# crates/e2e/ (ytd-e2e, 개발용 — 배포하지 않음)
역할: 화면 없이 engine + platform 실제 포트로 실제 동작을 점검하는 하네스(5단계). 점검 시나리오가 바뀔 때 수정된다
공개 진입점: `cargo run -p ytd-e2e -- <tools|formats|cancel|all> [URL] [--data <dir>] [--out <dir>]` (bin 크레이트)
의존: 들어오는 것 없음 · 나가는 것 engine·platform·core·tokio·serde_json·tracing-subscriber · 금지: tauri, src-tauri, 제품 크레이트가 이 크레이트를 의존하는 것
| 파일 | 역할 |
|---|---|
| src/main.rs | 인자 해석, 임시 앱 데이터·저장 폴더 준비, Ports 조립(platform 실제 구현 + StdoutSink), saveDir 설정 |
| src/scenarios.rs | 시나리오: 도구 준비 대기 → 포맷 7종 다운로드(새 파일 경로·크기·확장자) → 건너뛰기·전체 중지 → shutdown 후 /proc 에 yt-dlp·ffmpeg·deno 잔존 0 |
규칙: 실제 네트워크(GitHub·martin-riedl·YouTube)를 쓴다 — 자동 테스트(`cargo test`)에 넣지 않고 수동 실행만. 결과는 시나리오별 PASS/FAIL 한 줄, FAIL 있으면 종료 코드 1. 임시 폴더는 지우지 않고 경로 출력. 프로세스 잔존 검사는 Linux(/proc) 전용 — 이름 기반이라 같은 이름의 외부 프로세스가 있으면 오탐. 파일 350줄·함수 50줄.
ADR: docs/design/baseline.md, docs/design/process-control.md, docs/design/tools-provisioning.md
