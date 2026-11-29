# crates/platform/ (ytd-platform)
역할: OS·외부 I/O 방식(프로세스 종료, HTTP, 파일 원자 쓰기, 압축, xattr, 쓰기 검사)이 바뀔 때 수정된다 — V3 는 여기에 OS 파일 추가
공개 진입점: UnixProcessRunner · ReqwestHttp · JsonFileStore · SystemClock · unzip_single · remove_quarantine · check_writable — 모두 core::ports 구현 또는 단일 함수
의존: 들어오는 것 src-tauri(조립) · 나가는 것 core(포트 trait·타입) · 금지: engine, tauri, 규칙 로직(파싱·검증은 core)
| 파일 | 역할 |
|---|---|
| src/process_unix.rs | process_group(0) 실행, killpg SIGTERM→3초→SIGKILL, 줄 단위 읽기 |
| src/http.rs | reqwest(native-tls): 리다이렉트 해석, 스트리밍 받기·진행률·sha256, 타임아웃(연결 10s·메타 15s·무수신 30s) |
| src/store.rs | JSON 원자 쓰기(임시→rename), 손상 시 .bak |
| src/archive.rs | zip 에서 실행 파일 1개 꺼내기(경로 탈출 방지) |
| src/os_macos.rs | quarantine xattr 제거(cfg macos), 다른 OS 는 no-op |
| src/fs_check.rs | 저장 폴더 쓰기 가능 검사(blocking 스레드, TCC 질문 유발) |
| src/clock.rs | SystemClock |
테스트: cargo test -p ytd-platform (tests/process.rs 는 sh 손자 프로세스로 그룹 종료 검증, Linux). Linux 는 OpenSSL dev 헤더 필요(native-tls → openssl-sys)
macOS 타깃 확인: cargo check -p ytd-platform --target aarch64-apple-darwin (의존·기능 추가 시 다시)
규칙: 셸 금지(argv 배열). 자동 재시도 없음. rustls/aws-lc-rs 등 C 빌드 의존 추가 금지. zip 기능 추가 시 macOS 타깃 check 재실행. OS 분기는 파일 단위 cfg.
ADR: docs/design/process-control.md, docs/design/tools-provisioning.md, docs/design/ipc-and-platform.md
