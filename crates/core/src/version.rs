//! semver 비교·v 접두·프리릴리스 (F12).

use semver::Version;

/// 최신 태그가 현재 버전보다 새로우면 true. 양쪽 모두 `v` 접두를 허용한다.
/// 태그가 semver 가 아니거나 프리릴리스면 false(무시, F12). 빌드 메타데이터는 비교하지 않는다.
pub fn is_newer(current: &str, latest_tag: &str) -> bool {
    let (Some(current), Some(latest)) = (parse(current), parse(latest_tag)) else {
        return false;
    };
    latest.pre.is_empty() && latest.cmp_precedence(&current).is_gt()
}

fn parse(s: &str) -> Option<Version> {
    let s = s.trim();
    Version::parse(s.strip_prefix('v').unwrap_or(s)).ok()
}
