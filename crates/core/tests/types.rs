use std::collections::BTreeMap;
use std::fmt::Debug;
use std::path::PathBuf;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ytd_core::dto::{
    AppUpdate, Bootstrap, Event, FailureReason, HistoryChanged, ItemId, ItemState, QueueItem,
    QueueSnapshot, QueueSummary, ToolId, ToolsPhase, ToolsState,
};
use ytd_core::format::{Format, FormatKind};
use ytd_core::options::{ItemOptions, SubtitleFormat, SubtitleOptions};
use ytd_core::settings::Settings;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T, expected: Value) {
    let json = serde_json::to_value(value).unwrap();
    assert_eq!(json, expected);
    let back: T = serde_json::from_value(json).unwrap();
    assert_eq!(&back, value);
}

fn options(subs: bool) -> ItemOptions {
    ItemOptions {
        save_dir: PathBuf::from("/Users/a/Downloads"),
        subtitles: SubtitleOptions {
            enabled: subs,
            lang: "ko".into(),
            format: SubtitleFormat::Srt,
        },
        thumbnail: false,
        structured: true,
        max_n: 5,
        single_only: false,
    }
}

#[test]
fn format_has_seven_with_quality_tags_and_kinds() {
    let tags: Vec<_> = Format::ALL.iter().map(|f| f.quality_tag()).collect();
    assert_eq!(
        tags,
        ["best", "1080p", "720p", "480p", "mp3", "audio", "flac"]
    );
    let audio: Vec<_> = Format::ALL
        .into_iter()
        .filter(|f| f.kind() == FormatKind::Audio)
        .collect();
    assert_eq!(audio, [Format::Mp3, Format::AudioOriginal, Format::Flac]);
    assert_eq!(Format::default(), Format::Best);
}

#[test]
fn format_serde_ids() {
    let ids = serde_json::to_value(Format::ALL).unwrap();
    let expected = [
        "best",
        "p1080",
        "p720",
        "p480",
        "mp3",
        "audioOriginal",
        "flac",
    ];
    assert_eq!(ids, json!(expected));
    round_trip(&FormatKind::Audio, json!("audio"));
}

#[test]
fn item_options_round_trip() {
    round_trip(
        &options(true),
        json!({
            "saveDir": "/Users/a/Downloads",
            "subtitles": {"enabled": true, "lang": "ko", "format": "srt"},
            "thumbnail": false,
            "structured": true,
            "maxN": 5,
            "singleOnly": false
        }),
    );
}

#[test]
fn audio_format_fixes_subtitles_off() {
    for f in [Format::Mp3, Format::AudioOriginal, Format::Flac] {
        assert!(!options(true).fixed_for(f).subtitles.enabled, "{f:?}");
    }
    assert!(options(true).fixed_for(Format::P720).subtitles.enabled);
    assert_eq!(options(true).fixed_for(Format::Mp3).subtitles.lang, "ko");
}

#[test]
fn failure_reason_codes_round_trip() {
    round_trip(
        &FailureReason::Unavailable {
            raw: "Private video".into(),
        },
        json!({"code": "Unavailable", "raw": "Private video"}),
    );
    let login = FailureReason::LoginRequired;
    round_trip(&login, json!({"code": "LoginRequired"}));
    round_trip(
        &FailureReason::Partial {
            failed: 2,
            total: 5,
        },
        json!({"code": "Partial", "failed": 2, "total": 5}),
    );
}

#[test]
fn queue_snapshot_round_trip() {
    let item = |id, state| QueueItem {
        id: ItemId(id),
        url: "https://youtu.be/abc".into(),
        title: "https://youtu.be/abc".into(),
        format: Format::P1080,
        state,
    };
    let snapshot = QueueSnapshot {
        items: vec![
            item(1, ItemState::Waiting),
            item(
                2,
                ItemState::Done {
                    already_exists: true,
                },
            ),
            item(
                3,
                ItemState::Failed {
                    reason: FailureReason::NoSpace,
                },
            ),
        ],
        paused: false,
        summary: QueueSummary {
            waiting: 1,
            running: 0,
            failed: 1,
        },
    };
    let url = "https://youtu.be/abc";
    let base = json!({"url": url, "title": url, "format": "p1080"});
    let with = |extra: Value| {
        let mut v = base.clone();
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        v
    };
    round_trip(
        &snapshot,
        json!({
            "items": [
                with(json!({"id": 1, "state": "waiting"})),
                with(json!({"id": 2, "state": "done", "alreadyExists": true})),
                with(json!({"id": 3, "state": "failed", "reason": {"code": "NoSpace"}})),
            ],
            "paused": false,
            "summary": {"waiting": 1, "running": 0, "failed": 1}
        }),
    );
}

#[test]
fn tools_state_round_trip() {
    let state = ToolsState {
        phase: ToolsPhase::Installing,
        progress: BTreeMap::from([(ToolId::YtDlp, 50.0)]),
        error: None,
        versions: BTreeMap::from([(ToolId::Deno, "v2.9.8".to_string())]),
        ytdlp_checked_at: Some(1_700_000_000_000),
    };
    round_trip(
        &state,
        json!({
            "phase": "installing",
            "progress": {"ytdlp": 50.0},
            "versions": {"deno": "v2.9.8"},
            "ytdlpCheckedAt": 1_700_000_000_000_i64
        }),
    );
}

#[test]
fn bootstrap_serializes_bin_dir() {
    let boot = Bootstrap {
        settings: Settings::defaults(PathBuf::from("/downloads")),
        formats: vec![],
        tools: ToolsState {
            phase: ToolsPhase::Ready,
            progress: BTreeMap::new(),
            error: None,
            versions: BTreeMap::new(),
            ytdlp_checked_at: None,
        },
        queue: QueueSnapshot {
            items: vec![],
            paused: false,
            summary: QueueSummary::default(),
        },
        history: vec![],
        app_version: "0.1.0".into(),
        bin_dir: "/app/bin".into(),
    };
    let json = serde_json::to_value(&boot).unwrap();
    assert_eq!(json["binDir"], "/app/bin");
    let back: Bootstrap = serde_json::from_value(json).unwrap();
    assert_eq!(back, boot);
}

#[test]
fn event_name_and_payload() {
    let event = Event::AppUpdate(AppUpdate {
        version: "0.2.0".into(),
        url: "https://example.invalid/r".into(),
    });
    assert_eq!(event.name(), "app:update");
    assert_eq!(
        serde_json::to_value(&event).unwrap(),
        json!({"version": "0.2.0", "url": "https://example.invalid/r"})
    );
}

#[test]
fn history_changed_event_name_and_payload() {
    let event = Event::HistoryChanged(HistoryChanged {
        entries: vec![],
        save_failed: true,
    });
    assert_eq!(event.name(), "history:changed");
    assert_eq!(
        serde_json::to_value(&event).unwrap(),
        json!({"entries": [], "saveFailed": true})
    );
}
