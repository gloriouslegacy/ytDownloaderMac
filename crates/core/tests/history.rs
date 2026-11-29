use std::path::PathBuf;

use serde_json::json;
use ytd_core::format::Format;
use ytd_core::history::{HistoryEntry, MAX_ENTRIES, push};

fn entry(n: i64) -> HistoryEntry {
    HistoryEntry {
        id: format!("{n}-0"),
        title: format!("t{n}"),
        url: format!("https://youtu.be/{n}"),
        format: Format::Mp3,
        finished_at: n,
        ok: n % 2 == 0,
        path: PathBuf::from(format!("/d/{n}.mp3")),
    }
}

#[test]
fn t7_1_cap_500_drops_oldest() {
    let mut entries = Vec::new();
    for n in 1..=500 {
        push(&mut entries, entry(n));
    }
    assert_eq!(entries.len(), MAX_ENTRIES);
    assert_eq!(entries.last().unwrap().finished_at, 1);

    push(&mut entries, entry(501));
    assert_eq!(entries.len(), 500);
    assert_eq!(entries[0].finished_at, 501);
    assert_eq!(entries.last().unwrap().finished_at, 2);
}

#[test]
fn push_puts_newest_first() {
    let mut entries = vec![entry(1)];
    push(&mut entries, entry(2));
    let order: Vec<_> = entries.iter().map(|e| e.finished_at).collect();
    assert_eq!(order, [2, 1]);
}

#[test]
fn entry_serde_camel_case() {
    assert_eq!(
        serde_json::to_value(entry(2)).unwrap(),
        json!({
            "id": "2-0",
            "title": "t2",
            "url": "https://youtu.be/2",
            "format": "mp3",
            "finishedAt": 2,
            "ok": true,
            "path": "/d/2.mp3"
        })
    );
}
