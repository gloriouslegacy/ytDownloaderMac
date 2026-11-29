//! settings_service (F9): T9.2 왕복 저장·T9.3 손상 파일·거부 코드·저장 폴더 쓰기 검사.

mod support;

use std::path::{Path, PathBuf};

use serde_json::json;
use ytd_core::dto::Event;
use ytd_core::ports::{FsErrorKind, Loaded, Store};
use ytd_core::settings::{Settings, Theme};
use ytd_engine::settings_service::{FILE, SettingsService, SettingsUpdateError};

use support::{Fakes, paths};

fn defaults() -> Settings {
    Settings::defaults(PathBuf::from("/downloads"))
}

fn rejected(e: SettingsUpdateError) -> (&'static str, String) {
    match e {
        SettingsUpdateError::Rejected { code, key } => (code, key),
        other => panic!("expected Rejected, got {other:?}"),
    }
}

#[tokio::test]
async fn t9_2_update_saves_and_survives_reload() {
    let fakes = Fakes::new();
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    let saved = svc
        .update(&json!({"maxN": 20, "theme": "dark", "subtitles": {"lang": "en"}}))
        .await
        .unwrap();

    assert_eq!(saved.max_n, 20);
    assert_eq!(saved.theme, Theme::Dark);
    assert_eq!(saved.subtitles.lang, "en");
    assert!(
        !saved.subtitles.enabled,
        "nested patch keeps other subtitle keys"
    );
    let file = fakes.store.get(FILE).unwrap();
    assert_eq!(file["schema"], 1);
    assert_eq!(file["maxN"], 20);
    assert_eq!(
        fakes.sink.events(),
        vec![Event::SettingsChanged(saved.clone())]
    );

    let reloaded = SettingsService::load(&fakes.ports(), &paths()).await;
    assert_eq!(reloaded.get().await, saved);
}

#[tokio::test]
async fn t9_3_corrupt_file_starts_with_defaults_and_bak() {
    let fakes = Fakes::new();
    fakes.store.set(FILE, Loaded::Corrupt);

    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    assert_eq!(svc.get().await, defaults());
    let bak = fakes.store.load("settings.json.bak").await.unwrap();
    assert_eq!(bak, Loaded::Corrupt);
}

#[tokio::test]
async fn missing_file_starts_with_defaults_using_download_dir() {
    let fakes = Fakes::new();
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;
    assert_eq!(svc.get().await, defaults());
}

#[tokio::test]
async fn bad_key_falls_back_alone_and_others_kept() {
    let fakes = Fakes::new();
    fakes.store.set(
        FILE,
        Loaded::Value(json!({"schema": 1, "theme": "blue", "maxN": 20})),
    );

    let svc = SettingsService::load(&fakes.ports(), &paths()).await;
    let got = svc.get().await;

    assert_eq!(got.theme, Theme::System);
    assert_eq!(got.max_n, 20);
}

#[tokio::test]
async fn out_of_range_is_rejected_without_saving() {
    let fakes = Fakes::new();
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    let err = svc.update(&json!({"maxN": 0})).await.unwrap_err();

    assert_eq!(err.to_dto().code, "OutOfRange");
    assert_eq!(rejected(err), ("OutOfRange", "maxN".into()));
    assert_eq!(svc.get().await, defaults());
    assert!(fakes.store.get(FILE).is_none());
    assert!(fakes.sink.events().is_empty());
}

#[tokio::test]
async fn max_n_outside_u16_or_null_is_out_of_range() {
    let fakes = Fakes::new();
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    for bad in [json!(-1), json!(70000), json!(null)] {
        let err = svc.update(&json!({ "maxN": bad })).await.unwrap_err();
        assert_eq!(rejected(err), ("OutOfRange", "maxN".into()), "{bad}");
    }
    let err = svc.update(&json!({"maxN": "5"})).await.unwrap_err();
    assert_eq!(rejected(err), ("Invalid", "maxN".into()));
    assert!(fakes.store.get(FILE).is_none());
}

#[tokio::test]
async fn wrong_type_is_rejected_as_invalid_with_key() {
    let fakes = Fakes::new();
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    let patch = json!({"notify": false, "theme": "blue"});
    let err = svc.update(&patch).await.unwrap_err();

    assert_eq!(rejected(err), ("Invalid", "theme".into()));
    assert!(svc.get().await.notify, "rejected patch changes nothing");
}

#[tokio::test]
async fn unwritable_save_dir_is_rejected() {
    let fakes = Fakes::new();
    let dir = Path::new("/locked");
    fakes.fs.put_dir(dir);
    let fs = &fakes.fs;
    fs.fail("check_writable", dir, FsErrorKind::NotWritable);
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    let patch = json!({"saveDir": "/locked"});
    let dto = svc.update(&patch).await.unwrap_err().to_dto();

    assert_eq!(dto.code, "NotWritable");
    assert_eq!(dto.detail.as_deref(), Some("saveDir"));
    assert_eq!(svc.get().await.save_dir, PathBuf::from("/downloads"));
}

#[tokio::test]
async fn writable_save_dir_is_checked_then_saved() {
    let fakes = Fakes::new();
    fakes.fs.put_dir(Path::new("/music"));
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    let saved = svc.update(&json!({"saveDir": "/music"})).await.unwrap();

    assert_eq!(saved.save_dir, PathBuf::from("/music"));
    let checked = ("check_writable", PathBuf::from("/music"));
    assert!(fakes.fs.calls().contains(&checked));
}

#[tokio::test]
async fn save_failure_keeps_previous_settings_and_emits_nothing() {
    let fakes = Fakes::new();
    fakes.store.fail_save(FILE);
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    let err = svc.update(&json!({"maxN": 20})).await.unwrap_err();

    assert!(matches!(err, SettingsUpdateError::Save(_)));
    assert_eq!(svc.get().await.max_n, 5);
    assert!(fakes.sink.events().is_empty());
}

#[tokio::test]
async fn ytdlp_checked_at_is_saved() {
    let fakes = Fakes::new();
    let svc = SettingsService::load(&fakes.ports(), &paths()).await;

    let saved = svc.set_ytdlp_checked_at(support::T0).await.unwrap();

    assert_eq!(saved.ytdlp_checked_at, Some(support::T0));
    let file = fakes.store.get(FILE).unwrap();
    assert_eq!(file["ytdlpCheckedAt"], support::T0);
}
