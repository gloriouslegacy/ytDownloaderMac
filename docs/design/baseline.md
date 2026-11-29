# 0001 구조 기준선 — 크레이트 4개 + TS 프런트
상태: 확정      날짜: 2026-11-30

## 조건
S1~S11, Q1(UI 무정지)·Q2(자식 프로세스 미잔존)·Q3(손상 파일 내성), C1~C5(Tauri 2 + Vanilla TS + Vite, macOS 12+ Universal, 서명 없음, Linux 개발·단위 테스트, macOS CI 최종 1회), V1 포맷 추가, V2 예약 다운로드, V3 Windows/Linux, V4 쿠키·프록시. 고정: 엔진은 yt-dlp.
한 줄: 순수 규칙은 Tauri·tokio 를 모르는 크레이트에, 외부 I/O 는 포트(trait) 뒤에, 화면 문구는 TS 한 곳에 둔다.

## 결정

### D1 모듈 경계·의존 방향 (지금 도입)
Cargo 워크스페이스(루트 `Cargo.toml`) + Vite 프런트. 의존은 위→아래 한 방향, Cargo 의존 목록이 역행을 컴파일 오류로 막는다.

```
src/ (ui, TS) ──invoke/listen──▶ src-tauri/ (desktop: 조립·명령·이벤트·창 수명)
                                   │            │
                                   ▼            ▼
                         crates/engine/   crates/platform/   (engine 은 platform 을 모른다)
                          (유스케이스·비동기) (실제 I/O 구현)
                                   │            │
                                   ▼            ▼
                              crates/core/  (순수 규칙 + 포트 trait + IPC DTO)
```

| 모듈 | 바뀌는 때 | 허용 의존 | 금지 |
|---|---|---|---|
| `crates/core` (ytd-core) | yt-dlp 인자·진행 줄·실패 문구 규칙, 큐 규칙, 설정 키, 도구 소스 표가 바뀔 때 | serde, serde_json, thiserror, async-trait, semver | tokio, reqwest, tauri, std::process, std::fs 쓰기, 시계 직접 호출 |
| `crates/engine` (ytd-engine) | 유스케이스 흐름(설치·업데이트 순서, 큐 구동, 저장 시점)이 바뀔 때 | core, tokio(rt·sync·time), tracing | platform, tauri, reqwest, std::process 직접 |
| `crates/platform` (ytd-platform) | OS·외부 I/O 방식(프로세스 종료, HTTP, 파일 원자 쓰기, 압축, xattr)이 바뀔 때 — V3 | core, tokio(process·fs), reqwest(native-tls), zip, sha2, libc, tracing | engine, tauri |
| `src-tauri` (ytd-desktop) | 명령·이벤트 목록, 창·메뉴·종료 흐름, 플러그인·권한이 바뀔 때 | core, engine, platform, tauri 2 + 플러그인 | 규칙 로직(파싱·검증)을 여기 두지 않음 |
| `src` (ui) | 화면·문구·테마가 바뀔 때 | @tauri-apps/api·플러그인(`ipc.ts`·`native.ts` 에서만) | 다른 파일의 `@tauri-apps/*` 직접 import |

- 근거 한 줄: core·engine·platform 은 webkit2gtk 없이 Linux 에서 `cargo test` 된다(C5). desktop 은 얇게 둬서 macOS 에서만 보이는 결함 면적을 줄인다.

### D2 I/O 경계 (지금 도입) — 포트는 `core::ports`, 구현은 platform·desktop, 가짜는 engine 테스트
| 포트 | 실제 구현 | 가짜(테스트) | 타임아웃·재시도·실패 모드 |
|---|---|---|---|
| `ProcessRunner` | platform `process_unix.rs`(프로세스 그룹) | 스크립트 줄을 내보내는 FakeRunner | 다운로드 무제한(사용자 취소), `--version` 20초. 종료: SIGTERM→3초→SIGKILL. 자동 재시도 없음 → `design/process-control.md` |
| `Http` | platform `http.rs`(reqwest) | 응답 표 FakeHttp | 연결 10초, 메타 요청 전체 15초, 다운로드는 30초 무수신이면 실패(전체 상한 없음). 자동 재시도 없음(사용자 [재시도]). User-Agent `ytDownloaderMac/<ver>`. 인증 없음 → `design/tools-provisioning.md` |
| `Store` | platform `store.rs`(JSON 원자 쓰기: 임시 파일→rename, 손상 시 `.bak`) | 메모리 맵 | 쓰기 실패는 오류 반환 + 로그, 앱은 계속 |
| `Clock` | platform `SystemClock` | 고정 시각 | 24시간 판정(F2)·기록 시각(F7) |
| `EventSink` | desktop `events.rs`(AppHandle.emit, 진행 스로틀) | 기록용 Vec | emit 실패는 로그만 |
| 알림 | **TS** `notify.ts`(notification 플러그인) | 가짜 알림기(vitest) | 문구가 TS i18n 에 있으므로 프런트가 보낸다 |
| 앱 데이터 경로 | desktop 이 Tauri `app_data_dir()`·`download_dir()` 로 구해 engine 에 PathBuf 로 주입 | 임시 폴더 | — |

### D3 도메인 타입 (지금 도입, core)
`ItemId(u64, 세션 내 증가)`, `Format`(7종 enum, V1), `ItemOptions`(F3 스냅샷 — 저장 폴더·자막·썸네일·구조화·최대 N·단일 영상만; V4 때 `network` 필드 추가), `ItemState`(Waiting/Running/Done{already_exists}/Failed{reason}/Skipped), `FailureReason`(Unavailable{raw}/LoginRequired/NoSpace/Postprocess/ToolMissing/Partial{failed,total}/Raw{text} — **문구가 아니라 코드**, TS 가 번역), `Progress`, `Settings`, `HistoryEntry{id: 타임스탬프+순번 문자열}`, `ToolId`(YtDlp/Ffmpeg/Ffprobe/Deno), `Platform{os, arch}`, `ToolSource`.

### D4 데이터 소유권 (지금 도입)
| 데이터 | 유일한 쓰기 주체 | 위치·형식 |
|---|---|---|
| 큐 | engine `queue_runner`(액터 1개) | 메모리만(F3) |
| `settings.json` | engine `settings_service` | 앱 데이터 폴더, `{"schema":1, ...}` |
| `history.json` | engine `history_service` | 앱 데이터 폴더, `{"schema":1, "entries":[...]}` 최신 위, 500 상한 |
| `bin/*`, `tools.json`(설치 버전·sha256·설치 시각) | engine `tool_manager` | 앱 데이터 폴더 |
| `tmp/<item-id>/` | engine `download_job` | yt-dlp `-P temp:` 중간 파일, 끝·취소 시 삭제, 시작 시 전체 청소 |
| 앱 로그 | desktop `logging.rs` 초기화, 모두 `tracing` 으로 기록 | Tauri `app_log_dir()` |
- **되돌리기 어려움**: JSON 파일 형식과 번들 ID(앱 데이터 경로·TCC 식별). 그래서 `schema` 필드를 처음부터 넣고, 키 추가는 "없으면 기본값"(F9 규칙)으로 호환한다. 키 이름 변경·삭제는 schema 올림 + 읽기 시 이관(확장 뒤 축소: 새 키 쓰기·옛 키 읽기 1 릴리스 → 옛 키 제거).

### D5 인터페이스 (변경 축·I/O 경계에만)
- 지금 도입: D2 의 포트 5개(각각 실제+가짜 두 구현이 지금 있음). `ToolSource` 는 trait 이 아니라 enum(`GithubLatest{repo, asset}`·`RiedlLatest{os, arch, file}`) — 두 변종이 지금 있고 해석 방식이 같다(리다이렉트로 버전 얻기).
- V1 포맷: trait 아님. `Format` enum + `args.rs` 표 + UI 는 `bootstrap.formats` 로 받은 목록을 그린다 → 새 포맷 1개 = core 2파일 + i18n 2파일.
- V2 예약: **도입 조건** — V2 확정 시 engine `schedule.rs` + platform `scheduler_<os>.rs`(launchd) + `Scheduler` 포트. 지금은 `Engine::enqueue(text, format)` 를 UI 와 무관한 진입점으로 둬서 예약 트리거가 같은 길을 쓰게만 한다.
- V3 OS: `Platform` 키로 도구 소스 표 선택(core `tools.rs`), OS 차이는 platform 의 `process_<unix|windows>.rs`·`os_<macos|linux|windows>.rs` 파일 단위 `cfg`. 알림·클립보드·대화상자는 Tauri 플러그인이 이미 OS 를 가린다.
- V4 쿠키·프록시: `ItemOptions.network`·`Settings` 키·`args.rs` 플래그 추가. 로그에 인자를 쓸 때 `--cookies`·`--proxy`·`--username`·`--password` 다음 값은 `***` 로 가린다(지금 마스킹 함수 도입, 대상 목록만 늘림).
- 그 밖(서비스 간 호출 등): 두 번째 구현체가 생기면.

### D6 패턴 (지금 도입)
- 큐 = **순수 상태 머신 + 액터**. core `Queue::apply(input) -> Vec<Effect>`(Start/Kill/Finished/Drained), engine 이 tokio 태스크 1개로 소유하고 mpsc 로 UI 명령·프로세스 이벤트를 받는다. 푸는 문제: UI 명령(건너뛰기·중지)과 프로세스 종료 이벤트가 경쟁하는 것, F2 "큐 진행 중이면 교체 거부"를 같은 소유자에게 물어 일관되게 판정하는 것.
- 진행 이벤트는 desktop 에서 항목당 초당 4회로 스로틀, 로그 줄은 100ms 묶음(Q1).
- 계층 이름(헥사고날 등)은 쓰지 않는다. 포트는 테스트 가짜와 V3 때문에만 둔다.

### D7 캐시 — 도입 안 함
응답 시간 품질 속성이 없다. 업데이트 확인은 F2 의 24시간 규칙이 이미 횟수를 막는다. 조건: GitHub 응답 429/403 이 로그에 보이면 최신 버전 조회 결과를 `tools.json` 에 TTL 1시간으로 둔다.

### D8 줄 수 상한 (지금 도입)
- 파일: Rust·TS 모두 목표 350줄(모듈 예산), 게이트 상한 500. 테스트 파일도 같다. i18n 문구 파일(`ko.ts`·`en.ts`)도 350 넘으면 영역별로 나눈다.
- 함수: 50줄. 예외는 표 형태 `match`(인자 표·매핑 표)만 80줄까지.
- 넘을 신호가 오면 implementer 는 `분할 필요` 로 반환(경계는 이 문서의 "바뀌는 때" 기준).

### D9 로그 (지금 도입)
- 라이브러리: Rust `tracing` + `tracing-subscriber`(fmt, 텍스트) + `tracing-appender`(일 단위 회전, 7개 보관). core 는 로그를 쓰지 않는다(값을 반환), engine·platform·desktop 만 쓴다.
- 형식: `2026-11-30T00:03:12.345+09:00 INFO ytd_engine::queue_runner: item finished item=17 op=dl exit=1 dur_ms=5321` — 한 줄 key=value.
- 상관 ID: 큐 항목은 `item=<ItemId>`(tracing span 필드, 그 항목의 모든 줄에 붙음), 도구 작업은 `op=tools-<install|update>-<순번>`, 업데이트 확인 `op=appcheck`. 프런트 로그는 `log_ui` 명령으로 같은 파일에 `target=ui`.
- 측정할 것: 항목별 종료 코드·소요 ms·실패 사유 코드, 도구별 받은 바이트·소요 ms·검증 결과, 프로세스 종료에 걸린 ms·SIGKILL 사용 여부. yt-dlp 원문 줄은 실패 시 마지막 50줄만 파일 로그에 남긴다(전체는 UI 로그 패널).

### D10 자동 검사 — **사용자 승인 대상, 제안만**
| 검사 | 제안 | 이유 |
|---|---|---|
| `cargo fmt --check` | 켬 | 비용 0 |
| `cargo clippy --workspace --exclude ytd-desktop -- -D warnings` (+ desktop 은 webkit 있는 환경에서) | 켬 | Linux 에서 macOS 코드 못 보는 부분을 줄여 줌 |
| `tsc --noEmit` (strict, noUnusedLocals) | 켬 | Vanilla TS 의 유일한 정적 검사 |
| ESLint | 끔(도입 조건: TS 파일 25개 초과 또는 import 규칙 위반 1회) | 지금은 아래 grep 검사로 충분 |
| 의존 방향 | Rust 는 Cargo 가 강제(추가 도구 없음). TS 는 `npm run check:imports` — `src/` 에서 `ipc.ts`·`native.ts` 밖의 `@tauri-apps` import 를 grep 으로 찾으면 실패 | 규칙 1개라 린터 불필요 |
| macOS 타깃 `cargo check` | 켬(가능하면) — `design/ipc-and-platform.md` §C5 | C5 위험 완화 |

### D11 모듈 안내 파일 전체 적용 (`FABLE_REQUIRE_FOLDER_MD`) — 켬 제안
모듈 5개(`crates/core`·`crates/engine`·`crates/platform`·`src-tauri`·`src`)에 한 장씩, 하위 폴더는 상위 안내로 통과. `prototype/` 은 이미 있음. `.github/` 은 [모름] → 열린 문제.

### D12 테스트 위치·명령 (지금 도입)
- Rust: 크레이트마다 `tests/<영역>.rs`(공개 API 대상). 비공개 도우미만 인라인 `#[cfg(test)]` 50줄 이하.
- TS: `src/**/<이름>.test.ts`(vitest, 순수 함수만. DOM 테스트는 도입 조건: 화면 회귀 2회).
- 명령(Linux): `cargo test -p ytd-core -p ytd-engine -p ytd-platform` · `npm test`(vitest run) · `npm run typecheck`. desktop: `cargo check -p ytd-desktop`(webkit2gtk-4.1 dev 패키지 필요).
- 실제 다운로드·알림·종료 정리는 F14 수동 점검 목록(macOS).

### D13 저장소 루트 배치
루트: `Cargo.toml`(워크스페이스), `package.json`, `tsconfig.json`, `vite.config.ts`, `README.md`, `.github/workflows/release.yml`. Vite `root: "src"` 로 html 진입점(`index.html`·`settings.html`)을 `src/` 안에 둔다. 설정 창은 프로토타입대로 별도 창(Vite 멀티 페이지).

## 근거
- 변경 축 4개 중 V1·V4 는 "인자 규칙" 한 곳(core `args.rs`), V3 는 "I/O 방식"(platform)과 "도구 소스 표"(core `tools.rs`), V2 는 새 진입점(engine) — 축마다 고칠 곳이 1~2파일로 모인다.
- 외부 I/O 5종(프로세스·HTTP·파일·시계·알림)이 전부 포트 뒤라 F4·F1·F2·F7·F9 테스트가 가짜로 Linux 에서 돈다. [실측] Tauri 2.13.0 이 최신 2.x 태그(`gh api repos/tauri-apps/tauri/releases`).
- 사용자 문구를 TS 한 곳에 두면 F10 "ko·en 키 집합 일치" 테스트가 하나로 끝난다. 그래서 실패 사유·도구 오류는 Rust 가 코드로 보낸다.
- 알림을 TS 로 둔 근거: [실측] notification 플러그인 데스크톱 구현은 `permission_state()` 가 항상 `Granted`(plugins-workspace `notification/src/desktop.rs` L193-206) — Rust 쪽에 둬도 거부 판정 이점이 없다.

## 검토한 대안
| 안 | 내용 | 얻는 것 | 포기하는 것 | 판정 |
|---|---|---|---|---|
| **A(채택)** | 크레이트 4개 + TS | Linux 테스트에 GTK 불필요, 의존 역행을 컴파일러가 막음, 모듈 안내 30줄에 맞는 크기 | 워크스페이스 설정·크레이트 간 공개 API 관리 비용, 처음 구성 파일 4벌 | 채택 |
| B | 단일 크레이트 `src-tauri` 안에 `core/`·`engine/`·`platform/` 모듈 | 파일 수·설정 최소, 시작이 빠름 | `cargo test` 가 tauri·webkit2gtk 를 빌드해야 함(Linux 의존 패키지·느린 테스트), 모듈 간 역행을 리뷰로만 막음, 안내 파일 1장에 파일 20개 이상 | 되돌리기 쉬움(나중에 크레이트로 빼기). 사용자가 단순함을 원하면 이 안 |
| C | TS 중심 — 큐·인자·파싱을 TS 에 두고 Rust 는 shell/fs/http 플러그인만 | 로직 한 언어, vitest 하나 | shell 플러그인 kill 은 직계 자식만 → PyInstaller 손자·ffmpeg 남음(Q2 위반 위험), stdout 줄마다 IPC 왕복, V3 OS 분기는 어차피 Rust 필요, 웹뷰에 shell 권한 노출 | 기각 |
| D | 스택 변경(Swift/SwiftUI) | 알림·TCC·서명 없는 앱 동작이 네이티브로 확실 | C5(Linux 개발·테스트) 불가, V3 불가 | 기각(C2 확정) |

## 결과
- 영향 모듈: 전부(새 프로젝트). 안내 초안 `docs/nav-drafts/{core,engine,platform,desktop,ui}.md`.
- 첫 구현 작업(승인 시): 워크스페이스 뼈대 + D10 승인 검사 + `design/ipc-and-platform.md` §C5 의 macOS 타깃 check 실측.
- 구현 규칙: D8 줄 수, D9 로그 형식·상관 ID, yt-dlp 호출은 argv 배열(셸 없음)·URL 앞에 `--`.

## F 배치 (명세 배치 칸용, 예상 증가 줄 수는 테스트 제외 / 테스트 별도)
| F | 배치 모듈(파일) | 증가(본문) | 테스트 |
|---|---|---|---|
| F1 | core `tools.rs` · engine `tool_manager.rs` · platform `http.rs`·`archive.rs`·`os_macos.rs` · desktop `commands.rs` · ui `views/banners.ts` | ~600 | ~250 |
| F2 | engine `tool_manager.rs` · core `tools.rs`(24h 판정)·`version.rs` · ui `views/settings/tools.ts` | ~200 | ~120 |
| F3 | core `intake.rs` · engine `queue_runner.rs` · platform `fs_check.rs` · ui `views/input.ts` | ~330 | ~150 |
| F4 | core `queue.rs`·`failure.rs` · engine `queue_runner.rs`·`download_job.rs` · platform `process_unix.rs` · ui `views/queue.ts` | ~850 | ~350 |
| F5 | core `args.rs`·`format.rs`·`options.rs` | ~280 | ~220 |
| F6 | core `progress.rs` · ui `views/queue.ts`(행 표시)·`views/log.ts`·`logbuf.ts`·`format.ts` | ~300 | ~150 |
| F7 | core `history.rs` · engine `history_service.rs` · platform `store.rs` · desktop `commands.rs`(reveal) · ui `views/history.ts` | ~420 | ~150 |
| F8 | ui `notify.ts` | ~70 | ~50 |
| F9 | core `settings.rs` · engine `settings_service.rs` · platform `store.rs`(F7 과 공유) · ui `views/settings/*.ts` | ~520 | ~180 |
| F10 | ui `i18n/index.ts`·`ko.ts`·`en.ts` | ~360 | ~40 |
| F11 | ui `theme.ts` | ~50 | ~30 |
| F12 | core `version.rs` · engine `update_check.rs` · ui `views/banners.ts` | ~140 | ~70 |
| F13 | desktop `lifecycle.rs` · engine `queue_runner.rs`(shutdown) · platform `process_unix.rs`(F4 공유) | ~180 | ~60 |
| F14 | `.github/workflows/release.yml` · `src-tauri/tauri.conf.json` · `README.md` | ~120 | 워크플로 1회 |
예산 초과 예측: engine `queue_runner.rs`(F3·F4·F13 이 모임) ≈ 300 → 350 근접, 선분할 후보는 `download_job.rs` 를 처음부터 분리(위 표에 반영). ui `views/queue.ts` ≈ 250.

## 승인 (2026-11-30 사용자)
- 4 크레이트 구조(core·engine·platform·src-tauri) + src(ui) 승인. 번들 ID `io.github.gloriouslegacy.ytdownloadermac`.
- D10 자동 검사: cargo fmt --check, cargo clippy -D warnings, tsc strict, import 방향 grep 검사 채택. ESLint 도입 안 함(도입 조건: TS 규칙 위반이 리뷰에서 반복될 때).
- 모듈 안내 파일 전체 적용(require-md) 켬, 모듈 5개.

## 추가 결정 (2026-11-30 · 메인, 3단계 착수 전)
- D2 보강: engine 은 platform 을 모르므로 도구 설치·항목 임시 폴더에 필요한 파일 조작을 `core::ports::Fs` 포트로 둔다(create_dir_all · remove_dir_all · rename · set_executable · remove_quarantine · sha256_file · unzip_single · check_writable · exists 등). 실제 구현은 platform `fs.rs`(기존 archive·os_macos·fs_check·http::sha256_file 조합), 가짜는 engine 테스트. 포트 6종(Process·Http·Store·Fs·Clock·EventSink).
- 체크섬 파일 줄 파서(`<hex>  <파일명>`)는 core `tools.rs`. `due_for_check` 는 last > now(시계 역행)이면 true.

## 점검 (2026-11-30 · 4단계 끝, 커밋 531fa14, architect)
결정된 것은 바꾸지 않는다. 아래는 현재 코드와 이 문서의 차이와 권장(제안)이다.

### 경계·의존 [실측]
- Cargo 의존 역행 없음: engine→core 만, platform→core 만, desktop→core·engine·platform·tauri. core 에 tokio·reqwest·tauri·std::process·std::fs 없음. engine 에 std::fs·std::process·tokio::fs/process·SystemTime 없음(`Instant::now` 는 소요 ms 측정용 — 시계 포트 대상 아님).
- TS: `@tauri-apps/*` 는 `ipc.ts`·`native.ts` 에만(`npm run check:imports` ok). views 는 ipc·native 를 직접 import 하지 않고 `ViewCtx` 로만 받는다.
- D1 허용 의존 표와 다름(문서 보정, 위반 아님): core 에 serde_json(표에 있음), engine 에 async-trait·serde_json(표에 없음), platform 에 async-trait·serde_json·futures-util(표에 없음). → 표에 추가로 본다.
- D5 "포트 5개" → 추가 결정대로 6개(Fs). 각 포트에 실제+가짜 두 구현이 지금 있다.

### 어긋남 (권장은 [제안], 코드 수정은 별도 발주)
| 위치 | 설계 | 현재 | 심각도 | 권장 |
|---|---|---|---|---|
| engine `download_job.rs` `item start` 로그 | D5·0003 결과: 시작 인자 로그 시 V4 비밀 값 마스킹 함수 **지금 도입** | `tracing::info!(?args, …)` 그대로, 마스킹 함수 없음 | 중 — V4(쿠키·프록시) 추가 때 `--cookies`·`--password` 값이 로그 파일에 남는다 | core `args.rs` 에 `mask_for_log(&[String]) -> Vec<String>`(대상 목록 4개) + download_job 이 그 결과를 로그. 테스트 core 1개 |
| engine `download_job.rs` 실패 로그 | D9: 한 줄 key=value | `tail = %…join("\n")` → 마지막 50줄이 여러 줄로 기록 [추정: 포매터에 이스케이프 없음] | 낮 — 로그 줄 단위 grep·상관 ID 검색이 깨진다 | `?` 로 찍거나 줄마다 `line=` 별도 이벤트 |
| desktop `commands.rs::history_requeue` | 명령은 위임만(모듈 규칙) | 기록 목록을 받아 id 로 찾고 enqueue — 조회 로직이 desktop 에 있음 | 낮 — V2 예약이 "기록 다시 받기"를 쓸 때 같은 조회를 또 만든다 | engine `api.rs` 에 `history_requeue(id)` 로 이동 |
| desktop → `ytd_engine::tool_manager::{ToolsOutcome, ToolsTarget}` | engine 공개 진입점은 `Engine` 메서드 | 내부 모듈 경로 직접 참조(모듈이 테스트 때문에 pub) | 낮 | `lib.rs` 에서 `pub use` 재수출 후 desktop 은 그 경로만 |
| V1 새 포맷 수정 파일 | D5: core 2 + i18n 2 = 4 | core `format.rs`·`args.rs` + `src/types.ts`(Format 유니언) + i18n 2 = 5파일, 2모듈 | 낮(문서 보정) | 이 수치로 문서 갱신. types.ts 는 Rust 와 같은 발주 규칙이라 그대로 |

### 줄 수 (D8, `wc -l`·스크래치 스크립트 실측)
- 파일 500 초과 0, 350 초과 0. **350 도달**: engine `tests/queue.rs`(350). 근접(≥300): engine `tool_manager.rs` 332·core `tests/queue.rs` 332·platform `tests/http.rs` 305.
- 함수 50 초과: ui `views/input.ts::mountInput` 54 · engine `download_job.rs::Output::push` 53(대부분 match) · core `tools.rs::sources` 67(표 match, 80 예외 안) · 테스트 `store.test.ts::boot` 174(픽스처 리터럴)·core `tests/queue.rs::t4_1…` 54·core `tests/types.rs::queue_snapshot_round_trip` 53. 정확히 50: engine `lib.rs::Engine::start`·`tool_manager.rs::attempt`·core `queue.rs::apply`.
- 모듈 본문 합계: core 1,728 · engine 2,086 · platform 973 · desktop 636 · ui(테스트 제외 TS) 2,838.
- 5단계 결함 수정이 몰릴 곳 = `tool_manager.rs`(332)·`download_job.rs`(292)·`views/input.ts`(280). 선분할 후보: `tool_manager.rs` 의 진행·이벤트 발행(`on_progress`·`emit`·`load_versions`, ~50줄)을 `tool_manager/report.rs` 로, engine `tests/queue.rs` 는 다음 테스트부터 `tests/queue_more.rs` 에.

### 중복 정리 위치 [제안]
| 묶음 | 현재 | 제안 위치 | 이유 |
|---|---|---|---|
| 창 시작 코드 | `main.ts`·`settings.ts` 가 logError·onMissing·applyLanguage·bindTabs·START_FAILED·showStartFailed·connect·start 를 거의 같게 두 벌(~100줄) | `src/boot.ts`: `boot({window, mount, sideEffect?})` | 시작 순서(F10 버퍼 재생 등)가 바뀔 때 두 곳을 같이 고쳐야 한다 |
| 템플릿 붙이기·문구 다시 넣기 | `mountTemplate` 3벌(input·queue·log, input 판은 data-ta 추가) + `settings/general.ts::applyTexts` 를 메인 창 view(history·banners·quit-modal)와 main.ts 가 import | `src/views/dom.ts`(mountTemplate 하나 + applyTexts·byId) | 설정 패널 파일에 메인 창 공용 헬퍼가 있어 의존이 꼬였다 |
| 명령 실패 → store | `reportCommandError`(input·queue)·`commandFail`(banners)·`send`(history)·`failWith`(general) 5벌 | `views/dom.ts` 또는 `views/ctx.ts` 옆 `views/report.ts` 하나 | CommandError 처리 규칙이 바뀌면 5곳 |
| 언어 변경 감시 | `settings.language !== lang` 6벌(input·queue·banners·history·quit-modal·toast) | `views/dom.ts` 의 `onLanguage(ctx)` 헬퍼 | 같은 이유 |
- 단순 대안: `views/settings/general.ts` 의 공용 헬퍼를 그대로 두고 mountTemplate 만 거기로 합치기 — 파일 1개 덜 생기나 설정 패널 변경 축과 섞인다. 새 파일 1개(`views/dom.ts`) 쪽을 권장.

### 5단계 하네스 위치 [제안]
- **권장: 새 워크스페이스 멤버 `crates/e2e`(ytd-e2e, bin, publish=false)** — 의존 core·engine·platform·tokio, tauri 없음. 실제 포트 6종(EventSink 는 stdout 기록) + `Paths{app_data: 임시, platform: Linux}` 로 `Engine::start` → 도구 설치 → 포맷 7종 enqueue → drained 대기 → skip/stop_all/shutdown 후 `pgrep` 잔존 0 확인. 실행 `cargo run -p ytd-e2e -- <출력 폴더> <URL>`, `cargo test` 기본 대상에 들지 않게 bin 으로만.
- 대안 `src-tauri/examples/e2e.rs`: 새 크레이트·안내 파일이 필요 없다. 대신 tauri·webkit2gtk 를 함께 빌드해야 하고, desktop 은 bin 크레이트라 `main.rs` 조립 코드를 재사용할 수 없어 어차피 Ports 조립을 다시 쓴다 → 얻는 것이 적다.
- 기각: engine `tests/` 에서 platform 을 dev-dependency 로 — engine↔platform 무관 원칙(D1)을 테스트 경로로 깬다.
- 조립 코드 중복(~15줄)은 받아들인다. 두 번째 조립 루트가 생겨도 공용 조립 함수를 둘 크레이트가 없다(engine·platform 서로 모름).
