//! 도구 작업 사유 코드·오류 DTO 변환과 포트 오류 → 사유 번역.

use ytd_core::dto::{ErrorDto, ToolId};
use ytd_core::ports::{FsError, FsErrorKind, HttpError};

use super::Op;

/// 사유 코드(tools-provisioning.md 결과 절). 문구는 TS 가 번역.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolsFailure {
    Network,
    Http { status: u16 },
    ChecksumMismatch,
    Extract,
    VersionCheckFailed,
    NotWritable,
    QueueBusy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolsError {
    pub code: ToolsFailure,
    /// 실패한 도구(큐 사용 중·staging 청소 실패면 None).
    pub tool: Option<ToolId>,
}

impl ToolsError {
    /// `{code, detail}`: detail 은 도구 키(`ffmpeg`), Http 면 `ffmpeg:404`. 경로·원문은 로그에만.
    pub fn to_dto(&self) -> ErrorDto {
        let (code, status) = match self.code {
            ToolsFailure::Http { status } => ("Http".into(), Some(status)),
            other => (format!("{other:?}"), None),
        };
        let detail = self.tool.map(tool_key).map(|t| match status {
            Some(s) => format!("{t}:{s}"),
            None => t,
        });
        ErrorDto { code, detail }
    }
}

/// Network·Timeout·Invalid → Network, Status → Http, Io → NotWritable(tools-provisioning.md 구현 확정).
pub(super) fn http_fail(op: &Op, tool: ToolId, err: HttpError) -> ToolsError {
    tracing::warn!(op = %op.tag, ?tool, error = %err, "tool http failed");
    let code = match err {
        HttpError::Network { .. } | HttpError::Timeout { .. } | HttpError::Invalid { .. } => {
            ToolsFailure::Network
        }
        HttpError::Status { status, .. } => ToolsFailure::Http { status },
        HttpError::Io { .. } => ToolsFailure::NotWritable,
    };
    let tool = Some(tool);
    ToolsError { code, tool }
}

/// Extract → Extract, 그 밖(NotWritable·Io 등) → NotWritable.
pub(super) fn fs_fail(tag: &str, tool: Option<ToolId>, err: FsError) -> ToolsError {
    tracing::warn!(op = tag, ?tool, error = %err, "tool fs failed");
    let code = match err.kind {
        FsErrorKind::Extract => ToolsFailure::Extract,
        _ => ToolsFailure::NotWritable,
    };
    ToolsError { code, tool }
}

/// TS 키(`ytdlp`·`ffmpeg`·`ffprobe`·`deno`).
fn tool_key(tool: ToolId) -> String {
    serde_json::to_value(tool)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .expect("ToolId serializes to a string")
}
