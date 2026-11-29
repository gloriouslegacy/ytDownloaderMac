//! 종료 흐름(F13, docs/design/process-control.md 종료 흐름): 창 닫기·⌘Q·ExitRequested 를 가로채
//! 진행 중이면 `app:close-requested` 로 TS 모달을 띄우고, 아니면 `Engine::shutdown` 후 종료한다.
//! 설정 창 닫기는 숨김. 앱 메뉴(설정 ⌘, · 직접 만든 Quit ⌘Q)도 여기서 만든다 — 직접 항목은
//! 설정 언어로(F10), 언어가 바뀌면 `MenuSink` 가 메뉴를 다시 만든다.

use std::sync::Mutex;
use std::time::Instant;

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Window, WindowEvent, Wry};
use ytd_core::dto::{CloseRequested, Event};
use ytd_core::ports::EventSink;
use ytd_core::settings::Language;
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

/// 직접 만든 메뉴 항목 (설정, 종료) 라벨. 메뉴는 웹뷰 밖이라 "Rust 는 사용자 문구를 갖지 않는다"의 예외.
fn menu_labels(language: Language) -> (&'static str, &'static str) {
    match language {
        Language::Ko => ("설정…", "종료"),
        Language::En => ("Settings…", "Quit"),
    }
}

/// 앱 메뉴: 설정(⌘,)·숨기기·Quit(⌘Q), 입력창 ⌘C·⌘V 용 편집 메뉴.
pub fn menu(app: &AppHandle, language: Language) -> tauri::Result<Menu<Wry>> {
    let (settings, quit) = menu_labels(language);
    let settings = MenuItem::with_id(app, MENU_SETTINGS, settings, true, Some("CmdOrCtrl+,"))?;
    let quit = MenuItem::with_id(app, MENU_QUIT, quit, true, Some("CmdOrCtrl+Q"))?;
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

/// engine 이벤트를 그대로 넘기면서 `settings:changed` 의 언어가 바뀌면 메뉴를 다시 만든다.
pub struct MenuSink {
    app: AppHandle,
    inner: Box<dyn EventSink>,
    /// 지금 메뉴의 언어. 빌더는 `Language::default()` 로 만든다(main).
    language: Mutex<Language>,
}

impl MenuSink {
    pub fn new(app: AppHandle, inner: Box<dyn EventSink>) -> Self {
        Self {
            app,
            inner,
            language: Mutex::new(Language::default()),
        }
    }

    /// 언어가 지금 메뉴와 다르면 다시 만든다(시작 시 설정 언어·변경 시). 실패하면 이전 메뉴 유지.
    pub fn set_language(&self, language: Language) {
        {
            let mut current = self.language.lock().expect("menu language mutex poisoned");
            if *current == language {
                return;
            }
            *current = language;
        }
        // 잠금을 푼 뒤 만든다: 메뉴 작업은 메인 스레드를 기다릴 수 있다.
        if let Err(e) = menu(&self.app, language).and_then(|m| self.app.set_menu(m)) {
            tracing::warn!(op = "menu", ?language, error = %e, "rebuild app menu failed");
        }
    }
}

impl EventSink for MenuSink {
    fn emit(&self, event: Event) {
        if let Event::SettingsChanged(settings) = &event {
            self.set_language(settings.language);
        }
        self.inner.emit(event);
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

    #[test]
    fn menu_labels_follow_language() {
        assert_eq!(menu_labels(Language::Ko), ("설정…", "종료"));
        assert_eq!(menu_labels(Language::En), ("Settings…", "Quit"));
    }
}
