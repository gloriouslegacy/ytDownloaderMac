//! 항목 1개 실행 (F4·F5·F6, docs/design/process-control.md "항목 실행"):
//! `tmp/<id>` 생성 → yt-dlp spawn → 줄마다 진행·로그 이벤트 → 종료 판정 → `tmp/<id>` 삭제.
//! 큐 상태는 바꾸지 않는다 — 결과를 [`JobOutcome`] 으로 queue_runner 에 돌려준다.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::watch;
use tracing::Instrument;
use ytd_core::args::{self, ToolPaths};
use ytd_core::dto::{Event, FailureReason, ItemId, LogLines, QueueProgress, Stage};
use ytd_core::failure;
use ytd_core::ports::{
    EventSink, ExitInfo, Fs, LineSink, ProcHandle, ProcSpec, ProcessRunner, SpawnError,
};
use ytd_core::progress::{self, ProgressEvent};
use ytd_core::queue::{Exit, ItemSpec};

/// 실패 사유·로그용으로 보관하는 마지막 줄 수.
const KEEP_LINES: usize = 50;
/// 건너뛰기·전체 중지·종료 때 SIGTERM 뒤 SIGKILL 까지의 유예(F4·Q2).
const GRACE: Duration = Duration::from_secs(3);
/// 같은 경로에 이미 있어 받지 않았다는 yt-dlp 줄(F5) [추정, 5단계 실측].
const ALREADY_LINE: &str = "has already been downloaded";

/// 작업에 필요한 포트와 앱 데이터 경로.
pub(crate) struct JobCtx {
    pub runner: Arc<dyn ProcessRunner>,
    pub fs: Arc<dyn Fs>,
    pub sink: Arc<dyn EventSink>,
    pub app_data: PathBuf,
}

/// 작업 결과: 큐에 넣을 종료 판정과 옮겨진 최종 파일 경로(정규화됨, F7 저장 경로용).
pub(crate) struct JobOutcome {
    pub id: ItemId,
    pub exit: Exit,
    pub files: Vec<PathBuf>,
}

/// 한 실행의 출력 상태. 실행마다 새로 만들어 재시도 때 이전 줄이 섞이지 않는다.
#[derive(Default)]
struct Output {
    tail: VecDeque<String>,
    files: Vec<PathBuf>,
    already: bool,
    /// 마커 n_entries 최댓값 = 하위 영상 전체 수(N). 추출 단계 실패 영상은 마커가 안 찍혀 마커 수로 세지 않는다.
    total: u32,
    /// `ERROR:` 줄 수 = 실패한 하위 영상 수(M).
    errors: u32,
    index: Option<u32>,
    count: Option<u32>,
}

/// 항목 하나를 끝까지 실행한다. `kill` 이 true 가 되거나 송신 측이 사라지면 프로세스 그룹을 종료한다.
pub(crate) async fn run(
    ctx: &JobCtx,
    spec: ItemSpec,
    mut kill: watch::Receiver<bool>,
    on_title: impl Fn(String) + Send + Sync + 'static,
) -> JobOutcome {
    let started = Instant::now();
    let tmp = tmp_dir(ctx, spec.id);
    let output = Arc::new(Mutex::new(Output::default()));
    let sink = line_sink(ctx.sink.clone(), spec.id, output.clone(), on_title);
    let result = execute(ctx, &spec, &tmp, &mut kill, sink).await;
    remove_tmp(ctx, &tmp).await;
    let mut out = std::mem::take(&mut *lock(&output));
    let exit = match result {
        Ok(info) => judge(info, &mut out, spec.options.max_n),
        Err(reason) => Exit::Failed(reason),
    };
    let dur_ms = started.elapsed().as_millis() as u64;
    match &exit {
        Exit::Done { already_exists } => tracing::info!(dur_ms, already_exists, "item done"),
        Exit::Failed(reason) => tracing::warn!(
            dur_ms,
            reason = ?reason,
            tail = ?Vec::from(out.tail),
            "item failed"
        ),
    }
    JobOutcome {
        id: spec.id,
        exit,
        files: out.files,
    }
}

/// 작업 태스크가 패닉해 [`run`] 이 결과를 못 냈을 때: `tmp/<id>` 를 지우고 실패로 끝낸다(F4·F5).
/// 떠 있던 프로세스는 [`TerminateOnDrop`] 이 종료한다.
pub(crate) async fn panicked(ctx: &JobCtx, id: ItemId) -> JobOutcome {
    remove_tmp(ctx, &tmp_dir(ctx, id)).await;
    let text = "internal error".into();
    JobOutcome {
        id,
        exit: Exit::Failed(FailureReason::Raw { text }),
        files: Vec::new(),
    }
}

fn tmp_dir(ctx: &JobCtx, id: ItemId) -> PathBuf {
    ctx.app_data.join("tmp").join(id.0.to_string())
}

async fn remove_tmp(ctx: &JobCtx, tmp: &Path) {
    if let Err(e) = ctx.fs.remove_dir_all(tmp).await {
        tracing::warn!(error = %e, "tmp cleanup failed");
    }
}

/// `tmp/<id>` 생성 → spawn → 종료(또는 종료 요청 시 terminate) 까지. 실행 전 실패는 사유로.
async fn execute(
    ctx: &JobCtx,
    spec: &ItemSpec,
    tmp: &Path,
    kill: &mut watch::Receiver<bool>,
    sink: LineSink,
) -> Result<ExitInfo, FailureReason> {
    ctx.fs.create_dir_all(tmp).await.map_err(|e| {
        tracing::warn!(error = %e, "tmp create failed");
        failure::map(&[&e.message])
    })?;
    let bin = ctx.app_data.join("bin");
    let paths = ToolPaths {
        bin_dir: bin.clone(),
        deno: bin.join("deno"),
        temp_dir: tmp.to_path_buf(),
    };
    let args = args::build(&spec.url, spec.format, &spec.options, &paths);
    tracing::info!(args = ?args::mask_for_log(&args), "item start");
    let mut path_env = bin.clone().into_os_string();
    path_env.push(":/usr/bin:/bin");
    let proc = ProcSpec {
        program: bin.join("yt-dlp"),
        args: args.into_iter().map(OsString::from).collect(),
        env: vec![("PATH".into(), path_env)],
        cwd: None,
    };
    let handle: Arc<dyn ProcHandle> = Arc::from(ctx.runner.spawn(proc, sink).map_err(|e| {
        tracing::warn!(error = %e, "spawn failed");
        match e {
            SpawnError::NotFound { .. } => FailureReason::ToolMissing,
            SpawnError::Io { message, .. } => failure::map(&[message]),
        }
    })?);
    let mut guard = TerminateOnDrop(Some(handle.clone()));
    let wait = handle.wait();
    tokio::pin!(wait);
    let info = tokio::select! {
        info = &mut wait => info,
        () = killed(kill) => {
            let report = handle.terminate(GRACE).await;
            tracing::info!(forced = report.forced, ms = report.ms, "item terminated");
            wait.await
        }
    };
    guard.0 = None;
    tracing::info!(code = ?info.code, signal = ?info.signal, "item exited");
    Ok(info)
}

/// 프로세스가 끝나기 전에 [`execute`] 가 버려지면(spawn 이후 작업 태스크 패닉 등) terminate 를 띄운다
/// — 러너에 kill_on_drop 이 없어 자식이 남지 않게 한다(F13·Q2).
struct TerminateOnDrop(Option<Arc<dyn ProcHandle>>);

impl Drop for TerminateOnDrop {
    fn drop(&mut self) {
        let Some(handle) = self.0.take() else {
            return;
        };
        // 패닉 되감기 중 다시 패닉하면 abort 되므로 런타임이 없을 때도 spawn 하지 않는다.
        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            tracing::error!("no runtime to terminate orphaned item process");
            return;
        };
        let terminate = async move {
            let report = handle.terminate(GRACE).await;
            tracing::warn!(forced = report.forced, ms = report.ms, "orphan terminated");
        };
        rt.spawn(terminate.in_current_span());
    }
}

/// 종료 요청(true) 또는 송신 측(액터)이 사라짐 — 둘 다 종료한다(Q2).
async fn killed(kill: &mut watch::Receiver<bool>) {
    // Err = 송신 측 없음 → 종료 쪽으로 판정.
    let _ = kill.wait_for(|k| *k).await;
}

/// 줄마다: `log:lines` 발행, 보관, 진행 해석 → `queue:progress`, 마커 제목(재생목록 우선) → `on_title`.
fn line_sink(
    sink: Arc<dyn EventSink>,
    id: ItemId,
    output: Arc<Mutex<Output>>,
    on_title: impl Fn(String) + Send + Sync + 'static,
) -> LineSink {
    Box::new(move |_stream, line| {
        let (progress, title) = lock(&output).push(id, &line);
        sink.emit(Event::LogLines(LogLines {
            id,
            lines: vec![line],
        }));
        if let Some(p) = progress {
            sink.emit(Event::QueueProgress(p));
        }
        if let Some(t) = title {
            on_title(t);
        }
    })
}

impl Output {
    fn push(&mut self, id: ItemId, line: &str) -> (Option<QueueProgress>, Option<String>) {
        if self.tail.len() == KEEP_LINES {
            self.tail.pop_front();
        }
        self.tail.push_back(line.to_string());
        let trimmed = line.trim();
        self.errors += u32::from(trimmed.starts_with("ERROR:"));
        self.already |= trimmed.contains(ALREADY_LINE);
        let mut progress = QueueProgress {
            id,
            percent: None,
            speed: None,
            eta: None,
            index: self.index,
            count: self.count,
            stage: Stage::Downloading,
        };
        match progress::parse_line(line) {
            None => (None, None),
            Some(ProgressEvent::Download {
                percent,
                speed,
                eta,
            }) => (
                Some(QueueProgress {
                    percent,
                    speed,
                    eta,
                    ..progress
                }),
                None,
            ),
            Some(ProgressEvent::Item {
                index,
                count,
                playlist_title,
                title,
            }) => {
                (self.index, self.count) = (index, count);
                self.total = self.total.max(count.unwrap_or(0));
                (progress.index, progress.count) = (index, count);
                // 재생목록·채널 항목 제목은 재생목록 제목으로 고정(F4). 하위 영상 제목은
                // 진행 이벤트에 자리가 없어 버린다(로그 줄에는 남는다).
                (Some(progress), playlist_title.or(title))
            }
            Some(ProgressEvent::File { path }) => {
                // `//` 등은 구조화 폴더의 빈 재생목록 단계에서 생긴다 → components 로 정규화.
                self.files.push(Path::new(&path).components().collect());
                (None, None)
            }
            Some(ProgressEvent::Stage(stage)) => (Some(QueueProgress { stage, ..progress }), None),
        }
    }
}

/// 종료 코드 0 → 완료(단일 영상이 이미 있으면 "이미 있음"). 그 밖 → 하위 영상 일부 실패면
/// Partial(0<M<N), 아니면 F4 표 매핑. N 은 n_entries(자르기 전 전체 수일 수 있음)를 `--playlist-items 1:max_n` 으로 제한.
fn judge(info: ExitInfo, out: &mut Output, max_n: u16) -> Exit {
    if info.code == Some(0) {
        return Exit::Done {
            already_exists: out.already && out.count.is_none(),
        };
    }
    let total = out.total.min(u32::from(max_n));
    if out.errors > 0 && out.errors < total {
        return Exit::Failed(FailureReason::Partial {
            failed: out.errors,
            total,
        });
    }
    Exit::Failed(failure::map(out.tail.make_contiguous()))
}

fn lock(m: &Mutex<Output>) -> std::sync::MutexGuard<'_, Output> {
    m.lock().expect("job output mutex poisoned")
}
