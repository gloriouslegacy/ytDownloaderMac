//! history_service (F7): T7.2 손상 파일·T7.3 삭제가 파일을 안 지움·reveal 경로 확인·저장.

mod support;

use std::path::{Path, PathBuf};

use serde_json::json;
use ytd_core::dto::{Event, HistoryChanged};
use ytd_core::format::Format;
use ytd_core::history::HistoryEntry;
use ytd_core::ports::{Loaded, Store};
use ytd_engine::history_service::{FILE, HistoryError, HistoryService};

use support::{Fakes, T0};

async fn add(svc: &HistoryService, path: &str) -> HistoryEntry {
    svc.add(
        "Lo-fi Mix".into(),
        "https://youtu.be/abc".into(),
        Format::P1080,
        true,
        PathBuf::from(path),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn t7_2_corrupt_file_starts_empty_with_bak() {
    let fakes = Fakes::new();
    fakes.store.set(FILE, Loaded::Corrupt);

    let svc = HistoryService::load(&fakes.ports()).await;

    assert!(svc.list().await.is_empty());
    let bak = fakes.store.load("history.json.bak").await.unwrap();
    assert_eq!(bak, Loaded::Corrupt);
}

#[tokio::test]
async fn missing_file_starts_empty() {
    let fakes = Fakes::new();
    let svc = HistoryService::load(&fakes.ports()).await;
    assert!(svc.list().await.is_empty());
}

#[tokio::test]
async fn t7_3_remove_and_clear_do_not_touch_files() {
    let fakes = Fakes::new();
    let file = Path::new("/downloads/Lo-fi Mix [1080p].mp4");
    fakes.fs.put_file(file, b"video");
    let svc = HistoryService::load(&fakes.ports()).await;
    let first = add(&svc, "/downloads/Lo-fi Mix [1080p].mp4").await;
    add(&svc, "/downloads/Lo-fi Mix [1080p].mp4").await;

    svc.remove(&first.id).await.unwrap();
    assert_eq!(svc.list().await.len(), 1);
    svc.clear().await.unwrap();

    assert!(svc.list().await.is_empty());
    assert_eq!(fakes.store.get(FILE).unwrap()["entries"], json!([]));
    assert_eq!(fakes.fs.read(file), Some(b"video".to_vec()));
    assert!(fakes.fs.calls().is_empty(), "no Fs call on remove/clear");
}

#[tokio::test]
async fn add_puts_newest_first_and_survives_reload() {
    let fakes = Fakes::new();
    let svc = HistoryService::load(&fakes.ports()).await;

    let a = add(&svc, "/downloads/a.mp4").await;
    let b = add(&svc, "/downloads/b.mp4").await;

    assert_eq!(a.id, format!("{T0}-0"));
    assert_eq!(b.id, format!("{T0}-1"));
    assert_eq!(a.finished_at, T0);
    let file = fakes.store.get(FILE).unwrap();
    assert_eq!(file["schema"], 1);
    let reloaded = HistoryService::load(&fakes.ports()).await.list().await;
    assert_eq!(reloaded, vec![b, a]);
}

#[tokio::test]
async fn remove_unknown_id_is_not_found() {
    let fakes = Fakes::new();
    let svc = HistoryService::load(&fakes.ports()).await;
    let err = svc.remove("nope").await.unwrap_err();
    assert!(matches!(err, HistoryError::NotFound { .. }));
}

#[tokio::test]
async fn reveal_target_returns_existing_path() {
    let fakes = Fakes::new();
    fakes.fs.put_dir(Path::new("/downloads/playlist"));
    let svc = HistoryService::load(&fakes.ports()).await;
    let e = add(&svc, "/downloads/playlist").await;

    let target = svc.reveal_target(&e.id).await.unwrap();
    assert_eq!(target, PathBuf::from("/downloads/playlist"));
}

#[tokio::test]
async fn reveal_target_of_moved_file_is_not_found() {
    let fakes = Fakes::new();
    let svc = HistoryService::load(&fakes.ports()).await;
    let e = add(&svc, "/downloads/moved.mp4").await;

    let err = svc.reveal_target(&e.id).await.unwrap_err();

    assert_eq!(err.to_dto().code, "NotFound");
    assert!(matches!(err, HistoryError::FileMissing { .. }));
}

#[tokio::test]
async fn save_failure_returns_error_and_keeps_memory() {
    let fakes = Fakes::new();
    fakes.store.fail_save(FILE);
    let svc = HistoryService::load(&fakes.ports()).await;

    let (title, url, path) = ("t".into(), "u".into(), PathBuf::from("/x"));
    let err = svc
        .add(title, url, Format::Mp3, false, path)
        .await
        .unwrap_err();

    assert!(matches!(err, HistoryError::Save(_)));
    assert_eq!(svc.list().await.len(), 1);
    let changed = HistoryChanged {
        entries: svc.list().await,
        save_failed: true,
    };
    assert_eq!(fakes.sink.events(), vec![Event::HistoryChanged(changed)]);
}

#[tokio::test]
async fn add_remove_clear_emit_history_changed() {
    let fakes = Fakes::new();
    let svc = HistoryService::load(&fakes.ports()).await;
    let a = add(&svc, "/downloads/a.mp4").await;
    let b = add(&svc, "/downloads/b.mp4").await;
    svc.remove(&a.id).await.unwrap();
    let _ = svc.remove("nope").await;
    svc.clear().await.unwrap();

    let lists = vec![vec![a.clone()], vec![b.clone(), a], vec![b], vec![]];
    let expected: Vec<Event> = lists
        .into_iter()
        .map(|entries| {
            Event::HistoryChanged(HistoryChanged {
                entries,
                save_failed: false,
            })
        })
        .collect();
    assert_eq!(fakes.sink.events(), expected, "no event for unknown id");
}

#[tokio::test]
async fn unreadable_entries_are_dropped_on_load() {
    let fakes = Fakes::new();
    let svc = HistoryService::load(&fakes.ports()).await;
    let good = add(&svc, "/downloads/a.mp4").await;
    let mut file = fakes.store.get(FILE).unwrap();
    let entries = file["entries"].as_array_mut().unwrap();
    entries.push(json!({"id": 1}));
    fakes.store.set(FILE, Loaded::Value(file));

    let reloaded = HistoryService::load(&fakes.ports()).await.list().await;

    assert_eq!(reloaded, vec![good]);
}
