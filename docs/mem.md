# 세션 메모 (갱신 2026-11-30 · 커밋 92dd09f 기준)
## 끝낸 것 (최근)
- kickoff·0단계(cec20a1)·1단계 core 순수 규칙(92dd09f) 완료, core 테스트 75개·clippy·fmt 통과, reviewer 3회 충족
- 명세 변경: F3 입력 10,000줄·8,192바이트 상한+경고, F8 완료·실패 0 이면 큐 종료 알림 생략(사용자 승인)
- 메인 결정 기록: design/ipc-and-platform.md·process-control.md 끝 '구현 확정' 절
## 열린 것
- 2단계 platform: s2_0(골격·clock·os_macos·fs_check) 발주 중 → 이후 병렬 process / http / store / archive
- 3단계로 넘길 것: ClearDone 시 drained 집계 감소(낮음), 시계 역행 시 즉시 확인, 체크섬 파일 파서, 경로 `//` 정규화, 재시도 시 항목 로그 버퍼 초기화, 도구 버전은 리다이렉트 버전 기준
- 5단계 실측: yt-dlp 진행 템플릿·[ytd-post] quiet 출력, Linux 도구 URL
- 아이콘 임시, 릴리스 저장소는 6단계 전 사용자 생성
## 다음에
- 2단계 병렬 발주 → reviewer → 커밋 → 3단계 engine
