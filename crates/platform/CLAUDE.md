# crates/platform/ (ytd-platform)
역할: OS·외부 I/O 방식(프로세스 종료, HTTP, 파일 조작, 원자 쓰기, 압축, xattr, 쓰기 검사)이 바뀔 때 수정된다 — V3 는 여기에 OS 파일 추가
공개 진입점: UnixProcessRunner · ReqwestHttp(+Timeouts, sha256_file, check_redirect) · JsonFileStore · OsFs · SystemClock · unzip_single · remove_quarantine · check_writable — core::ports 구현 또는 단일 함수
의존: 들어오는 것 src-tauri(조립) · 나가는 것 core(포트 trait·타입) · 금지: engine, tauri, 규칙 로직(파싱·검증은 core)
| 파일 | 역할 |
|---|---|
| src/process_unix.rs | process_group(0) 실행, killpg SIGTERM→3초→SIGKILL, 줄 단위 읽기(tokio 런타임 안에서 spawn) |
| src/http.rs | reqwest(native-tls): 리다이렉트 해석, 스트리밍 받기·진행률·sha256, 타임아웃(10s·15s·무수신 30s), https→http 리다이렉트 거부. 호스트 검사는 core tools::ToolSource::resolve 몫 |
| src/fs.rs | core Fs 포트 구현(OsFs): 아래 함수 조합, blocking 은 spawn_blocking. PermissionDenied 는 NotWritable 로 매핑 |
| src/store.rs | JSON 원자 쓰기(임시→fsync→rename), 손상·10MiB 초과 시 .bak, 이름 경로 탈출 거부. 호출은 직렬 전제 |
| src/archive.rs | zip 에서 실행 파일 1개 꺼내기(경로 탈출·심볼릭 링크 거부, 500MiB·10,000항목 상한, 0755) |
| src/os_macos.rs | quarantine xattr 제거(cfg macos), 다른 OS 는 no-op |
| src/fs_check.rs | 저장 폴더 쓰기 가능 검사(blocking, TCC 질문 유발) |
| src/clock.rs | SystemClock |
테스트: cargo test -p ytd-platform (tests/basic·process·store·archive·http·fs). process 는 sh 손자 그룹 종료(Linux), http 는 로컬 TcpListener 서버. 읽기 전용 폴더 테스트는 비 root 전제. Linux 는 OpenSSL dev 헤더 필요
macOS 타깃 확인: CC_aarch64_apple_darwin=clang cargo check -p ytd-platform --target aarch64-apple-darwin (의존·기능 추가 시 다시)
규칙: 셸 금지(argv 배열). 자동 재시도 없음. 어댑터는 실패를 로그하지 않고 오류로 반환(로그는 engine). rustls/aws-lc-rs 등 C 빌드 의존 금지. OS 분기는 파일 단위 cfg.
ADR: docs/design/process-control.md, docs/design/tools-provisioning.md, docs/design/ipc-and-platform.md, docs/design/baseline.md('추가 결정' Fs 포트)
