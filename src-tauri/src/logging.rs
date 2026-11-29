//! tracing 초기화(docs/design/baseline.md D9): app_log_dir 에 일 회전·7개 보관, 한 줄 key=value.
//! 프런트 로그(`log_ui`)는 같은 파일에 `target=ui` 로 남긴다.

use std::borrow::Cow;
use std::fmt;
use std::path::Path;

use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime, OffsetTime, UtcTime};
use tracing_subscriber::fmt::writer::BoxMakeWriter;
use ytd_core::dto::ErrorDto;

const KEEP_FILES: usize = 7;

/// 로그 줄 시각. 로컬 시간대를 못 구하면 UTC.
pub struct Timer {
    inner: Box<dyn FormatTime + Send + Sync>,
    local: bool,
}

impl Timer {
    /// 스레드가 하나일 때만 로컬 시간대를 구할 수 있다(time 크레이트) — tauri 빌더 전에 부른다.
    pub fn capture() -> Self {
        match OffsetTime::local_rfc_3339() {
            Ok(t) => Self {
                inner: Box::new(t),
                local: true,
            },
            Err(_) => Self {
                inner: Box::new(UtcTime::rfc_3339()),
                local: false,
            },
        }
    }
}

impl FormatTime for Timer {
    fn format_time(&self, w: &mut Writer<'_>) -> fmt::Result {
        self.inner.format_time(w)
    }
}

/// 전역 subscriber 를 설치한다(앱에서 1회). 로그 파일을 못 열면 stderr 로 남기고 WARN.
pub fn init(log_dir: &Path, timer: Timer) {
    let local = timer.local;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("ytd")
        .filename_suffix("log")
        .max_log_files(KEEP_FILES)
        .build(log_dir);
    let (writer, file_err) = match appender {
        Ok(a) => (BoxMakeWriter::new(a), None),
        Err(e) => (BoxMakeWriter::new(std::io::stderr), Some(e)),
    };
    tracing_subscriber::fmt()
        .with_timer(timer)
        .with_ansi(false)
        .with_max_level(LevelFilter::INFO)
        .with_writer(writer)
        .init();
    if let Some(e) = file_err {
        tracing::warn!(op = "logging", error = %e, "log file unavailable, logging to stderr");
    }
    if !local {
        tracing::warn!(op = "logging", "local time offset unavailable, using UTC");
    }
}

/// `log_ui` 메시지 길이 상한(바이트). 넘는 부분은 잘라 표시한다.
const UI_MESSAGE_MAX: usize = 2048;

/// 상한을 넘으면 문자 경계에서 자르고 잘린 바이트 수를 붙인다.
fn clip(message: &str) -> Cow<'_, str> {
    if message.len() <= UI_MESSAGE_MAX {
        return Cow::Borrowed(message);
    }
    let kept = message.floor_char_boundary(UI_MESSAGE_MAX);
    Cow::Owned(format!(
        "{}…[truncated {} bytes]",
        &message[..kept],
        message.len() - kept
    ))
}

/// `log_ui` 명령: 웹뷰 로그 한 줄. 메시지는 Debug 표기로 남겨 줄바꿈이 한 줄 형식을 깨지 않게 한다.
pub fn ui(level: &str, message: &str) -> Result<(), ErrorDto> {
    let message = clip(message);
    match level {
        "error" => tracing::error!(target: "ui", msg = ?message),
        "warn" => tracing::warn!(target: "ui", msg = ?message),
        "info" => tracing::info!(target: "ui", msg = ?message),
        "debug" => tracing::debug!(target: "ui", msg = ?message),
        _ => {
            return Err(ErrorDto {
                code: "Invalid".into(),
                detail: Some("level".into()),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_message_is_kept() {
        let m = "a".repeat(UI_MESSAGE_MAX);
        assert_eq!(clip(&m), m);
    }

    #[test]
    fn long_message_is_cut_at_char_boundary_and_marked() {
        let m = "가".repeat(UI_MESSAGE_MAX); // 3바이트 문자, 2048 은 경계가 아님
        let clipped = clip(&m);
        let (kept, mark) = clipped.split_once('…').unwrap();
        assert_eq!(kept.len(), 2046);
        assert_eq!(mark, format!("[truncated {} bytes]", m.len() - 2046));
    }
}
