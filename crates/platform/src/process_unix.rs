//! UnixProcessRunner: 새 프로세스 그룹으로 실행, stdout·stderr 줄 단위 전달, killpg SIGTERM→grace→SIGKILL
//! (docs/design/process-control.md, F4·F13·Q2). macOS·Linux 공통.

use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::watch;
use ytd_core::ports::{
    ExitInfo, LineSink, ProcHandle, ProcSpec, ProcessRunner, SpawnError, Stream, TerminateReport,
};

/// 그룹 생존 확인 간격.
const POLL: Duration = Duration::from_millis(50);
/// SIGKILL 뒤 그룹이 비길 기다리는 상한(커널 정리·고아 reap 지연).
const KILL_SETTLE: Duration = Duration::from_secs(1);

/// tokio 런타임 안에서 `spawn` 해야 한다(읽기·reap 태스크를 띄운다).
#[derive(Debug, Clone, Copy, Default)]
pub struct UnixProcessRunner;

impl ProcessRunner for UnixProcessRunner {
    fn spawn(&self, spec: ProcSpec, on_line: LineSink) -> Result<Box<dyn ProcHandle>, SpawnError> {
        let program = spec.program;
        let mut cmd = Command::new(&program);
        cmd.args(spec.args)
            .envs(spec.env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        if let Some(cwd) = spec.cwd {
            cmd.current_dir(cwd);
        }
        let mut child = cmd.spawn().map_err(|e| spawn_error(program.clone(), e))?;
        // 새 그룹의 리더라 pgid == pid. reap 전이라 id 는 항상 있다.
        let pgid = child.id().expect("pid before wait") as libc::pid_t;
        // 인자는 비밀 값이 섞일 수 있어 남기지 않는다(V4).
        tracing::info!(op = "proc", pgid, program = %program.display(), "spawned");

        let sink = Arc::new(on_line);
        let out = child.stdout.take().expect("stdout piped");
        let err = child.stderr.take().expect("stderr piped");
        let readers = [
            tokio::spawn(read_lines(out, Stream::Out, sink.clone(), pgid)),
            tokio::spawn(read_lines(err, Stream::Err, sink, pgid)),
        ];
        let (tx, rx) = watch::channel(None);
        let started = Instant::now();
        tokio::spawn(async move {
            // 먼저 reap 해야 리더 좀비가 그룹에 남지 않아 terminate 의 생존 확인이 끝난다.
            let status = child.wait().await.expect("child reaped only here");
            // 출력을 다 넘긴 뒤 종료를 알린다. 손자가 파이프를 쥐고 있으면 그만큼 더 기다린다.
            for reader in readers {
                if let Err(e) = reader.await {
                    tracing::error!(op = "proc", pgid, error = %e, "output reader task failed");
                }
            }
            let info = ExitInfo {
                code: status.code(),
                signal: status.signal(),
            };
            let dur_ms = started.elapsed().as_millis() as u64;
            tracing::info!(op = "proc", pgid, code = ?info.code, signal = ?info.signal, dur_ms, "exited");
            tx.send_replace(Some(info));
        });
        Ok(Box::new(UnixProcHandle { pgid, exit: rx }))
    }
}

struct UnixProcHandle {
    pgid: libc::pid_t,
    exit: watch::Receiver<Option<ExitInfo>>,
}

#[async_trait]
impl ProcHandle for UnixProcHandle {
    async fn wait(&self) -> ExitInfo {
        let mut rx = self.exit.clone();
        let done = rx
            .wait_for(Option::is_some)
            .await
            .expect("reap task panicked");
        done.expect("wait_for returns Some")
    }

    async fn terminate(&self, grace: Duration) -> TerminateReport {
        let pgid = self.pgid;
        let started = Instant::now();
        let mut forced = false;
        if signal_group(pgid, libc::SIGTERM) && !wait_group_gone(pgid, grace).await {
            forced = true;
            signal_group(pgid, libc::SIGKILL);
            if !wait_group_gone(pgid, KILL_SETTLE).await {
                tracing::error!(
                    op = "proc",
                    pgid,
                    "process group still present after SIGKILL"
                );
            }
        }
        let ms = started.elapsed().as_millis() as u64;
        tracing::info!(op = "proc", pgid, forced, ms, "terminated");
        TerminateReport { forced, ms }
    }
}

fn spawn_error(program: PathBuf, e: io::Error) -> SpawnError {
    if e.kind() == io::ErrorKind::NotFound {
        SpawnError::NotFound { program }
    } else {
        SpawnError::Io {
            program,
            message: e.to_string(),
        }
    }
}

/// 그룹에 신호를 보냈으면 true. 이미 빈 그룹(ESRCH)이면 false.
fn signal_group(pgid: libc::pid_t, sig: libc::c_int) -> bool {
    // SAFETY: killpg 는 메모리를 건드리지 않는 시스템 호출이다.
    if unsafe { libc::killpg(pgid, sig) } == 0 {
        return true;
    }
    let e = io::Error::last_os_error();
    if e.raw_os_error() != Some(libc::ESRCH) {
        tracing::error!(op = "proc", pgid, sig, error = %e, "killpg failed");
    }
    false
}

/// limit 안에 그룹이 비면 true.
async fn wait_group_gone(pgid: libc::pid_t, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while group_alive(pgid) {
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(POLL).await;
    }
    true
}

fn group_alive(pgid: libc::pid_t) -> bool {
    // SAFETY: 신호 0 은 존재 확인만 하는 시스템 호출이다.
    let rc = unsafe { libc::kill(-pgid, 0) };
    rc == 0 || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// 줄 끝 `\n`·`\r` 을 떼고 UTF-8 이 아니면 대체 문자로 바꿔 넘긴다.
async fn read_lines(
    reader: impl AsyncRead + Unpin,
    stream: Stream,
    sink: Arc<LineSink>,
    pgid: libc::pid_t,
) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf).await {
            Ok(0) => return,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buf);
                sink(stream, line.trim_end_matches(['\n', '\r']).to_owned());
            }
            Err(e) => {
                tracing::warn!(op = "proc", pgid, ?stream, error = %e, "output read stopped");
                return;
            }
        }
    }
}
