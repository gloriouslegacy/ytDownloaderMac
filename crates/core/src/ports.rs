//! I/O 포트 trait(baseline.md D2). 실제 구현은 platform·desktop, 가짜는 engine 테스트.
//! ProcessRunner 시그니처는 docs/design/process-control.md "포트" 절을 따른다.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;

use crate::dto::{Event, UnixMillis};

/// 실행할 프로세스. 셸을 거치지 않는다(argv 배열).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// 추가·덮어쓸 환경변수(예: `PATH=<bin>:/usr/bin:/bin`).
    pub env: Vec<(OsString, OsString)>,
    pub cwd: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Out,
    Err,
}

/// 출력 줄 콜백. 메인 스레드가 아닌 읽기 태스크에서 불린다(Q1).
pub type LineSink = Box<dyn Fn(Stream, String) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitInfo {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminateReport {
    /// grace 안에 끝나지 않아 SIGKILL 을 썼는지.
    pub forced: bool,
    pub ms: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum SpawnError {
    /// 실행 파일 없음 → FailureReason::ToolMissing(F4).
    #[error("program not found: {}", program.display())]
    NotFound { program: PathBuf },
    #[error("spawn failed: {}: {message}", program.display())]
    Io { program: PathBuf, message: String },
}

/// 띄운 프로세스(그룹) 1개. `wait` 중에도 `terminate` 할 수 있게 `&self`.
#[async_trait]
pub trait ProcHandle: Send + Sync {
    async fn wait(&self) -> ExitInfo;
    /// 그룹 전체에 SIGTERM → grace 뒤 남으면 SIGKILL.
    async fn terminate(&self, grace: Duration) -> TerminateReport;
}

pub trait ProcessRunner: Send + Sync {
    fn spawn(&self, spec: ProcSpec, on_line: LineSink) -> Result<Box<dyn ProcHandle>, SpawnError>;
}

/// 받은 바이트·전체 바이트(모르면 None) 콜백. `'a` 로 호출부 로컬을 빌릴 수 있다.
pub type ByteProgress<'a> = dyn Fn(u64, Option<u64>) + Send + Sync + 'a;

/// F1 예외 구분: 네트워크(`Network`·`Timeout`)·HTTP 4xx·5xx(`Status`)·로컬 쓰기(`Io`)·응답 이상(`Invalid`).
/// 사유 코드 매핑은 tools-provisioning.md 결과 절.
#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    /// 연결 실패·DNS·연결 끊김.
    #[error("network error: {url}: {message}")]
    Network { url: String, message: String },
    /// 연결·메타 요청 시간 초과 또는 다운로드 무수신.
    #[error("timeout: {url}")]
    Timeout { url: String },
    #[error("http status {status}: {url}")]
    Status { url: String, status: u16 },
    /// 받은 파일을 로컬에 만들거나 쓰지 못함(쓰기 권한 없음 등).
    #[error("local io failed: {}: {message}", path.display())]
    Io { path: PathBuf, message: String },
    /// Location 없음·본문 상한 초과·UTF-8 아님 등 쓸 수 없는 응답.
    #[error("invalid response: {url}: {message}")]
    Invalid { url: String, message: String },
}

/// 연결 10초·메타 요청 15초·다운로드 30초 무수신 실패, 자동 재시도 없음(D2).
#[async_trait]
pub trait Http: Send + Sync {
    /// 리다이렉트를 따르지 않고 `Location` 값을 돌려준다. 3xx 가 아니면 Status 오류.
    async fn resolve_redirect(&self, url: &str) -> Result<String, HttpError>;
    /// 체크섬 파일 같은 작은 텍스트 본문.
    async fn get_text(&self, url: &str) -> Result<String, HttpError>;
    /// `dest` 에 받아 쓰고 받은 바이트 수를 돌려준다.
    async fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &ByteProgress<'_>,
    ) -> Result<u64, HttpError>;
}

/// `Store::load` 결과. Corrupt 면 구현이 이미 `<name>.bak` 으로 옮겼다(F7·F9).
#[derive(Debug, Clone, PartialEq)]
pub enum Loaded {
    Missing,
    Corrupt,
    Value(serde_json::Value),
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("store read failed: {name}: {message}")]
    Read { name: String, message: String },
    #[error("store write failed: {name}: {message}")]
    Write { name: String, message: String },
}

/// 앱 데이터 폴더의 JSON 파일(`settings.json`·`history.json`·`tools.json`). 쓰기는 원자적.
#[async_trait]
pub trait Store: Send + Sync {
    async fn load(&self, name: &str) -> Result<Loaded, StoreError>;
    async fn save(&self, name: &str, value: &serde_json::Value) -> Result<(), StoreError>;
}

/// `FsError` 종류. 쓰기 검사(F3·F9)는 Missing·NotDirectory·NotWritable 을 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsErrorKind {
    Missing,
    NotDirectory,
    /// 권한 거부(TCC 포함)·쓰기 검사 임시 파일 생성 실패.
    NotWritable,
    /// zip 손상·멤버 없음·상한 초과·위험 항목(F1 "압축 해제 실패").
    Extract,
    /// 그 밖의 입출력 실패.
    Io,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("fs {kind:?}: {}: {message}", path.display())]
pub struct FsError {
    pub kind: FsErrorKind,
    pub path: PathBuf,
    pub message: String,
}

/// 도구 설치(staging → 검증 → 해제 → 0755 → quarantine → rename)·항목 임시 폴더·저장 폴더 쓰기 검사·
/// 시작 시 staging 청소에 쓰는 파일 조작(baseline.md 추가 결정).
#[async_trait]
pub trait Fs: Send + Sync {
    async fn create_dir_all(&self, path: &Path) -> Result<(), FsError>;
    /// 없으면 성공.
    async fn remove_dir_all(&self, path: &Path) -> Result<(), FsError>;
    /// 같은 볼륨 안 원자 교체(대상이 있으면 덮어쓴다).
    async fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError>;
    /// 권한 0755.
    async fn set_executable(&self, path: &Path) -> Result<(), FsError>;
    /// macOS `com.apple.quarantine` 제거, 속성이 없거나 다른 OS 면 성공.
    async fn remove_quarantine(&self, path: &Path) -> Result<(), FsError>;
    /// 소문자 hex 64자.
    async fn sha256_file(&self, path: &Path) -> Result<String, FsError>;
    /// zip 에서 파일 이름이 `exe_name` 인 멤버 하나를 `dest` 에 0755 로 꺼낸다.
    async fn unzip_single(&self, zip: &Path, exe_name: &str, dest: &Path) -> Result<(), FsError>;
    /// 폴더에 실제 임시 파일을 만들고 지워 본다.
    async fn check_writable(&self, dir: &Path) -> Result<(), FsError>;
    async fn exists(&self, path: &Path) -> Result<bool, FsError>;
}

pub trait Clock: Send + Sync {
    fn now(&self) -> UnixMillis;
}

/// emit 실패는 구현이 로그만 남긴다(D2).
pub trait EventSink: Send + Sync {
    fn emit(&self, event: Event);
}
