//! settings.json 읽기(손상 .bak 은 Store 가)·검증·저장·변경 이벤트 (F9).
//! 파일 형식은 `{"schema":1, ...Settings 키}` 평면 객체(baseline.md 저장 파일 표).

use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;
use tokio::sync::Mutex;
use ytd_core::dto::{ErrorDto, Event, UnixMillis};
use ytd_core::ports::{EventSink, Fs, FsError, Loaded, Store, StoreError};
use ytd_core::settings::{Settings, SettingsError, merge_defaults, validate};

use crate::{Paths, Ports};

pub const FILE: &str = "settings.json";
const SCHEMA: u64 = 1;

/// `settings_update` 거부·실패. 코드는 `to_dto` 로(ipc-and-platform.md 명령 표).
#[derive(Debug)]
pub enum SettingsUpdateError {
    /// 범위 밖(`OutOfRange`)·형식·타입 불일치(`Invalid`). `key` 는 JSON 키.
    Rejected { code: &'static str, key: String },
    /// 새 저장 폴더 쓰기 검사 실패(없음·폴더 아님·권한 포함).
    NotWritable(FsError),
    /// settings.json 쓰기 실패. 메모리 설정은 바뀌지 않았다.
    Save(StoreError),
}

impl SettingsUpdateError {
    pub fn to_dto(&self) -> ErrorDto {
        let (code, detail) = match self {
            Self::Rejected { code, key } => (*code, Some(key.clone())),
            Self::NotWritable(_) => ("NotWritable", Some("saveDir".into())),
            Self::Save(_) => ("SaveFailed", None),
        };
        ErrorDto {
            code: code.into(),
            detail,
        }
    }
}

impl From<SettingsError> for SettingsUpdateError {
    fn from(e: SettingsError) -> Self {
        let (code, key) = match e {
            SettingsError::OutOfRange { key } => ("OutOfRange", key),
            SettingsError::Invalid { key } => ("Invalid", key),
        };
        Self::Rejected {
            code,
            key: key.into(),
        }
    }
}

/// 현재 설정 보관·변경. 변경은 잠금 안에서 검증→저장→반영→이벤트 순으로 직렬화된다.
pub struct SettingsService {
    store: Arc<dyn Store>,
    fs: Arc<dyn Fs>,
    sink: Arc<dyn EventSink>,
    current: Mutex<Settings>,
}

impl SettingsService {
    /// 없음·손상·읽기 실패 → 전부 기본값, 값 → 키 단위 기본값 대체(F9). 기본 저장 폴더는 `paths.download_dir`.
    pub async fn load(ports: &Ports, paths: &Paths) -> Self {
        let defaults = Settings::defaults(paths.download_dir.clone());
        let current = match ports.store.load(FILE).await {
            Ok(Loaded::Value(v)) => merge_defaults(&v, defaults),
            Ok(Loaded::Missing) => {
                tracing::info!(file = FILE, "settings missing, using defaults");
                defaults
            }
            Ok(Loaded::Corrupt) => {
                tracing::warn!(
                    file = FILE,
                    backup = "settings.json.bak",
                    "settings corrupt, using defaults"
                );
                defaults
            }
            Err(e) => {
                tracing::warn!(file = FILE, error = %e, "settings read failed, using defaults");
                defaults
            }
        };
        Self {
            store: ports.store.clone(),
            fs: ports.fs.clone(),
            sink: ports.sink.clone(),
            current: Mutex::new(current),
        }
    }

    pub async fn get(&self) -> Settings {
        self.current.lock().await.clone()
    }

    /// 부분 변경(`Partial<Settings>` JSON 객체, 중첩 객체는 키 단위 병합) → 타입·범위 검사 →
    /// 저장 폴더가 바뀌면 쓰기 검사 → 저장 → `settings:changed`. 거부·실패면 아무것도 바뀌지 않는다.
    pub async fn update(&self, patch: &Value) -> Result<Settings, SettingsUpdateError> {
        let mut cur = self.current.lock().await;
        let next = apply(&cur, patch).inspect_err(log_rejected)?;
        validate(&next)
            .map_err(SettingsUpdateError::from)
            .inspect_err(log_rejected)?;
        if next.save_dir != cur.save_dir {
            self.fs.check_writable(&next.save_dir).await.map_err(|e| {
                tracing::info!(kind = ?e.kind, "settings update rejected: save dir not writable");
                SettingsUpdateError::NotWritable(e)
            })?;
        }
        self.commit(&mut cur, next).await
    }

    /// yt-dlp 마지막 업데이트 확인 시각 갱신(tool_manager 가 부른다, F2 24h 판정).
    pub async fn set_ytdlp_checked_at(
        &self,
        at: UnixMillis,
    ) -> Result<Settings, SettingsUpdateError> {
        let mut cur = self.current.lock().await;
        let next = Settings {
            ytdlp_checked_at: Some(at),
            ..cur.clone()
        };
        self.commit(&mut cur, next).await
    }

    /// 저장에 성공했을 때만 메모리에 반영하고 이벤트를 낸다.
    async fn commit(
        &self,
        cur: &mut Settings,
        next: Settings,
    ) -> Result<Settings, SettingsUpdateError> {
        let started = Instant::now();
        let saved = match encode(&next) {
            Ok(value) => self.store.save(FILE, &value).await,
            Err(e) => Err(e),
        };
        if let Err(e) = saved {
            tracing::warn!(file = FILE, error = %e, "settings save failed, keeping previous settings");
            return Err(SettingsUpdateError::Save(e));
        }
        tracing::debug!(
            file = FILE,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "settings saved"
        );
        *cur = next.clone();
        self.sink.emit(Event::SettingsChanged(next.clone()));
        Ok(next)
    }
}

fn log_rejected(e: &SettingsUpdateError) {
    if let SettingsUpdateError::Rejected { code, key } = e {
        tracing::info!(code, key = %key, "settings update rejected");
    }
}

/// `Settings` → `{"schema":1, ...}`. 저장 폴더가 UTF-8 이 아니면 쓰기 오류.
fn encode(settings: &Settings) -> Result<Value, StoreError> {
    let mut value = serde_json::to_value(settings).map_err(|e| StoreError::Write {
        name: FILE.into(),
        message: e.to_string(),
    })?;
    value["schema"] = SCHEMA.into();
    Ok(value)
}

/// 현재 값에 patch 를 키마다 병합하며 역직렬화해 본다. 처음 실패한 키가 거부의 key.
/// `maxN` 의 u16 밖 숫자·null(TS NaN 직렬화)은 `OutOfRange`, 그 밖 실패는 `Invalid`.
fn apply(current: &Settings, patch: &Value) -> Result<Settings, SettingsUpdateError> {
    let invalid = |key: &str| SettingsUpdateError::Rejected {
        code: "Invalid",
        key: key.into(),
    };
    let rejected = |key: &str, value: &Value| match value {
        Value::Number(_) | Value::Null if key == "maxN" => SettingsUpdateError::Rejected {
            code: "OutOfRange",
            key: key.into(),
        },
        _ => invalid(key),
    };
    let fields = patch.as_object().ok_or_else(|| invalid("patch"))?;
    let mut merged = encode(current).map_err(SettingsUpdateError::Save)?;
    let mut next = current.clone();
    for (key, value) in fields {
        merge(&mut merged[key.as_str()], value);
        next = serde_json::from_value(merged.clone()).map_err(|_| rejected(key, value))?;
    }
    Ok(next)
}

/// 객체끼리는 키 단위로 재귀 병합, 그 밖은 덮어쓴다.
fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, p) => *b = p.clone(),
    }
}
