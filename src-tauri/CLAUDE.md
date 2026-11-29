# src-tauri/ (ytd-desktop)
역할: Tauri 명령·이벤트 목록, 창·메뉴·종료 흐름, 플러그인·권한·번들 설정이 바뀔 때 수정된다
공개 진입점: main()(조립 루트) · #[tauri::command] 목록(docs/design/ipc-and-platform.md 표) · 이벤트 9종
의존: 들어오는 것 src(ui, IPC) · 나가는 것 engine·platform·core·tauri 2·플러그인(notification·clipboard-manager·dialog·opener) · 금지: 규칙 로직(파싱·검증·상태 전이), engine 우회한 파일·프로세스 직접 호출
| 파일 | 역할 |
|---|---|
| src/main.rs | 플러그인 등록, 경로(app_data_dir·download_dir) 구해 Engine 조립, 앱 메뉴(직접 만든 Quit ⌘Q) |
| src/commands.rs | 명령 → engine 위임, 오류 {code, detail} 직렬화 |
| src/events.rs | EventSink 구현(emit), 진행 초당 4회 스로틀·로그 100ms 묶음 |
| src/lifecycle.rs | CloseRequested·ExitRequested 가로채기, 종료 확인·shutdown(F13) |
| src/logging.rs | tracing 초기화(app_log_dir, 일 회전 7개), log_ui 수신 |
| tauri.conf.json | 번들 ID io.github.gloriouslegacy.ytdownloadermac·창 2개(main, settings, dragDropEnabled false)·CSP·universal 빌드 |
| capabilities/default.json | 웹뷰 권한(core·notification·clipboard 읽기·dialog open·opener URL 범위) |
| icons/ | `npx tauri icon` 생성물(현재 임시 단색 — 실제 아이콘으로 교체 예정) |
테스트: cargo check -p ytd-desktop (Linux, webkit2gtk-4.1 dev 필요). 단위 테스트 두지 않음(로직 없음). 동작 확인은 macOS 수동 점검
macOS 타깃 확인: CC_aarch64_apple_darwin=clang cargo check -p ytd-desktop --target aarch64-apple-darwin (objc2-exception-helper 가 .m 을 컴파일, gcc 는 -arch 미지원)
규칙: 명령 함수는 10줄 안팎 위임만. 새 명령·이벤트는 src/types.ts 와 같은 발주에서. fs·shell·http 플러그인 추가 금지. release 빌드 전 dist/ 필요(4단계 src 이후).
ADR: docs/design/ipc-and-platform.md, docs/design/process-control.md(종료 흐름)
