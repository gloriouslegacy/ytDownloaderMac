# crates/engine/ (ytd-engine)
역할: 큐 구동·항목 실행·도구 설치/교체·설정/기록 저장·업데이트 확인의 흐름(순서·시점)이 바뀔 때 수정된다
공개 진입점: Engine::new(Ports, Paths) · enqueue(text, format) · queue 명령(skip/retry/remove/stop_all/resume/clear_done) · tools_install/update · settings_update · history_* · check_app_update · shutdown
의존: 들어오는 것 src-tauri · 나가는 것 core(규칙·포트 trait) · 금지: platform, tauri, reqwest, std::process 직접(포트로만)
| 파일 | 역할 |
|---|---|
| src/lib.rs | Engine 조립·공개 API |
| src/queue_runner.rs | 큐 액터(tokio 태스크 1개, mpsc), Queue::apply 효과 실행 |
| src/download_job.rs | 항목 1개 실행: tmp/<id>, spawn, 줄 해석, 종료·정리 |
| src/tool_manager.rs | 받기→검증→해제→quarantine→버전 확인→원자 교체, 24h 자동 확인 |
| src/settings_service.rs | settings.json 읽기(손상 .bak)·검증·저장·변경 이벤트 |
| src/history_service.rs | history.json 읽기/쓰기·500 상한·reveal 경로 확인 |
| src/update_check.rs | 앱 최신 릴리스 리다이렉트 → 버전 비교(F12) |
테스트: cargo test -p ytd-engine (tests/ 에서 FakeRunner·FakeHttp·메모리 Store·고정 Clock)
규칙: 큐 상태는 queue_runner 만 바꾼다. 도구 교체 전 queue_runner 에 IsIdle 질의(F2). 로그는 tracing, 항목은 span item=<id>, 도구는 op=tools-*. 실패는 core 코드로 이벤트 발행(문구 X).
ADR: docs/design/baseline.md, docs/design/tools-provisioning.md, docs/design/process-control.md
