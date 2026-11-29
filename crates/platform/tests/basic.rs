//! clock·os_macos·fs_check 실제 파일시스템 검사(F2·F1·F3·F9).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use ytd_core::ports::Clock;
use ytd_platform::clock::SystemClock;
use ytd_platform::fs_check::{WriteCheckError, check_writable};
use ytd_platform::os_macos::remove_quarantine;

/// 테스트별 빈 임시 폴더. 끝에서 직접 지운다.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ytd-platform-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn system_clock_returns_current_unix_millis() {
    let now = SystemClock.now();
    // 2024-01-01 이후, 2100 이전.
    assert!(
        (1_704_067_200_000..4_102_444_800_000).contains(&now),
        "{now}"
    );
}

#[test]
fn writable_dir_passes_and_leaves_no_probe() {
    let dir = scratch("writable");
    assert!(check_writable(&dir).is_ok());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn missing_dir_is_missing() {
    let dir = scratch("missing");
    let r = check_writable(&dir.join("nope"));
    assert!(matches!(r, Err(WriteCheckError::Missing)), "{r:?}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn file_is_not_directory() {
    let dir = scratch("file");
    let file = dir.join("a.txt");
    fs::write(&file, b"x").unwrap();
    let r = check_writable(&file);
    assert!(matches!(r, Err(WriteCheckError::NotDirectory)), "{r:?}");
    fs::remove_dir_all(&dir).unwrap();
}

/// root 로 돌리면 권한 검사가 무시되어 실패한다(일반 사용자 전제).
#[test]
fn read_only_dir_is_not_writable() {
    let dir = scratch("readonly");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let r = check_writable(&dir);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert!(matches!(r, Err(WriteCheckError::NotWritable(_))), "{r:?}");
}

#[test]
fn remove_quarantine_without_attribute_succeeds() {
    let dir = scratch("quarantine");
    let file = dir.join("tool");
    fs::write(&file, b"#!/bin/sh\n").unwrap();
    assert!(remove_quarantine(&file).is_ok());
    assert!(file.exists());
    fs::remove_dir_all(&dir).unwrap();
}
