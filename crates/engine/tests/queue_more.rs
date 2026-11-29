//! 큐 액터 + 항목 실행 추가 케이스(F4·F5·F13) — Partial 의 N 기준, 작업 태스크 패닉 복구.
//! tests/queue.rs 가 350줄 한도라 여기 둔다.

mod support;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use support::{Fakes, Script, paths, wait_until};
use ytd_core::dto::{Event, FailureReason, ItemId};
use ytd_core::format::Format;
use ytd_core::options::{ItemOptions, SubtitleFormat, SubtitleOptions};
use ytd_core::queue::ItemSpec;
use ytd_engine::queue_runner::{FinishedHook, FinishedRecord, QueueHandle, spawn_queue};

struct NoHook;

impl FinishedHook for NoHook {
    fn on_finished(&self, _record: FinishedRecord) {}
}

fn start() -> (Fakes, QueueHandle) {
    let fakes = Fakes::new();
    let q = spawn_queue(&fakes.ports(), &paths(), Arc::new(NoHook));
    (fakes, q)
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

/// 발행된 `item:finished` 사유(완료면 None)를 `n` 개 모일 때까지 기다려 돌려준다.
async fn reasons(fakes: &Fakes, n: usize) -> Vec<Option<FailureReason>> {
    let collect = || -> Vec<Option<FailureReason>> {
        let pick = |e| match e {
            Event::ItemFinished(f) => Some(f.reason),
            _ => None,
        };
        fakes.sink.events().into_iter().filter_map(pick).collect()
    };
    wait_until("item:finished", || collect().len() >= n).await;
    collect()
}

#[tokio::test]
async fn t4_5_partial_total_from_n_entries() {
    let (fakes, q) = start();
    // 2개 중 두 번째는 추출 단계에서 실패해 마커가 안 찍힌다 → N 은 마커 수(1)가 아닌 n_entries(2).
    let lines = ["[ytd-item] 1/2 Mix\tA", "ERROR: Video unavailable"];
    fakes.runner.push(Script::new(1, &lines));
    q.add(vec![spec(1)]).unwrap();

    let partial = FailureReason::Partial {
        failed: 1,
        total: 2,
    };
    assert_eq!(reasons(&fakes, 1).await, [Some(partial)]);
}

#[tokio::test]
async fn t4_5_partial_total_capped_by_max_n() {
    let (fakes, q) = start();
    // n_entries 는 `--playlist-items 1:5` 로 자르기 전 채널 전체 수(300) → N 은 max_n(5) 로 제한.
    let lines = ["[ytd-item] 1/300 Channel\tA", "ERROR: Video unavailable"];
    fakes.runner.push(Script::new(1, &lines));
    q.add(vec![spec(1)]).unwrap();

    let partial = FailureReason::Partial {
        failed: 1,
        total: 5,
    };
    assert_eq!(reasons(&fakes, 1).await, [Some(partial)]);
}

#[tokio::test]
async fn t4_2_task_panic_fails_item_and_starts_next() {
    let (fakes, q) = start();
    fakes.runner.push(Script::panicking());
    fakes.runner.push(Script::new(0, &[]));
    q.add(vec![spec(1), spec(2)]).unwrap();

    let internal = FailureReason::Raw {
        text: "internal error".into(),
    };
    assert_eq!(reasons(&fakes, 2).await, [Some(internal), None]);
    let tmp = PathBuf::from("/app/tmp/1");
    assert!(fakes.fs.calls().contains(&("remove_dir_all", tmp)));
    assert!(q.is_idle().await.unwrap());
}

#[tokio::test]
async fn t13_panic_after_spawn_terminates_process() {
    let (fakes, q) = start();
    let script = Script {
        wait_panic: true,
        ..Script::held(&[])
    };
    fakes.runner.push(script);
    q.add(vec![spec(1)]).unwrap();

    let internal = FailureReason::Raw {
        text: "internal error".into(),
    };
    assert_eq!(reasons(&fakes, 1).await, [Some(internal)]);
    wait_until("terminate", || !fakes.runner.terminations().is_empty()).await;
    assert_eq!(fakes.runner.terminations(), [Duration::from_secs(3)]);
}
