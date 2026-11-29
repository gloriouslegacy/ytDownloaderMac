//! Engine 명령 메서드(docs/design/ipc-and-platform.md 명령 표). desktop 이 얇게 위임하고, 오류는
//! `{code, detail?}`(`ErrorDto`)로 돌려준다. 시작·종료는 lib.rs.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::Value;
use ytd_core::dto::{
    AppUpdate, Bootstrap, ErrorDto, Event, FormatInfo, ItemId, ItemState, ToolsPhase,
};
use ytd_core::format::Format;
use ytd_core::history::HistoryEntry;
use ytd_core::intake;
use ytd_core::options::ItemOptions;
use ytd_core::ports::{EventSink, Http};
use ytd_core::queue::ItemSpec;
use ytd_core::settings::Settings;

use crate::history_service::HistoryError;
use crate::queue_runner::QueueClosed;
use crate::tool_manager::{ToolsError, ToolsReport, ToolsTarget};
use crate::update_check::{self, AppUpdate as Checked};
use crate::{Engine, record_checked};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// `enqueue` 결과(F3). 입력창에는 `remaining_text` 만 남긴다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnqueueResult {
    pub added: Vec<ItemId>,
    /// URL 이 아닌 줄 + 10,000줄을 넘어 처리하지 않은 줄(입력 순서, `\n` 으로 이음).
    pub remaining_text: String,
    pub invalid_count: usize,
    pub duplicate_count: usize,
    pub unprocessed_count: usize,
}

impl From<QueueClosed> for ErrorDto {
    fn from(_: QueueClosed) -> Self {
        code("QueueClosed")
    }
}

fn code(code: &str) -> ErrorDto {
    ErrorDto {
        code: code.into(),
        detail: None,
    }
}

impl Engine {
    /// 첫 화면 데이터. 도구 상태의 확인 시각은 설정 값(F2).
    pub async fn bootstrap(&self) -> Result<Bootstrap, ErrorDto> {
        let settings = self.settings.get().await;
        let mut tools = self.tracker.last();
        tools.ytdlp_checked_at = settings.ytdlp_checked_at;
        let formats = Format::ALL.map(|id| FormatInfo {
            id,
            kind: id.kind(),
        });
        Ok(Bootstrap {
            settings,
            formats: formats.to_vec(),
            tools,
            queue: self.queue.snapshot().await?,
            history: self.history.list().await,
            app_version: APP_VERSION.into(),
            bin_dir: self.paths.app_data.join("bin").display().to_string(),
        })
    }

    /// F3: 도구 준비 확인 → 그 순간 설정으로 옵션 스냅샷 → 대기·진행 (URL, 포맷) 기준 해석 →
    /// 저장 폴더 쓰기 검사 → 큐 끝에 추가. 거부 코드 `ToolsNotReady`·`NotWritable`(detail 저장 폴더).
    pub async fn enqueue(&self, text: &str, format: Format) -> Result<EnqueueResult, ErrorDto> {
        let phase = self.tracker.last().phase;
        if phase != ToolsPhase::Ready {
            tracing::info!(op = "enqueue", ?phase, "enqueue rejected: tools not ready");
            return Err(code("ToolsNotReady"));
        }
        let options = item_options(self.settings.get().await).fixed_for(format);
        // 스냅샷~add 를 직렬화한다. add 는 mpsc 순서대로 처리되므로 다음 호출의 스냅샷에 앞선 add 가 보인다.
        let _serial = self.enqueue_lock.lock().await;
        let snapshot = self.queue.snapshot().await?;
        let active = snapshot
            .items
            .iter()
            .filter(|i| matches!(i.state, ItemState::Waiting | ItemState::Running));
        let intake = intake::parse(text, format, active.map(|i| (i.url.as_str(), i.format)));
        if !intake.urls.is_empty() {
            let dir = &options.save_dir;
            self.ports.fs.check_writable(dir).await.map_err(|e| {
                tracing::info!(op = "enqueue", kind = ?e.kind, "enqueue rejected: save dir not writable");
                ErrorDto {
                    code: "NotWritable".into(),
                    detail: Some(dir.display().to_string()),
                }
            })?;
        }
        let added = self.add_items(intake.urls, format, options)?;
        tracing::info!(
            op = "enqueue",
            added = added.len(),
            invalid = intake.invalid.len(),
            duplicates = intake.duplicates,
            unprocessed = intake.unprocessed.len(),
            "items enqueued"
        );
        Ok(EnqueueResult {
            added,
            remaining_text: [intake.invalid.as_slice(), &intake.unprocessed]
                .concat()
                .join("\n"),
            invalid_count: intake.invalid.len(),
            duplicate_count: intake.duplicates,
            unprocessed_count: intake.unprocessed.len(),
        })
    }

    /// URL 마다 ItemId 를 발급해 큐 끝에 넣는다(없으면 큐를 건드리지 않음).
    fn add_items(
        &self,
        urls: Vec<String>,
        format: Format,
        options: ItemOptions,
    ) -> Result<Vec<ItemId>, ErrorDto> {
        let specs: Vec<ItemSpec> = urls
            .into_iter()
            .map(|url| ItemSpec {
                id: ItemId(self.next_id.fetch_add(1, Ordering::Relaxed)),
                url,
                format,
                options: options.clone(),
            })
            .collect();
        let added = specs.iter().map(|s| s.id).collect();
        if !specs.is_empty() {
            self.queue.add(specs)?;
        }
        Ok(added)
    }

    pub fn skip(&self, id: ItemId) -> Result<(), ErrorDto> {
        Ok(self.queue.skip(id)?)
    }
    pub fn retry(&self, id: ItemId) -> Result<(), ErrorDto> {
        Ok(self.queue.retry(id)?)
    }
    pub fn remove(&self, id: ItemId) -> Result<(), ErrorDto> {
        Ok(self.queue.remove(id)?)
    }
    pub fn stop_all(&self) -> Result<(), ErrorDto> {
        Ok(self.queue.stop_all()?)
    }
    pub fn resume(&self) -> Result<(), ErrorDto> {
        Ok(self.queue.resume()?)
    }
    pub fn clear_done(&self) -> Result<(), ErrorDto> {
        Ok(self.queue.clear_done()?)
    }

    /// 진행 중 항목 있음(F13 종료 확인 모달 여부).
    pub async fn is_running(&self) -> Result<bool, ErrorDto> {
        Ok(self.queue.is_running().await?)
    }

    /// F1 [재시도]: 없는 도구만 설치.
    pub async fn tools_install(&self) -> Result<ToolsReport, ErrorDto> {
        self.tools_done(self.tools.install().await).await
    }

    /// F2 수동 업데이트.
    pub async fn tools_update(&self, target: ToolsTarget) -> Result<ToolsReport, ErrorDto> {
        self.tools_done(self.tools.update(target).await).await
    }

    async fn tools_done(
        &self,
        result: Result<ToolsReport, ToolsError>,
    ) -> Result<ToolsReport, ErrorDto> {
        let report = result.map_err(|e| e.to_dto())?;
        record_checked(&self.settings, report.checked_at).await;
        Ok(report)
    }

    pub async fn settings_update(&self, patch: &Value) -> Result<Settings, ErrorDto> {
        self.settings.update(patch).await.map_err(|e| e.to_dto())
    }

    pub async fn history_list(&self) -> Vec<HistoryEntry> {
        self.history.list().await
    }

    /// 없는 id 는 무시한다.
    pub async fn history_remove(&self, id: &str) -> Result<(), ErrorDto> {
        match self.history.remove(id).await {
            Err(HistoryError::NotFound { .. }) => {
                tracing::debug!(id, "history remove: no such entry, ignored");
                Ok(())
            }
            other => other.map_err(|e| e.to_dto()),
        }
    }

    pub async fn history_clear(&self) -> Result<(), ErrorDto> {
        self.history.clear().await.map_err(|e| e.to_dto())
    }

    /// F7 [다시 큐에]: 기록의 URL·포맷을 현재 설정으로 F3 `enqueue`. 없는 id 는 `NotFound`.
    pub async fn history_requeue(&self, id: &str) -> Result<EnqueueResult, ErrorDto> {
        let entry = self.history.list().await.into_iter().find(|e| e.id == id);
        let Some(entry) = entry else {
            tracing::debug!(id, "history requeue: no such entry");
            return Err(code("NotFound"));
        };
        self.enqueue(&entry.url, entry.format).await
    }

    /// [파인더에서 보기] 대상. 경로가 없으면 `NotFound`.
    pub async fn history_reveal_target(&self, id: &str) -> Result<PathBuf, ErrorDto> {
        self.history.reveal_target(id).await.map_err(|e| e.to_dto())
    }

    /// F12: `Some` = 새 버전, `None` = 최신, 실패는 모두 `Network`(메인 결정). 시작 확인만 `app:update` 를 낸다.
    pub async fn check_app_update(&self, manual: bool) -> Result<Option<AppUpdate>, ErrorDto> {
        check_app(&*self.ports.http, &*self.ports.sink, manual).await
    }
}

/// 시작 때 1회. 실패는 update_check 가 WARN 으로 남겼다(시작 흐름을 막지 않음).
pub(crate) async fn startup_app_check(http: Arc<dyn Http>, sink: Arc<dyn EventSink>) {
    let _ = check_app(&*http, &*sink, false).await;
}

async fn check_app(
    http: &dyn Http,
    sink: &dyn EventSink,
    manual: bool,
) -> Result<Option<AppUpdate>, ErrorDto> {
    match update_check::check_app_update(http, APP_VERSION, manual).await {
        Checked::NewVersion { version, url } => {
            let update = AppUpdate { version, url };
            if !manual {
                sink.emit(Event::AppUpdate(update.clone()));
            }
            Ok(Some(update))
        }
        Checked::Latest => Ok(None),
        Checked::Failed { .. } => Err(code("Network")),
    }
}

/// [큐에 추가] 시점 설정 → 항목 옵션(F9 "메인 화면 옵션 = 다운로드 기본값").
fn item_options(s: Settings) -> ItemOptions {
    ItemOptions {
        save_dir: s.save_dir,
        subtitles: s.subtitles,
        thumbnail: s.thumbnail,
        structured: s.structured,
        max_n: s.max_n,
        single_only: s.single_only,
    }
}
