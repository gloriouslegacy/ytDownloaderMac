//! ytd-engine: 큐 구동·항목 실행·도구 설치/교체·설정/기록 저장·업데이트 확인의 흐름을 둔다.
//! 외부 I/O 는 ytd-core 의 포트 trait 로만 한다(docs/design/baseline.md D1·D2).

mod api;
pub mod download_job;
pub mod history_service;
pub mod queue_runner;
pub mod settings_service;
pub mod tool_manager;
pub mod update_check;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Instant;

use async_trait::async_trait;
use tokio::task::{JoinError, JoinHandle, JoinSet};
use ytd_core::dto::{Event, ToolsPhase, ToolsState, UnixMillis};
use ytd_core::ports::{Clock, EventSink, Fs, Http, ProcessRunner, Store};
use ytd_core::tools::Platform;

pub use api::EnqueueResult;
use history_service::HistoryService;
use queue_runner::{FinishedHook, FinishedRecord, QueueHandle, spawn_queue};
use settings_service::SettingsService;
use tool_manager::{IdleProbe, ToolManager};
pub use tool_manager::{ToolsOutcome, ToolsReport, ToolsTarget};

/// 포트 6종(baseline.md D2·추가 결정). 실제 구현은 desktop 이, 가짜는 테스트가 주입한다.
#[derive(Clone)]
pub struct Ports {
    pub runner: Arc<dyn ProcessRunner>,
    pub http: Arc<dyn Http>,
    pub store: Arc<dyn Store>,
    pub fs: Arc<dyn Fs>,
    pub clock: Arc<dyn Clock>,
    pub sink: Arc<dyn EventSink>,
}

/// desktop 이 구해 주입하는 경로(baseline.md D2 "앱 데이터 경로").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// `bin/`·`tmp/`·`settings.json`·`history.json`·`tools.json` 이 놓이는 앱 데이터 폴더.
    pub app_data: PathBuf,
    /// 기본 저장 폴더.
    pub download_dir: PathBuf,
    /// 도구 소스 표 키(V3).
    pub platform: Platform,
}

/// engine 공개 API(시작·종료는 여기, 명령 메서드는 api.rs). desktop 은 `start` 한 번 뒤 명령을 위임한다.
pub struct Engine {
    /// `sink` 는 `tools:state` 를 기억하는 `ToolsTracker` 로 감싼 것.
    ports: Ports,
    paths: Paths,
    settings: Arc<SettingsService>,
    history: Arc<HistoryService>,
    queue: QueueHandle,
    tools: Arc<ToolManager>,
    tracker: Arc<ToolsTracker>,
    next_id: AtomicU64,
    /// `enqueue` 의 중복 판정 스냅샷~큐 추가 구간(F3).
    enqueue_lock: tokio::sync::Mutex<()>,
    /// 진행 중인 기록 저장 태스크. `shutdown` 이 큐 종료 뒤 모두 기다린다(F7).
    recording: Arc<StdMutex<JoinSet<()>>>,
    /// 시작 때 띄운 도구 설치·앱 확인 태스크. `shutdown` 이 중단한다(F13).
    background: StdMutex<Vec<JoinHandle<()>>>,
}

impl Engine {
    /// 설정·기록 읽기 → `tmp/`·`bin/.staging/` 잔여물 청소 → 큐 액터 → 백그라운드로 도구 설치(이어서
    /// 24h 자동 확인)·앱 업데이트 확인 1회(F1·F2·F12). 백그라운드 결과는 이벤트로만 알린다.
    pub async fn start(ports: Ports, paths: Paths) -> Self {
        let started = Instant::now();
        let tracker = Arc::new(ToolsTracker {
            inner: ports.sink.clone(),
            last: StdMutex::new(ToolsState {
                phase: ToolsPhase::Missing,
                progress: Default::default(),
                error: None,
                versions: Default::default(),
                ytdlp_checked_at: None,
            }),
        });
        let ports = Ports {
            sink: tracker.clone(),
            ..ports
        };
        let settings = Arc::new(SettingsService::load(&ports, &paths).await);
        let history = Arc::new(HistoryService::load(&ports).await);
        let bin = paths.app_data.join("bin");
        for dir in [paths.app_data.join("tmp"), bin.join(".staging")] {
            remove_leftovers(&*ports.fs, &dir, "startup").await;
        }
        let recording = Arc::default();
        let hook = Arc::new(RecordHistory(history.clone(), Arc::clone(&recording)));
        let queue = spawn_queue(&ports, &paths, hook);
        let idle = Arc::new(QueueIdle(queue.clone()));
        let tools = Arc::new(ToolManager::new(ports.clone(), paths.clone(), idle));
        let background = vec![
            tokio::spawn(startup_tools(tools.clone(), settings.clone())),
            tokio::spawn(api::startup_app_check(
                ports.http.clone(),
                ports.sink.clone(),
            )),
        ];
        let dur_ms = started.elapsed().as_millis() as u64;
        tracing::info!(op = "startup", platform = ?paths.platform, dur_ms, "engine started");
        Self {
            ports,
            paths,
            settings,
            history,
            queue,
            tools,
            tracker,
            next_id: AtomicU64::new(1),
            enqueue_lock: Default::default(),
            recording,
            background: StdMutex::new(background),
        }
    }

    /// F13: 시작 태스크(도구 설치 포함) 중단 → 진행 항목 terminate(3초)·`tmp/<id>` 삭제 → 진행 중 기록 저장
    /// 대기(F7) → `bin/.staging/` 삭제.
    /// 이후 큐 명령은 `QueueClosed` 오류. 두 번 불러도 된다.
    pub async fn shutdown(&self) {
        let started = Instant::now();
        let tasks =
            std::mem::take(&mut *self.background.lock().expect("background mutex poisoned"));
        for task in tasks {
            task.abort();
        }
        if self.queue.shutdown().await.is_err() {
            tracing::debug!(op = "shutdown", "queue already stopped");
        }
        // 큐가 멈춰 새 기록은 생기지 않는다. 진행 중인 저장을 끝까지 기다린다(F7).
        let mut recording = std::mem::take(&mut *lock_recording(&self.recording));
        while let Some(joined) = recording.join_next().await {
            log_record_join(joined);
        }
        let staging = self.paths.app_data.join("bin").join(".staging");
        remove_leftovers(&*self.ports.fs, &staging, "shutdown").await;
        let dur_ms = started.elapsed().as_millis() as u64;
        tracing::info!(op = "shutdown", dur_ms, "engine shut down");
    }

    pub fn ports(&self) -> &Ports {
        &self.ports
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }
}

/// 마지막 `tools:state` 를 기억하고 그대로 넘기는 sink(bootstrap·enqueue 도구 준비 판정).
struct ToolsTracker {
    inner: Arc<dyn EventSink>,
    last: StdMutex<ToolsState>,
}

impl ToolsTracker {
    fn last(&self) -> ToolsState {
        self.last
            .lock()
            .expect("tools state mutex poisoned")
            .clone()
    }
}

impl EventSink for ToolsTracker {
    fn emit(&self, event: Event) {
        if let Event::ToolsState(state) = &event {
            *self.last.lock().expect("tools state mutex poisoned") = state.clone();
        }
        self.inner.emit(event);
    }
}

/// F7: 끝난 항목(완료·실패)을 기록에 더한다. 액터를 막지 않게 저장은 별도 태스크(`shutdown` 이 기다림).
struct RecordHistory(Arc<HistoryService>, Arc<StdMutex<JoinSet<()>>>);

impl FinishedHook for RecordHistory {
    fn on_finished(&self, record: FinishedRecord) {
        let history = self.0.clone();
        let path = record_path(&record);
        let FinishedRecord { spec, event, .. } = record;
        let mut tasks = lock_recording(&self.1);
        // 끝난 저장 태스크는 여기서 거둬 집합이 쌓이지 않게 한다.
        while let Some(joined) = tasks.try_join_next() {
            log_record_join(joined);
        }
        tasks.spawn(async move {
            // 저장 실패는 history_service 가 WARN 으로 남겼고 메모리 기록은 유지된다.
            let _ = history
                .add(event.title, spec.url, spec.format, event.ok, path)
                .await;
        });
    }
}

fn lock_recording(m: &StdMutex<JoinSet<()>>) -> std::sync::MutexGuard<'_, JoinSet<()>> {
    m.lock().expect("recording mutex poisoned")
}

/// 저장 태스크 패닉은 기록 1건 유실 — 사람이 볼 수 있게 남긴다.
fn log_record_join(joined: Result<(), JoinError>) {
    if let Err(e) = joined {
        tracing::error!(op = "history-add", error = %e, "history save task failed");
    }
}

/// 기록의 저장 경로: 파일 1개면 그 파일, 여러 개(재생목록·채널)면 공통 폴더, 없으면(실패 등) 저장 폴더.
fn record_path(record: &FinishedRecord) -> PathBuf {
    match record.files.as_slice() {
        [] => record.spec.options.save_dir.clone(),
        [one] => one.clone(),
        [first, rest @ ..] => {
            let mut dir = first.parent();
            while let Some(d) = dir.filter(|d| !rest.iter().all(|f| f.starts_with(d))) {
                dir = d.parent();
            }
            dir.map_or_else(|| record.spec.options.save_dir.clone(), Path::to_path_buf)
        }
    }
}

/// F2 교체 전 유휴 질의.
struct QueueIdle(QueueHandle);

#[async_trait]
impl IdleProbe for QueueIdle {
    async fn is_idle(&self) -> bool {
        // 액터가 멈췄으면(종료 중) 교체하지 않는다.
        self.0.is_idle().await.unwrap_or(false)
    }
}

/// F1 설치 → 성공이면 확인 시각 기록 → F2 24h 자동 확인. 설치 실패는 tool_manager 가 로그·이벤트로
/// 알렸고, 자동 확인이 그 오류 표시를 덮지 않게 건너뛴다.
async fn startup_tools(tools: Arc<ToolManager>, settings: Arc<SettingsService>) {
    let Ok(report) = tools.install().await else {
        return;
    };
    record_checked(&settings, report.checked_at).await;
    let last = settings.get().await.ytdlp_checked_at;
    if let Some(Ok(report)) = tools.auto_check(last).await {
        record_checked(&settings, report.checked_at).await;
    }
}

/// yt-dlp 확인 성공 시각을 설정에 남긴다(F2).
async fn record_checked(settings: &SettingsService, at: Option<UnixMillis>) {
    if let Some(at) = at {
        // 저장 실패는 settings_service 가 WARN 으로 남겼다. 다음 시작 때 다시 확인한다.
        let _ = settings.set_ytdlp_checked_at(at).await;
    }
}

/// 비정상 종료·중단 잔여 폴더 삭제. 실패해도 흐름은 계속한다.
async fn remove_leftovers(fs: &dyn Fs, dir: &Path, op: &'static str) {
    if let Err(e) = fs.remove_dir_all(dir).await {
        tracing::warn!(op, error = %e, "leftover cleanup failed");
    }
}
