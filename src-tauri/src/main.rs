//! ytd-desktop 조립 루트: 플러그인 등록, 경로를 구해 platform 어댑터로 Engine 조립, IPC 명령 등록.
//! 앱 메뉴·창 닫기·종료 흐름은 lifecycle(F13).

mod commands;
mod events;
mod lifecycle;
mod logging;

use std::error::Error;
use std::sync::Arc;

use tauri::{App, Manager};
use ytd_core::settings::Language;
use ytd_core::tools::{Arch, Os, Platform};
use ytd_engine::{Engine, Paths, Ports};
use ytd_platform::clock::SystemClock;
use ytd_platform::fs::OsFs;
use ytd_platform::http::ReqwestHttp;
use ytd_platform::process_unix::UnixProcessRunner;
use ytd_platform::store::JsonFileStore;

/// 도구 소스 표 키(V3). Linux 는 개발용.
const PLATFORM: Platform = Platform {
    os: if cfg!(target_os = "macos") {
        Os::MacOs
    } else {
        Os::Linux
    },
    arch: if cfg!(target_arch = "aarch64") {
        Arch::Arm64
    } else {
        Arch::X86_64
    },
};

fn main() {
    let timer = logging::Timer::capture();
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .menu(|app| lifecycle::menu(app, Language::default()))
        .on_menu_event(lifecycle::on_menu_event)
        .on_window_event(lifecycle::on_window_event)
        .setup(move |app| {
            setup(app, timer)
                .inspect_err(|e| tracing::error!(op = "setup", error = %e, "app setup failed"))
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::settings_update,
            commands::tools_install,
            commands::tools_update,
            commands::queue_add,
            commands::queue_skip,
            commands::queue_retry,
            commands::queue_remove,
            commands::queue_stop_all,
            commands::queue_resume,
            commands::queue_clear_done,
            commands::history_remove,
            commands::history_clear,
            commands::history_requeue,
            commands::history_reveal,
            commands::app_check_update,
            commands::app_quit,
            commands::open_settings,
            commands::log_ui,
        ])
        .build(tauri::generate_context!())
        .expect("tauri 앱 빌드 실패")
        .run(lifecycle::on_run_event);
}

/// 로그 초기화 → 경로 → 포트 조립 → `Engine::start`(설정·기록 읽기, 백그라운드 도구 설치)
/// → 메뉴를 설정 언어로 → 상태 등록.
fn setup(app: &mut App, timer: logging::Timer) -> Result<(), Box<dyn Error>> {
    logging::init(&app.path().app_log_dir()?, timer);
    let paths = Paths {
        app_data: app.path().app_data_dir()?,
        download_dir: app.path().download_dir()?,
        platform: PLATFORM,
    };
    let handle = app.handle();
    let sink = Arc::new(lifecycle::MenuSink::new(
        handle.clone(),
        Box::new(events::TauriSink::new(handle.clone())),
    ));
    let ports = Ports {
        runner: Arc::new(UnixProcessRunner),
        http: Arc::new(ReqwestHttp::new()?),
        store: Arc::new(JsonFileStore::new(&paths.app_data)),
        fs: Arc::new(OsFs),
        clock: Arc::new(SystemClock),
        sink: sink.clone(),
    };
    let engine = tauri::async_runtime::block_on(Engine::start(ports, paths));
    match tauri::async_runtime::block_on(engine.bootstrap()) {
        Ok(b) => sink.set_language(b.settings.language),
        Err(e) => tracing::warn!(op = "menu", code = %e.code, "menu kept default language"),
    }
    app.manage(engine);
    Ok(())
}
