//! ytd-e2e: 화면 없이 engine + platform 실제 포트로 시나리오를 돌리는 개발용 하네스(5단계 점검).
//! 실제 네트워크를 쓰므로 `cargo test` 에 넣지 않고 수동 실행만 한다.

mod scenarios;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use scenarios::{Command, Harness};
use tokio::sync::mpsc;
use ytd_core::dto::Event;
use ytd_core::ports::EventSink;
use ytd_core::tools::{Arch, Os, Platform};
use ytd_engine::{Engine, Paths, Ports};
use ytd_platform::clock::SystemClock;
use ytd_platform::fs::OsFs;
use ytd_platform::http::ReqwestHttp;
use ytd_platform::process_unix::UnixProcessRunner;
use ytd_platform::store::JsonFileStore;

const DEFAULT_URL: &str = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
const SUMMARY_MAX: usize = 200;

/// 도구 소스 표 키(src-tauri 와 같은 방식).
const PLATFORM: Platform = Platform {
    os: if cfg!(target_os = "macos") {
        Os::MacOs
    } else {
        Os::Linux
    },
    arch: if cfg!(target_arch = "aarch64") {
        Arch::Arm64
    } else {
        Arch::X86_64
    },
};

const USAGE: &str = "\
사용법: cargo run -p ytd-e2e -- <명령> [URL] [옵션]

명령:
  tools          앱 데이터 폴더에 도구 4종 설치 후 버전 출력
  formats [URL]  포맷 7종을 차례로 받아 결과 파일 경로·크기·확장자 출력
  cancel [URL]   진행 중 건너뛰기·전체 중지 → shutdown 후 yt-dlp·ffmpeg·deno 프로세스 잔존 0 확인
  all [URL]      tools → formats → cancel 순서

옵션:
  --data <dir>   앱 데이터 폴더(재사용하면 도구 재설치를 건너뜀). 기본: 새 임시 폴더
  --out <dir>    저장 폴더. 기본: 새 임시 폴더
  -h, --help     이 사용법

기본 URL: https://www.youtube.com/watch?v=jNQXAC9IVRw
결과: 시나리오마다 `PASS 이름 내용` / `FAIL 이름 사유` 한 줄, 하나라도 FAIL 이면 종료 코드 1.
실제 네트워크(GitHub·martin-riedl·YouTube)를 쓴다.";

struct Args {
    command: Command,
    url: String,
    data: Option<PathBuf>,
    out: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("오류: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    match run(args).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("준비 실패: {e}");
            ExitCode::from(2)
        }
    }
}

/// `Ok(None)` 은 도움말 요청.
fn parse_args(mut argv: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let (mut command, mut url, mut data, mut out) = (None, None, None, None);
    while let Some(arg) = argv.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--data" | "--out" => {
                let dir = argv.next().ok_or(format!("{arg} 뒤에 폴더가 필요하다"))?;
                let slot = if arg == "--data" { &mut data } else { &mut out };
                *slot = Some(PathBuf::from(dir));
            }
            s if s.starts_with('-') => return Err(format!("알 수 없는 옵션: {s}")),
            s if command.is_none() => command = Some(Command::parse(s)?),
            s if url.is_none() && command != Some(Command::Tools) => url = Some(s.to_owned()),
            s => return Err(format!("남는 인자: {s}")),
        }
    }
    Ok(Some(Args {
        command: command.ok_or("명령이 필요하다")?,
        url: url.unwrap_or_else(|| DEFAULT_URL.into()),
        data,
        out,
    }))
}

/// 폴더 준비 → Ports 조립 → `Engine::start` → 저장 폴더 설정 → 시나리오 → 결과 출력.
/// `Ok(false)` 는 FAIL 이 하나라도 있음.
async fn run(args: Args) -> Result<bool, Box<dyn Error>> {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let root = std::env::temp_dir().join(format!("ytd-e2e-{}-{millis}", std::process::id()));
    let data = prepare_dir(args.data, &root, "data")?;
    let out = prepare_dir(args.out, &root, "out")?;
    let (tx, events) = mpsc::unbounded_channel();
    let ports = Ports {
        runner: Arc::new(UnixProcessRunner),
        http: Arc::new(ReqwestHttp::new()?),
        store: Arc::new(JsonFileStore::new(&data)),
        fs: Arc::new(OsFs),
        clock: Arc::new(SystemClock),
        sink: Arc::new(StdoutSink(tx)),
    };
    let paths = Paths {
        app_data: data.clone(),
        download_dir: out.clone(),
        platform: PLATFORM,
    };
    let engine = Engine::start(ports, paths).await;
    // --data 재사용 때 settings.json 의 이전 저장 폴더 대신 이번 --out 을 쓴다.
    if let Err(e) = engine
        .settings_update(&serde_json::json!({ "saveDir": out }))
        .await
    {
        engine.shutdown().await;
        return Err(format!("saveDir 설정 실패: code={} detail={:?}", e.code, e.detail).into());
    }
    let mut harness = Harness::new(engine, events, args.url, out.clone());
    let results = harness.run(args.command).await;
    for result in &results {
        println!("{result}");
    }
    println!("data={} out={}", data.display(), out.display());
    Ok(results.iter().all(|r| r.ok))
}

/// 주어진 폴더(없으면 `root/name`)를 만들고 절대 경로로 돌려준다. 지우지 않는다(결과 확인용).
fn prepare_dir(given: Option<PathBuf>, root: &Path, name: &str) -> std::io::Result<PathBuf> {
    let dir = given.unwrap_or_else(|| root.join(name));
    std::fs::create_dir_all(&dir)?;
    std::fs::canonicalize(dir)
}

/// 이벤트마다 `event <이름> <요약>` 한 줄을 표준출력에 쓰고 시나리오 채널로 넘긴다.
struct StdoutSink(mpsc::UnboundedSender<Event>);

impl EventSink for StdoutSink {
    fn emit(&self, event: Event) {
        println!("event {} {}", event.name(), summary(&event));
        // 받는 쪽(Harness)이 이미 끝났으면 남은 이벤트는 버린다.
        let _ = self.0.send(event);
    }
}

fn summary(event: &Event) -> String {
    if let Event::LogLines(l) = event {
        return format!("id={} lines={}", l.id.0, l.lines.len());
    }
    let json = serde_json::to_string(event).unwrap_or_else(|e| format!("<직렬화 실패 {e}>"));
    json.chars().take(SUMMARY_MAX).collect()
}
