//! F1 도구 설치·F2 도구 업데이트(tool_manager).

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use serde_json::json;
use support::{FakeFs, FakeHttp, Fakes, Script, T0, fake_sha256, paths};
use ytd_core::dto::{Event, ToolId, ToolsPhase};
use ytd_core::ports::{ByteProgress, Fs, Http, HttpError, Loaded};
use ytd_core::tools::{ToolSource, ToolSpec, sources};
use ytd_engine::tool_manager::{
    IdleProbe, ToolManager, ToolsError, ToolsFailure, ToolsOutcome, ToolsReport, ToolsTarget,
};

const HOUR: i64 = 60 * 60 * 1000;

struct Idle(AtomicBool);

#[async_trait]
impl IdleProbe for Idle {
    async fn is_idle(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// 지정 URL 의 download 가 부분 파일을 쓴 뒤 끊긴다(T1.2). 나머지는 FakeHttp 그대로.
struct CutHttp {
    inner: Arc<FakeHttp>,
    fs: Arc<FakeFs>,
    cut_url: String,
}

#[async_trait]
impl Http for CutHttp {
    async fn resolve_redirect(&self, url: &str) -> Result<String, HttpError> {
        self.inner.resolve_redirect(url).await
    }
    async fn get_text(&self, url: &str) -> Result<String, HttpError> {
        self.inner.get_text(url).await
    }
    async fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &ByteProgress<'_>,
    ) -> Result<u64, HttpError> {
        if url != self.cut_url {
            return self.inner.download(url, dest, on_progress).await;
        }
        self.fs.put_file(dest, b"part");
        on_progress(4, Some(10));
        Err(HttpError::Network {
            url: url.into(),
            message: "reset".into(),
        })
    }
}

fn manager(f: &Fakes, idle: bool) -> ToolManager {
    ToolManager::new(f.ports(), paths(), Arc::new(Idle(AtomicBool::new(idle))))
}

fn specs() -> [ToolSpec; 4] {
    sources(paths().platform)
}

fn spec(tool: ToolId) -> ToolSpec {
    specs().into_iter().find(|s| s.tool == tool).unwrap()
}

fn bin(spec: &ToolSpec) -> PathBuf {
    PathBuf::from("/app/bin").join(spec.exe_name)
}

/// 리다이렉트·체크섬·파일을 표에 올리고 최종 다운로드 URL 을 돌려준다.
fn serve(f: &Fakes, spec: &ToolSpec, version: &str, bytes: &[u8], checksum: &str) -> String {
    let location = match spec.source {
        ToolSource::GithubLatest { repo, asset, .. } => {
            format!("https://github.com/{repo}/releases/download/{version}/{asset}")
        }
        ToolSource::RiedlLatest { os, arch, asset } => {
            format!("https://ffmpeg.martin-riedl.de/download/{os}/{arch}/1795_{version}/{asset}")
        }
    };
    let r = spec.source.resolve(&location).unwrap();
    f.http.redirect(&spec.source.latest_url(), &location);
    let sums = format!("{checksum}  {}\n", spec.source.asset());
    f.http.text(&r.checksum_url, &sums);
    f.http.file(&r.url, bytes);
    r.url
}

/// 올바른 체크섬으로 올리고 버전 명령 성공 대본을 넣는다.
fn serve_ok(f: &Fakes, spec: &ToolSpec, version: &str, bytes: &[u8]) -> String {
    f.runner.push(Script::new(0, &[version]));
    serve(f, spec, version, bytes, &fake_sha256(bytes))
}

/// 4개를 v1 로 설치해 둔 상태.
fn installed(f: &Fakes) {
    for s in specs() {
        f.fs.put_file(&bin(&s), b"old");
    }
    let versions = json!({"ytdlp": "1", "ffmpeg": "1", "ffprobe": "1", "deno": "1"});
    f.store.set("tools.json", Loaded::Value(versions));
}

async fn staging_gone(f: &Fakes) -> bool {
    !f.fs.exists(Path::new("/app/bin/.staging")).await.unwrap()
}

fn last_state(f: &Fakes) -> ytd_core::dto::ToolsState {
    match f.sink.events().pop() {
        Some(Event::ToolsState(s)) => s,
        other => panic!("last event: {other:?}"),
    }
}

fn failed(code: ToolsFailure, tool: ToolId) -> Result<ToolsReport, ToolsError> {
    let tool = Some(tool);
    Err(ToolsError { code, tool })
}

#[tokio::test]
async fn t1_1_installs_all_four_executable() {
    let f = Fakes::new();
    for s in specs() {
        serve_ok(&f, &s, "1", s.exe_name.as_bytes());
    }
    let report = manager(&f, true).install().await.unwrap();

    assert_eq!(report.outcome, ToolsOutcome::Updated);
    assert_eq!(report.checked_at, Some(T0));
    for s in specs() {
        let tool = s.tool;
        let got = f.fs.read(&bin(&s));
        assert_eq!(got.as_deref(), Some(s.exe_name.as_bytes()), "{tool:?}");
        assert!(f.fs.is_executable(&bin(&s)), "{tool:?}");
        assert_eq!(report.versions[&tool], "1");
    }
    let spawned = f.runner.spawned();
    let flags: Vec<_> = spawned.iter().map(|p| p.args[0].clone()).collect();
    assert_eq!(flags, ["--version", "-version", "-version", "--version"]);
    let calls = f.fs.calls();
    let unquarantined = calls.iter().filter(|(op, _)| *op == "remove_quarantine");
    assert_eq!(unquarantined.count(), 4);
    let versions = json!({"ytdlp": "1", "ffmpeg": "1", "ffprobe": "1", "deno": "1"});
    assert_eq!(f.store.get("tools.json"), Some(versions));
    assert!(staging_gone(&f).await);
    let state = last_state(&f);
    let got = (state.phase, state.error, state.ytdlp_checked_at);
    assert_eq!(got, (ToolsPhase::Ready, None, Some(T0)));
}

#[tokio::test]
async fn t1_2_download_cut_leaves_no_partial_file() {
    let f = Fakes::new();
    let mut urls: Vec<String> = specs().iter().map(|s| serve_ok(&f, s, "1", b"x")).collect();
    let cut_url = urls.swap_remove(1); // ffmpeg
    let (inner, fs) = (f.http.clone(), f.fs.clone());
    let mut ports = f.ports();
    ports.http = Arc::new(CutHttp { inner, fs, cut_url });
    let tm = ToolManager::new(ports, paths(), Arc::new(Idle(AtomicBool::new(true))));

    let got = tm.install().await;

    assert_eq!(got, failed(ToolsFailure::Network, ToolId::Ffmpeg));
    assert!(staging_gone(&f).await, "받다 만 파일 없음");
    for s in specs() {
        assert_eq!(f.fs.read(&bin(&s)), None, "{:?} 교체 없음", s.tool);
    }
    let state = last_state(&f);
    assert_eq!(state.phase, ToolsPhase::Failed);
    assert_eq!(state.error.unwrap().code, "Network");
}

#[tokio::test]
async fn t1_4_installed_tools_are_not_downloaded() {
    let f = Fakes::new();
    installed(&f);
    let report = manager(&f, true).install().await.unwrap();

    assert_eq!(report.outcome, ToolsOutcome::Latest);
    assert_eq!(report.checked_at, None);
    assert!(f.http.requests().is_empty());
    assert!(f.runner.spawned().is_empty());
    assert_eq!(last_state(&f).phase, ToolsPhase::Ready);
}

#[tokio::test]
async fn t1_5_checksum_mismatch_deletes_file() {
    let f = Fakes::new();
    for s in specs() {
        serve_ok(&f, &s, "1", b"bin");
    }
    serve(&f, &spec(ToolId::Deno), "1", b"bin", &"0".repeat(64));

    let got = manager(&f, true).install().await;

    assert_eq!(got, failed(ToolsFailure::ChecksumMismatch, ToolId::Deno));
    assert!(staging_gone(&f).await);
    assert_eq!(f.fs.read(&bin(&spec(ToolId::Deno))), None);
    assert_eq!(last_state(&f).error.unwrap().code, "ChecksumMismatch");
}

#[tokio::test]
async fn t2_1_failed_version_check_keeps_old_tool() {
    let f = Fakes::new();
    installed(&f);
    let ytdlp = spec(ToolId::YtDlp);
    serve(&f, &ytdlp, "2", b"new", &fake_sha256(b"new"));
    f.runner.push(Script::new(1, &[]));

    let got = manager(&f, true).update(ToolsTarget::YtDlp).await;

    assert_eq!(got, failed(ToolsFailure::VersionCheckFailed, ToolId::YtDlp));
    assert_eq!(f.fs.read(&bin(&ytdlp)).as_deref(), Some(&b"old"[..]));
    assert_eq!(f.store.get("tools.json").unwrap()["ytdlp"], "1");
    assert!(staging_gone(&f).await);
    let state = last_state(&f);
    assert_eq!(state.phase, ToolsPhase::Ready, "기존 도구 계속 사용");
    assert_eq!(state.error.unwrap().code, "VersionCheckFailed");
}

#[tokio::test]
async fn t2_1_media_pair_replaced_only_when_both_pass() {
    let f = Fakes::new();
    installed(&f);
    serve_ok(&f, &spec(ToolId::Ffmpeg), "2", b"new");
    let new = fake_sha256(b"new");
    serve(&f, &spec(ToolId::Ffprobe), "2", b"new", &new);
    f.runner.push(Script::new(1, &[]));

    let got = manager(&f, true).update(ToolsTarget::Media).await;

    let want = failed(ToolsFailure::VersionCheckFailed, ToolId::Ffprobe);
    assert_eq!(got, want);
    for tool in [ToolId::Ffmpeg, ToolId::Ffprobe, ToolId::Deno] {
        let kept = f.fs.read(&bin(&spec(tool)));
        assert_eq!(kept.as_deref(), Some(&b"old"[..]), "{tool:?}");
    }
}

#[tokio::test]
async fn t2_2_auto_check_only_after_24h() {
    let f = Fakes::new();
    installed(&f);
    let tm = manager(&f, true);
    assert_eq!(tm.auto_check(Some(T0 - 23 * HOUR)).await, None);
    assert!(f.http.requests().is_empty(), "24시간 안엔 확인 요청 없음");

    serve(&f, &spec(ToolId::YtDlp), "1", b"old", &fake_sha256(b"old"));
    let report = tm.auto_check(Some(T0 - 25 * HOUR)).await.unwrap().unwrap();
    assert_eq!(report.outcome, ToolsOutcome::Latest);
    assert_eq!(report.checked_at, Some(T0));
    assert_eq!(f.http.requests().len(), 1, "같은 버전이면 받지 않음");
}

#[tokio::test]
async fn t2_3_busy_queue_refuses_replace() {
    let f = Fakes::new();
    installed(&f);
    let ytdlp = spec(ToolId::YtDlp);
    serve_ok(&f, &ytdlp, "2", b"new");
    let tm = manager(&f, false);

    let busy = Err(ToolsError {
        code: ToolsFailure::QueueBusy,
        tool: None,
    });
    assert_eq!(tm.update(ToolsTarget::YtDlp).await, busy);
    assert_eq!(f.fs.read(&bin(&ytdlp)).as_deref(), Some(&b"old"[..]));
    assert_eq!(f.store.get("tools.json").unwrap()["ytdlp"], "1");
    assert!(staging_gone(&f).await);

    f.runner.push(Script::new(0, &["2"]));
    let auto = tm.auto_check(None).await.unwrap();
    assert_eq!(auto, busy, "자동 확인도 거부·시각 미갱신");
    assert_eq!(last_state(&f).error, None, "자동이면 사유는 로그에만");
}
