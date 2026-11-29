//! 점검 시나리오: 도구 설치 → 포맷 7종 다운로드 → 건너뛰기·전체 중지 → shutdown 후 프로세스 잔존 0 확인.
//! 이벤트는 main 의 sink 가 채널로 넘긴다. 결과는 시나리오별 `PASS|FAIL 이름 내용` 한 줄.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Instant, sleep, timeout_at};
use ytd_core::dto::{ErrorDto, Event, ItemId, ItemState, ToolsPhase};
use ytd_core::format::Format;
use ytd_engine::Engine;

const TOOLS_TIMEOUT: Duration = Duration::from_secs(600);
const FORMAT_TIMEOUT: Duration = Duration::from_secs(300);
const STATE_TIMEOUT: Duration = Duration::from_secs(60);
const LEFTOVER_GRACE: Duration = Duration::from_secs(3);
const TOOL_NAMES: [&str; 3] = ["yt-dlp", "ffmpeg", "deno"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Tools,
    Formats,
    Cancel,
    All,
}

impl Command {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "tools" => Ok(Self::Tools),
            "formats" => Ok(Self::Formats),
            "cancel" => Ok(Self::Cancel),
            "all" => Ok(Self::All),
            _ => Err(format!("알 수 없는 명령: {s}")),
        }
    }
}

/// 시나리오 결과 한 줄.
pub struct Outcome {
    pub ok: bool,
    line: String,
}

impl Outcome {
    fn new(name: &str, result: Result<String, String>) -> Self {
        match result {
            Ok(detail) => Self {
                ok: true,
                line: format!("PASS {name} {detail}"),
            },
            Err(reason) => Self {
                ok: false,
                line: format!("FAIL {name} {reason}"),
            },
        }
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.line)
    }
}

pub struct Harness {
    engine: Engine,
    events: UnboundedReceiver<Event>,
    url: String,
    out: PathBuf,
}

impl Harness {
    pub fn new(
        engine: Engine,
        events: UnboundedReceiver<Event>,
        url: String,
        out: PathBuf,
    ) -> Self {
        Self {
            engine,
            events,
            url,
            out,
        }
    }

    /// 모든 명령은 도구 준비를 먼저 확인한다(enqueue 전제). 끝에 항상 shutdown(두 번 불러도 됨).
    pub async fn run(&mut self, command: Command) -> Vec<Outcome> {
        let tools = self.wait_tools().await;
        let ready = tools.is_ok();
        let mut results = vec![Outcome::new("tools", tools)];
        if ready && matches!(command, Command::Formats | Command::All) {
            for format in Format::ALL {
                let result = self.download(format).await;
                results.push(Outcome::new(&format!("formats:{format:?}"), result));
            }
        }
        if ready && matches!(command, Command::Cancel | Command::All) {
            results.extend(self.cancel().await);
        }
        self.engine.shutdown().await;
        results
    }

    /// `tools:state` 가 ready 가 될 때까지 기다려 도구 4종 버전을 돌려준다.
    async fn wait_tools(&mut self) -> Result<String, String> {
        let mut state = self.engine.bootstrap().await.map_err(dto)?.tools;
        if !matches!(state.phase, ToolsPhase::Ready | ToolsPhase::Failed) {
            state = self
                .wait_for(TOOLS_TIMEOUT, "tools:state ready", |e| match e {
                    Event::ToolsState(s)
                        if matches!(s.phase, ToolsPhase::Ready | ToolsPhase::Failed) =>
                    {
                        Some(s)
                    }
                    _ => None,
                })
                .await?;
        }
        if state.phase == ToolsPhase::Failed {
            return Err(format!("tools failed: {:?}", state.error));
        }
        if state.versions.len() != 4 {
            return Err(format!(
                "expected 4 tool versions, got {:?}",
                state.versions
            ));
        }
        let versions: Vec<String> = state
            .versions
            .iter()
            .map(|(id, v)| format!("{id:?}={v}"))
            .collect();
        Ok(versions.join(" "))
    }

    /// 포맷 1개를 받아 새로 생긴 파일의 경로·크기·확장자를 돌려준다.
    async fn download(&mut self, format: Format) -> Result<String, String> {
        let before: HashSet<PathBuf> = list_files(&self.out)?.into_iter().collect();
        let id = self.enqueue_one(format).await?;
        let finished = self
            .wait_for(FORMAT_TIMEOUT, "item:finished", |e| match e {
                Event::ItemFinished(f) if f.id == id => Some(f),
                _ => None,
            })
            .await?;
        if !finished.ok {
            return Err(format!("id={} failed: {:?}", id.0, finished.reason));
        }
        let new: Vec<String> = list_files(&self.out)?
            .iter()
            .filter(|p| !before.contains(*p))
            .map(|p| describe(p))
            .collect();
        if new.is_empty() {
            return Err(format!(
                "id={} ok but no new file in {} (already exists?)",
                id.0,
                self.out.display()
            ));
        }
        Ok(new.join(", "))
    }

    /// 진행 중 건너뛰기 → 진행 중 전체 중지 → shutdown → 도구 프로세스 잔존 0.
    async fn cancel(&mut self) -> Vec<Outcome> {
        let skip = self.cancel_running(Format::Best, |e, id| e.skip(id)).await;
        let stop = self.cancel_running(Format::P720, |e, _| e.stop_all()).await;
        self.engine.shutdown().await;
        vec![
            Outcome::new("cancel:skip", skip),
            Outcome::new("cancel:stop_all", stop),
            Outcome::new("cancel:no-leftover", no_leftover().await),
        ]
    }

    /// 항목을 넣고 Running 이 되면 `cancel` 을 불러 Skipped 로 끝나는지 본다.
    async fn cancel_running(
        &mut self,
        format: Format,
        cancel: fn(&Engine, ItemId) -> Result<(), ErrorDto>,
    ) -> Result<String, String> {
        let id = self.enqueue_one(format).await?;
        self.wait_for(STATE_TIMEOUT, "running", |e| {
            item_state(e, id).filter(|s| *s == ItemState::Running)
        })
        .await?;
        let running = tool_procs().map_err(|e| format!("read /proc: {e}"))?.len();
        cancel(&self.engine, id).map_err(dto)?;
        let state = self
            .wait_for(STATE_TIMEOUT, "state after cancel", |e| {
                item_state(e, id).filter(|s| *s != ItemState::Running)
            })
            .await?;
        match state {
            ItemState::Skipped => Ok(format!("id={} tool procs while running={running}", id.0)),
            other => Err(format!("id={} expected Skipped, got {other:?}", id.0)),
        }
    }

    async fn enqueue_one(&self, format: Format) -> Result<ItemId, String> {
        let r = self.engine.enqueue(&self.url, format).await.map_err(dto)?;
        match r.added.as_slice() {
            [id] => Ok(*id),
            _ => Err(format!(
                "expected 1 added, got {} (invalid={} duplicate={})",
                r.added.len(),
                r.invalid_count,
                r.duplicate_count
            )),
        }
    }

    /// `pick` 이 값을 내는 이벤트가 올 때까지 기다린다. 그 사이 이벤트는 버린다.
    async fn wait_for<T>(
        &mut self,
        timeout: Duration,
        what: &str,
        mut pick: impl FnMut(Event) -> Option<T>,
    ) -> Result<T, String> {
        let deadline = Instant::now() + timeout;
        loop {
            match timeout_at(deadline, self.events.recv()).await {
                Ok(Some(event)) => {
                    if let Some(found) = pick(event) {
                        return Ok(found);
                    }
                }
                Ok(None) => return Err(format!("event channel closed waiting for {what}")),
                Err(_) => return Err(format!("timeout {}s waiting for {what}", timeout.as_secs())),
            }
        }
    }
}

fn dto(e: ErrorDto) -> String {
    format!("error code={} detail={:?}", e.code, e.detail)
}

fn item_state(event: Event, id: ItemId) -> Option<ItemState> {
    let Event::QueueChanged(q) = event else {
        return None;
    };
    q.items.into_iter().find(|i| i.id == id).map(|i| i.state)
}

/// 폴더 아래 모든 파일(하위 폴더 포함 — 구조화 저장이면 하위 폴더에 생긴다).
fn list_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let read_err = |e: std::io::Error| format!("read dir {}: {e}", d.display());
        for entry in std::fs::read_dir(&d).map_err(read_err)? {
            let path = entry.map_err(read_err)?.path();
            if path.is_dir() {
                stack.push(path)
            } else {
                files.push(path)
            }
        }
    }
    Ok(files)
}

fn describe(path: &Path) -> String {
    let size =
        std::fs::metadata(path).map_or_else(|e| format!("size? {e}"), |m| format!("{}B", m.len()));
    let ext = path
        .extension()
        .map_or("-".into(), |x| x.to_string_lossy().into_owned());
    format!("{} {size} .{ext}", path.display())
}

/// shutdown 직후 종료 처리 중인 프로세스를 위해 잠깐 다시 본다.
async fn no_leftover() -> Result<String, String> {
    let deadline = Instant::now() + LEFTOVER_GRACE;
    loop {
        let left = tool_procs().map_err(|e| format!("read /proc: {e}"))?;
        if left.is_empty() {
            return Ok(format!("0 processes named {}", TOOL_NAMES.join("/")));
        }
        if Instant::now() >= deadline {
            return Err(format!("left after shutdown: {}", left.join(" ")));
        }
        sleep(Duration::from_millis(200)).await;
    }
}

/// `/proc/<pid>/comm` 에 도구 이름이 든 프로세스 `pid:comm` 목록(Linux 전용).
/// shortcut: 이 하네스가 띄운 것과 다른 프로그램의 같은 이름 프로세스를 구분하지 않음, 오탐이 나면 bin 경로로 거르기.
fn tool_procs() -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc")? {
        let entry = entry?;
        let pid = entry.file_name().to_string_lossy().into_owned();
        if !pid.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        // 목록을 읽는 사이 끝난 프로세스는 comm 이 없다 — 남은 것이 아니므로 건너뛴다.
        let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) else {
            continue;
        };
        let comm = comm.trim();
        if TOOL_NAMES.iter().any(|n| comm.contains(n)) {
            found.push(format!("{pid}:{comm}"));
        }
    }
    Ok(found)
}
