# 세션 메모 (갱신 2026-11-30 · 커밋 875fd0f 기준)
## 끝낸 것 (최근)
- kickoff·0단계(cec20a1)·1단계 core(92dd09f)·2단계 platform(875fd0f) 완료. core+platform 테스트 117개·clippy·fmt 통과
- 명세 변경: F3 입력 10,000줄·8,192바이트+경고, F8 완료·실패 0 이면 큐 종료 알림 생략(사용자 승인)
- 메인 결정 기록: design/*.md 끝 '구현 확정'·'추가 결정' 절(HttpError 매핑, Fs 포트 추가 등)
## 열린 것
- 3단계 engine: s3_0a(core Fs 포트·체크섬 파서·platform OsFs) 발주 중 → s3_0b(engine 골격·가짜 포트) → 병렬 tool_manager / queue_runner+download_job / settings+history / update_check+shutdown
- 3단계에 넣을 것: ClearDone 시 drained 집계 감소, 경로 `//` 정규화, 재시도 시 항목 로그 버퍼 초기화, 도구 버전은 리다이렉트 버전 기준, process terminate 가드(낮음)
- s2_http_r3(https→http 거부) 은 reviewer 생략하고 커밋함 — 단계 끝 점검 때 함께 볼 것
- 5단계 실측: yt-dlp 진행 템플릿·[ytd-post] quiet 출력, Linux 도구 URL / macOS 실기: quarantine·TCC·손자 종료
## 다음에
- 3단계 진행 → reviewer → 커밋 → 4단계 desktop·UI
