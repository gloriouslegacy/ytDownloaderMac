//! OsFs(core Fs 포트) 실제 파일 조작 검사(F1 설치 단계·F3/F9 쓰기 검사 종류 구분).

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use ytd_core::ports::{Fs, FsErrorKind};
use ytd_platform::fs::OsFs;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// 테스트별 빈 임시 폴더. 끝에서 직접 지운다.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ytd-fs-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn mode(path: &std::path::Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// F1 흐름: staging 생성 → 해시 → 해제 → 0755 → quarantine → rename → staging 삭제.
#[tokio::test]
async fn install_flow_steps() {
    let dir = scratch("flow");
    let staging = dir.join(".staging/deno-1");
    OsFs.create_dir_all(&staging).await.unwrap();
    let zip = staging.join("deno.zip");
    let mut w = ZipWriter::new(File::create(&zip).unwrap());
    w.start_file("deno", SimpleFileOptions::default()).unwrap();
    w.write_all(b"deno-binary").unwrap();
    w.finish().unwrap();

    let raw = staging.join("raw");
    fs::write(&raw, b"abc").unwrap();
    assert_eq!(
        OsFs.sha256_file(&raw).await.unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    fs::set_permissions(&raw, fs::Permissions::from_mode(0o600)).unwrap();
    OsFs.set_executable(&raw).await.unwrap();
    assert_eq!(mode(&raw), 0o755);

    let exe = staging.join("deno");
    OsFs.unzip_single(&zip, "deno", &exe).await.unwrap();
    OsFs.remove_quarantine(&exe).await.unwrap();
    let bin = dir.join("deno");
    OsFs.rename(&exe, &bin).await.unwrap();
    assert_eq!(fs::read(&bin).unwrap(), b"deno-binary");
    assert_eq!(mode(&bin), 0o755);
    assert!(OsFs.exists(&bin).await.unwrap());

    OsFs.remove_dir_all(&dir.join(".staging")).await.unwrap();
    assert!(!OsFs.exists(&staging).await.unwrap());
    // 이미 없으면 성공(시작 시 staging 청소).
    OsFs.remove_dir_all(&dir.join(".staging")).await.unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn unzip_errors_are_extract_kind() {
    let dir = scratch("unzip");
    let zip = dir.join("bad.zip");
    fs::write(&zip, b"not a zip").unwrap();
    let err = OsFs
        .unzip_single(&zip, "ffmpeg", &dir.join("ffmpeg"))
        .await
        .unwrap_err();
    assert_eq!(err.kind, FsErrorKind::Extract, "{err}");
    assert_eq!(err.path, zip);
    let missing = OsFs
        .unzip_single(&dir.join("none.zip"), "ffmpeg", &dir.join("ffmpeg"))
        .await
        .unwrap_err();
    assert_eq!(missing.kind, FsErrorKind::Missing, "{missing}");
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn check_writable_kinds() {
    let dir = scratch("writable");
    OsFs.check_writable(&dir).await.unwrap();
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

    let missing = OsFs.check_writable(&dir.join("nope")).await.unwrap_err();
    assert_eq!(missing.kind, FsErrorKind::Missing);
    assert_eq!(missing.path, dir.join("nope"));

    let file = dir.join("a.txt");
    fs::write(&file, b"x").unwrap();
    let not_dir = OsFs.check_writable(&file).await.unwrap_err();
    assert_eq!(not_dir.kind, FsErrorKind::NotDirectory);

    // root 로 돌리면 권한 검사가 무시되어 실패한다(일반 사용자 전제).
    let ro = dir.join("ro");
    fs::create_dir(&ro).unwrap();
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
    let r = OsFs.check_writable(&ro).await;
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(r.unwrap_err().kind, FsErrorKind::NotWritable);
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn io_errors_carry_path_and_kind() {
    let dir = scratch("io");
    let gone = dir.join("gone");
    assert!(!OsFs.exists(&gone).await.unwrap());
    let err = OsFs.rename(&gone, &dir.join("x")).await.unwrap_err();
    assert_eq!((err.kind, err.path), (FsErrorKind::Missing, gone.clone()));
    let err = OsFs.sha256_file(&gone).await.unwrap_err();
    assert_eq!(err.kind, FsErrorKind::Missing);
    fs::remove_dir_all(&dir).unwrap();
}
