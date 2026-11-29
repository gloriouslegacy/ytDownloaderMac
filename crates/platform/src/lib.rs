//! ytd-platform: OS·외부 I/O(프로세스 그룹 종료, HTTP, JSON 원자 쓰기, 압축 해제, xattr, 쓰기 검사)를
//! ytd-core 포트 trait 의 구현으로 둔다(docs/design/baseline.md D1·D2). engine·tauri 는 모른다.

pub mod archive;
pub mod clock;
pub mod fs;
pub mod fs_check;
pub mod http;
pub mod os_macos;
pub mod process_unix;
pub mod store;
