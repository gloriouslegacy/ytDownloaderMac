//! core `Fs` 포트 구현(baseline.md 추가 결정). archive·os_macos·fs_check·http::sha256_file 를 묶고,
//! blocking 함수는 spawn_blocking 으로 돌린다. 실패는 로그하지 않고 FsError 로 돌려준다.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use async_trait::async_trait;
use ytd_core::ports::{Fs, FsError, FsErrorKind};

use crate::archive::{self, UnzipError};
use crate::fs_check::{self, WriteCheckError};
use crate::{http, os_macos};

#[derive(Debug, Clone, Copy, Default)]
pub struct OsFs;

#[async_trait]
impl Fs for OsFs {
    async fn create_dir_all(&self, path: &Path) -> Result<(), FsError> {
        tokio::fs::create_dir_all(path).await.map_err(io_err(path))
    }

    async fn remove_dir_all(&self, path: &Path) -> Result<(), FsError> {
        match tokio::fs::remove_dir_all(path).await {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_err(path)(e)),
            _ => Ok(()),
        }
    }

    async fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        tokio::fs::rename(from, to).await.map_err(io_err(from))
    }

    async fn set_executable(&self, path: &Path) -> Result<(), FsError> {
        let mode = std::fs::Permissions::from_mode(0o755);
        tokio::fs::set_permissions(path, mode)
            .await
            .map_err(io_err(path))
    }

    async fn remove_quarantine(&self, path: &Path) -> Result<(), FsError> {
        let owned = path.to_path_buf();
        blocking(path, move || os_macos::remove_quarantine(&owned))
            .await?
            .map_err(io_err(path))
    }

    async fn sha256_file(&self, path: &Path) -> Result<String, FsError> {
        http::sha256_file(path).await.map_err(io_err(path))
    }

    async fn unzip_single(&self, zip: &Path, exe_name: &str, dest: &Path) -> Result<(), FsError> {
        let (zip_owned, name, dest_owned) =
            (zip.to_path_buf(), exe_name.to_owned(), dest.to_path_buf());
        blocking(zip, move || {
            archive::unzip_single(&zip_owned, &name, &dest_owned)
        })
        .await?
        .map_err(|e| match e {
            UnzipError::Io { path, source } => io_err(&path)(source),
            other => FsError {
                kind: FsErrorKind::Extract,
                path: zip.to_path_buf(),
                message: other.to_string(),
            },
        })
    }

    async fn check_writable(&self, dir: &Path) -> Result<(), FsError> {
        let owned = dir.to_path_buf();
        blocking(dir, move || fs_check::check_writable(&owned))
            .await?
            .map_err(|e| {
                let (kind, message) = match e {
                    WriteCheckError::Missing => (FsErrorKind::Missing, "missing".to_owned()),
                    WriteCheckError::NotDirectory => {
                        (FsErrorKind::NotDirectory, "not a directory".to_owned())
                    }
                    WriteCheckError::NotWritable(e) => (FsErrorKind::NotWritable, e.to_string()),
                };
                FsError {
                    kind,
                    path: dir.to_path_buf(),
                    message,
                }
            })
    }

    async fn exists(&self, path: &Path) -> Result<bool, FsError> {
        tokio::fs::try_exists(path).await.map_err(io_err(path))
    }
}

/// io::Error → FsError. 권한 거부는 NotWritable, 없음은 Missing, 나머지는 Io.
fn io_err(path: &Path) -> impl FnOnce(io::Error) -> FsError + '_ {
    move |e| FsError {
        kind: match e.kind() {
            io::ErrorKind::NotFound => FsErrorKind::Missing,
            io::ErrorKind::PermissionDenied => FsErrorKind::NotWritable,
            _ => FsErrorKind::Io,
        },
        path: path.to_path_buf(),
        message: e.to_string(),
    }
}

/// blocking 작업을 spawn_blocking 으로. 패닉은 그대로 올리고, 런타임 종료로 취소되면 Io 오류.
async fn blocking<T: Send + 'static>(
    path: &Path,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, FsError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| match e.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            Err(e) => FsError {
                kind: FsErrorKind::Io,
                path: path.to_path_buf(),
                message: e.to_string(),
            },
        })
}
