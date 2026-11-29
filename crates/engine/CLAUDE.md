# crates/engine/ (ytd-engine)
역할: 큐 구동·항목 실행·도구 설치/교체·설정/기록 저장·업데이트 확인의 흐름(순서·시점)이 바뀔 때 수정된다
공개 진입점: Engine::start(Ports, Paths) async · shutdown · bootstrap · enqueue(text, format) → EnqueueResult · skip/retry/remove/stop_all/resume/clear_done · is_running · tools_install/tools_update · settings_update · history_list/remove/clear/reveal_target · check_app_update(manual) — 오류는 모두 core ErrorDto
의존: 들어오는 것 src-tauri · 나가는 것 core(규칙·포트 trait 6종) · 금지: platform, tauri, reqwest, std::process 직접(포트로만)
| 파일 | 역할 |
|---|---|
| src/lib.rs | Engine 조립·start/shutdown, ToolsTracker(마지막 tools:state), FinishedHook→기록, IdleProbe→큐 |
| src/api.rs | Engine 명령 메서드, EnqueueResult(serde 없음 — desktop 이 IPC 모양으로 변환) |
| src/queue_runner.rs | 큐 액터(tokio 태스크 1개, mpsc), Queue::apply 효과 실행, QueueHandle(snapshot 포함) |
| src/download_job.rs | 항목 1개 실행: tmp/<id>, spawn, 줄 해석, 실패 사유(마지막 50줄)·Partial, 종료·정리 |
| src/tool_manager.rs (+errors.rs·stage.rs) | 받기→체크섬→해제→0755→quarantine→버전 확인→전부 통과 시 원자 교체, 24h 자동 확인 |
| src/settings_service.rs | settings.json(평면 + schema:1) 읽기·검증·저장 성공 시 settings:changed |
| src/history_service.rs | history.json({schema,entries}) 읽기/쓰기·500 상한·reveal 경로 확인 |
| src/update_check.rs | 앱 최신 릴리스 리다이렉트 → 버전 비교(F12) |
테스트: cargo test -p ytd-engine (tests/ 에서 tests/support 의 Fakes: FakeRunner·FakeHttp·MemStore·FakeFs·FixedClock·RecordingSink). 통합 시나리오는 tests/engine.rs
규칙: 큐 상태는 queue_runner 만 바꾼다. 도구 교체 전 IdleProbe 질의(F2). FsError NotWritable 은 쓰기 검사일 때만 사용자 사유로. 로그는 tracing, 항목은 span item=<id>, 도구는 op=tools-*. 실패는 core 코드로 이벤트 발행(문구 X). desktop 은 종료 때 반드시 shutdown 호출.
ADR: docs/design/baseline.md, docs/design/tools-provisioning.md, docs/design/process-control.md, docs/design/ipc-and-platform.md
