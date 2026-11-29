//! 종료 흐름(F13, docs/design/process-control.md 종료 흐름): 창 닫기·⌘Q·ExitRequested 를 가로채
//! 진행 중이면 `app:close-requested` 로 TS 모달을 띄우고, 아니면 `Engine::shutdown` 후 종료한다.
//! 설정 창 닫기는 숨김. 앱 메뉴(설정 ⌘, · 직접 만든 Quit ⌘Q)도 여기서 만든다.

use std::time::Instant;

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Window, WindowEvent, Wry};
use ytd_core::dto::{CloseRequested, Event};
use ytd_engine::Engine;

const SETTINGS_WINDOW: &str = "settings";
const MENU_SETTINGS: &str = "settings";
const MENU_QUIT: &str = "quit";

/// 종료 요청에 대한 결정(T13.1).
#[derive(Debug, PartialEq, Eq)]
enum CloseAction {
    /// 진행 중 → 모달로 확인.
    Confirm,
    /// 진행 없음(대기만 있어도) → 바로 종료.
    Quit,
}

fn close_action(running: bool) -> CloseAction {
    if running {
        CloseAction::Confirm
    } else {
        CloseAction::Quit
    }
}

/// 앱 메뉴: 설정(⌘,)·숨기기·Quit(⌘Q), 입력창 ⌘C·⌘V 용 편집 메뉴.
pub fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let settings = MenuItem::with_id(app, MENU_SETTINGS, "Settings…", true, Some("CmdOrCtrl+,"))?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, Some("CmdOrCtrl+Q"))?;
    let app_menu = Submenu::with_items(
        app,
        "ytDownloader",
        true,
        &[
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit])
}

pub fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_QUIT => request_quit(app, "menu"),
        MENU_SETTINGS => show_settings(app),
        _ => {}
    }
}

/// 설정 창 닫기 → 숨김, 그 밖의 창 닫기 → 종료 요청.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    api.prevent_close();
    if window.label() != SETTINGS_WINDOW {
        request_quit(window.app_handle(), "window");
    } else if let Err(e) = window.hide() {
        tracing::warn!(op = "close", window = SETTINGS_WINDOW, error = %e, "hide settings window failed");
    }
}

/// `code` 가 있으면 `quit` 의 `app.exit` 이라 정리가 끝났다. 없으면(시스템 ⌘Q 등) 같은 흐름으로 돌린다.
pub fn on_run_event(app: &AppHandle, event: RunEvent) {
    if let RunEvent::ExitRequested {
        code: None, api, ..
    } = event
    {
        api.prevent_exit();
        request_quit(app, "exit");
    }
}

/// 진행 중 판정 → 모달 이벤트 또는 즉시 종료.
fn request_quit(app: &AppHandle, source: &'static str) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let running = match app.state::<Engine>().is_running().await {
            Ok(running) => running,
            Err(e) => {
                // 큐가 이미 닫힘(shutdown 진행·완료) → 진행 없음으로 본다.
                tracing::debug!(op = "close", code = %e.code, "queue closed");
                false
            }
        };
        tracing::info!(op = "close", source, running, "close requested");
        match close_action(running) {
            CloseAction::Confirm => {
                let event = Event::CloseRequested(CloseRequested { running });
                if let Err(e) = app.emit(event.name(), &event) {
                    tracing::error!(op = "close", error = %e, "emit close-requested failed");
                }
            }
            CloseAction::Quit => quit(&app).await,
        }
    });
}

/// `Engine::shutdown`(진행 항목 terminate 3초·tmp 삭제)을 기다린 뒤 종료(`app_quit`·즉시 종료).
pub async fn quit(app: &AppHandle) {
    let started = Instant::now();
    app.state::<Engine>().shutdown().await;
    let dur_ms = started.elapsed().as_millis() as u64;
    tracing::info!(op = "quit", dur_ms, "app exiting");
    app.exit(0);
}

fn show_settings(app: &AppHandle) {
    let Some(window) = app.get_webview_window(SETTINGS_WINDOW) else {
        tracing::warn!(op = "settings-window", "settings window missing");
        return;
    };
    if let Err(e) = window.show().and_then(|()| window.set_focus()) {
        tracing::warn!(op = "settings-window", error = %e, "show settings window failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_asks_for_confirmation() {
        assert_eq!(close_action(true), CloseAction::Confirm);
    }

    #[test]
    fn idle_or_waiting_only_quits_immediately() {
        assert_eq!(close_action(false), CloseAction::Quit);
    }
}
