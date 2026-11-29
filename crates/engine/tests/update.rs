//! F12 앱 새 버전 확인(update_check).

mod support;

use support::Fakes;
use ytd_core::ports::HttpError;
use ytd_engine::update_check::{AppUpdate, RELEASES_LATEST_URL, UpdateFailure, check_app_update};

const TAG_URL: &str = "https://github.com/gloriouslegacy/ytDownloaderMac/releases/tag/";

async fn check_with_location(location: &str) -> AppUpdate {
    let f = Fakes::new();
    f.http.redirect(RELEASES_LATEST_URL, location);
    check_app_update(f.http.as_ref(), "1.0.0", true).await
}

async fn check_tag(tag: &str) -> AppUpdate {
    check_with_location(&format!("{TAG_URL}{tag}")).await
}

fn failed(code: UpdateFailure) -> AppUpdate {
    AppUpdate::Failed { code }
}

#[tokio::test]
async fn newer_tag_returns_version_and_release_page() {
    let got = check_tag("v1.2.0").await;
    assert_eq!(
        got,
        AppUpdate::NewVersion {
            version: "1.2.0".into(),
            url: format!("{TAG_URL}v1.2.0"),
        }
    );
}

#[tokio::test]
async fn same_or_older_tag_is_latest() {
    assert_eq!(check_tag("v1.0.0").await, AppUpdate::Latest);
    assert_eq!(check_tag("0.9.0").await, AppUpdate::Latest);
}

#[tokio::test]
async fn prerelease_or_non_semver_tag_is_ignored() {
    assert_eq!(check_tag("v2.0.0-beta.1").await, AppUpdate::Latest);
    assert_eq!(check_tag("nightly").await, AppUpdate::Latest);
}

#[tokio::test]
async fn no_release_404_fails_with_status() {
    let f = Fakes::new(); // 표에 없는 URL 은 404
    let got = check_app_update(f.http.as_ref(), "1.0.0", false).await;
    assert_eq!(got, failed(UpdateFailure::Http { status: 404 }));
    assert_eq!(f.http.requests(), [RELEASES_LATEST_URL]);
}

#[tokio::test]
async fn t12_3_offline_returns_failure_only() {
    let f = Fakes::new();
    let err = HttpError::Network {
        url: RELEASES_LATEST_URL.into(),
        message: "offline".into(),
    };
    f.http.fail(RELEASES_LATEST_URL, err);
    let got = check_app_update(f.http.as_ref(), "1.0.0", false).await;
    assert_eq!(got, failed(UpdateFailure::Network));
    assert_eq!(f.http.requests().len(), 1, "재시도·추가 요청 없음");
    assert!(f.sink.events().is_empty(), "이벤트 없음, 결과만 반환");
}

#[tokio::test]
async fn unexpected_location_is_invalid() {
    for loc in [
        "https://example.com/gloriouslegacy/ytDownloaderMac/releases/tag/v9.0.0",
        "https://github.com/gloriouslegacy/ytDownloaderMac/releases",
        &format!("{TAG_URL}v9.0.0/extra"),
        TAG_URL,
    ] {
        let got = check_with_location(loc).await;
        assert_eq!(got, failed(UpdateFailure::Invalid), "{loc}");
    }
}
