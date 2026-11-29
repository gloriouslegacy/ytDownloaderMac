use ytd_core::version::is_newer;

#[test]
fn t12_1_semver_compare() {
    assert!(is_newer("1.0.0", "1.2.0"));
    assert!(!is_newer("1.2.0", "1.0.0"));
    assert!(!is_newer("1.2.0", "1.2.0"));
    assert!(is_newer("1.0.0", "v1.2.0"));
    assert!(is_newer("v1.0.0", "v1.0.1"));
    assert!(is_newer("1.9.0", "1.10.0"));
    assert!(!is_newer("1.10.0", "1.9.0"));
    assert!(!is_newer("1.2.0", "v1.2.0+build.5"));
}

#[test]
fn t12_2_prerelease_and_non_semver_ignored() {
    assert!(!is_newer("1.0.0", "v1.2.0-beta.1"));
    assert!(!is_newer("1.0.0", "2.0.0-rc.1"));
    assert!(!is_newer("1.0.0", "v1.2"));
    assert!(!is_newer("1.0.0", "nightly"));
    assert!(!is_newer("1.0.0", ""));
}
