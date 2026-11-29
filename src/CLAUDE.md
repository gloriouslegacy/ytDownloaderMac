# src/ (ui, Vanilla TS + Vite)
역할: 화면 배치·문구(ko/en)·테마·알림 발송·로그 패널 표시가 바뀔 때 수정된다
공개 진입점: index.html + main.ts(메인 창) · settings.html + settings.ts(설정 창) — Vite root 가 이 폴더
의존: 들어오는 것 없음 · 나가는 것 src-tauri(명령·이벤트) · 금지: ipc.ts·native.ts 밖에서 @tauri-apps/* import, 큐·설정 규칙 재구현(Rust 가 판정)
| 파일 | 역할 |
|---|---|
| boot.ts | 두 창 공통 시작 순서(구독→bootstrap→버퍼 재생→언어·테마→mount), 시작 실패 화면+[다시 시도], 오류 기록 |
| main.ts · settings.ts | 창별 mount 목록·탭 전환, 알림·로그 패널(메인만) |
| ipc.ts · native.ts | 명령·이벤트 이름의 유일한 위치 · 클립보드·알림·폴더 대화상자·URL 열기 |
| types.ts | Rust DTO 미러(serde 모양 그대로 — 바꿀 때 Rust 와 같은 발주) |
| store.ts | 이벤트·명령 결과 → AppState(순수 reducer, 낙관적 갱신 없음) |
| views/ctx.ts · views/dom.ts | 화면 조각 계약(메인 소유) · 공용 DOM 도우미(mountTemplate·applyTexts·reportCommandError·languageWatch) |
| views/input·queue·log.ts | 입력·옵션·경고(F3) · 큐 행·진행(F4·F6) · 로그 패널(append) |
| views/history·banners·quit-modal·toast.ts | 기록(F7) · 도구/새 버전/폴더 배너 · 종료 모달(F13) · 토스트(toast·toastError) |
| views/settings/*.ts | 설정 패널 4개(일반·기본값·도구·정보), 설정 전용 헬퍼는 general.ts |
| i18n/index.ts · ko.ts · en.ts | t(key)·codeText, ko 대체·누락 키 log_ui(F10). 말투 "~어요/~해 주세요" |
| theme.ts · notify.ts · logbuf.ts · format.ts | 테마(F11) · 알림 문구·끔(F8) · 5,000줄(F6) · 진행·시각 표시 |
| styles.css | 라이트/다크 변수·구성 요소 |
테스트: npm test (vitest, src/**/*.test.ts, 순수 함수만) · npm run typecheck · npm run check:imports · npm run build
규칙: 요소 id 는 prototype/*.html 을 따른다. 문구는 i18n 키로만. 사용자·원문 값은 textContent(innerHTML 은 정적 템플릿만). 언어 변경은 재mount 없이 update 에서 문구만 다시. 파일 350줄·함수 50줄.
ADR: docs/design/baseline.md, docs/design/ipc-and-platform.md
