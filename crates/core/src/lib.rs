//! ytd-core: yt-dlp 인자·진행 줄·실패 사유·큐 규칙·설정·기록·도구 소스 표 같은 순수 규칙과
//! 포트 trait·IPC DTO 를 둔다. tokio·파일 쓰기·프로세스·시계 직접 호출 없음(docs/design/baseline.md D1).

pub mod args;
pub mod dto;
pub mod failure;
pub mod format;
pub mod history;
pub mod intake;
pub mod options;
pub mod ports;
pub mod progress;
pub mod queue;
pub mod settings;
pub mod tools;
pub mod version;
