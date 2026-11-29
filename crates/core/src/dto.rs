//! IPC 이벤트·스냅샷·오류 코드 타입(docs/design/ipc-and-platform.md 이벤트 표). 필드는 camelCase,
//! 사유·오류는 문구가 아니라 코드(TS 가 번역). TS 미러는 src/types.ts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::format::{Format, FormatKind};
use crate::history::HistoryEntry;
use crate::settings::Settings;

/// Unix epoch 밀리초. 시각은 `ports::Clock` 으로만 얻는다.
pub type UnixMillis = i64;

/// 큐 항목 ID(세션 내 증가).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ItemId(pub u64);

/// 도구 4종. serde 는 `ytdlp`·`ffmpeg`·`ffprobe`·`deno`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolId {
    YtDlp,
    Ffmpeg,
    Ffprobe,
    Deno,
}

/// 항목 실패 사유 코드(F4 ①~⑤ + 도구 없음·재생목록 일부 실패). `{"code":"Unavailable","raw":…}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code")]
pub enum FailureReason {
    /// ① Private video / Video unavailable — 원문 포함.
    Unavailable { raw: String },
    /// ② Sign in to confirm / age-restricted.
    LoginRequired,
    /// ③ No space left.
    NoSpace,
    /// ④ Postprocessing / ffmpeg.
    Postprocess,
    /// 도구 실행 파일 없음(F4 예외).
    ToolMissing,
    /// 재생목록·채널 하위 영상 일부 실패 "N개 중 M개 실패".
    Partial { failed: u32, total: u32 },
    /// ⑤ 일치 없음 — `ERROR:` 뒤 원문.
    Raw { text: String },
}

/// 항목 상태: 대기 → 진행 → 완료|실패|건너뜀(F4). `{"state":"done","alreadyExists":true}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ItemState {
    Waiting,
    Running,
    Done {
        /// 같은 경로에 이미 있어 받지 않음(F5 "이미 있음").
        #[serde(rename = "alreadyExists")]
        already_exists: bool,
    },
    Failed {
        reason: FailureReason,
    },
    Skipped,
}

/// `queue:changed` 의 항목 행.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: ItemId,
    pub url: String,
    /// 메타 정보 전에는 URL, 받은 뒤엔 영상·재생목록 제목(F4).
    pub title: String,
    pub format: Format,
    #[serde(flatten)]
    pub state: ItemState,
}

/// 툴바 요약 "N개 대기 · N개 진행 · N개 실패".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSummary {
    pub waiting: u32,
    pub running: u32,
    pub failed: u32,
}

/// `queue:changed` 페이로드.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub items: Vec<QueueItem>,
    pub paused: bool,
    pub summary: QueueSummary,
}

/// 진행 단계 표시(F6 다운로드 중 / 변환 중).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Downloading,
    Converting,
}

/// `queue:progress` 페이로드. 단위 표기 변환(KiB→KB 등)은 TS(F6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueProgress {
    pub id: ItemId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<f64>,
    /// yt-dlp 원문 속도 토큰(예: `3.10MiB/s`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<String>,
    /// 남은 초. `Unknown` 이면 없음.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta: Option<u32>,
    /// 재생목록·채널 n/m 의 n.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    pub stage: Stage,
}

/// 명령 오류·도구 오류 직렬화 형태 `{code, detail?}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorDto {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolsPhase {
    Missing,
    Installing,
    Ready,
    Updating,
    Failed,
}

/// `tools:state` 페이로드.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsState {
    pub phase: ToolsPhase,
    /// 도구별 진행률(%).
    pub progress: BTreeMap<ToolId, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorDto>,
    pub versions: BTreeMap<ToolId, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ytdlp_checked_at: Option<UnixMillis>,
}

/// `bootstrap.formats` 원소.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatInfo {
    pub id: Format,
    pub kind: FormatKind,
}

/// `log:lines` 페이로드(100ms 묶음).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLines {
    pub id: ItemId,
    pub lines: Vec<String>,
}

/// `item:finished` 페이로드(TS 알림 F8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemFinished {
    pub id: ItemId,
    pub title: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<FailureReason>,
}

/// `queue:drained` 페이로드.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueDrained {
    pub done: u32,
    pub failed: u32,
}

/// `app:update` 페이로드.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdate {
    pub version: String,
    pub url: String,
}

/// `app:close-requested` 페이로드.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseRequested {
    pub running: bool,
}

/// `history:changed` 페이로드(F7): 기록 추가·삭제·전체 삭제 뒤 메모리 목록(최신이 앞).
/// 저장 실패여도 목록을 싣고 `save_failed` 로 알린다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryChanged {
    pub entries: Vec<HistoryEntry>,
    pub save_failed: bool,
}

/// `bootstrap` 명령 반환.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub settings: Settings,
    pub formats: Vec<FormatInfo>,
    pub tools: ToolsState,
    pub queue: QueueSnapshot,
    /// 최신이 앞.
    pub history: Vec<HistoryEntry>,
    pub app_version: String,
    /// 도구 설치 폴더(앱 데이터 `bin/`, 설정 도구 탭 표시용).
    pub bin_dir: String,
}

/// Rust → TS 이벤트. 직렬화 결과는 페이로드만, 이름은 `name()`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Event {
    ToolsState(ToolsState),
    QueueChanged(QueueSnapshot),
    QueueProgress(QueueProgress),
    LogLines(LogLines),
    ItemFinished(ItemFinished),
    QueueDrained(QueueDrained),
    SettingsChanged(Settings),
    HistoryChanged(HistoryChanged),
    AppUpdate(AppUpdate),
    CloseRequested(CloseRequested),
}

impl Event {
    pub fn name(&self) -> &'static str {
        match self {
            Event::ToolsState(_) => "tools:state",
            Event::QueueChanged(_) => "queue:changed",
            Event::QueueProgress(_) => "queue:progress",
            Event::LogLines(_) => "log:lines",
            Event::ItemFinished(_) => "item:finished",
            Event::QueueDrained(_) => "queue:drained",
            Event::SettingsChanged(_) => "settings:changed",
            Event::HistoryChanged(_) => "history:changed",
            Event::AppUpdate(_) => "app:update",
            Event::CloseRequested(_) => "app:close-requested",
        }
    }
}
