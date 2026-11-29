# 세션 메모 (갱신 2026-11-30 · 커밋 ec6c51a 기준)
## 끝낸 것 (최근)
- 로드맵 0~6단계 완료. v0.1.0 릴리스: https://github.com/gloriouslegacy/ytDownloaderMac/releases/tag/v0.1.0 (ytDownloader_0.1.0_universal.dmg, 9.8MB)
- 최종 CI 2회: 1회차 Tauri 버전 불일치(tauri 2.12.7 : @tauri-apps/api 2.13) → api 를 ~2.12.5 로 고정, v0.1.0 태그 재지정(사용자 승인) → 성공
- 5단계 Linux e2e 11/11 PASS(docs/archive/2026-11-30-e2e-linux.md). Rust 196·TS 108 테스트 통과
- MIT 라이선스, 아이콘(src-tauri/icons/icon.svg)
## 열린 것
- macOS 실기 수동 점검(사용자): 첫 실행 '그래도 열기', 도구 설치·quarantine, ~/Downloads TCC, 포맷 7종, 알림, ⌘Q·Dock 종료 후 프로세스 잔존, 드롭·클립보드, 설정 창·메뉴 언어
- tauri-plugin 이 tauri-utils ~2.10 을 요구해 tauri 크레이트 2.12 고정 — 플러그인 갱신 시 npm @tauri-apps/api 와 같이 올릴 것
- 낮음 잔여: 큐 Shutdown 이 Done 보다 먼저면 막 끝난 항목 기록 누락, 패닉 시 tmp·terminate 순서, Edit 메뉴 제목 영문, history send target 공용화
## 다음에
- 사용자의 macOS 점검 결과에 따라 결함 수정 → 다음 버전(태그 = v+tauri.conf.json version)
