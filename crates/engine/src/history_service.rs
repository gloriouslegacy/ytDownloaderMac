//! history.json 읽기/쓰기·500 상한·reveal 경로 확인 (F7).
//! 파일 형식은 `{"schema":1, "entries":[...]}` 최신이 앞(baseline.md 저장 파일 표).
//! 삭제는 기록만 지우고 다운로드 파일은 건드리지 않는다.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use serde_json::{Value, json};
use tokio::sync::Mutex;
use ytd_core::dto::{ErrorDto, Event, HistoryChanged};
use ytd_core::format::Format;
use ytd_core::history::{self, HistoryEntry, MAX_ENTRIES};
use ytd_core::ports::{Clock, EventSink, Fs, FsError, Loaded, Store, StoreError};

use crate::Ports;

pub const FILE: &str = "history.json";
const SCHEMA: u64 = 1;

#[derive(Debug)]
pub enum HistoryError {
    /// 그 id 의 기록이 없음.
    NotFound { id: String },
    /// 기록의 저장 경로에 파일·폴더가 없음("파일을 찾을 수 없음").
    FileMissing { path: PathBuf },
    /// 경로 존재 확인 자체가 실패.
    Fs(FsError),
    /// history.json 쓰기 실패. 메모리 기록에는 변경이 반영돼 있다.
    Save(StoreError),
}

impl HistoryError {
    pub fn to_dto(&self) -> ErrorDto {
        let code = match self {
            Self::NotFound { .. } | Self::FileMissing { .. } => "NotFound",
            Self::Fs(_) => "Io",
            Self::Save(_) => "SaveFailed",
        };
        ErrorDto {
            code: code.into(),
            detail: None,
        }
    }
}

/// 기록 목록 보관·변경. 변경은 잠금 안에서 메모리 반영 → 저장 순으로 직렬화된다.
pub struct HistoryService {
    store: Arc<dyn Store>,
    fs: Arc<dyn Fs>,
    clock: Arc<dyn Clock>,
    sink: Arc<dyn EventSink>,
    entries: Mutex<Vec<HistoryEntry>>,
    seq: AtomicU64,
}

impl HistoryService {
    /// 없음·손상·읽기 실패 → 빈 기록(손상 파일의 .bak 은 Store 가 남긴다, F7).
    pub async fn load(ports: &Ports) -> Self {
        let entries = match ports.store.load(FILE).await {
            Ok(Loaded::Value(v)) => decode(&v),
            Ok(Loaded::Missing) => Vec::new(),
            Ok(Loaded::Corrupt) => {
                tracing::warn!(
                    file = FILE,
                    backup = "history.json.bak",
                    "history corrupt, starting empty"
                );
                Vec::new()
            }
            Err(e) => {
                tracing::warn!(file = FILE, error = %e, "history read failed, starting empty");
                Vec::new()
            }
        };
        Self {
            store: ports.store.clone(),
            fs: ports.fs.clone(),
            clock: ports.clock.clone(),
            sink: ports.sink.clone(),
            entries: Mutex::new(entries),
            seq: AtomicU64::new(0),
        }
    }

    /// 최신이 앞.
    pub async fn list(&self) -> Vec<HistoryEntry> {
        self.entries.lock().await.clone()
    }

    /// 끝난 항목(완료·실패) 1개를 맨 앞에 추가한다. 건너뜀은 호출자가 부르지 않는다.
    /// id 는 `<완료 시각 ms>-<세션 순번>`, 완료 시각은 Clock.
    pub async fn add(
        &self,
        title: String,
        url: String,
        format: Format,
        ok: bool,
        path: PathBuf,
    ) -> Result<HistoryEntry, HistoryError> {
        let mut entries = self.entries.lock().await;
        let finished_at = self.clock.now();
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        let entry = HistoryEntry {
            id: format!("{finished_at}-{seq}"),
            title,
            url,
            format,
            finished_at,
            ok,
            path,
        };
        history::push(&mut entries, entry.clone());
        tracing::info!(id = %entry.id, ok, "history entry added");
        self.save(&entries).await?;
        Ok(entry)
    }

    pub async fn remove(&self, id: &str) -> Result<(), HistoryError> {
        let mut entries = self.entries.lock().await;
        let pos = entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| HistoryError::NotFound { id: id.into() })?;
        entries.remove(pos);
        tracing::info!(id, "history entry removed");
        self.save(&entries).await
    }

    pub async fn clear(&self) -> Result<(), HistoryError> {
        let mut entries = self.entries.lock().await;
        entries.clear();
        tracing::info!("history cleared");
        self.save(&entries).await
    }

    /// [파인더에서 보기] 대상 경로. 저장 경로가 없으면 `FileMissing`(파인더를 열지 않는다).
    pub async fn reveal_target(&self, id: &str) -> Result<PathBuf, HistoryError> {
        let path = self
            .entries
            .lock()
            .await
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.path.clone())
            .ok_or_else(|| HistoryError::NotFound { id: id.into() })?;
        match self.fs.exists(&path).await {
            Ok(true) => Ok(path),
            Ok(false) => {
                tracing::info!(id, "history reveal target missing");
                Err(HistoryError::FileMissing { path })
            }
            Err(e) => {
                tracing::warn!(id, error = %e, "history reveal exists check failed");
                Err(HistoryError::Fs(e))
            }
        }
    }

    /// 저장한 뒤 성공·실패와 무관하게 메모리 목록으로 `history:changed` 를 낸다(F7).
    async fn save(&self, entries: &[HistoryEntry]) -> Result<(), HistoryError> {
        let started = Instant::now();
        let saved = match serde_json::to_value(entries) {
            Ok(list) => {
                let value = json!({ "schema": SCHEMA, "entries": list });
                self.store.save(FILE, &value).await
            }
            Err(e) => Err(StoreError::Write {
                name: FILE.into(),
                message: e.to_string(),
            }),
        };
        self.sink.emit(Event::HistoryChanged(HistoryChanged {
            entries: entries.to_vec(),
            save_failed: saved.is_err(),
        }));
        if let Err(e) = saved {
            tracing::warn!(file = FILE, error = %e, "history save failed, keeping in-memory history");
            return Err(HistoryError::Save(e));
        }
        tracing::debug!(
            file = FILE,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "history saved"
        );
        Ok(())
    }
}

/// `entries` 배열에서 읽을 수 있는 항목만, 500개까지.
fn decode(value: &Value) -> Vec<HistoryEntry> {
    let Some(raw) = value.get("entries").and_then(Value::as_array) else {
        tracing::warn!(file = FILE, "history has no entries array, starting empty");
        return Vec::new();
    };
    let mut entries: Vec<HistoryEntry> = raw
        .iter()
        .filter_map(|e| serde_json::from_value(e.clone()).ok())
        .collect();
    if entries.len() != raw.len() {
        tracing::warn!(
            file = FILE,
            dropped = raw.len() - entries.len(),
            "history entries unreadable, dropped"
        );
    }
    entries.truncate(MAX_ENTRIES);
    entries
}
