# 0004 프런트↔백엔드 계약과 웹뷰·macOS 권한 (F3·F7·F8·F9·F12·F13·F14)
상태: 확정      날짜: 2026-11-30

## 조건
S3·S7·S8·S9·S10·S11, Q1, C4(서명 없음)·C5(Linux 개발, macOS CI 최종 1회), V1(포맷 목록), V3.
한 줄: 웹뷰에는 우리 명령 + 플러그인 4개(알림·클립보드 읽기·폴더 대화상자·URL 열기)만 열고, 문구는 TS, 규칙·상태는 Rust 가 갖는다.

## 결정

### 명령 (TS → Rust, desktop `commands.rs`, 모두 얇은 위임) — 지금 도입
오류는 `{code: string, detail?: string}` 로 직렬화, TS 가 `code` 를 i18n 키로 번역.
| 명령 | 인자 | 반환 | F |
|---|---|---|---|
| `bootstrap` | — | `{settings, formats:[{id,kind:"video"\|"audio"}], tools: ToolsState, queue: QueueSnapshot, history: HistoryEntry[], appVersion}` | 전체 |
| `settings_update` | `patch: Partial<Settings>` | `Settings` / 오류 `{code:"OutOfRange"\|"NotWritable"\|"Invalid", detail:key}` | F9 |
| `tools_install` | — | `()` (진행은 이벤트) | F1 |
| `tools_update` | `target:"ytdlp"\|"media"` | `{result:"updated"\|"latest", versions}` / 오류 코드(0002 결과 절) | F2 |
| `queue_add` | `text, format` | `{added:ItemId[], remainingText, invalidCount, duplicateCount}` / 오류 `NotWritable{path}`·`ToolsNotReady` | F3 |
| `queue_skip`·`queue_retry`·`queue_remove` | `id` | `()` | F4 |
| `queue_stop_all`·`queue_resume`·`queue_clear_done` | — | `()` | F4 |
| `history_remove` | `id` | `()` | F7 |
| `history_clear` | — | `()` | F7 |
| `history_requeue` | `id` | `queue_add` 와 같음 | F7 |
| `history_reveal` | `id` | `()` / 오류 `NotFound` (Rust 가 opener 의 reveal 호출) | F7 |
| `app_check_update` | `manual: bool` | `{result:"newer",version,url}\|{result:"latest"}` / 오류 `Network` | F12 |
| `app_quit` | — | `()` (종료 확인 후) | F13 |
| `log_ui` | `level, message` | `()` | F10(누락 키 로그) |
- `queue_add` 에 옵션을 넘기지 않는다: 명세 F9 "메인 화면 옵션 = 설정 다운로드 기본값" 이므로 Rust 가 그 순간의 `Settings` 로 `ItemOptions` 스냅샷을 만든다(F3 불변 보장이 한 곳).
- 포맷 목록을 `bootstrap.formats` 로 내려 V1 추가 시 UI 는 i18n 라벨만 더한다.

### 이벤트 (Rust → TS, desktop `events.rs`) — 지금 도입
| 이벤트 | 페이로드 | 빈도 |
|---|---|---|
| `tools:state` | `{phase:"missing"\|"installing"\|"ready"\|"updating"\|"failed", progress:{[tool]:pct}, error?, versions, ytdlpCheckedAt?}` | 단계 변화 + 진행 초당 4회 |
| `queue:changed` | `QueueSnapshot{items:[{id,url,title,format,state,reason?,note?}], paused, summary}` | 상태 전이 때만 |
| `queue:progress` | `{id, percent?, speed?, eta?, index?, count?, stage}` | 항목당 초당 4회 상한 |
| `log:lines` | `{id, lines:string[]}` | 100ms 묶음 |
| `item:finished` | `{id, title, ok, reason?}` | 항목 끝(→ TS 알림 F8) |
| `queue:drained` | `{done, failed}` | 대기·진행 0 이 될 때(→ F8) |
| `settings:changed` | `Settings` | 저장 성공 때 — 메인·설정 두 창 동기화 |
| `app:update` | `{version, url}` | 시작 확인에서 새 버전일 때 |
| `app:close-requested` | `{running: true}` | 진행 중 창 닫기·⌘Q(F13) |
- TS 타입은 `src/types.ts` 에 손으로 미러. 도입 조건: 계약 불일치 버그 1회 또는 명령 25개 초과 시 `tauri-specta` 로 생성.
- 계약 호환: 앱과 프런트가 같은 번들이라 버전 호환 기간은 필요 없다. 바꿀 때 Rust DTO·`types.ts` 를 같은 발주에서 바꾼다.

### 웹뷰 권한 (`src-tauri/capabilities/default.json`, 창 `main`·`settings`) — 지금 도입
`core:default`, `notification:default`, `clipboard-manager:allow-read-text`, `dialog:allow-open`, `opener:allow-open-url`(범위 `https://github.com/gloriouslegacy/ytDownloaderMac/*`). fs·shell·http 플러그인은 **넣지 않는다**. CSP `default-src 'self'; style-src 'self' 'unsafe-inline'`, 원격 콘텐츠 없음.

### ⑤ 드롭·클립보드·알림 (지금 도입)
- 드롭: 창 설정 `dragDropEnabled: false` → 웹뷰가 HTML5 `drop` 을 받아 `dataTransfer.getData("text/uri-list")`·`"text/plain"` 을 입력창 끝에 덧붙인다. 우리는 파일 드롭이 필요 없다.
- 붙여넣기 버튼: `navigator.clipboard.readText()` 대신 clipboard-manager 플러그인 `readText()`(Rust 측 읽기 — WKWebView 의 "붙여넣기" 확인 말풍선을 피함 [추정]). ⌘V 는 입력창 기본 동작이라 항상 된다.
- 알림: notification 플러그인 `sendNotification` 을 TS `notify.ts` 에서. **권한 거부를 알 수 없다** [실측: 데스크톱 `permission_state()`·`request_permission()` 이 항상 Granted 반환] → F8 의 "권한 거부 시 토스트 + 설정 안내" 는 판정 불가. 사용자 결정 필요(아래 근거·대안).

### ⑥ ~/Downloads TCC (지금 도입)
- 쓰기 가능 검사(F3·F9)는 Rust 프로세스(앱 자신)에서, 저장 폴더에 임시 파일 생성·삭제로 한다(platform `fs_check.rs`). 첫 검사 때 "다운로드 폴더 접근" 시스템 질문이 **앱 이름으로** 뜨게 해서 yt-dlp 가 처음 쓰다 실패하는 일을 막는다. 거부면 EPERM → `NotWritable` → "저장 폴더에 쓸 수 없어요".
- 이 검사는 질문 응답까지 막히므로 tokio blocking 스레드에서(Q1).
- [추정] 서명 없는(ad-hoc) 앱은 TCC 가 cdhash 로 식별 → 앱 업데이트마다 다시 묻는다. README 첫 실행 안내에 한 줄 추가 제안.

### ⑦ C5 위험 완화 — Linux 에서 macOS 타깃 검사 (첫 구현 작업에서 실측)
1. `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.
2. `cargo check -p ytd-core -p ytd-engine -p ytd-platform --target aarch64-apple-darwin` — 링크를 안 하므로 C 빌드 의존이 없으면 통과 예상 [추정]. 그래서 platform 의 TLS 는 reqwest `native-tls`(macOS 에선 Security.framework 바인딩, C 컴파일 없음 [추정])로 하고 `rustls`+`aws-lc-rs`(cmake·C 컴파일러 필요)는 피한다.
3. `cargo check -p ytd-desktop --target aarch64-apple-darwin` — tauri·wry 의 macOS 의존(objc2 계열) 중 build.rs 가 C 를 컴파일하면 macOS SDK 가 없어 실패할 수 있다 [모름]. 실패하면 desktop 은 Linux 타깃 check 만 하고, macOS 전용 코드(`#[cfg(target_os="macos")]`)를 platform 에 몰아 2단계로 덮는다.
- 2·3 결과를 이 문서 근거 칸에 [실측] 으로 갱신하고, 2가 실패하면 사용자에게 "macOS CI 에서 check 만 하는 작업을 일찍 1회 돌릴지"(C5 완화)를 묻는다.

## 근거
- [실측] Tauri 2.13.0 `tauri-utils/src/config.rs`: `drag_drop_enabled` 기본 true, "Disabling it is required to use HTML5 drag and drop on the frontend on Windows" — macOS 에 대한 언급은 없어 켠 상태에서 텍스트 드롭이 오는지 [모름]. 파일 드롭이 필요 없으므로 끄는 쪽이 양쪽 다 안전.
- [실측] plugins-workspace 에 `clipboard-manager`·`notification`·`dialog`·`opener`·`log` 플러그인 존재.
- [실측] 알림 플러그인 데스크톱: macOS 는 `notify-rust` 경로(`show()`), 권한 API 는 항상 Granted.
- [추정] macOS 10.15+ 는 `~/Downloads` 를 TCC 로 보호, 자식 프로세스 접근은 "책임 프로세스"(앱)로 귀속.
- [모름] 서명 없는 앱에서 notify-rust(macOS) 알림이 실제로 보이는지, 처음에 권한 질문이 뜨는지 — macOS 수동 점검 전엔 확인 불가.

## 검토한 대안
| 안 | 얻는 것 | 포기하는 것 |
|---|---|---|
| **문구 TS·상태 Rust·이벤트 스냅샷(채택)** | i18n 한 곳, 상태 소유자 하나, 스냅샷이라 TS 상태 꼬임 없음 | `queue:changed` 마다 전체 목록 전송(항목 수백 개까진 무시 가능 [추정]) |
| 큐 상태를 TS 가 소유, Rust 는 실행만 | 화면 반응 빠름 | 상태 이중화, F2 "큐 비었나" 판정이 IPC 왕복, 창 2개 동기화 어려움 |
| 알림을 Rust 에서 발송 | 창이 없어도 발송 | 문구 카탈로그를 Rust 에도 둬야 함(F10 키 일치 검사 2벌) |
| F8 거부 판정용 `UNUserNotificationCenter` 직접 호출(objc2) | 권한 상태를 정말로 알 수 있음 | 서명 없는 앱에서 동작 [모름], macOS 전용 코드 증가·Linux 검증 불가 |
| 설정 창을 메인 창 안 모달로 | 창 1개·이벤트 동기화 불필요 | 프로토타입(`settings-window`)과 다름 |

## 결과
- desktop `commands.rs`·`events.rs`·`lifecycle.rs`·`capabilities/default.json`·`tauri.conf.json`, ui `ipc.ts`·`native.ts`·`types.ts`.
- 사용자 결정: F8 권한 거부 처리(권장: 판정을 빼고 설정 일반 탭에 "알림이 안 보이면 시스템 설정 > 알림에서 허용하세요" 고정 안내, 토스트는 F8 명세에서 제거).
- 수동 점검(macOS) 추가 제안: 텍스트·URL 드롭, [붙여넣기], 알림 표시, ~/Downloads 첫 질문, ⌘Q 모달.

## 승인 (2026-11-30 사용자)
- F8 권한 거부: 판정을 빼고 설정 일반 탭에 고정 안내 문구. 앱 안 토스트 대체 없음(명세 F8 변경).

## C5 실측 (2026-11-30)
선언 상태: platform 의존 reqwest 0.12.28(기본 기능 끔, `native-tls`·`stream`) · sha2 0.10.9 · zip 2.6.1(기본 기능 끔, `deflate`) · tokio 1.54.1(`process`·`fs`) · libc 0.2.191 · tracing. 코드는 비어 있음(lib.rs 문서 주석만).
- `rustup target add aarch64-apple-darwin x86_64-apple-darwin` — 통과.
- `cargo check -p ytd-core -p ytd-engine -p ytd-platform --target aarch64-apple-darwin` — 통과. [실측] macOS 타깃 트리에 `cc` 없음(`cargo tree --target aarch64-apple-darwin -i cc` 결과 없음), TLS 는 security-framework 3.7.0·core-foundation 0.10.1(C 컴파일 없음).
- `cargo check -p ytd-core -p ytd-engine -p ytd-platform --target x86_64-apple-darwin` — 통과. 원인 없음.
- 경고: 미사용 의존(`cargo::unused_dependencies`)·미사용 workspace 의존 경고만 — 코드가 생기면 사라짐. 오류 아님.
- [실측] Linux 호스트 빌드는 native-tls 가 openssl-sys(`cc`)를 끌어온다 → Linux 에서 `cargo test` 하려면 OpenSSL 개발 헤더 필요(이 환경엔 있음).
- [추정] zip 기본 기능(bzip2·zstd 등)은 C 빌드를 끌어올 수 있어 꺼 뒀다(켠 상태는 미실측). 기능 추가 시 macOS 타깃 check 다시 확인.
- 3단계(`ytd-desktop`) 는 src-tauri 발주 이후 — 미수행.
- [실측] `cargo check -p ytd-desktop --target aarch64-apple-darwin`(tauri 2.13.0·wry 0.58.2, 빈 Builder) — 기본 상태 실패: wry 가 켠 `objc2/exception` 의 objc2-exception-helper 0.1.1 build.rs 가 `.m` 1개를 `cc`(호스트 gcc)로 컴파일, `-arch` 미지원 오류. `CC_aarch64_apple_darwin=clang`(Ubuntu clang 21, 헤더 include 없어 SDK 불필요) 지정 시 통과. 우회 후보: CI·스크립트에서 이 환경변수 지정 / `.cargo/config.toml` `[env]` 고정 / desktop 은 Linux 타깃 check 만(⑦-3 원안).

## 구현 확정 (2026-11-30 · 메인 결정, s1_0 반환)
- 큐 항목 행 이벤트 필드 `note?` → `alreadyExists?`(F5 "이미 있음" 전용). 다른 용도가 생기면 필드 추가.
- 포트 시그니처(crates/core/src/ports.rs 가 원본): Http `resolve_redirect`·`get_text`·`download(url, dest, progress)`, Store `load → Missing|Corrupt|Value`(Corrupt 면 구현이 .bak 이동)·`save`, Clock `now → UnixMillis(i64)`, EventSink `emit(Event)`(반환 없음). ProcHandle `wait`·`terminate` 는 `&self`.
- 진행 이벤트 `speed` 는 yt-dlp 원문 문자열, `eta` 는 남은 초(u32). 표기 변환은 TS(F6).
- `settings:changed` 이벤트와 bootstrap DTO(Settings·HistoryEntry)는 settings·history 구현 발주에서 dto 에 추가.
- desktop macOS 타깃 check (2026-11-30 · s4_desk): 알림 플러그인 → notify-rust → mac-notification-sys 가 build.rs 에서 macOS SDK(Cocoa.h)를 요구해 Linux 에서 실패. notification 의존만 뺀 사본은 통과(우리 코드는 macOS 타깃 컴파일 OK). 메인 결정: desktop 의 macOS 컴파일 확인은 최종 macOS CI(C5)로 넘기고, Linux 에서는 core·engine·platform 만 macOS 타깃 check. dialog 플러그인이 tauri-plugin-fs 를 의존으로 끌어오지만 등록·권한 부여는 하지 않는다(규칙 "fs 플러그인 금지"는 등록·capabilities 기준).
- 이벤트 추가 (2026-11-30 · 메인 결정): `history:changed` `{entries: HistoryEntry[], saveFailed: bool}` — 기록 추가·삭제·전체 삭제 때. saveFailed 면 TS 토스트 "기록을 저장하지 못했어요"(F7). 설정 저장 실패는 settings_update 오류 SaveFailed → 토스트(F9).
- 화면 조각 계약: src/views/ctx.ts(MountView·ViewCtx) — view 는 ipc 로 명령, dispatch 로 결과, 낙관적 갱신 없음.
- 구현 확정 (2026-11-30 · s4_life): CSP 에 `connect-src 'self' ipc: http://ipc.localhost` 추가(Tauri 2 IPC). 메인 창 설정 버튼은 웹뷰 창 권한 대신 `open_settings` 명령(Rust 가 창 보이기·포커스)으로 — 배선 발주에서 추가. 앱 메뉴의 직접 만든 항목(Settings…·Quit)은 영문 고정(Rust 는 사용자 문구를 갖지 않는 규칙의 예외 — 5단계 점검 때 재검토). Edit 메뉴는 macOS 표준 항목.
- 구현 확정 (2026-11-30 · s4_wire_b): bootstrap 반환에 `binDir`(도구 설치 폴더) 추가, 명령 `open_settings`(인자 없음, settings 창 show+focus, 오류 NotFound·Io, F9) 추가. 설정 창 도구 탭은 AppState.binDir 을 쓴다(메인 결정 — bootstrap 재호출 대신).

## 점검 (2026-11-30 · 4단계 끝, 커밋 531fa14, architect)
- [실측] 명령 19개(위 표 18 + `open_settings`)가 `generate_handler!` 와 일치. 이벤트 10종(`history:changed` 포함)이 core `Event::name` 과 일치. capabilities 는 이 문서 웹뷰 권한 절과 같다(fs·shell·http 없음).
- 표 보정: `queue_add`·`history_requeue` 반환에 `unprocessedCount` 가 더 있다(F3 10,000줄 초과 미처리 수). 코드가 맞고 표가 낡음.
- 표 보정: CSP 는 위 '구현 확정'대로 `connect-src 'self' ipc: http://ipc.localhost`.
- [실측] `tauri.conf.json` 에 universal 설정은 없다(번들 targets dmg·app, minimumSystemVersion 12.0). Universal 은 빌드 명령 `--target universal-apple-darwin` 몫 → 6단계 release.yml 에서 지정해야 한다(src-tauri 안내 파일 표의 "universal" 문구는 오해 소지).
- [제안] `history_requeue` 의 기록 조회를 engine 으로(→ baseline 점검 표). desktop 이 `ytd_engine::tool_manager::{ToolsOutcome, ToolsTarget}` 를 내부 모듈 경로로 참조 — engine `lib.rs` 재수출 권장.
- desktop macOS 타깃 check 는 최종 CI 로 넘김(위 확정) — 6단계 release.yml 에 desktop `cargo check --target aarch64-apple-darwin` 단계를 빌드 앞에 두면 실패 위치가 빨리 보인다 [제안].
- 구현 확정 (2026-11-30 · s5_polish): 앞의 "메뉴 직접 항목 영문 고정" 결정을 대체 — 설정…/종료 라벨은 Rust 안 ko/en 표(menu_labels), settings:changed 의 언어 변화 때 메뉴 재구성(MenuSink). Edit 하위 메뉴 제목·앱 이름은 영문 유지. log_ui 메시지 2KB 상한.
