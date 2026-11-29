# crates/core/ (ytd-core)
역할: yt-dlp 인자·진행 줄·실패 사유·URL 줄·큐 규칙·설정 키·기록 상한·도구 소스 표가 바뀔 때 수정된다
공개 진입점: args::{build, *_TAG, *_TEMPLATE, *_MARKER} · progress::parse_line · failure::map · intake::parse · Queue::{apply, snapshot, is_idle, is_running} · settings::{Settings::defaults, validate, merge_defaults} · history::push · tools::{sources, ToolSource::resolve, parse_checksum, due_for_check} · version::is_newer · Format · ItemOptions::fixed_for · ports::*(Process·Http·Store·Fs·Clock·EventSink) · dto::*
의존: 들어오는 것 engine·platform·src-tauri · 나가는 것 없음 · 금지: tokio, reqwest, tauri, std::process, 파일 쓰기, 시계 직접 호출(시각은 인자로)
| 파일 | 역할 |
|---|---|
| src/format.rs | Format 7종·화질 표기(V1) |
| src/options.rs | ItemOptions 스냅샷(V4 때 network 추가) |
| src/args.rs | 항목 → yt-dlp 인자(F5 표, URL 앞 `--`), 출력 프로토콜 상수의 원본 |
| src/progress.rs | 진행 줄·마커 줄 해석(F6), 태그는 args 상수 사용 |
| src/failure.rs | ERROR 줄 → FailureReason 코드(F4 ①~⑤) |
| src/intake.rs | 입력 텍스트 → URL 목록·무효·중복·미처리(F3, 10,000줄·8,192바이트) |
| src/queue.rs | 큐 상태 머신 apply(input) → effects(F4·F8 drained) |
| src/settings.rs | 설정 모델·범위 검사·키 단위 기본값(F9) |
| src/history.rs | 기록 항목·500 상한(F7) |
| src/tools.rs | 도구 소스 표(Platform 키, V3)·Location 파서·체크섬 파일 파서·24h 판정(역행 시 true) |
| src/version.rs | semver 비교·v 접두·프리릴리스(F12) |
| src/ports.rs | ProcessRunner·Http(HttpError 5종)·Store·Fs(FsError)·Clock·EventSink trait |
| src/dto.rs | IPC 이벤트·스냅샷 타입(serde, camelCase) |
테스트: cargo test -p ytd-core (tests/<영역>.rs, args↔progress 일치는 tests/protocol.rs)
규칙: 사용자 문구를 만들지 않는다(코드만 반환, 번역은 ui). 로그를 쓰지 않는다(값으로 반환). 파일 350줄·함수 50줄(표 match 80).
ADR: docs/design/baseline.md, docs/design/process-control.md, docs/design/tools-provisioning.md
