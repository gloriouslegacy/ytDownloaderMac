//! zip 에서 실행 파일 1개 꺼내기(F1, tools-provisioning.md 3·4단계). 경로 탈출 방지로 항목은 파일
//! 이름만 비교하고, 쓰는 곳은 호출자가 준 대상 경로뿐이다. blocking — 호출자가 spawn_blocking.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read, Seek, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

use zip::ZipArchive;
use zip::result::ZipError;

/// 꺼낼 항목의 압축 해제 크기 상한.
pub const MAX_UNPACKED_BYTES: u64 = 500 * 1024 * 1024;
/// zip 항목 수 상한(배포처 zip 은 항목 1~수 개).
pub const MAX_ENTRIES: usize = 10_000;

/// 압축 해제 실패 사유. 호출자가 F1 "압축 해제 실패" 로 옮긴다.
#[derive(Debug)]
pub enum UnzipError {
    /// zip 열기, 대상 쓰기·권한·rename 실패.
    Io {
        path: PathBuf,
        source: io::Error,
    },
    /// zip 구조 손상, CRC 불일치 등.
    Corrupt(ZipError),
    /// 이름이 같은 파일 항목이 없음(절대 경로·`..` 항목은 무시되므로 여기로 온다).
    NotFound(String),
    TooManyEntries(usize),
    TooLarge(u64),
    /// 이름이 같은 항목이 심볼릭 링크, 또는 exe_name·대상 경로가 파일 이름 하나가 아님.
    Unsafe(String),
}

impl fmt::Display for UnzipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "unzip io {}: {source}", path.display()),
            Self::Corrupt(e) => write!(f, "corrupt zip: {e}"),
            Self::NotFound(name) => write!(f, "zip entry not found: {name}"),
            Self::TooManyEntries(n) => write!(f, "too many zip entries: {n} > {MAX_ENTRIES}"),
            Self::TooLarge(n) => write!(f, "zip entry too large: {n} > {MAX_UNPACKED_BYTES}"),
            Self::Unsafe(name) => write!(f, "unsafe zip entry or name: {name}"),
        }
    }
}

impl std::error::Error for UnzipError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Corrupt(e) => Some(e),
            _ => None,
        }
    }
}

/// zip 안에서 파일 이름이 `exe_name` 인 첫 항목(하위 폴더 안 포함)을 `dest` 에 0755 로 쓴다.
/// 같은 폴더의 임시 파일에 쓴 뒤 rename 하고, 실패하면 임시 파일을 지운다.
pub fn unzip_single(zip_path: &Path, exe_name: &str, dest: &Path) -> Result<(), UnzipError> {
    let started = Instant::now();
    let result = extract(zip_path, exe_name, dest);
    let dur_ms = started.elapsed().as_millis();
    match &result {
        Ok(()) => tracing::debug!(op = "unzip", zip = %zip_path.display(), entry = exe_name,
            dest = %dest.display(), dur_ms, result = "ok"),
        Err(e) => tracing::warn!(op = "unzip", zip = %zip_path.display(), entry = exe_name,
            dur_ms, error = %e, "unzip failed"),
    }
    result
}

fn extract(zip_path: &Path, exe_name: &str, dest: &Path) -> Result<(), UnzipError> {
    if exe_name.is_empty() || exe_name.contains('/') || exe_name == "." || exe_name == ".." {
        return Err(UnzipError::Unsafe(exe_name.to_owned()));
    }
    let tmp = part_path(dest)?;
    let file = File::open(zip_path).map_err(io_at(zip_path))?;
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(UnzipError::Corrupt)?;
    if archive.len() > MAX_ENTRIES {
        return Err(UnzipError::TooManyEntries(archive.len()));
    }
    let index = find_entry(&mut archive, exe_name)?;
    let mut entry = archive.by_index(index).map_err(UnzipError::Corrupt)?;
    let result =
        write_entry(&mut entry, &tmp).and_then(|()| fs::rename(&tmp, dest).map_err(io_at(dest)));
    if result.is_err()
        && let Err(e) = fs::remove_file(&tmp)
        && e.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(op = "unzip", path = %tmp.display(), error = %e, "partial file left behind");
    }
    result
}

/// 대상과 같은 폴더의 `.<이름>.part-<pid>`(같은 볼륨이라 rename 이 원자적).
fn part_path(dest: &Path) -> Result<PathBuf, UnzipError> {
    let name = dest
        .file_name()
        .ok_or_else(|| UnzipError::Unsafe(dest.display().to_string()))?;
    let mut part = OsString::from(".");
    part.push(name);
    part.push(format!(".part-{}", std::process::id()));
    Ok(dest.with_file_name(part))
}

fn find_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    exe_name: &str,
) -> Result<usize, UnzipError> {
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(UnzipError::Corrupt)?;
        // 절대 경로·`..` 로 밖을 가리키는 항목은 enclosed_name 이 None 이라 건너뛴다.
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        if entry.is_dir() || path.file_name() != Some(OsStr::new(exe_name)) {
            continue;
        }
        if entry.is_symlink() {
            return Err(UnzipError::Unsafe(entry.name().to_owned()));
        }
        if entry.size() > MAX_UNPACKED_BYTES {
            return Err(UnzipError::TooLarge(entry.size()));
        }
        return Ok(i);
    }
    Err(UnzipError::NotFound(exe_name.to_owned()))
}

/// 선언 크기와 별개로 실제로 읽은 바이트도 상한을 넘으면 멈춘다. 읽기 오류(CRC 포함)는 Corrupt.
fn write_entry(entry: &mut impl Read, tmp: &Path) -> Result<(), UnzipError> {
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp)
        .map_err(io_at(tmp))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = entry
            .read(&mut buf)
            .map_err(|e| UnzipError::Corrupt(ZipError::Io(e)))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_UNPACKED_BYTES {
            return Err(UnzipError::TooLarge(total));
        }
        out.write_all(&buf[..n]).map_err(io_at(tmp))?;
    }
    // umask 와 무관하게 0755 로 맞춘다.
    out.set_permissions(fs::Permissions::from_mode(0o755))
        .map_err(io_at(tmp))?;
    out.sync_all().map_err(io_at(tmp))
}

fn io_at(path: &Path) -> impl FnOnce(io::Error) -> UnzipError + '_ {
    move |source| UnzipError::Io {
        path: path.to_path_buf(),
        source,
    }
}
