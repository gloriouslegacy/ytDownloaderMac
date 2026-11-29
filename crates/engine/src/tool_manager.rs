//! 도구 받기→검증→해제→quarantine→버전 확인→원자 교체, 24h 자동 확인 (F1·F2).
//! 흐름·사유 코드는 docs/design/tools-provisioning.md. 도구 버전은 리다이렉트 버전을 `tools.json` 에 기록한다.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Instant;

use async_trait::async_trait;
use tokio::sync::Mutex;
use ytd_core::dto::{ErrorDto, Event, ToolId, ToolsPhase, ToolsState, UnixMillis};
use ytd_core::ports::{FsError, Loaded};
use ytd_core::tools::{Resolved, ToolSpec, due_for_check, sources};

use crate::{Paths, Ports};

mod errors;
mod stage;

pub use errors::{ToolsError, ToolsFailure};
use errors::{fs_fail, http_fail};

const TOOLS_STORE: &str = "tools.json";
///`tools:state` 진행 이벤트 초당 4회 상한(ipc-and-platform.md).
const PROGRESS_INTERVAL_MS: UnixMillis = 250;

/// 큐 유휴 질의(F2). 대기·진행 항목이 0 이면 true. 구현은 queue_runner(통합 발주).
#[async_trait]
pub trait IdleProbe: Send + Sync {
    async fn is_idle(&self) -> bool;
}

/// `tools_update` 대상: yt-dlp 단독 / ffmpeg·ffprobe·deno 함께.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolsTarget {
    YtDlp,
    Media,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolsOutcome {
    /// 하나 이상 설치·교체함.
    Updated,
    /// 받을 것이 없었음(이미 설치·최신).
    Latest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolsReport {
    pub outcome: ToolsOutcome,
    /// `tools.json` 의 도구별 버전(리다이렉트 버전).
    pub versions: BTreeMap<ToolId, String>,
    /// yt-dlp 확인이 성공(최신이거나 교체·설치)한 시각. 설정 기록은 호출자 몫(F2).
    pub checked_at: Option<UnixMillis>,
}

/// 도구 작업 1회의 진행 상태.
struct Op {
    tag: String,
    seq: u64,
    running: ToolsPhase,
    auto: bool,
    versions: BTreeMap<ToolId, String>,
    progress: StdMutex<BTreeMap<ToolId, f64>>,
    last_emit: AtomicI64,
}

/// 도구 설치·교체. 작업은 한 번에 하나(내부 잠금)이고 매 작업 시작·끝에 `bin/.staging/` 을 비운다.
pub struct ToolManager {
    ports: Ports,
    paths: Paths,
    idle: Arc<dyn IdleProbe>,
    seq: AtomicU64,
    lock: Mutex<()>,
}

impl ToolManager {
    pub fn new(ports: Ports, paths: Paths, idle: Arc<dyn IdleProbe>) -> Self {
        Self {
            ports,
            paths,
            idle,
            seq: AtomicU64::new(0),
            lock: Mutex::new(()),
        }
    }

    /// F1: `bin/` 에 없는 도구만 설치한다(시작 시·[재시도]). 모두 있으면 요청 없이 `Latest`.
    pub async fn install(&self) -> Result<ToolsReport, ToolsError> {
        let _guard = self.lock.lock().await;
        let missing = self
            .missing()
            .await
            .map_err(|e| fs_fail("tools-install", None, e))?;
        self.run(ToolsPhase::Installing, missing, false).await
    }

    /// F2 수동: 리다이렉트 버전이 기록과 다르거나 도구가 없으면 받아 교체한다.
    pub async fn update(&self, target: ToolsTarget) -> Result<ToolsReport, ToolsError> {
        let _guard = self.lock.lock().await;
        let specs = sources(self.paths.platform)
            .into_iter()
            .filter(|s| (s.tool == ToolId::YtDlp) == (target == ToolsTarget::YtDlp))
            .collect();
        self.run(ToolsPhase::Updating, specs, false).await
    }

    /// F2 자동: 마지막 확인 후 24시간이 지났을 때만 yt-dlp 를 확인한다(아니면 None, 요청 없음).
    /// 실패는 이벤트에 사유를 싣지 않는다(로그만). `install` 이 yt-dlp 를 막 설치했으면 그 `checked_at` 을 넘긴다.
    pub async fn auto_check(
        &self,
        last_checked: Option<UnixMillis>,
    ) -> Option<Result<ToolsReport, ToolsError>> {
        if !due_for_check(last_checked, self.ports.clock.now()) {
            tracing::debug!(op = "tools-autocheck", ?last_checked, "check not due");
            return None;
        }
        let _guard = self.lock.lock().await;
        let specs = sources(self.paths.platform)
            .into_iter()
            .filter(|s| s.tool == ToolId::YtDlp)
            .collect();
        Some(self.run(ToolsPhase::Updating, specs, true).await)
    }

    async fn run(
        &self,
        running: ToolsPhase,
        specs: Vec<ToolSpec>,
        auto: bool,
    ) -> Result<ToolsReport, ToolsError> {
        let started = Instant::now();
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let kind = match running {
            ToolsPhase::Installing => "install",
            _ => "update",
        };
        let tag = format!("tools-{kind}-{seq}");
        let mut op = Op {
            versions: self.load_versions(&tag).await,
            tag,
            seq,
            running,
            auto,
            progress: StdMutex::default(),
            last_emit: AtomicI64::new(0),
        };
        self.emit(&op, running, None, None);
        let result = self.attempt(&op, &specs).await;
        if let Err(err) = self.ports.fs.remove_dir_all(&self.staging()).await {
            tracing::warn!(op = %op.tag, error = %err, "staging cleanup failed");
        }
        let result = result.map(|changed| {
            let outcome = match changed {
                Some(versions) => {
                    op.versions = versions;
                    ToolsOutcome::Updated
                }
                None => ToolsOutcome::Latest,
            };
            (outcome, specs.iter().any(|s| s.tool == ToolId::YtDlp))
        });
        self.finish(&op, result, started).await
    }

    /// 받을 도구를 모두 staging 에 준비한 뒤에만 교체한다(ffmpeg·ffprobe 짝 포함, 하나라도 실패면 교체 없음).
    /// 교체했으면 새 버전표.
    async fn attempt(
        &self,
        op: &Op,
        specs: &[ToolSpec],
    ) -> Result<Option<BTreeMap<ToolId, String>>, ToolsError> {
        let fs = &self.ports.fs;
        fs.remove_dir_all(&self.staging())
            .await
            .map_err(|e| fs_fail(&op.tag, None, e))?;
        let mut staged = Vec::new();
        for spec in specs {
            let resolved = self.resolve(op, spec).await?;
            let bin = self.bin().join(spec.exe_name);
            let present = fs.exists(&bin).await;
            let present = present.map_err(|e| fs_fail(&op.tag, Some(spec.tool), e))?;
            if present && op.versions.get(&spec.tool) == Some(&resolved.version) {
                continue;
            }
            let exe = self.prepare(op, spec, &resolved).await?;
            staged.push((spec, exe, resolved.version));
        }
        if staged.is_empty() {
            return Ok(None);
        }
        if !self.idle.is_idle().await {
            tracing::info!(op = %op.tag, "queue busy, replace refused");
            return Err(ToolsError {
                code: ToolsFailure::QueueBusy,
                tool: None,
            });
        }
        let mut versions = op.versions.clone();
        for (spec, exe, version) in staged {
            // shortcut: 중간 rename 실패면 앞서 교체한 도구의 버전이 기록되지 않는다, 다음 확인이 같은 버전을 다시 받으면 다시 본다
            fs.rename(&exe, &self.bin().join(spec.exe_name))
                .await
                .map_err(|e| fs_fail(&op.tag, Some(spec.tool), e))?;
            versions.insert(spec.tool, version);
        }
        let value = serde_json::to_value(&versions).expect("tool versions serialize");
        let saved = self.ports.store.save(TOOLS_STORE, &value).await;
        saved.map_err(|err| {
            tracing::error!(op = %op.tag, error = %err, "tools.json save failed");
            ToolsError {
                code: ToolsFailure::NotWritable,
                tool: None,
            }
        })?;
        Ok(Some(versions))
    }

    async fn resolve(&self, op: &Op, spec: &ToolSpec) -> Result<Resolved, ToolsError> {
        let location = self
            .ports
            .http
            .resolve_redirect(&spec.source.latest_url())
            .await
            .map_err(|e| http_fail(op, spec.tool, e))?;
        spec.source.resolve(&location).map_err(|err| {
            tracing::warn!(op = %op.tag, tool = ?spec.tool, error = %err, "unexpected redirect");
            ToolsError {
                code: ToolsFailure::Network,
                tool: Some(spec.tool),
            }
        })
    }

    async fn finish(
        &self,
        op: &Op,
        result: Result<(ToolsOutcome, bool), ToolsError>,
        started: Instant,
    ) -> Result<ToolsReport, ToolsError> {
        let dur_ms = started.elapsed().as_millis() as u64;
        let missing = self.missing().await.map(|m| !m.is_empty()).unwrap_or(true);
        let phase = match (missing, result.is_ok()) {
            (false, _) => ToolsPhase::Ready,
            (true, true) => ToolsPhase::Missing,
            (true, false) => ToolsPhase::Failed,
        };
        let (error, report) = match result {
            Ok((outcome, checked_ytdlp)) => {
                let checked_at = checked_ytdlp.then(|| self.ports.clock.now());
                tracing::info!(op = %op.tag, ?outcome, dur_ms, result = "ok", "tools op finished");
                let versions = op.versions.clone();
                let report = ToolsReport {
                    outcome,
                    versions,
                    checked_at,
                };
                (None, Ok(report))
            }
            Err(err) => {
                let (code, auto) = (err.code, op.auto);
                tracing::info!(op = %op.tag, ?code, dur_ms, auto, "tools op failed");
                ((!auto).then(|| err.to_dto()), Err(err))
            }
        };
        let checked_at = report.as_ref().ok().and_then(|r| r.checked_at);
        self.emit(op, phase, error, checked_at);
        report
    }

    fn on_progress(&self, op: &Op, tool: ToolId, got: u64, total: Option<u64>) {
        let Some(total) = total.filter(|t| *t > 0) else {
            return;
        };
        op.progress
            .lock()
            .expect("progress mutex poisoned")
            .insert(tool, got as f64 * 100.0 / total as f64);
        let now = self.ports.clock.now();
        let last = op.last_emit.load(Ordering::SeqCst);
        if got >= total || now - last >= PROGRESS_INTERVAL_MS {
            op.last_emit.store(now, Ordering::SeqCst);
            self.emit(op, op.running, None, None);
        }
    }

    fn emit(&self, op: &Op, phase: ToolsPhase, error: Option<ErrorDto>, at: Option<UnixMillis>) {
        let progress = op.progress.lock().expect("progress mutex poisoned").clone();
        self.ports.sink.emit(Event::ToolsState(ToolsState {
            phase,
            progress,
            error,
            versions: op.versions.clone(),
            ytdlp_checked_at: at,
        }));
    }

    async fn missing(&self) -> Result<Vec<ToolSpec>, FsError> {
        let mut missing = Vec::new();
        for spec in sources(self.paths.platform) {
            let bin = self.bin().join(spec.exe_name);
            if !self.ports.fs.exists(&bin).await? {
                missing.push(spec);
            }
        }
        Ok(missing)
    }

    /// `tools.json` 이 없거나 손상·읽기 실패면 빈 표(버전 모름 → 다음 확인에서 받음).
    async fn load_versions(&self, tag: &str) -> BTreeMap<ToolId, String> {
        match self.ports.store.load(TOOLS_STORE).await {
            Ok(Loaded::Value(v)) => serde_json::from_value(v).unwrap_or_else(|err| {
                tracing::warn!(op = tag, error = %err, "tools.json shape invalid, versions reset");
                BTreeMap::new()
            }),
            Ok(Loaded::Missing | Loaded::Corrupt) => BTreeMap::new(),
            Err(err) => {
                tracing::warn!(op = tag, error = %err, "tools.json read failed, versions reset");
                BTreeMap::new()
            }
        }
    }

    fn bin(&self) -> PathBuf {
        self.paths.app_data.join("bin")
    }

    fn staging(&self) -> PathBuf {
        self.bin().join(".staging")
    }
}
