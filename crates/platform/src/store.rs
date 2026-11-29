//! JsonFileStore: 앱 데이터 폴더의 JSON 파일로 `core::ports::Store` 구현(F7·F9, Q3).
//! 쓰기는 같은 폴더의 임시 파일 → fsync → rename(원자). 읽기 실패(파싱·크기 초과)는
//! `<name>.bak` 으로 옮기고(기존 .bak 덮어씀) `Loaded::Corrupt` 를 돌려준다.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use async_trait::async_trait;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use ytd_core::ports::{Loaded, Store, StoreError};

/// 이보다 큰 파일은 손상으로 본다(기록 500개·설정은 수십 KiB 수준).
pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// 같은 프로세스 안 동시 저장의 임시 파일 이름 충돌 방지.
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct JsonFileStore {
    dir: PathBuf,
}

impl JsonFileStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// 폴더 밖으로 나가는 이름(경로 구분자·`..`·빈 이름·NUL)은 거부한다.
    fn path_of(&self, name: &str) -> Result<PathBuf, String> {
        if name.is_empty() || name.contains(['/', '\\', '\0']) || name.contains("..") {
            return Err("invalid store name".to_string());
        }
        Ok(self.dir.join(name))
    }
}

fn read_err(name: &str, e: impl ToString) -> StoreError {
    StoreError::Read {
        name: name.to_string(),
        message: e.to_string(),
    }
}

fn write_err(name: &str, e: impl ToString) -> StoreError {
    StoreError::Write {
        name: name.to_string(),
        message: e.to_string(),
    }
}

/// 손상 파일을 `<name>.bak` 으로 옮긴다(rename 은 기존 .bak 을 덮어쓴다).
async fn quarantine(name: &str, path: &Path, reason: &str) -> Result<Loaded, StoreError> {
    let bak = path.with_file_name(format!("{name}.bak"));
    fs::rename(path, &bak)
        .await
        .map_err(|e| write_err(name, format!("move to .bak: {e}")))?;
    tracing::warn!(op = "store-load", name, reason, bak = %bak.display(), "corrupt file moved to .bak");
    Ok(Loaded::Corrupt)
}

/// 임시 파일에 쓰고 fsync 한다. 실패 시 호출자가 임시 파일을 지운다.
async fn write_synced(tmp: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp)
        .await?;
    file.write_all(bytes).await?;
    file.sync_all().await
}

#[async_trait]
impl Store for JsonFileStore {
    async fn load(&self, name: &str) -> Result<Loaded, StoreError> {
        let started = Instant::now();
        let path = self.path_of(name).map_err(|e| read_err(name, e))?;
        let len = match fs::metadata(&path).await {
            Ok(m) => m.len(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Loaded::Missing),
            Err(e) => return Err(read_err(name, e)),
        };
        if len > MAX_FILE_BYTES {
            return quarantine(name, &path, "too large").await;
        }
        let bytes = match fs::read(&path).await {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Loaded::Missing),
            Err(e) => return Err(read_err(name, e)),
        };
        match serde_json::from_slice(&bytes) {
            Ok(value) => {
                let elapsed_ms = started.elapsed().as_millis() as u64;
                tracing::debug!(
                    op = "store-load",
                    name,
                    bytes = len,
                    elapsed_ms,
                    result = "ok"
                );
                Ok(Loaded::Value(value))
            }
            Err(_) => quarantine(name, &path, "invalid json").await,
        }
    }

    async fn save(&self, name: &str, value: &serde_json::Value) -> Result<(), StoreError> {
        let started = Instant::now();
        let path = self.path_of(name).map_err(|e| write_err(name, e))?;
        let bytes = serde_json::to_vec_pretty(value).map_err(|e| write_err(name, e))?;
        fs::create_dir_all(&self.dir)
            .await
            .map_err(|e| write_err(name, format!("create dir: {e}")))?;
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = self
            .dir
            .join(format!(".{name}.tmp-{}-{seq}", std::process::id()));
        let result = match write_synced(&tmp, &bytes).await {
            Ok(()) => fs::rename(&tmp, &path).await,
            Err(e) => Err(e),
        };
        if let Err(e) = result {
            if let Err(rm) = fs::remove_file(&tmp).await
                && rm.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(op = "store-save", name, tmp = %tmp.display(), error = %rm, "temp file left behind");
            }
            return Err(write_err(name, e));
        }
        let elapsed_ms = started.elapsed().as_millis() as u64;
        tracing::debug!(
            op = "store-save",
            name,
            bytes = bytes.len(),
            elapsed_ms,
            result = "ok"
        );
        Ok(())
    }
}
