//! IPC 명령(docs/design/ipc-and-platform.md 명령 표) → Engine 얇은 위임. 오류는 core `ErrorDto`
//! `{code, detail?}` 를 그대로 직렬화한다(TS 가 code 를 번역).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use ytd_core::dto::{Bootstrap, ErrorDto, ItemId, ToolId};
use ytd_core::format::Format;
use ytd_core::settings::Settings;
use ytd_engine::tool_manager::{ToolsOutcome, ToolsTarget};
use ytd_engine::{Engine, EnqueueResult};

use crate::{lifecycle, logging};

type Cmd<T> = Result<T, ErrorDto>;

/// `queue_add`·`history_requeue` 반환.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueAdded {
    added: Vec<ItemId>,
    remaining_text: String,
    invalid_count: usize,
    duplicate_count: usize,
    unprocessed_count: usize,
}

impl From<EnqueueResult> for QueueAdded {
    fn from(r: EnqueueResult) -> Self {
        Self {
            added: r.added,
            remaining_text: r.remaining_text,
            invalid_count: r.invalid_count,
            duplicate_count: r.duplicate_count,
            unprocessed_count: r.unprocessed_count,
        }
    }
}

/// `tools_update` 인자 `"ytdlp" | "media"`.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Ytdlp,
    Media,
}

#[derive(Serialize)]
pub struct ToolsUpdated {
    result: &'static str,
    versions: BTreeMap<ToolId, String>,
}

/// `app_check_update` 반환 `{result:"newer",version,url} | {result:"latest"}`.
#[derive(Serialize)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum UpdateCheck {
    Newer { version: String, url: String },
    Latest,
}

fn error(code: &str) -> ErrorDto {
    ErrorDto {
        code: code.into(),
        detail: None,
    }
}

#[tauri::command]
pub async fn bootstrap(engine: State<'_, Engine>) -> Cmd<Bootstrap> {
    engine.bootstrap().await
}

#[tauri::command]
pub async fn settings_update(engine: State<'_, Engine>, patch: Value) -> Cmd<Settings> {
    engine.settings_update(&patch).await
}

#[tauri::command]
pub async fn tools_install(engine: State<'_, Engine>) -> Cmd<()> {
    engine.tools_install().await.map(drop)
}

#[tauri::command]
pub async fn tools_update(engine: State<'_, Engine>, target: Target) -> Cmd<ToolsUpdated> {
    let target = match target {
        Target::Ytdlp => ToolsTarget::YtDlp,
        Target::Media => ToolsTarget::Media,
    };
    let report = engine.tools_update(target).await?;
    let result = match report.outcome {
        ToolsOutcome::Updated => "updated",
        ToolsOutcome::Latest => "latest",
    };
    Ok(ToolsUpdated {
        result,
        versions: report.versions,
    })
}

#[tauri::command]
pub async fn queue_add(engine: State<'_, Engine>, text: String, format: Format) -> Cmd<QueueAdded> {
    engine.enqueue(&text, format).await.map(QueueAdded::from)
}

#[tauri::command]
pub fn queue_skip(engine: State<'_, Engine>, id: ItemId) -> Cmd<()> {
    engine.skip(id)
}

#[tauri::command]
pub fn queue_retry(engine: State<'_, Engine>, id: ItemId) -> Cmd<()> {
    engine.retry(id)
}

#[tauri::command]
pub fn queue_remove(engine: State<'_, Engine>, id: ItemId) -> Cmd<()> {
    engine.remove(id)
}

#[tauri::command]
pub fn queue_stop_all(engine: State<'_, Engine>) -> Cmd<()> {
    engine.stop_all()
}

#[tauri::command]
pub fn queue_resume(engine: State<'_, Engine>) -> Cmd<()> {
    engine.resume()
}

#[tauri::command]
pub fn queue_clear_done(engine: State<'_, Engine>) -> Cmd<()> {
    engine.clear_done()
}

#[tauri::command]
pub async fn history_remove(engine: State<'_, Engine>, id: String) -> Cmd<()> {
    engine.history_remove(&id).await
}

#[tauri::command]
pub async fn history_clear(engine: State<'_, Engine>) -> Cmd<()> {
    engine.history_clear().await
}

/// 기록의 url·format 으로 다시 큐에 넣는다. 없는 id 는 `NotFound`.
#[tauri::command]
pub async fn history_requeue(engine: State<'_, Engine>, id: String) -> Cmd<QueueAdded> {
    let history = engine.history_list().await;
    let entry = history
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| error("NotFound"))?;
    engine
        .enqueue(&entry.url, entry.format)
        .await
        .map(QueueAdded::from)
}

/// [파인더에서 보기]. 경로가 없으면 engine 의 `NotFound`, 열기 실패는 `Io`.
#[tauri::command]
pub async fn history_reveal(app: AppHandle, engine: State<'_, Engine>, id: String) -> Cmd<()> {
    let path = engine.history_reveal_target(&id).await?;
    app.opener().reveal_item_in_dir(&path).map_err(|e| {
        tracing::warn!(op = "reveal", history = %id, error = %e, "reveal in finder failed");
        error("Io")
    })
}

#[tauri::command]
pub async fn app_check_update(engine: State<'_, Engine>, manual: bool) -> Cmd<UpdateCheck> {
    Ok(match engine.check_app_update(manual).await? {
        Some(u) => UpdateCheck::Newer {
            version: u.version,
            url: u.url,
        },
        None => UpdateCheck::Latest,
    })
}

/// 메인 창 설정 버튼(F9): 설정 창 보이기·포커스. 창이 없으면 `NotFound`, 보이기 실패는 `Io`.
#[tauri::command]
pub fn open_settings(app: AppHandle) -> Cmd<()> {
    let window = app.get_webview_window("settings").ok_or_else(|| {
        tracing::warn!(op = "settings-window", "settings window missing");
        error("NotFound")
    })?;
    window
        .show()
        .and_then(|()| window.set_focus())
        .map_err(|e| {
            tracing::warn!(op = "settings-window", error = %e, "show settings window failed");
            error("Io")
        })
}

/// 모달 [종료](F13): shutdown 완료 후 종료.
#[tauri::command]
pub async fn app_quit(app: AppHandle) -> Cmd<()> {
    lifecycle::quit(&app).await;
    Ok(())
}

#[tauri::command]
pub fn log_ui(level: String, message: String) -> Cmd<()> {
    logging::ui(&level, &message)
}
