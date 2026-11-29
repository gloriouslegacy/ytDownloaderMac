//! UnixProcessRunner 실제 프로세스 검증(Q2·F4·F13). Linux 전제(/bin/sh·sleep).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ytd_core::ports::{ProcHandle, ProcSpec, ProcessRunner, SpawnError, Stream};
use ytd_platform::process_unix::UnixProcessRunner;

type Lines = Arc<Mutex<Vec<(Stream, String)>>>;

/// 손자 2개를 띄우고 손자 pid 2개, sh pid(= pgid) 순으로 출력한다.
const GRANDCHILDREN: &str = "sleep 30 & echo $!; sleep 30 & echo $!; echo $$; wait";
const GRACE: Duration = Duration::from_secs(3);

fn spawn(program: &str, args: &[&str]) -> Result<(Box<dyn ProcHandle>, Lines), SpawnError> {
    let lines: Lines = Arc::default();
    let sink = lines.clone();
    let spec = ProcSpec {
        program: program.into(),
        args: args.iter().map(Into::into).collect(),
        env: vec![],
        cwd: None,
    };
    let handle = UnixProcessRunner.spawn(
        spec,
        Box::new(move |s, l| sink.lock().unwrap().push((s, l))),
    )?;
    Ok((handle, lines))
}

/// 출력 줄이 n 개 모일 때까지(최대 5초) 기다려 pid 로 읽는다.
async fn printed_pids(lines: &Lines, n: usize) -> Vec<i32> {
    for _ in 0..100 {
        {
            let l = lines.lock().unwrap();
            if l.len() >= n {
                return l.iter().map(|(_, s)| s.parse().unwrap()).collect();
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("pids not printed: {:?}", lines.lock().unwrap());
}

/// pid(음수면 그룹)가 아직 있는지.
fn alive(pid: i32) -> bool {
    // SAFETY: 신호 0 은 존재 확인만 한다.
    unsafe { libc::kill(pid, 0) == 0 }
}

fn assert_all_gone(pids: &[i32]) {
    assert!(!alive(-pids[2]), "process group {} survived", pids[2]);
    for &p in pids {
        assert!(!alive(p), "pid {p} survived");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn terminate_kills_whole_group_including_grandchildren() {
    let (h, lines) = spawn("/bin/sh", &["-c", GRANDCHILDREN]).unwrap();
    let pids = printed_pids(&lines, 3).await;
    assert!(alive(-pids[2]) && pids.iter().all(|&p| alive(p)));

    // wait 중에도 terminate 가 막히지 않는다.
    let (exit, report) = tokio::join!(h.wait(), h.terminate(GRACE));
    assert!(!report.forced, "{report:?}");
    assert!(report.ms < 3000, "{report:?}");
    assert_eq!(exit.code, None);
    assert_eq!(exit.signal, Some(libc::SIGTERM));
    assert_all_gone(&pids);
}

#[tokio::test(flavor = "multi_thread")]
async fn sigterm_ignoring_group_is_killed_after_grace() {
    let script = format!("trap '' TERM; {GRANDCHILDREN}");
    let (h, lines) = spawn("/bin/sh", &["-c", &script]).unwrap();
    let pids = printed_pids(&lines, 3).await;

    let report = h.terminate(GRACE).await;
    assert!(report.forced, "{report:?}");
    assert!((3000..4500).contains(&report.ms), "{report:?}");
    assert_eq!(h.wait().await.signal, Some(libc::SIGKILL));
    assert_all_gone(&pids);
}

#[tokio::test(flavor = "multi_thread")]
async fn lines_and_exit_code_are_delivered() {
    let script = "echo out1; echo err1 >&2; printf 'crlf\\r\\n'; printf 'tail'; exit 7";
    let (h, lines) = spawn("/bin/sh", &["-c", script]).unwrap();

    let exit = h.wait().await;
    assert_eq!(exit.code, Some(7));
    assert_eq!(exit.signal, None);
    let mut got = lines.lock().unwrap().clone();
    got.sort_by_key(|(s, _)| *s == Stream::Err);
    let want = [
        (Stream::Out, "out1"),
        (Stream::Out, "crlf"),
        (Stream::Out, "tail"),
        (Stream::Err, "err1"),
    ];
    assert_eq!(got, want.map(|(s, l)| (s, l.to_owned())));

    // 이미 끝난 그룹 terminate 는 신호 없이 바로 돌아온다.
    assert!(!h.terminate(GRACE).await.forced);
}

#[tokio::test]
async fn missing_program_is_not_found() {
    let r = spawn("/nonexistent/ytd-tool", &[]);
    assert!(
        matches!(r, Err(SpawnError::NotFound { .. })),
        "{:?}",
        r.err()
    );
}
