//! ReqwestHttp 를 로컬 TcpListener 테스트 서버로 검증(F1 다운로드·HTTP 오류·체크섬, F2, F12 리다이렉트).
//! 외부 네트워크를 쓰지 않는다.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use ytd_core::ports::{Http, HttpError};
use ytd_platform::http::{ReqwestHttp, Timeouts, check_redirect, sha256_file};

/// 경로별 응답 바이트. `stall` 이면 쓰고 나서 연결을 닫지 않고 멈춘다.
struct Route {
    path: &'static str,
    bytes: Vec<u8>,
    stall: bool,
}

fn route(path: &'static str, bytes: Vec<u8>) -> Route {
    let stall = false;
    Route { path, bytes, stall }
}

fn stalled(path: &'static str, bytes: Vec<u8>) -> Route {
    let stall = true;
    Route { path, bytes, stall }
}

fn reply(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body);
    out
}

fn redirect(status: &str, location: &str) -> Vec<u8> {
    reply(status, &format!("Location: {location}\r\n"), b"")
}

/// 서버를 띄우고 `http://127.0.0.1:<port>` 를 돌려준다. 없는 경로는 404.
async fn serve(routes: Vec<Route>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let routes: &'static [Route] = Box::leak(routes.into_boxed_slice());
    tokio::spawn(async move {
        loop {
            let (mut sock, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = sock.read(&mut buf).await.unwrap();
                    if n == 0 {
                        return;
                    }
                    req.extend_from_slice(&buf[..n]);
                }
                let line = String::from_utf8_lossy(&req);
                let path = line.split_whitespace().nth(1).unwrap_or("").to_owned();
                let found = routes.iter().find(|r| r.path == path);
                let not_found = || reply("404 Not Found", "", b"");
                let bytes = found.map_or_else(not_found, |r| r.bytes.clone());
                sock.write_all(&bytes).await.unwrap();
                if found.is_some_and(|r| r.stall) {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                }
            });
        }
    });
    base
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ytd-http-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn short(meta_ms: u64, idle_ms: u64) -> ReqwestHttp {
    ReqwestHttp::with_timeouts(Timeouts {
        connect: Duration::from_secs(10),
        meta: Duration::from_millis(meta_ms),
        idle: Duration::from_millis(idle_ms),
    })
    .unwrap()
}

fn assert_status(result: Result<impl std::fmt::Debug, HttpError>, want: u16) {
    match result {
        Err(HttpError::Status { status, .. }) => assert_eq!(status, want),
        other => panic!("expected Status {want}, got {other:?}"),
    }
}

fn assert_invalid(result: Result<impl std::fmt::Debug, HttpError>, needle: &str) {
    match result {
        Err(HttpError::Invalid { message, .. }) => assert!(message.contains(needle), "{message}"),
        other => panic!("expected Invalid({needle}), got {other:?}"),
    }
}

#[tokio::test]
async fn resolve_redirect_returns_location_without_following() {
    let loc = "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos";
    let rel = "/download/x/1_9.1/ffmpeg.zip";
    let base = serve(vec![
        route("/latest", redirect("302 Found", loc)),
        route("/temp", redirect("307 Temporary Redirect", rel)),
    ])
    .await;
    let http = ReqwestHttp::new().unwrap();
    let got = http.resolve_redirect(&format!("{base}/latest")).await;
    assert_eq!(got.unwrap(), loc);
    let got = http.resolve_redirect(&format!("{base}/temp")).await;
    assert_eq!(got.unwrap(), rel);
}

#[tokio::test]
async fn resolve_redirect_rejects_non_redirect_and_missing_location() {
    let base = serve(vec![
        route("/ok", reply("200 OK", "", b"hi")),
        route("/bare", reply("302 Found", "", b"")),
    ])
    .await;
    let http = ReqwestHttp::new().unwrap();
    assert_status(http.resolve_redirect(&format!("{base}/ok")).await, 200);
    assert_status(http.resolve_redirect(&format!("{base}/nope")).await, 404);
    let got = http.resolve_redirect(&format!("{base}/bare")).await;
    assert_invalid(got, "Location");
}

#[tokio::test]
async fn get_text_returns_body_and_maps_4xx_5xx() {
    let sums = "abc123  yt-dlp_macos\n";
    let base = serve(vec![
        route("/SUMS", reply("200 OK", "", sums.as_bytes())),
        route("/moved", redirect("302 Found", "/SUMS")),
        route("/boom", reply("500 Internal Server Error", "", b"")),
    ])
    .await;
    let http = ReqwestHttp::new().unwrap();
    assert_eq!(http.get_text(&format!("{base}/SUMS")).await.unwrap(), sums);
    assert_eq!(http.get_text(&format!("{base}/moved")).await.unwrap(), sums);
    assert_status(http.get_text(&format!("{base}/nope")).await, 404);
    assert_status(http.get_text(&format!("{base}/boom")).await, 500);
}

#[tokio::test]
async fn get_text_rejects_body_over_one_mib() {
    let big = vec![b'a'; 1024 * 1024 + 1];
    let base = serve(vec![route("/big", reply("200 OK", "", &big))]).await;
    let http = ReqwestHttp::new().unwrap();
    let got = http.get_text(&format!("{base}/big")).await;
    assert_invalid(got, "exceeds");
}

#[tokio::test]
async fn get_text_times_out_on_meta_limit() {
    let base = serve(vec![stalled("/hang", Vec::new())]).await;
    let started = Instant::now();
    let got = short(300, 30_000).get_text(&format!("{base}/hang")).await;
    assert!(matches!(got, Err(HttpError::Timeout { .. })), "{got:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn download_streams_to_file_with_progress_and_follows_redirect() {
    let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let base = serve(vec![
        route("/file.zip", reply("200 OK", "", &body)),
        route("/latest", redirect("302 Found", "/file.zip")),
    ])
    .await;
    let dir = scratch("download");
    let dest = dir.join("file.zip");
    // progress 클로저가 로컬 `calls` 를 빌린다('static 불필요).
    let calls = Mutex::new(Vec::new());
    let progress = |got: u64, total: Option<u64>| calls.lock().unwrap().push((got, total));
    let url = format!("{base}/latest");
    let http = ReqwestHttp::new().unwrap();
    let n = http.download(&url, &dest, &progress).await.unwrap();
    assert_eq!(n, body.len() as u64);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    let calls = calls.into_inner().unwrap();
    assert_eq!(calls.last(), Some(&(n, Some(n))));
    assert!(calls.windows(2).all(|w| w[0].0 <= w[1].0));
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn download_http_error_leaves_no_file() {
    let base = serve(vec![]).await;
    let dir = scratch("download-404");
    let dest = dir.join("x.zip");
    let url = format!("{base}/x.zip");
    let http = ReqwestHttp::new().unwrap();
    let got = http.download(&url, &dest, &|_, _| {}).await;
    assert_status(got, 404);
    assert!(!dest.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn download_fails_after_idle_timeout_and_removes_partial_file() {
    let mut bytes = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n".to_vec();
    bytes.extend_from_slice(b"abc");
    let base = serve(vec![stalled("/slow", bytes)]).await;
    let dir = scratch("download-idle");
    let dest = dir.join("slow.bin");
    let url = format!("{base}/slow");
    let started = Instant::now();
    let got = short(15_000, 300).download(&url, &dest, &|_, _| {}).await;
    assert!(matches!(got, Err(HttpError::Timeout { .. })), "{got:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!dest.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn download_to_unwritable_dest_is_io_error() {
    let base = serve(vec![route("/f", reply("200 OK", "", b"data"))]).await;
    let dir = scratch("download-io");
    let dest = dir.join("missing-dir").join("f.bin");
    let got = ReqwestHttp::new()
        .unwrap()
        .download(&format!("{base}/f"), &dest, &|_, _| {})
        .await;
    match got {
        Err(HttpError::Io { path, .. }) => assert_eq!(path, dest),
        other => panic!("expected Io, got {other:?}"),
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn connection_refused_is_network_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    drop(listener);
    let got = ReqwestHttp::new().unwrap().get_text(&url).await;
    assert!(matches!(got, Err(HttpError::Network { .. })), "{got:?}");
}

#[tokio::test]
async fn sha256_file_matches_known_digest() {
    let dir = scratch("sha");
    let path = dir.join("abc.txt");
    std::fs::write(&path, b"abc").unwrap();
    let digest = sha256_file(&path).await.unwrap();
    let want = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(digest, want);
    std::fs::remove_dir_all(dir).unwrap();
}

fn urls(list: &[&str]) -> Vec<Url> {
    list.iter().map(|u| Url::parse(u).unwrap()).collect()
}

#[test]
fn check_redirect_refuses_https_to_http_downgrade() {
    let next = Url::parse("http://cdn.example/file").unwrap();
    let got = check_redirect(&urls(&["https://github.com/a"]), &next);
    assert!(got.unwrap_err().contains("https to http"));
    // 중간에 https 로 올라갔다가 다시 http 로 내려가도 거부.
    let chain = urls(&["http://127.0.0.1/a", "https://github.com/b"]);
    assert!(check_redirect(&chain, &next).is_err());
}

#[test]
fn check_redirect_allows_same_or_upgraded_scheme() {
    let https = Url::parse("https://objects.githubusercontent.com/f").unwrap();
    let http = Url::parse("http://127.0.0.1/f").unwrap();
    assert!(check_redirect(&urls(&["https://github.com/a"]), &https).is_ok());
    assert!(check_redirect(&urls(&["http://127.0.0.1/a"]), &http).is_ok());
    assert!(check_redirect(&urls(&["http://127.0.0.1/a"]), &https).is_ok());
}

#[test]
fn check_redirect_limits_to_ten_hops() {
    let next = Url::parse("https://example.com/n").unwrap();
    let ten = vec![Url::parse("https://example.com/p").unwrap(); 10];
    assert!(check_redirect(&ten, &next).is_ok());
    let eleven = vec![Url::parse("https://example.com/p").unwrap(); 11];
    let got = check_redirect(&eleven, &next);
    assert!(got.unwrap_err().contains("too many"));
}

#[tokio::test]
async fn refused_redirect_is_invalid_for_get_text_and_download() {
    let base = serve(vec![route("/loop", redirect("302 Found", "/loop"))]).await;
    let http = ReqwestHttp::new().unwrap();
    let url = format!("{base}/loop");
    assert_invalid(http.get_text(&url).await, "too many redirects");
    let dir = scratch("loop");
    let dest = dir.join("f");
    assert_invalid(http.download(&url, &dest, &|_, _| {}).await, "too many");
    assert!(!dest.exists());
    std::fs::remove_dir_all(dir).unwrap();
}
