//! 큐 액터 + 항목 실행(F4·F5·F6·F8) — FakeRunner 대본으로 T4.1~T4.5 흐름과 이벤트를 확인한다.

mod support;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use support::{Fakes, Script, paths, wait_until};
use ytd_core::dto::{
    Event, FailureReason, ItemFinished, ItemId, ItemState, LogLines, QueueDrained, QueueProgress,
    Stage,
};
use ytd_core::format::Format;
use ytd_core::options::{ItemOptions, SubtitleFormat, SubtitleOptions};
use ytd_core::ports::SpawnError;
use ytd_core::queue::ItemSpec;
use ytd_engine::queue_runner::{FinishedHook, FinishedRecord, QueueClosed, spawn_queue};

#[derive(Default)]
struct Hook(Mutex<Vec<FinishedRecord>>);

impl FinishedHook for Hook {
    fn on_finished(&self, record: FinishedRecord) {
        self.0.lock().unwrap().push(record);
    }
}

struct Rig {
    fakes: Fakes,
    hook: Arc<Hook>,
    q: ytd_engine::queue_runner::QueueHandle,
}

impl Rig {
    fn new() -> Self {
        let fakes = Fakes::new();
        let hook = Arc::new(Hook::default());
        let q = spawn_queue(&fakes.ports(), &paths(), hook.clone());
        Self { fakes, hook, q }
    }

    fn script(&self, code: i32, lines: &[&str]) {
        self.fakes.runner.push(Script::new(code, lines));
    }

    fn events(&self) -> Vec<Event> {
        self.fakes.sink.events()
    }

    fn finished(&self) -> Vec<ItemFinished> {
        let pick = |e| match e {
            Event::ItemFinished(f) => Some(f),
            _ => None,
        };
        self.events().into_iter().filter_map(pick).collect()
    }

    fn reasons(&self) -> Vec<Option<FailureReason>> {
        self.finished().into_iter().map(|f| f.reason).collect()
    }

    /// 마지막 `queue:changed` 의 (id, 상태)와 중지 여부.
    fn last_snapshot(&self) -> (Vec<(u64, ItemState)>, bool) {
        let pick = |e| match e {
            Event::QueueChanged(s) => Some(s),
            _ => None,
        };
        let snap = self.events().into_iter().rev().find_map(pick).unwrap();
        let states = snap.items.into_iter().map(|i| (i.id.0, i.state)).collect();
        (states, snap.paused)
    }

    fn state(&self, index: usize) -> ItemState {
        self.last_snapshot().0[index].1.clone()
    }

    async fn wait_finished(&self, n: usize) {
        wait_until("item:finished", || self.finished().len() >= n).await;
    }

    async fn wait_spawned(&self, n: usize) {
        wait_until("spawn", || self.fakes.runner.spawned().len() >= n).await;
    }
}

fn spec(id: u64) -> ItemSpec {
    ItemSpec {
        id: ItemId(id),
        url: format!("https://youtu.be/v{id}"),
        format: Format::Best,
        options: ItemOptions {
            save_dir: PathBuf::from("/downloads"),
            subtitles: SubtitleOptions {
                enabled: false,
                lang: "ko".into(),
                format: SubtitleFormat::Srt,
            },
            thumbnail: false,
            structured: false,
            max_n: 5,
            single_only: false,
        },
    }
}

fn specs(ids: &[u64]) -> Vec<ItemSpec> {
    ids.iter().map(|&id| spec(id)).collect()
}

fn unavailable() -> FailureReason {
    let raw = "[youtube] v2: Video unavailable".into();
    FailureReason::Unavailable { raw }
}

const UNAVAILABLE_LINE: &str = "ERROR: [youtube] v2: Video unavailable";

fn raw(text: &str) -> FailureReason {
    let text = text.into();
    FailureReason::Raw { text }
}

#[tokio::test]
async fn t4_1_done_failed_skipped_and_cleanup() {
    let rig = Rig::new();
    rig.script(0, &["[ytd-item] NA/NA Song"]);
    rig.script(1, &[UNAVAILABLE_LINE]);
    rig.fakes.runner.push(Script::held(&[]));
    rig.q.add(specs(&[1, 2, 3])).unwrap();
    rig.wait_spawned(3).await;
    rig.q.skip(ItemId(3)).unwrap();
    wait_until("skip", || rig.state(2) == ItemState::Skipped).await;

    let done = ItemState::Done {
        already_exists: false,
    };
    let failed = ItemState::Failed {
        reason: unavailable(),
    };
    let expected = [(1, done), (2, failed), (3, ItemState::Skipped)];
    assert_eq!(rig.last_snapshot().0, expected);
    assert_eq!(rig.reasons(), [None, Some(unavailable())], "skip: none");
    assert_eq!(rig.finished()[0].title, "Song", "title from marker");
    assert_eq!(rig.fakes.runner.terminations(), [Duration::from_secs(3)]);
    let tmp_calls = rig.fakes.fs.calls();
    for id in 1..=3 {
        let tmp = PathBuf::from(format!("/app/tmp/{id}"));
        assert!(tmp_calls.contains(&("create_dir_all", tmp.clone())));
        assert!(tmp_calls.contains(&("remove_dir_all", tmp)));
    }
    let records = rig.hook.0.lock().unwrap().clone();
    let ids: Vec<u64> = records.iter().map(|r| r.spec.id.0).collect();
    assert_eq!(ids, [1, 2], "hook: done·failed only");
}

#[tokio::test]
async fn t4_2_failure_starts_next_and_drains() {
    let rig = Rig::new();
    rig.script(0, &[]);
    rig.script(1, &[UNAVAILABLE_LINE]);
    rig.script(0, &[]);
    rig.q.add(specs(&[1, 2, 3])).unwrap();
    rig.wait_finished(3).await;
    let drained = Event::QueueDrained(QueueDrained { done: 2, failed: 1 });
    wait_until("drained", || rig.events().contains(&drained)).await;

    assert_eq!(rig.reasons(), [None, Some(unavailable()), None]);
    assert_eq!(rig.fakes.runner.spawned().len(), 3);
    assert!(rig.q.is_idle().await.unwrap());
    assert!(!rig.q.is_running().await.unwrap());
}

#[tokio::test]
async fn t4_3_stop_all_halts_until_resume() {
    let rig = Rig::new();
    rig.fakes.runner.push(Script::held(&[]));
    rig.script(0, &[]);
    rig.script(0, &[]);
    rig.q.add(specs(&[1, 2])).unwrap();
    rig.wait_spawned(1).await;
    assert!(rig.q.is_running().await.unwrap());
    rig.q.stop_all().unwrap();
    wait_until("skipped", || rig.state(0) == ItemState::Skipped).await;
    rig.q.add(specs(&[3])).unwrap();
    wait_until("added", || rig.last_snapshot().0.len() == 3).await;

    let (states, paused) = rig.last_snapshot();
    assert!(paused, "add keeps paused");
    assert_eq!(states[1].1, ItemState::Waiting);
    assert_eq!(rig.fakes.runner.spawned().len(), 1, "no auto start");
    assert!(!rig.q.is_idle().await.unwrap());

    rig.q.resume().unwrap();
    rig.wait_finished(2).await;
    assert_eq!(rig.fakes.runner.spawned().len(), 3);
}

#[tokio::test]
async fn t4_4_retry_same_options_with_fresh_line_buffer() {
    let rig = Rig::new();
    rig.script(1, &["ERROR: Private video"]);
    rig.script(1, &["boom"]);
    rig.q.add(specs(&[1])).unwrap();
    rig.wait_finished(1).await;
    rig.q.retry(ItemId(1)).unwrap();
    rig.wait_finished(2).await;

    let spawned = rig.fakes.runner.spawned();
    assert_eq!(spawned[0], spawned[1], "same fixed options");
    assert_eq!(rig.reasons()[1], Some(raw("boom")), "old lines cleared");
}

#[tokio::test]
async fn t4_5_failure_mapping_through_job() {
    let rig = Rig::new();
    let first = "[youtube] abc: Private video. Sign in if you've been granted access";
    let first_line = format!("ERROR: {first}");
    let lines = [
        first_line.as_str(),
        "ERROR: Sign in to confirm your age",
        "ERROR: [Errno 28] No space left on device",
        "ERROR: Postprocessing: Conversion failed!",
        "ERROR: something odd",
    ];
    for line in lines {
        rig.script(1, &["[download] noise", line]);
    }
    // 재생목록: 0<M<N 이면 Partial, M==N 이면 F4 표.
    let (a, b, c) = ("[ytd-item] 1/3 A", "[ytd-item] 2/3 B", "[ytd-item] 3/3 C");
    rig.script(1, &[a, b, UNAVAILABLE_LINE, c]);
    rig.script(1, &["[ytd-item] 1/1 A", UNAVAILABLE_LINE]);
    rig.q.add(specs(&[1, 2, 3, 4, 5, 6, 7])).unwrap();
    rig.wait_finished(7).await;

    let expected = [
        FailureReason::Unavailable { raw: first.into() },
        FailureReason::LoginRequired,
        FailureReason::NoSpace,
        FailureReason::Postprocess,
        raw("something odd"),
        FailureReason::Partial {
            failed: 1,
            total: 3,
        },
        unavailable(),
    ];
    assert_eq!(rig.reasons(), expected.map(Some));
}

#[tokio::test]
async fn tool_missing_fails_item_and_pauses() {
    let rig = Rig::new();
    let program = PathBuf::from("/app/bin/yt-dlp");
    let err = SpawnError::NotFound { program };
    rig.fakes.runner.push_spawn_error(err);
    rig.q.add(specs(&[1, 2])).unwrap();
    rig.wait_finished(1).await;
    wait_until("paused", || rig.last_snapshot().1).await;

    assert_eq!(rig.reasons(), [Some(FailureReason::ToolMissing)]);
    assert_eq!(rig.state(1), ItemState::Waiting);
}

#[tokio::test]
async fn f5_spawn_spec_already_exists_and_file_paths() {
    let rig = Rig::new();
    let lines = [
        "[download] /downloads/S [best].mp4 has already been downloaded",
        "[ytd-file] /downloads//Up//S [best].mp4",
    ];
    rig.script(0, &lines);
    rig.q.add(specs(&[7])).unwrap();
    rig.wait_finished(1).await;

    let spawned = rig.fakes.runner.spawned().remove(0);
    assert_eq!(spawned.program, PathBuf::from("/app/bin/yt-dlp"));
    assert!(spawned.args.contains(&"temp:/app/tmp/7".into()));
    assert_eq!(spawned.args.last(), Some(&"https://youtu.be/v7".into()));
    let path_env: (OsString, OsString) = ("PATH".into(), "/app/bin:/usr/bin:/bin".into());
    assert_eq!(spawned.env, [path_env]);
    let done = ItemState::Done {
        already_exists: true,
    };
    wait_until("done", || rig.state(0) == done).await;
    let record = rig.hook.0.lock().unwrap()[0].clone();
    let file = PathBuf::from("/downloads/Up/S [best].mp4");
    assert_eq!(record.files, [file], "`//` normalized");
    assert!(record.event.ok);
}

#[tokio::test]
async fn f6_progress_and_log_events() {
    let rig = Rig::new();
    let lines = [
        "[youtube] abc: Downloading webpage",
        "[ytd-item] 2/5 Mix\tClip",
        "[download]  42.0% of 50.00MiB at 3.10MiB/s ETA 00:37",
        "[ytd-post] started Merger",
    ];
    rig.script(0, &lines);
    rig.q.add(specs(&[1])).unwrap();
    rig.wait_finished(1).await;

    let (mut logs, mut progress) = (Vec::new(), Vec::new());
    for event in rig.events() {
        match event {
            Event::LogLines(LogLines { lines, .. }) => logs.extend(lines),
            Event::QueueProgress(p) => progress.push(p),
            _ => {}
        }
    }
    assert_eq!(logs, lines, "every line logged, unparsed too");
    let base = QueueProgress {
        id: ItemId(1),
        percent: None,
        speed: None,
        eta: None,
        index: Some(2),
        count: Some(5),
        stage: Stage::Downloading,
    };
    let download = QueueProgress {
        percent: Some(42.0),
        speed: Some("3.10MiB/s".into()),
        eta: Some(37),
        ..base.clone()
    };
    let converting = QueueProgress {
        stage: Stage::Converting,
        ..base.clone()
    };
    assert_eq!(progress, [base, download, converting]);
    assert_eq!(rig.finished()[0].title, "Mix", "playlist title wins");
}

#[tokio::test]
async fn shutdown_terminates_running_item_and_closes() {
    let rig = Rig::new();
    rig.fakes.runner.push(Script::held(&[]));
    rig.q.add(specs(&[1])).unwrap();
    rig.wait_spawned(1).await;
    rig.q.shutdown().await.unwrap();

    assert_eq!(rig.fakes.runner.terminations(), [Duration::from_secs(3)]);
    let removed = ("remove_dir_all", PathBuf::from("/app/tmp/1"));
    assert!(rig.fakes.fs.calls().contains(&removed));
    assert_eq!(rig.q.add(specs(&[2])), Err(QueueClosed));
    assert_eq!(rig.q.is_idle().await, Err(QueueClosed));
}
