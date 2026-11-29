# 세션 메모 (갱신 2026-11-30 · 커밋 531fa14 기준)
## 끝낸 것 (최근)
- 0~4단계 완료: core(92dd09f)·platform(875fd0f)·engine(01e9a6a)·desktop+화면(531fa14). Rust 189·TS 108 테스트, clippy·fmt·typecheck·check:imports·vite build 통과
- 명세 변경(사용자 승인): F3 입력 상한, F8 0/0 생략, F7·F9 저장 실패 토스트, 시작 실패 화면+[다시 시도]. 메인 결정: 말투 "~어요/~해 주세요" 통일, 메인 창 설정 거부 토스트
- 메인 결정 기록: design/*.md 끝 '구현 확정'·'추가 결정' 절
## 열린 것
- 단계 끝 점검 진행 중: architect(arch2, 경계·줄 수·중복 정리 제안·5단계 하네스 위치) + runner fable check
- 정리 후보: main.ts·settings.ts 시작 코드 두 벌, views 의 applyTexts·언어 감시·reportCommandError 복제, show_settings/open_settings 중복
- 낮음 잔여: 큐 Shutdown 이 Done 보다 먼저면 막 끝난 항목 기록 누락, 패닉 시 tmp·terminate 순서, log_ui 길이 상한 없음, 메뉴 직접 항목 영문
- desktop macOS 컴파일은 최종 CI 에서만(알림 플러그인이 SDK 요구)
## 다음에
- 5단계: Linux 실제 동작(도구 설치·7포맷 다운로드·종료 후 프로세스 0) → docs/archive 기록 → 6단계 릴리스(저장소 생성은 사용자)
