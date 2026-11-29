//! unzip_single 실제 zip 해제 검사(F1 압축 해제 실패 예외, 실행 권한 0755).

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ytd_platform::archive::{UnzipError, unzip_single};
use zip::CompressionMethod;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// 테스트별 빈 임시 폴더와 그 안의 빈 `out` 폴더. 끝에서 직접 지운다.
fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("ytd-archive-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let out = dir.join("out");
    fs::create_dir_all(&out).unwrap();
    (dir, out)
}

fn make_zip(path: &Path, method: CompressionMethod, entries: &[(&str, &[u8])]) {
    let mut w = ZipWriter::new(File::create(path).unwrap());
    let opts = SimpleFileOptions::default().compression_method(method);
    for (name, data) in entries {
        w.start_file(*name, opts).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn extracts_root_entry_with_0755() {
    let (dir, out) = scratch("root");
    let zip = dir.join("deno.zip");
    make_zip(
        &zip,
        CompressionMethod::Deflated,
        &[("README.md", b"readme"), ("deno", b"deno-binary")],
    );
    let dest = out.join("deno");
    unzip_single(&zip, "deno", &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), b"deno-binary");
    assert_eq!(
        fs::metadata(&dest).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(names(&out), ["deno"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn extracts_entry_inside_subfolder() {
    let (dir, out) = scratch("sub");
    let zip = dir.join("ffmpeg.zip");
    make_zip(
        &zip,
        CompressionMethod::Deflated,
        &[
            ("ffmpeg-9.1/doc/ffmpeg.txt", b"doc"),
            ("ffmpeg-9.1/bin/ffmpeg", b"ff"),
        ],
    );
    let dest = out.join("ffmpeg");
    unzip_single(&zip, "ffmpeg", &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), b"ff");
    assert_eq!(names(&out), ["ffmpeg"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn missing_name_is_not_found() {
    let (dir, out) = scratch("missing");
    let zip = dir.join("x.zip");
    make_zip(&zip, CompressionMethod::Deflated, &[("ffprobe", b"fp")]);
    let err = unzip_single(&zip, "ffmpeg", &out.join("ffmpeg")).unwrap_err();
    assert!(matches!(err, UnzipError::NotFound(_)), "{err:?}");
    assert!(names(&out).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn traversal_entry_creates_nothing_outside() {
    let (dir, out) = scratch("traversal");
    let zip = dir.join("evil.zip");
    make_zip(&zip, CompressionMethod::Deflated, &[("../evil", b"evil")]);
    let err = unzip_single(&zip, "evil", &out.join("evil")).unwrap_err();
    assert!(matches!(err, UnzipError::NotFound(_)), "{err:?}");
    assert!(names(&out).is_empty());
    assert_eq!(names(&dir), ["evil.zip", "out"]);
    assert!(!dir.parent().unwrap().join("evil").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn garbage_zip_is_corrupt_and_leaves_nothing() {
    let (dir, out) = scratch("garbage");
    let zip = dir.join("bad.zip");
    fs::write(&zip, b"this is not a zip archive").unwrap();
    let err = unzip_single(&zip, "deno", &out.join("deno")).unwrap_err();
    assert!(matches!(err, UnzipError::Corrupt(_)), "{err:?}");
    assert!(names(&out).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn crc_mismatch_is_corrupt_and_leaves_no_partial_file() {
    let (dir, out) = scratch("crc");
    let zip = dir.join("crc.zip");
    let payload = b"PAYLOAD-PAYLOAD-PAYLOAD-PAYLOAD";
    make_zip(&zip, CompressionMethod::Stored, &[("deno", payload)]);
    let mut bytes = fs::read(&zip).unwrap();
    let at = bytes
        .windows(payload.len())
        .position(|w| w == payload)
        .unwrap();
    bytes[at] ^= 0xff;
    fs::write(&zip, bytes).unwrap();
    let err = unzip_single(&zip, "deno", &out.join("deno")).unwrap_err();
    assert!(matches!(err, UnzipError::Corrupt(_)), "{err:?}");
    assert!(names(&out).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn symlink_entry_is_rejected() {
    let (dir, out) = scratch("symlink");
    let zip = dir.join("link.zip");
    let mut w = ZipWriter::new(File::create(&zip).unwrap());
    w.add_symlink("deno", "/bin/sh", SimpleFileOptions::default())
        .unwrap();
    w.finish().unwrap();
    let err = unzip_single(&zip, "deno", &out.join("deno")).unwrap_err();
    assert!(matches!(err, UnzipError::Unsafe(_)), "{err:?}");
    assert!(names(&out).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

/// 선언된 압축 해제 크기를 600MiB 로 바꾼 zip(로컬·중앙 헤더 둘 다).
#[test]
fn oversized_declared_entry_is_rejected() {
    let (dir, out) = scratch("large");
    let zip = dir.join("large.zip");
    make_zip(&zip, CompressionMethod::Stored, &[("deno", b"small")]);
    let mut bytes = fs::read(&zip).unwrap();
    let huge = (600u32 * 1024 * 1024).to_le_bytes();
    for (sig, offset) in [(b"PK\x03\x04", 22), (b"PK\x01\x02", 24)] {
        let at = bytes.windows(4).position(|w| w == sig).unwrap();
        bytes[at + offset..at + offset + 4].copy_from_slice(&huge);
    }
    fs::write(&zip, bytes).unwrap();
    let err = unzip_single(&zip, "deno", &out.join("deno")).unwrap_err();
    assert!(matches!(err, UnzipError::TooLarge(_)), "{err:?}");
    assert!(names(&out).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}
