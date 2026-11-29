# 세션 메모 (갱신 2026-11-30 · 커밋 efea41b 기준)
## 끝낸 것 (최근)
- 로드맵 0~6단계 완료. v0.1.0 릴리스: https://github.com/gloriouslegacy/ytDownloaderMac/releases/tag/v0.1.0 (ytDownloader_0.1.0_universal.dmg)
- macOS 실기 확인(사용자): ① 설치·첫 실행 ② 도구 설치·도구 탭 버전 ③ 다운로드(여러 줄·붙여넣기/드롭·mp4/mp3·TCC) ⑥ 설정 창 언어·메뉴·테마 — 정상
- 5단계 Linux e2e 11/11 PASS(docs/archive/2026-11-30-e2e-linux.md). Rust 196·TS 108 테스트 통과
## 열린 것
- macOS 실기 미확인(사용자가 실사용 중 피드백 예정): ④ 완료 알림 ⑤ 다운로드 중 ⌘Q 확인창·종료 후 yt-dlp/ffmpeg 잔존
- tauri-plugin 이 tauri-utils ~2.10 을 요구해 tauri 크레이트 2.12 고정 — 플러그인 갱신 시 npm @tauri-apps/api 와 같이 올릴 것
- 낮음 잔여: 큐 Shutdown 이 Done 보다 먼저면 막 끝난 항목 기록 누락, 패닉 시 tmp·terminate 순서, Edit 메뉴 제목 영문, history send target 공용화
## 다음에
- 사용자 피드백 → 결함 수정(버그 수정은 재현 테스트부터) → 다음 버전(태그 = v+tauri.conf.json version, 릴리스는 사용자 확인 후)
