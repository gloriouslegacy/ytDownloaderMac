# 세션 메모 (갱신 2026-11-30 · 커밋 01e9a6a 기준)
## 끝낸 것 (최근)
- 0단계(cec20a1)·1단계 core(92dd09f)·2단계 platform(875fd0f)·3단계 engine(01e9a6a). Rust 테스트 183개·clippy·fmt·macOS 타깃 check 통과
- 명세 변경(사용자 승인): F3 입력 상한+경고, F8 0/0 큐 종료 알림 생략, F7·F9 저장 실패 토스트
- 메인 결정 기록: design/*.md 끝 '구현 확정'·'추가 결정' 절(Fs 포트, HttpError 매핑, --ignore-errors 미사용, Partial N=min(n_entries,max_n) 등)
## 열린 것
- 4단계 1차 병렬: s4_desk(src-tauri 조립·명령·이벤트·로그) / s4_uibase(types·ipc·native·store+package.json) / s4_i18n(i18n·format·logbuf) / s4_theme(theme·notify·styles)
- 4단계 2차 예정: views(input·queue·log / history·banners·quit-modal / settings 4탭), index.html·main.ts·settings.html·settings.ts, lifecycle.rs·tauri.conf 창 2개·CSP·capabilities·app_quit
- 남은 낮음: 큐 Shutdown 이 Done 보다 먼저면 막 끝난 항목 기록 누락, 패닉 시 tmp 삭제·terminate 순서 비보장
- 5단계 실측: yt-dlp 진행·[ytd-post]·마커 탭·n_entries 의미, Linux 도구 URL / macOS 실기: quarantine·TCC·손자 종료
## 다음에
- 4단계 1차 → reviewer → 2차 → 커밋 → 단계 끝 architect 점검(경계 변경: Fs 포트·api.rs)
