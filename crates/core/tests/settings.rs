use std::path::PathBuf;

use serde_json::json;
use ytd_core::dto::Event;
use ytd_core::format::Format;
use ytd_core::options::SubtitleFormat;
use ytd_core::settings::{Language, Settings, SettingsError, Theme, merge_defaults, validate};

fn defaults() -> Settings {
    Settings::defaults(PathBuf::from("/Users/a/Downloads"))
}

#[test]
fn t9_1_defaults() {
    let json = serde_json::to_value(defaults()).unwrap();
    assert_eq!(
        json,
        json!({
            "saveDir": "/Users/a/Downloads",
            "defaultFormat": "best",
            "subtitles": {"enabled": false, "lang": "ko", "format": "srt"},
            "thumbnail": false,
            "structured": false,
            "maxN": 5,
            "singleOnly": false,
            "language": "ko",
            "theme": "system",
            "notify": true,
            "ytdlpCheckedAt": null
        })
    );
    assert_eq!(validate(&defaults()), Ok(()));
}

#[test]
fn t9_4_max_n_range() {
    let with_max_n = |n| {
        let mut s = defaults();
        s.max_n = n;
        validate(&s)
    };
    let out = Err(SettingsError::OutOfRange { key: "maxN" });
    for n in [0, 1000] {
        assert_eq!(with_max_n(n), out, "{n}");
    }
    for n in [1, 20, 999] {
        assert_eq!(with_max_n(n), Ok(()), "{n}");
    }
}

#[test]
fn t9_4_subtitle_lang_format() {
    let with_lang = |lang: &str| {
        let mut s = defaults();
        s.subtitles.lang = lang.into();
        validate(&s)
    };
    let invalid = Err(SettingsError::Invalid {
        key: "subtitles.lang",
    });
    for bad in ["k", "abcdefghijk", "ko_KR", "ko1", "한국", ""] {
        assert_eq!(with_lang(bad), invalid, "{bad}");
    }
    for good in ["ko", "en-US", "zh-Hant", "abcdefghij"] {
        assert_eq!(with_lang(good), Ok(()), "{good}");
    }
}

#[test]
fn merge_keeps_valid_keys_and_defaults_missing() {
    let v = json!({"schema": 1, "maxN": 20, "theme": "dark", "notify": false, "ytdlpCheckedAt": 1700000000000_i64});
    let s = merge_defaults(&v, defaults());
    assert_eq!(s.max_n, 20);
    assert_eq!(s.theme, Theme::Dark);
    assert!(!s.notify);
    assert_eq!(s.ytdlp_checked_at, Some(1_700_000_000_000));
    assert_eq!(s.save_dir, PathBuf::from("/Users/a/Downloads"));
    assert_eq!(s.language, Language::Ko);
}

#[test]
fn merge_replaces_only_bad_keys() {
    let v = json!({
        "saveDir": "/Volumes/x",
        "defaultFormat": "flac",
        "subtitles": {"enabled": true, "lang": "ko_KR", "format": "vtt"},
        "maxN": 0,
        "language": "fr",
        "theme": "blue",
        "thumbnail": "yes",
        "singleOnly": true
    });
    let mut expected = Settings {
        save_dir: PathBuf::from("/Volumes/x"),
        default_format: Format::Flac,
        single_only: true,
        ..defaults()
    };
    expected.subtitles.enabled = true;
    expected.subtitles.format = SubtitleFormat::Vtt;
    assert_eq!(merge_defaults(&v, defaults()), expected);
}

#[test]
fn merge_round_trips_and_non_object_is_defaults() {
    let mut custom = defaults();
    custom.max_n = 999;
    custom.language = Language::En;
    custom.subtitles.lang = "en-US".into();
    let v = serde_json::to_value(&custom).unwrap();
    assert_eq!(merge_defaults(&v, defaults()), custom);
    for v in [
        json!([1, 2]),
        json!(null),
        json!(3),
        json!({}),
        json!({"subtitles": 1}),
    ] {
        assert_eq!(merge_defaults(&v, defaults()), defaults(), "{v}");
    }
}

#[test]
fn settings_changed_event() {
    let event = Event::SettingsChanged(defaults());
    assert_eq!(event.name(), "settings:changed");
    assert_eq!(
        serde_json::to_value(&event).unwrap(),
        serde_json::to_value(defaults()).unwrap()
    );
}
