//! FakeRunner: spawn 마다 대본(줄·종료 코드)을 하나씩 꺼내고 spawn·terminate 를 기록한다.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::watch;
use ytd_core::ports::{
    ExitInfo, LineSink, ProcHandle, ProcSpec, ProcessRunner, SpawnError, Stream, TerminateReport,
};

use super::lock;

/// `hold` 프로세스가 terminate 로 끝났을 때의 종료 정보(SIGTERM).
pub const TERMINATED: ExitInfo = ExitInfo {
    code: None,
    signal: Some(15),
};

/// 프로세스 1회분 대본. spawn 때 `lines` 를 차례로 내보낸다.
/// `hold` 면 `terminate` 될 때까지 `wait` 가 끝나지 않고 `TERMINATED` 를 돌려준다.
#[derive(Debug, Clone)]
pub struct Script {
    pub lines: Vec<(Stream, String)>,
    pub exit: ExitInfo,
    pub hold: bool,
    /// spawn 이 줄을 내보낸 뒤 패닉한다(작업 태스크 패닉 주입).
    pub panic: bool,
    /// spawn 은 성공하고 `wait` 가 패닉한다(spawn 이후 작업 태스크 패닉 주입).
    pub wait_panic: bool,
}

impl Script {
    /// stdout 줄을 내보내고 `code` 로 끝난다.
    pub fn new(code: i32, out_lines: &[&str]) -> Self {
        Self {
            lines: out_lines
                .iter()
                .map(|l| (Stream::Out, l.to_string()))
                .collect(),
            exit: ExitInfo {
                code: Some(code),
                signal: None,
            },
            hold: false,
            panic: false,
            wait_panic: false,
        }
    }

    /// spawn 안에서 패닉한다.
    pub fn panicking() -> Self {
        Self {
            panic: true,
            ..Self::new(0, &[])
        }
    }

    /// stdout 줄을 내보내고 terminate 를 기다린다.
    pub fn held(out_lines: &[&str]) -> Self {
        Self {
            hold: true,
            ..Self::new(0, out_lines)
        }
    }
}

/// 대본은 FIFO. 대본이 없으면 spawn 이 `SpawnError::Io` 를 낸다.
#[derive(Default)]
pub struct FakeRunner {
    scripts: Mutex<VecDeque<Result<Script, SpawnError>>>,
    spawned: Mutex<Vec<ProcSpec>>,
    terminations: Arc<Mutex<Vec<Duration>>>,
}

impl FakeRunner {
    pub fn push(&self, script: Script) {
        lock(&self.scripts).push_back(Ok(script));
    }

    pub fn push_spawn_error(&self, err: SpawnError) {
        lock(&self.scripts).push_back(Err(err));
    }

    /// spawn 에 넘어온 명세(호출 순).
    pub fn spawned(&self) -> Vec<ProcSpec> {
        lock(&self.spawned).clone()
    }

    /// terminate 에 넘어온 grace(호출 순).
    pub fn terminations(&self) -> Vec<Duration> {
        lock(&self.terminations).clone()
    }
}

impl ProcessRunner for FakeRunner {
    fn spawn(&self, spec: ProcSpec, on_line: LineSink) -> Result<Box<dyn ProcHandle>, SpawnError> {
        let program = spec.program.clone();
        lock(&self.spawned).push(spec);
        let script = lock(&self.scripts)
            .pop_front()
            .unwrap_or(Err(SpawnError::Io {
                program,
                message: "FakeRunner: no script queued".into(),
            }))?;
        for (stream, line) in script.lines {
            on_line(stream, line);
        }
        assert!(!script.panic, "FakeRunner: injected panic");
        Ok(Box::new(FakeHandle {
            exit: script.exit,
            hold: script.hold,
            wait_panic: script.wait_panic,
            killed: watch::channel(false).0,
            terminations: self.terminations.clone(),
        }))
    }
}

struct FakeHandle {
    exit: ExitInfo,
    hold: bool,
    wait_panic: bool,
    killed: watch::Sender<bool>,
    terminations: Arc<Mutex<Vec<Duration>>>,
}

#[async_trait]
impl ProcHandle for FakeHandle {
    async fn wait(&self) -> ExitInfo {
        assert!(!self.wait_panic, "FakeRunner: injected wait panic");
        if !self.hold {
            return self.exit;
        }
        let mut rx = self.killed.subscribe();
        rx.wait_for(|killed| *killed)
            .await
            .expect("sender lives in self");
        TERMINATED
    }

    async fn terminate(&self, grace: Duration) -> TerminateReport {
        lock(&self.terminations).push(grace);
        self.killed.send_replace(true);
        TerminateReport {
            forced: false,
            ms: 0,
        }
    }
}
