//! core `EventSink` → Tauri `emit`(docs/design/ipc-and-platform.md 이벤트 표). 이벤트 이름은
//! `Event::name`, 페이로드는 직렬화 그대로. `queue:progress` 는 항목당 초당 4회 상한(단계가 바뀌면 바로),
//! `log:lines` 는 100ms 묶음. `tools:state` 진행 스로틀은 engine 이 한다.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use ytd_core::dto::{Event, ItemId, LogLines, QueueProgress, Stage};
use ytd_core::ports::EventSink;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
const LOG_BATCH: Duration = Duration::from_millis(100);

pub struct TauriSink {
    app: AppHandle,
    /// 항목별 마지막으로 보낸 진행 이벤트 시각·단계.
    last_progress: Mutex<HashMap<ItemId, (Instant, Stage)>>,
    logs: mpsc::UnboundedSender<LogLines>,
}

impl TauriSink {
    /// tauri async 런타임 안(setup)에서 부른다 — 로그 묶음 태스크를 띄운다.
    pub fn new(app: AppHandle) -> Self {
        let (logs, rx) = mpsc::unbounded_channel();
        tauri::async_runtime::spawn(batch_logs(app.clone(), rx));
        Self {
            app,
            last_progress: Mutex::default(),
            logs,
        }
    }

    fn progress_map(&self) -> std::sync::MutexGuard<'_, HashMap<ItemId, (Instant, Stage)>> {
        self.last_progress.lock().expect("progress mutex poisoned")
    }

    fn progress_due(&self, p: &QueueProgress) -> bool {
        let now = Instant::now();
        let mut last = self.progress_map();
        let due = last.get(&p.id).is_none_or(|(at, stage)| {
            *stage != p.stage || now.duration_since(*at) >= PROGRESS_INTERVAL
        });
        if due {
            last.insert(p.id, (now, p.stage));
        }
        due
    }
}

impl EventSink for TauriSink {
    fn emit(&self, event: Event) {
        match event {
            Event::LogLines(batch) => {
                if self.logs.send(batch).is_err() {
                    tracing::debug!(op = "events", "log batch task stopped, lines dropped");
                }
            }
            Event::QueueProgress(ref p) if !self.progress_due(p) => {}
            Event::ItemFinished(ref f) => {
                self.progress_map().remove(&f.id);
                send(&self.app, &event);
            }
            _ => send(&self.app, &event),
        }
    }
}

/// 첫 줄이 오면 100ms 기다렸다가 쌓인 줄을 항목별로 한 번에 보낸다.
async fn batch_logs(app: AppHandle, mut rx: mpsc::UnboundedReceiver<LogLines>) {
    while let Some(first) = rx.recv().await {
        tokio::time::sleep(LOG_BATCH).await;
        let mut by_item: BTreeMap<ItemId, Vec<String>> = BTreeMap::new();
        let mut push = |b: LogLines| by_item.entry(b.id).or_default().extend(b.lines);
        push(first);
        while let Ok(b) = rx.try_recv() {
            push(b);
        }
        for (id, lines) in by_item {
            send(&app, &Event::LogLines(LogLines { id, lines }));
        }
    }
}

fn send(app: &AppHandle, event: &Event) {
    if let Err(e) = app.emit(event.name(), event) {
        tracing::warn!(op = "events", event = event.name(), error = %e, "event emit failed");
    }
}
