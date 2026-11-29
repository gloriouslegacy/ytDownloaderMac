//! reqwest(native-tls) HTTP: 리다이렉트 해석·텍스트 받기·스트리밍 받기·타임아웃(tools-provisioning.md).
//! 자동 재시도 없음. 실패는 반환만 하고 로그는 호출부(engine)가 남긴다.
//! 호스트 검사는 core `tools::ToolSource::resolve` 가 담당하고, 이 어댑터는
//! 리다이렉트를 따를 때 https→http 스킴 다운그레이드만 막는다.

use std::error::Error as _;
use std::path::Path;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::header::LOCATION;
use reqwest::redirect::Policy;
use reqwest::{Client, Response, Url};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use ytd_core::ports::{ByteProgress, Http, HttpError};

/// `get_text` 본문 상한(체크섬 파일용).
const MAX_TEXT_BYTES: usize = 1024 * 1024;

/// 따라갈 리다이렉트 최대 횟수(reqwest 기본값과 같음).
const MAX_REDIRECTS: usize = 10;

/// 리다이렉트 판정. `previous` 는 최초 URL 을 포함한 지나온 URL 들(reqwest `Attempt::previous`).
/// 최대 횟수 초과, 직전 URL 이 https 인데 다음이 http 이면 거부 사유를 돌려준다.
/// 최초 URL 이 http 인 경우(로컬 테스트 서버)의 http→http 는 허용한다.
pub fn check_redirect(previous: &[Url], next: &Url) -> Result<(), String> {
    if previous.len() > MAX_REDIRECTS {
        return Err(format!("too many redirects (max {MAX_REDIRECTS})"));
    }
    if previous.last().is_some_and(|p| p.scheme() == "https") && next.scheme() == "http" {
        return Err(format!("https to http redirect refused: {next}"));
    }
    Ok(())
}

/// 연결·메타 요청(리다이렉트·텍스트) 전체·다운로드 무수신 타임아웃.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub connect: Duration,
    pub meta: Duration,
    pub idle: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            meta: Duration::from_secs(15),
            idle: Duration::from_secs(30),
        }
    }
}

pub struct ReqwestHttp {
    follow: Client,
    no_follow: Client,
    meta: Duration,
}

impl ReqwestHttp {
    pub fn new() -> std::io::Result<Self> {
        Self::with_timeouts(Timeouts::default())
    }

    /// TLS 백엔드 초기화 실패 시 오류.
    pub fn with_timeouts(t: Timeouts) -> std::io::Result<Self> {
        let build = |policy| {
            Client::builder()
                .connect_timeout(t.connect)
                .read_timeout(t.idle)
                .redirect(policy)
                .build()
                .map_err(std::io::Error::other)
        };
        Ok(Self {
            follow: build(Policy::custom(|attempt| {
                match check_redirect(attempt.previous(), attempt.url()) {
                    Ok(()) => attempt.follow(),
                    Err(reason) => attempt.error(reason),
                }
            }))?,
            no_follow: build(Policy::none())?,
            meta: t.meta,
        })
    }

    async fn stream_to_file(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &ByteProgress<'_>,
    ) -> Result<u64, HttpError> {
        let resp = ok_status(url, self.follow.get(url).send().await)?;
        let total = resp.content_length();
        let write_err = |e: std::io::Error| HttpError::Io {
            path: dest.to_owned(),
            message: e.to_string(),
        };
        let mut file = tokio::fs::File::create(dest).await.map_err(write_err)?;
        let mut stream = resp.bytes_stream();
        let mut received = 0u64;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| reqwest_err(url, e))?;
            file.write_all(&chunk).await.map_err(write_err)?;
            received += chunk.len() as u64;
            on_progress(received, total);
        }
        file.flush().await.map_err(write_err)?;
        Ok(received)
    }
}

#[async_trait]
impl Http for ReqwestHttp {
    async fn resolve_redirect(&self, url: &str) -> Result<String, HttpError> {
        let started = Instant::now();
        let resp = self
            .no_follow
            .get(url)
            .timeout(self.meta)
            .send()
            .await
            .map_err(|e| reqwest_err(url, e))?;
        let status = resp.status();
        if !status.is_redirection() {
            return Err(status_err(url, &resp));
        }
        let location = resp
            .headers()
            .get(LOCATION)
            .ok_or_else(|| invalid(url, format!("{status} without Location header")))?
            .to_str()
            .map_err(|e| invalid(url, format!("Location is not ASCII: {e}")))?
            .to_owned();
        tracing::debug!(
            op = "http-redirect",
            url,
            status = status.as_u16(),
            ms = elapsed_ms(started)
        );
        Ok(location)
    }

    async fn get_text(&self, url: &str) -> Result<String, HttpError> {
        let started = Instant::now();
        let resp = ok_status(url, self.follow.get(url).timeout(self.meta).send().await)?;
        let mut stream = resp.bytes_stream();
        let mut body = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| reqwest_err(url, e))?;
            if body.len() + chunk.len() > MAX_TEXT_BYTES {
                return Err(invalid(url, format!("body exceeds {MAX_TEXT_BYTES} bytes")));
            }
            body.extend_from_slice(&chunk);
        }
        let text =
            String::from_utf8(body).map_err(|e| invalid(url, format!("body is not UTF-8: {e}")))?;
        tracing::debug!(
            op = "http-text",
            url,
            bytes = text.len(),
            ms = elapsed_ms(started)
        );
        Ok(text)
    }

    /// 실패하면 받던 `dest` 를 지운다(부분 파일을 남기지 않음).
    async fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &ByteProgress<'_>,
    ) -> Result<u64, HttpError> {
        let started = Instant::now();
        let result = self.stream_to_file(url, dest, on_progress).await;
        match &result {
            Ok(bytes) => {
                tracing::debug!(op = "http-download", url, bytes, ms = elapsed_ms(started));
            }
            Err(_) => {
                if let Err(e) = tokio::fs::remove_file(dest).await
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    tracing::warn!(op = "http-download", url, error = %e, "partial file left behind");
                }
            }
        }
        result
    }
}

/// 파일 SHA-256 소문자 hex(설치 흐름 2단계, 스트리밍으로 읽음).
pub async fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn ok_status(url: &str, sent: reqwest::Result<Response>) -> Result<Response, HttpError> {
    let resp = sent.map_err(|e| reqwest_err(url, e))?;
    if resp.status().is_success() {
        Ok(resp)
    } else {
        Err(status_err(url, &resp))
    }
}

fn status_err(url: &str, resp: &Response) -> HttpError {
    HttpError::Status {
        url: url.to_owned(),
        status: resp.status().as_u16(),
    }
}

fn invalid(url: &str, message: String) -> HttpError {
    HttpError::Invalid {
        url: url.to_owned(),
        message,
    }
}

/// 타임아웃은 Timeout, 리다이렉트 거부(`check_redirect`)는 Invalid,
/// 나머지(연결 실패·DNS·끊김)는 원인 연쇄를 붙인 Network.
fn reqwest_err(url: &str, e: reqwest::Error) -> HttpError {
    let url = url.to_owned();
    if e.is_timeout() {
        return HttpError::Timeout { url };
    }
    let mut message = e.to_string();
    let mut source = e.source();
    while let Some(s) = source {
        message.push_str(": ");
        message.push_str(&s.to_string());
        source = s.source();
    }
    if e.is_redirect() {
        return HttpError::Invalid { url, message };
    }
    HttpError::Network { url, message }
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}
