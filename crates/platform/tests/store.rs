//! JsonFileStore 실제 파일시스템 검사(T7.2·T9.3 저장 부분, F7·F9·Q3).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use ytd_core::ports::{Loaded, Store, StoreError};
use ytd_platform::store::{JsonFileStore, MAX_FILE_BYTES};

/// 테스트별 빈 임시 폴더. 끝에서 직접 지운다.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ytd-store-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn save_then_load_round_trips() {
    let dir = scratch("roundtrip");
    let store = JsonFileStore::new(&dir);
    let value = json!({"theme": "dark", "maxConcurrent": 2, "list": [1, 2, 3]});
    store.save("settings.json", &value).await.unwrap();
    assert_eq!(
        store.load("settings.json").await.unwrap(),
        Loaded::Value(value)
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn missing_file_is_missing() {
    let dir = scratch("missing");
    let store = JsonFileStore::new(&dir);
    assert_eq!(store.load("history.json").await.unwrap(), Loaded::Missing);
    fs::remove_dir_all(&dir).unwrap();
}

/// T7.2 저장 부분: 손상 기록 → Corrupt + history.json.bak, 원본 제거, 기존 .bak 덮어씀.
#[tokio::test]
async fn corrupt_history_moves_to_bak() {
    let dir = scratch("corrupt-history");
    fs::write(dir.join("history.json"), b"{not json").unwrap();
    fs::write(dir.join("history.json.bak"), b"old backup").unwrap();
    let store = JsonFileStore::new(&dir);
    assert_eq!(store.load("history.json").await.unwrap(), Loaded::Corrupt);
    assert_eq!(entries(&dir), vec!["history.json.bak"]);
    assert_eq!(
        fs::read(dir.join("history.json.bak")).unwrap(),
        b"{not json"
    );
    assert_eq!(store.load("history.json").await.unwrap(), Loaded::Missing);
    fs::remove_dir_all(&dir).unwrap();
}

/// T9.3 저장 부분: 손상 설정 → Corrupt + settings.json.bak.
#[tokio::test]
async fn corrupt_settings_moves_to_bak() {
    let dir = scratch("corrupt-settings");
    fs::write(dir.join("settings.json"), b"").unwrap();
    let store = JsonFileStore::new(&dir);
    assert_eq!(store.load("settings.json").await.unwrap(), Loaded::Corrupt);
    assert_eq!(entries(&dir), vec!["settings.json.bak"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn oversized_file_is_corrupt() {
    let dir = scratch("oversized");
    let file = fs::File::create(dir.join("history.json")).unwrap();
    file.set_len(MAX_FILE_BYTES + 1).unwrap();
    let store = JsonFileStore::new(&dir);
    assert_eq!(store.load("history.json").await.unwrap(), Loaded::Corrupt);
    assert_eq!(entries(&dir), vec!["history.json.bak"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn overwrite_replaces_whole_file_and_leaves_no_temp() {
    let dir = scratch("overwrite");
    let store = JsonFileStore::new(&dir);
    store.save("history.json", &json!([1, 2, 3])).await.unwrap();
    store.save("history.json", &json!([4])).await.unwrap();
    assert_eq!(entries(&dir), vec!["history.json"]);
    assert_eq!(
        store.load("history.json").await.unwrap(),
        Loaded::Value(json!([4]))
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// rename 이 실패하면(대상이 비지 않은 폴더) 기존 내용은 그대로, 임시 파일은 남지 않는다.
#[tokio::test]
async fn failed_save_keeps_target_and_removes_temp() {
    let dir = scratch("failed-save");
    fs::create_dir(dir.join("history.json")).unwrap();
    fs::write(dir.join("history.json").join("keep"), b"x").unwrap();
    let store = JsonFileStore::new(&dir);
    let err = store.save("history.json", &json!([1])).await.unwrap_err();
    assert!(matches!(err, StoreError::Write { .. }), "{err:?}");
    assert_eq!(entries(&dir), vec!["history.json"]);
    assert_eq!(entries(&dir.join("history.json")), vec!["keep"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn save_creates_missing_dir() {
    let dir = scratch("create-dir");
    let nested = dir.join("a").join("b");
    let store = JsonFileStore::new(&nested);
    store.save("tools.json", &json!({})).await.unwrap();
    assert_eq!(entries(&nested), vec!["tools.json"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn path_escaping_names_are_rejected() {
    let dir = scratch("bad-names");
    let store = JsonFileStore::new(dir.join("data"));
    for name in [
        "",
        "../x.json",
        "a/b.json",
        "a\\b.json",
        "..",
        "x..json",
        "nul\0.json",
    ] {
        assert!(
            matches!(
                store.save(name, &json!(1)).await,
                Err(StoreError::Write { .. })
            ),
            "save {name:?}"
        );
        assert!(
            matches!(store.load(name).await, Err(StoreError::Read { .. })),
            "load {name:?}"
        );
    }
    assert_eq!(entries(&dir), Vec::<String>::new());
    fs::remove_dir_all(&dir).unwrap();
}
