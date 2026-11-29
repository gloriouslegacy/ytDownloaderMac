# src-tauri/ (ytd-desktop)
역할: Tauri 명령·이벤트 목록, 창·메뉴·종료 흐름, 플러그인·권한·번들 설정이 바뀔 때 수정된다
공개 진입점: main()(조립 루트) · #[tauri::command] 목록(docs/design/ipc-and-platform.md 표) · 이벤트(core dto Event::name)
의존: 들어오는 것 src(ui, IPC) · 나가는 것 engine·platform·core·tauri 2·플러그인(notification·clipboard-manager·dialog·opener) · 금지: 규칙 로직(파싱·검증·상태 전이), engine 우회한 파일·프로세스 직접 호출
| 파일 | 역할 |
|---|---|
| src/main.rs | 플러그인 등록, 로그 초기화, 경로·Platform 구해 Ports 6종 조립 → Engine::start → manage, 메뉴(저장된 언어)·창 이벤트 연결 |
| src/commands.rs | 명령 → engine 위임, 오류는 ErrorDto 그대로, IPC 반환 모양 변환, app_quit·open_settings |
| src/events.rs | TauriSink(EventSink): emit, queue:progress 항목당 250ms 스로틀, log:lines 100ms 묶음 |
| src/lifecycle.rs | 창 닫기·⌘Q·ExitRequested → close_action → app:close-requested 또는 quit(shutdown 후 exit), 설정 창 숨김, 앱 메뉴(menu_labels ko/en), MenuSink(언어 변경 시 메뉴 재구성) |
| src/logging.rs | tracing 초기화(app_log_dir, 일 회전 7개, key=value, 로컬 시각), log_ui(target=ui, 2KB 상한 clip) |
| tauri.conf.json | 번들 ID io.github.gloriouslegacy.ytdownloadermac·창 2개(main 900x640, settings 숨김 시작, dragDropEnabled false)·CSP(connect-src ipc:)·targets dmg/app, minimumSystemVersion 12.0. universal 은 빌드 명령 --target 으로(.github) |
| capabilities/default.json | 웹뷰 권한(core·notification·clipboard 읽기·dialog open·opener URL 은 릴리스 저장소 범위) |
| icons/ | 원본 icons/icon.svg(파란 둥근 사각형 + 흰 다운로드 화살표) → `npx tauri icon src-tauri/icons/icon.svg -o src-tauri/icons` 생성물 |
테스트: cargo test·check·clippy -p ytd-desktop (Linux, webkit2gtk-4.1 dev 필요). 단위 테스트는 순수 함수만(close_action·menu_labels·clip). 동작 확인은 Linux 실행 + macOS 수동 점검
macOS 타깃 확인: Linux 에서 불가(mac-notification-sys 가 macOS SDK 요구) — 최종 macOS CI 에서만
규칙: 명령 함수는 위임만. 새 명령·이벤트는 src/types.ts·ipc.ts 와 같은 발주에서. fs·shell·http 플러그인 등록·권한 금지(dialog 가 fs 를 의존으로 끌어오는 것은 허용). 종료 때 Engine::shutdown 필수. 메뉴 직접 항목 라벨만 Rust 안 ko/en 표(사용자 문구 규칙의 예외). release 빌드 전 dist/ 필요.
ADR: docs/design/ipc-and-platform.md, docs/design/process-control.md(종료 흐름)
