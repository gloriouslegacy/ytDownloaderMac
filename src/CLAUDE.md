# src/ (ui, Vanilla TS + Vite)
역할: 화면 배치·문구(ko/en)·테마·알림 발송·로그 패널 표시가 바뀔 때 수정된다
공개 진입점: index.html + main.ts(메인 창) · settings.html + settings.ts(설정 창) — Vite root 가 이 폴더
의존: 들어오는 것 없음 · 나가는 것 src-tauri(명령·이벤트) · 금지: ipc.ts·native.ts 밖에서 @tauri-apps/* import, 큐·설정 규칙 재구현(Rust 가 판정)
| 파일 | 역할 |
|---|---|
| ipc.ts | invoke·listen 래퍼(명령·이벤트 이름의 유일한 위치) |
| native.ts | 플러그인: 클립보드 읽기·알림·폴더 대화상자·URL 열기 |
| types.ts | Rust DTO 미러 타입 |
| store.ts | 이벤트 → 화면 상태(순수 reducer) |
| views/input.ts | 입력창·붙여넣기·드롭·포맷·옵션 행(F3) |
| views/queue.ts · views/log.ts | 큐 행·진행 표시(F4·F6) · 로그 패널·복사 |
| views/history.ts · views/banners.ts · views/quit-modal.ts | 기록(F7) · 도구/업데이트/폴더 배너(F1·F2·F12) · 종료 모달(F13) |
| views/settings/*.ts | 설정 탭 4개: 일반·다운로드 기본값·도구·정보(F9) |
| i18n/index.ts · ko.ts · en.ts | t(key) 와 ko 대체·누락 키 log_ui(F10), 오류·사유 코드 문구 |
| theme.ts · notify.ts · logbuf.ts · format.ts | 테마 결정(F11) · 알림 문구·끔 처리(F8) · 5,000줄 상한(F6) · 진행·시각 표시 |
| styles.css | 라이트/다크 변수 |
테스트: npm test (vitest, src/**/*.test.ts, 순수 함수만) · npm run typecheck · npm run check:imports
규칙: 요소 id 는 prototype/*.html 의 id 를 따른다. 문구는 i18n 키로만(하드코딩 금지). 상태 진실은 Rust — 낙관적 갱신 없이 이벤트로 그린다.
ADR: docs/design/baseline.md, docs/design/ipc-and-platform.md
