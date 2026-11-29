//! 큐 액터 (F4·F8, docs/design/baseline.md "큐 = 순수 상태 머신 + 액터"): tokio 태스크 1개가
//! core `Queue` 를 소유하고 mpsc 로 명령·작업 결과를 받아 `Queue::apply` 효과(Start·Kill·Emit)를
//! 실행한다. 큐 상태는 이 액터만 바꾼다. 항목 실행은 download_job.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tracing::Instrument;
use ytd_core::dto::{Event, ItemFinished, ItemId, QueueSnapshot};
use ytd_core::ports::EventSink;
use ytd_core::queue::{Effect, Input, ItemSpec, Queue};

use crate::download_job::{self, JobCtx, JobOutcome};
use crate::{Paths, Ports};

/// 끝난 항목(완료·실패) 하나. 건너뜀은 오지 않는다(F7).
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedRecord {
    pub spec: ItemSpec,
    /// 발행한 `item:finished` 와 같은 값(제목·성공·사유).
    pub event: ItemFinished,
    /// 옮겨진 최종 파일 경로(정규화됨). 실패·이미 있음이면 비어 있을 수 있다.
    pub files: Vec<PathBuf>,
}

/// 항목이 끝났을 때 부르는 훅(기록 F7 은 history 쪽이 구현). 액터 안에서 불리므로 오래 막지 않는다.
pub trait FinishedHook: Send + Sync {
    fn on_finished(&self, record: FinishedRecord);
}

/// 액터가 이미 멈춤(`shutdown` 뒤).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueClosed;

impl fmt::Display for QueueClosed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("queue actor stopped")
    }
}

impl std::error::Error for QueueClosed {}

enum Msg {
    Apply(Input),
    Ask(Ask, oneshot::Sender<bool>),
    Snapshot(oneshot::Sender<QueueSnapshot>),
    Done(JobOutcome),
    Shutdown(oneshot::Sender<()>),
}

enum Ask {
    Idle,
    Running,
}

/// 큐 액터에 명령을 보내는 핸들. 복제해 여러 곳에서 쓴다.
#[derive(Clone)]
pub struct QueueHandle {
    tx: mpsc::UnboundedSender<Msg>,
}

impl QueueHandle {
    pub fn add(&self, items: Vec<ItemSpec>) -> Result<(), QueueClosed> {
        self.apply(Input::Add(items))
    }
    pub fn skip(&self, id: ItemId) -> Result<(), QueueClosed> {
        self.apply(Input::Skip(id))
    }
    pub fn retry(&self, id: ItemId) -> Result<(), QueueClosed> {
        self.apply(Input::Retry(id))
    }
    pub fn remove(&self, id: ItemId) -> Result<(), QueueClosed> {
        self.apply(Input::Remove(id))
    }
    pub fn stop_all(&self) -> Result<(), QueueClosed> {
        self.apply(Input::StopAll)
    }
    pub fn resume(&self) -> Result<(), QueueClosed> {
        self.apply(Input::Resume)
    }
    pub fn clear_done(&self) -> Result<(), QueueClosed> {
        self.apply(Input::ClearDone)
    }

    /// 대기·진행 항목 없음(F2 도구 교체 허용 판정).
    pub async fn is_idle(&self) -> Result<bool, QueueClosed> {
        self.ask(Ask::Idle).await
    }

    /// 진행 중 항목 있음(F13 종료 확인).
    pub async fn is_running(&self) -> Result<bool, QueueClosed> {
        self.ask(Ask::Running).await
    }

    /// 현재 큐 스냅샷(bootstrap·F3 중복 판정).
    pub async fn snapshot(&self) -> Result<QueueSnapshot, QueueClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(Msg::Snapshot(reply))?;
        rx.await.map_err(|_| QueueClosed)
    }

    /// 진행 항목을 terminate(3초)·tmp 삭제까지 끝내고 액터를 멈춘다. 이후 명령은 `QueueClosed`.
    pub async fn shutdown(&self) -> Result<(), QueueClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(Msg::Shutdown(reply))?;
        rx.await.map_err(|_| QueueClosed)
    }

    fn apply(&self, input: Input) -> Result<(), QueueClosed> {
        self.send(Msg::Apply(input))
    }

    async fn ask(&self, ask: Ask) -> Result<bool, QueueClosed> {
        let (reply, rx) = oneshot::channel();
        self.send(Msg::Ask(ask, reply))?;
        rx.await.map_err(|_| QueueClosed)
    }

    fn send(&self, msg: Msg) -> Result<(), QueueClosed> {
        self.tx.send(msg).map_err(|_| QueueClosed)
    }
}

/// 큐 액터를 띄운다(tokio 런타임 안에서). `shutdown` 을 불러야 태스크가 끝난다.
pub fn spawn_queue(ports: &Ports, paths: &Paths, hook: Arc<dyn FinishedHook>) -> QueueHandle {
    let (tx, rx) = mpsc::unbounded_channel();
    let actor = Actor {
        queue: Queue::new(),
        ctx: Arc::new(JobCtx {
            runner: ports.runner.clone(),
            fs: ports.fs.clone(),
            sink: ports.sink.clone(),
            app_data: paths.app_data.clone(),
        }),
        sink: ports.sink.clone(),
        hook,
        tx: tx.clone(),
        job: None,
    };
    tokio::spawn(actor.run(rx));
    QueueHandle { tx }
}

/// 진행 중 작업. `kill` 을 true 로 바꾸면 download_job 이 프로세스 그룹을 종료한다.
struct Job {
    spec: ItemSpec,
    kill: watch::Sender<bool>,
    task: JoinHandle<()>,
}

struct Actor {
    queue: Queue,
    ctx: Arc<JobCtx>,
    sink: Arc<dyn EventSink>,
    hook: Arc<dyn FinishedHook>,
    /// 작업 태스크가 제목·결과를 보낼 송신자.
    tx: mpsc::UnboundedSender<Msg>,
    job: Option<Job>,
}

impl Actor {
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Msg>) {
        while let Some(msg) = rx.recv().await {
            match msg {
                Msg::Apply(input) => {
                    let fx = self.queue.apply(input);
                    self.run_effects(fx, None);
                }
                Msg::Done(outcome) => self.finish(outcome),
                Msg::Ask(ask, reply) => {
                    let value = match ask {
                        Ask::Idle => self.queue.is_idle(),
                        Ask::Running => self.queue.is_running(),
                    };
                    // 묻던 쪽이 기다리지 않게 됐으면 답할 곳이 없다.
                    let _ = reply.send(value);
                }
                Msg::Snapshot(reply) => {
                    let _ = reply.send(self.queue.snapshot());
                }
                Msg::Shutdown(reply) => {
                    self.shutdown().await;
                    let _ = reply.send(());
                    return;
                }
            }
        }
    }

    fn finish(&mut self, outcome: JobOutcome) {
        let Some(job) = self.job.take_if(|j| j.spec.id == outcome.id) else {
            return;
        };
        let fx = self.queue.apply(Input::Exited {
            id: outcome.id,
            exit: outcome.exit,
        });
        self.run_effects(fx, Some((job.spec, outcome.files)));
    }

    /// 효과를 순서대로 실행한다. `finished` 는 이번 `item:finished` 에 붙일 실행 정보.
    fn run_effects(&mut self, fx: Vec<Effect>, mut finished: Option<(ItemSpec, Vec<PathBuf>)>) {
        for effect in fx {
            match effect {
                Effect::Start(spec) => self.start(spec),
                Effect::Kill(id) => {
                    if let Some(job) = self.job.as_ref().filter(|j| j.spec.id == id) {
                        job.kill.send_replace(true);
                    }
                }
                Effect::Emit(event) => {
                    if let Event::ItemFinished(f) = &event
                        && let Some((spec, files)) = finished.take()
                    {
                        self.hook.on_finished(FinishedRecord {
                            spec,
                            event: f.clone(),
                            files,
                        });
                    }
                    self.sink.emit(event);
                }
            }
        }
    }

    fn start(&mut self, spec: ItemSpec) {
        let id = spec.id;
        let (kill, kill_rx) = watch::channel(false);
        let (ctx, tx) = (self.ctx.clone(), self.tx.clone());
        let title_tx = tx.clone();
        let on_title = move |title| {
            // 액터가 멈춘 뒤(shutdown)의 제목은 반영할 곳이 없다.
            let _ = title_tx.send(Msg::Apply(Input::Title { id, title }));
        };
        let job_spec = spec.clone();
        let span = tracing::info_span!("item", item = id.0, op = "dl");
        let task = tokio::spawn(
            async move {
                let job_ctx = ctx.clone();
                // 작업을 따로 띄워 패닉을 JoinError 로 받는다 — 안 그러면 Done 이 안 와 Running 에 멈춘다.
                let job = tokio::spawn(
                    async move { download_job::run(&job_ctx, job_spec, kill_rx, on_title).await }
                        .in_current_span(),
                );
                let outcome = match job.await {
                    Ok(outcome) => outcome,
                    Err(e) => {
                        tracing::error!(error = %e, "item task panicked");
                        download_job::panicked(&ctx, id).await
                    }
                };
                let _ = tx.send(Msg::Done(outcome));
            }
            .instrument(span),
        );
        self.job = Some(Job { spec, kill, task });
    }

    async fn shutdown(&mut self) {
        let running = self.job.as_ref().map(|j| j.spec.id.0);
        tracing::info!(op = "shutdown", running = ?running, "queue shutdown");
        if let Some(job) = self.job.take() {
            job.kill.send_replace(true);
            if let Err(e) = job.task.await {
                tracing::error!(op = "shutdown", error = %e, "item task failed");
            }
        }
    }
}
