use std::path::PathBuf;

use ytd_core::dto::{
    Event, FailureReason, ItemFinished, ItemId, ItemState, QueueDrained, QueueSnapshot,
};
use ytd_core::format::Format;
use ytd_core::options::{ItemOptions, SubtitleFormat, SubtitleOptions};
use ytd_core::queue::{Effect, Exit, Input, ItemSpec, Queue};

fn spec(id: u64, max_n: u16) -> ItemSpec {
    ItemSpec {
        id: ItemId(id),
        url: format!("https://youtu.be/v{id}"),
        format: Format::P720,
        options: ItemOptions {
            save_dir: PathBuf::from("/Users/a/Downloads"),
            subtitles: SubtitleOptions {
                enabled: true,
                lang: "ko".into(),
                format: SubtitleFormat::Srt,
            },
            thumbnail: false,
            structured: true,
            max_n,
            single_only: false,
        },
    }
}

fn add(ids: &[u64]) -> Input {
    Input::Add(ids.iter().map(|&id| spec(id, 5)).collect())
}

fn done(id: u64) -> Input {
    Input::Exited {
        id: ItemId(id),
        exit: Exit::Done {
            already_exists: false,
        },
    }
}

fn failed(id: u64, reason: FailureReason) -> Input {
    Input::Exited {
        id: ItemId(id),
        exit: Exit::Failed(reason),
    }
}

fn unavailable() -> FailureReason {
    FailureReason::Unavailable {
        raw: "Video unavailable".into(),
    }
}

fn starts(fx: &[Effect]) -> Vec<u64> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Start(s) => Some(s.id.0),
            _ => None,
        })
        .collect()
}

fn states(q: &Queue) -> Vec<(u64, ItemState)> {
    let QueueSnapshot { items, .. } = q.snapshot();
    items.into_iter().map(|i| (i.id.0, i.state)).collect()
}

fn emitted(fx: &[Effect], name: &str) -> Vec<Event> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Emit(ev) if ev.name() == name => Some(ev.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn t4_1_transitions_done_failed_skipped() {
    let mut q = Queue::new();
    let fx = q.apply(add(&[1, 2, 3]));
    assert_eq!(starts(&fx), [1]);
    assert_eq!(emitted(&fx, "queue:changed").len(), 1);
    assert!(q.is_running() && !q.is_idle());

    let fx = q.apply(done(1));
    assert_eq!(starts(&fx), [2]);
    let finished = ItemFinished {
        id: ItemId(1),
        title: "https://youtu.be/v1".into(),
        ok: true,
        reason: None,
    };
    assert_eq!(
        emitted(&fx, "item:finished"),
        [Event::ItemFinished(finished)]
    );

    q.apply(failed(2, unavailable()));
    let fx = q.apply(Input::Skip(ItemId(3)));
    assert_eq!(fx, [Effect::Kill(ItemId(3))]);
    assert_eq!(q.apply(Input::Skip(ItemId(3))), [], "kill requested once");

    // 종료 요청 뒤 결과는 실패로 와도 건너뜀, 건너뜀은 item:finished 없음.
    let fx = q.apply(failed(3, FailureReason::Raw { text: "x".into() }));
    assert!(emitted(&fx, "item:finished").is_empty());
    assert_eq!(
        states(&q),
        [
            (
                1,
                ItemState::Done {
                    already_exists: false
                }
            ),
            (
                2,
                ItemState::Failed {
                    reason: unavailable()
                }
            ),
            (3, ItemState::Skipped),
        ]
    );
    let drained = QueueDrained { done: 1, failed: 1 };
    assert_eq!(
        emitted(&fx, "queue:drained"),
        [Event::QueueDrained(drained)]
    );
    assert!(q.is_idle() && !q.is_running());
    assert_eq!(q.snapshot().summary.failed, 1);
}

#[test]
fn t4_2_failure_starts_next() {
    let mut q = Queue::new();
    q.apply(add(&[1, 2]));
    let fx = q.apply(failed(1, unavailable()));
    assert_eq!(starts(&fx), [2]);
    let ev = emitted(&fx, "item:finished");
    assert!(
        matches!(&ev[..], [Event::ItemFinished(f)] if !f.ok && f.reason == Some(unavailable()))
    );
    assert!(emitted(&fx, "queue:drained").is_empty());
}

#[test]
fn at_most_one_running() {
    let mut q = Queue::new();
    q.apply(add(&[1]));
    let fx = q.apply(add(&[2, 3]));
    assert!(starts(&fx).is_empty());
    assert_eq!(q.snapshot().summary.running, 1);
    assert_eq!(q.snapshot().summary.waiting, 2);
}

#[test]
fn t4_3_stop_all_halts_auto_start_until_resume() {
    let mut q = Queue::new();
    q.apply(add(&[1, 2]));
    let fx = q.apply(Input::StopAll);
    assert_eq!(fx[0], Effect::Kill(ItemId(1)));
    assert!(q.snapshot().paused);

    let fx = q.apply(done(1));
    assert!(starts(&fx).is_empty());
    assert!(emitted(&fx, "queue:drained").is_empty());
    assert_eq!(
        states(&q),
        [(1, ItemState::Skipped), (2, ItemState::Waiting)]
    );

    let fx = q.apply(add(&[3]));
    assert!(starts(&fx).is_empty(), "new add keeps paused");
    assert!(q.snapshot().paused);

    let fx = q.apply(Input::Resume);
    assert_eq!(starts(&fx), [2]);
    assert!(!q.snapshot().paused);
    assert_eq!(q.apply(Input::Resume), [], "no-op when not paused");
}

#[test]
fn tool_missing_pauses_queue() {
    let mut q = Queue::new();
    q.apply(add(&[1, 2]));
    let fx = q.apply(failed(1, FailureReason::ToolMissing));
    assert!(starts(&fx).is_empty());
    assert!(q.snapshot().paused);
    assert_eq!(starts(&q.apply(Input::Resume)), [2]);
}

#[test]
fn t4_4_retry_requeues_at_end_with_same_options() {
    let mut q = Queue::new();
    let first = spec(1, 7);
    q.apply(Input::Add(vec![first.clone(), spec(2, 5)]));
    q.apply(failed(1, unavailable()));

    assert!(starts(&q.apply(Input::Retry(ItemId(1)))).is_empty());
    assert_eq!(
        states(&q),
        [(2, ItemState::Running), (1, ItemState::Waiting)]
    );
    let fx = q.apply(done(2));
    assert!(fx.contains(&Effect::Start(first)));

    // 건너뜀도 재시도 가능, 대기·진행·완료는 재시도 불가.
    q.apply(Input::Skip(ItemId(1)));
    q.apply(done(1));
    assert_eq!(starts(&q.apply(Input::Retry(ItemId(1)))), [1]);
    assert_eq!(q.apply(Input::Retry(ItemId(1))), []);
    assert_eq!(q.apply(Input::Retry(ItemId(2))), []);
}

#[test]
fn drained_counts_only_current_run() {
    let mut q = Queue::new();
    q.apply(add(&[1]));
    q.apply(done(1));
    q.apply(add(&[2]));
    let fx = q.apply(failed(2, unavailable()));
    let drained = QueueDrained { done: 0, failed: 1 };
    assert_eq!(
        emitted(&fx, "queue:drained"),
        [Event::QueueDrained(drained)]
    );
}

#[test]
fn f8_no_drained_when_nothing_done_or_failed() {
    let mut q = Queue::new();
    q.apply(add(&[1]));
    q.apply(Input::Skip(ItemId(1)));
    let fx = q.apply(done(1));
    assert!(q.is_idle());
    assert!(emitted(&fx, "queue:drained").is_empty(), "skip only");

    // 생략도 구간 경계: 다음 구간은 그 뒤 끝난 것만 센다.
    q.apply(add(&[2]));
    let fx = q.apply(done(2));
    let drained = QueueDrained { done: 1, failed: 0 };
    assert_eq!(
        emitted(&fx, "queue:drained"),
        [Event::QueueDrained(drained)]
    );
}

#[test]
fn drained_when_last_waiting_removed_while_paused() {
    let mut q = Queue::new();
    q.apply(add(&[1, 2, 3]));
    q.apply(done(1));
    q.apply(Input::StopAll);
    let fx = q.apply(done(2));
    assert!(emitted(&fx, "queue:drained").is_empty(), "3 still waiting");

    let fx = q.apply(Input::Remove(ItemId(3)));
    let drained = QueueDrained { done: 1, failed: 0 };
    assert_eq!(
        emitted(&fx, "queue:drained"),
        [Event::QueueDrained(drained)]
    );
}

#[test]
fn remove_only_waiting_and_clear_done() {
    let mut q = Queue::new();
    q.apply(add(&[1, 2, 3]));
    assert_eq!(q.apply(Input::Remove(ItemId(1))), [], "running");
    let fx = q.apply(Input::Remove(ItemId(3)));
    assert_eq!(emitted(&fx, "queue:changed").len(), 1);
    q.apply(done(1));
    q.apply(failed(2, unavailable()));
    q.apply(Input::ClearDone);
    assert_eq!(
        states(&q),
        [(
            2,
            ItemState::Failed {
                reason: unavailable()
            }
        )]
    );
    assert_eq!(q.apply(Input::ClearDone), []);
}

#[test]
fn title_update_and_stale_exit_ignored() {
    let mut q = Queue::new();
    q.apply(add(&[1]));
    let fx = q.apply(Input::Title {
        id: ItemId(1),
        title: "Song".into(),
    });
    assert_eq!(q.snapshot().items[0].title, "Song");
    assert_eq!(emitted(&fx, "queue:changed").len(), 1);
    assert_eq!(q.apply(done(9)), [], "unknown id");
    q.apply(done(1));
    assert_eq!(q.apply(done(1)), [], "already finished");
}

#[test]
fn drained_counts_survive_clear_done_while_running() {
    let mut q = Queue::new();
    q.apply(add(&[1, 2, 3]));
    q.apply(done(1));
    q.apply(done(2));
    q.apply(Input::ClearDone);
    let fx = q.apply(done(3));
    let drained = QueueDrained { done: 3, failed: 0 };
    assert_eq!(
        emitted(&fx, "queue:drained"),
        [Event::QueueDrained(drained)]
    );
}

#[test]
fn drained_counts_final_state_after_retry_in_same_run() {
    let mut q = Queue::new();
    q.apply(add(&[1, 2]));
    q.apply(failed(1, unavailable()));
    q.apply(Input::Retry(ItemId(1)));
    q.apply(done(2));
    let fx = q.apply(done(1));
    let drained = QueueDrained { done: 2, failed: 0 };
    assert_eq!(
        emitted(&fx, "queue:drained"),
        [Event::QueueDrained(drained)]
    );
}
