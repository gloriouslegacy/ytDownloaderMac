# ytDownloader Mac — 프로젝트 규칙

Windows 전용 ytDownloader(WPF) 의 macOS 판. Tauri 2(Rust) + Vanilla TypeScript + Vite, macOS 12+ Universal, 서명 없음.

## 문서
- 요구사항 `docs/requirements/mac-app.md` · 기능명세 `docs/spec/mac-app.md`(F1~F14) · 로드맵 `docs/roadmap.md`
- 구조 색인 `docs/structure.md` · 설계 `docs/design/`(baseline · tools-provisioning · process-control · ipc-and-platform)
- 모듈 규칙은 각 모듈 `CLAUDE.md`(crates/core · crates/engine · crates/platform · src-tauri · src)

## 명령 (Linux 개발 PC)
- Rust 테스트: `cargo test -p ytd-core -p ytd-engine -p ytd-platform`
- 데스크톱 컴파일 확인: `cargo check -p ytd-desktop` (webkit2gtk-4.1 dev 필요)
- macOS 타깃 컴파일 확인(C5 완화): `CC_aarch64_apple_darwin=clang cargo check --workspace --exclude ytd-desktop --target aarch64-apple-darwin` (x86_64 도 같게). desktop 은 알림 플러그인이 macOS SDK 를 요구해 최종 macOS CI 에서만 확인. 의존·기능 추가 때마다 돌린다
- 정적 검사: `cargo fmt --all --check` · `cargo clippy --workspace --exclude ytd-desktop -- -D warnings`
- TS: `npm test`(vitest) · `npm run typecheck`(tsc strict) · `npm run check:imports`
- macOS 빌드·릴리스는 GitHub Actions 최종 1회만(요구사항 C5). 평소에 워크플로를 돌리지 않는다.

## 공통 규칙
- 의존 방향: src →(IPC)→ src-tauri → engine·platform → core. engine 과 platform 은 서로 모른다.
- 외부 I/O(프로세스·HTTP·파일·시계)는 core::ports trait 뒤에. 테스트는 가짜 구현으로.
- 사용자에게 보이는 문구는 TS i18n(ko/en)에만. Rust 는 오류·사유 코드만 보낸다.
- yt-dlp 등 외부 실행은 argv 배열(셸 금지), URL 앞에 `--`.
- 파일 350줄 목표(상한 500), 함수 50줄(표 형태 match 80). 넘을 듯하면 분할 필요로 반환.
- 로그: tracing 한 줄 key=value, 상관 ID `item=<id>` / `op=tools-*` / `op=appcheck`. core 는 로그를 쓰지 않는다.
- 기본 포맷: 영상 mp4, 음원 mp3. 예약 다운로드는 범위 밖(V2).
- `prototype/` 은 버리는 목업 — 제품 코드가 import 하지 않는다. 화면 요소 id 는 목업 id 를 따른다.

## 금지
- Tauri fs·shell·http 플러그인 추가, rustls/aws-lc-rs 등 C 빌드 의존 추가(macOS 타깃 check 유지).
- 서명·공증 관련 설정 추가(사용자 결정 C4 전까지).

## Compact Instructions
- 진행 중 발주명과 완료 기준, 미해결 결정을 요약에 남긴다
- 세션 메모는 `docs/mem.md`; 규칙은 안내 파일에 있으니 요약에 반복하지 않는다
