//! 앱 최신 릴리스 리다이렉트 → 버전 비교 (F12). 자동 설치는 하지 않는다.

use std::time::Instant;

use ytd_core::ports::{Http, HttpError};
use ytd_core::version::is_newer;

/// 리다이렉트로 최신 릴리스 태그를 얻는다(tools-provisioning.md, API 한도 없음).
pub const RELEASES_LATEST_URL: &str =
    "https://github.com/gloriouslegacy/ytDownloaderMac/releases/latest";
const TAG_PREFIX: &str = "https://github.com/gloriouslegacy/ytDownloaderMac/releases/tag/";

/// F12 확인 결과. 프리릴리스·semver 아닌 태그는 `Latest`(무시).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppUpdate {
    /// `url` 은 그 태그의 릴리스 페이지.
    NewVersion {
        version: String,
        url: String,
    },
    Latest,
    /// 시작 확인이면 호출자가 로그만 남기고, 수동이면 "확인하지 못했어요"로 번역한다.
    Failed {
        code: UpdateFailure,
    },
}

/// 실패 사유 코드(문구는 TS 가 번역).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateFailure {
    /// 연결 실패·시간 초과.
    Network,
    /// 3xx 가 아닌 응답(릴리스가 없으면 404).
    Http { status: u16 },
    /// Location 없음·형식이 `/releases/tag/<tag>` 가 아님.
    Invalid,
}

/// 최신 릴리스를 1회 확인한다. 실패는 `Failed` 로만 돌려주고 시작 흐름을 막지 않는다(T12.3).
pub async fn check_app_update(http: &dyn Http, current_version: &str, manual: bool) -> AppUpdate {
    let started = Instant::now();
    let result = match http.resolve_redirect(RELEASES_LATEST_URL).await {
        Ok(location) => from_location(&location, current_version),
        Err(err) => {
            tracing::warn!(op = "appcheck", manual, error = %err, "release redirect failed");
            AppUpdate::Failed {
                code: failure_code(&err),
            }
        }
    };
    tracing::info!(
        op = "appcheck",
        manual,
        current = current_version,
        result = ?result,
        dur_ms = started.elapsed().as_millis() as u64,
        "app update checked"
    );
    result
}

fn from_location(location: &str, current_version: &str) -> AppUpdate {
    let Some(tag) = parse_tag(location) else {
        tracing::warn!(op = "appcheck", location, "unexpected release location");
        return AppUpdate::Failed {
            code: UpdateFailure::Invalid,
        };
    };
    if !is_newer(current_version, tag) {
        return AppUpdate::Latest;
    }
    AppUpdate::NewVersion {
        version: tag.strip_prefix('v').unwrap_or(tag).to_owned(),
        url: format!("{TAG_PREFIX}{tag}"),
    }
}

/// `https://github.com/<repo>/releases/tag/<tag>` 에서 `<tag>`. 호스트·경로가 다르면 None.
fn parse_tag(location: &str) -> Option<&str> {
    let tag = location.strip_prefix(TAG_PREFIX)?;
    let valid = !tag.is_empty() && !tag.contains(['/', '?', '#']);
    valid.then_some(tag)
}

fn failure_code(err: &HttpError) -> UpdateFailure {
    match err {
        HttpError::Network { .. } | HttpError::Timeout { .. } | HttpError::Io { .. } => {
            UpdateFailure::Network
        }
        HttpError::Status { status, .. } => UpdateFailure::Http { status: *status },
        HttpError::Invalid { .. } => UpdateFailure::Invalid,
    }
}
