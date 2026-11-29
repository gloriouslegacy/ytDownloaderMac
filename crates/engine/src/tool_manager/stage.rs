//! staging 준비: 받기 → SHA-256 → (zip 해제) → 0755 → quarantine 제거 → 버전 명령.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ytd_core::dto::ToolId;
use ytd_core::ports::{ProcSpec, Stream};
use ytd_core::tools::{Resolved, ToolSpec, parse_checksum};

use super::errors::{ToolsError, ToolsFailure, fs_fail, http_fail};
use super::{Op, ToolManager};

const VERSION_TIMEOUT: Duration = Duration::from_secs(20);
const KILL_GRACE: Duration = Duration::from_secs(1);

impl ToolManager {
    /// 받기 → SHA-256 → (zip 해제) → 0755 → quarantine 제거 → 버전 명령. staging 안 실행 파일 경로.
    pub(super) async fn prepare(
        &self,
        op: &Op,
        spec: &ToolSpec,
        r: &Resolved,
    ) -> Result<PathBuf, ToolsError> {
        let started = Instant::now();
        let (fs, tool) = (&self.ports.fs, spec.tool);
        let fs_err = |e| fs_fail(&op.tag, Some(tool), e);
        let dir = self.staging().join(format!("{}-{}", spec.exe_name, op.seq));
        let exe = dir.join(spec.exe_name);
        let file = match spec.archived {
            true => dir.join(spec.source.asset()),
            false => exe.clone(),
        };
        fs.create_dir_all(&dir).await.map_err(fs_err)?;
        let sums = self.ports.http.get_text(&r.checksum_url).await;
        let sums = sums.map_err(|e| http_fail(op, tool, e))?;
        let expected = parse_checksum(&sums, spec.source.asset());
        let on_progress = |got, total| self.on_progress(op, tool, got, total);
        let bytes = self.ports.http.download(&r.url, &file, &on_progress).await;
        let bytes = bytes.map_err(|e| http_fail(op, tool, e))?;
        let actual = fs.sha256_file(&file).await.map_err(fs_err)?;
        if expected.as_deref() != Some(actual.as_str()) {
            tracing::warn!(op = %op.tag, ?tool, bytes, ?expected, actual, "checksum mismatch");
            return Err(ToolsError {
                code: ToolsFailure::ChecksumMismatch,
                tool: Some(tool),
            });
        }
        if spec.archived {
            let unzipped = fs.unzip_single(&file, spec.exe_name, &exe).await;
            unzipped.map_err(fs_err)?;
        }
        fs.set_executable(&exe).await.map_err(fs_err)?;
        fs.remove_quarantine(&exe).await.map_err(fs_err)?;
        self.check_version(op, tool, &exe).await?;
        let dur_ms = started.elapsed().as_millis() as u64;
        tracing::info!(op = %op.tag, ?tool, version = %r.version, bytes, dur_ms, result = "ok", "tool staged");
        Ok(exe)
    }

    /// `<exe> --version`(ffmpeg·ffprobe 는 `-version`)이 20초 안에 코드 0 으로 끝나야 통과.
    async fn check_version(&self, op: &Op, tool: ToolId, exe: &Path) -> Result<(), ToolsError> {
        let flag = match tool {
            ToolId::Ffmpeg | ToolId::Ffprobe => "-version",
            _ => "--version",
        };
        let spec = ProcSpec {
            program: exe.into(),
            args: vec![flag.into()],
            env: Vec::new(),
            cwd: None,
        };
        let spawned = self.ports.runner.spawn(spec, Box::new(|_: Stream, _| {}));
        let cause = match spawned {
            Err(err) => err.to_string(),
            Ok(handle) => match tokio::time::timeout(VERSION_TIMEOUT, handle.wait()).await {
                Ok(exit) if exit.code == Some(0) => return Ok(()),
                Ok(exit) => format!("{exit:?}"),
                Err(_) => {
                    handle.terminate(KILL_GRACE).await;
                    "timeout".into()
                }
            },
        };
        tracing::warn!(op = %op.tag, ?tool, cause, "version check failed");
        Err(ToolsError {
            code: ToolsFailure::VersionCheckFailed,
            tool: Some(tool),
        })
    }
}
