//! Engine 공개 API 통합 시나리오(F1·F2·F3·F4·F7·F12·F13) — 가짜 포트 6종으로 시작부터 종료까지.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use support::{Fakes, MemStore, Script, T0, fake_sha256, paths, wait_until};
use ytd_core::dto::{AppUpdate, Event, ItemState, ToolsPhase};
use ytd_core::format::Format;
use ytd_core::ports::{FsErrorKind, HttpError, Loaded, Store, StoreError};
use ytd_core::tools::{ToolSource, ToolSpec, sources};
use ytd_engine::update_check::RELEASES_LATEST_URL;
use ytd_engine::{Engine, Ports};

const NEW_RELEASE: &str = "https://github.com/gloriouslegacy/ytDownloaderMac/releases/tag/v99.0.0";

fn bin(spec: &ToolSpec) -> PathBuf {
    PathBuf::from("/app/bin").join(spec.exe_name)
}

/// 도구 하나를 버전 `2` 로 올리고(리다이렉트·체크섬·파일) 버전 명령 성공 대본을 넣는다.
fn serve_ok(f: &Fakes, spec: &ToolSpec) {
    let bytes = spec.exe_name.as_bytes();
    let location = match spec.source {
        ToolSource::GithubLatest { repo, asset, .. } => {
            format!("https://github.com/{repo}/releases/download/2/{asset}")
        }
        ToolSource::RiedlLatest { os, arch, asset } => {
            format!("https://ffmpeg.martin-riedl.de/download/{os}/{arch}/1795_2/{asset}")
        }
    };
    let r = spec.source.resolve(&location).unwrap();
    f.http.redirect(&spec.source.latest_url(), &location);
    let sums = format!("{}  {}\n", fake_sha256(bytes), spec.source.asset());
    f.http.text(&r.checksum_url, &sums);
    f.http.file(&r.url, bytes);
    f.runner.push(Script::new(0, &["2"]));
}

/// 4개 설치·오늘 확인함 → start 가 아무것도 받지 않고 ready. 저장 폴더 있음.
fn installed(f: &Fakes) {
    for s in sources(paths().platform) {
        f.fs.put_file(&bin(&s), b"old");
    }
    let versions = json!({"ytdlp": "1", "ffmpeg": "1", "ffprobe": "1", "deno": "1"});
    f.store.set("tools.json", Loaded::Value(versions));
    let settings = json!({"schema": 1, "ytdlpCheckedAt": T0});
    f.store.set("settings.json", Loaded::Value(settings));
    f.fs.put_dir(Path::new("/downloads"));
}

fn tools_phase(f: &Fakes) -> Option<ToolsPhase> {
    let pick = |e: &Event| match e {
        Event::ToolsState(s) => Some(s.phase),
        _ => None,
    };
    f.sink.events().iter().rev().find_map(pick)
}

async fn wait_phase(f: &Fakes, phase: ToolsPhase) {
    wait_until("tools phase", || tools_phase(f) == Some(phase)).await;
}

fn saved_history_len(f: &Fakes) -> usize {
    let entries = f.store.get("history.json").map(|v| v["entries"].clone());
    entries
        .and_then(|e| e.as_array().map(Vec::len))
        .unwrap_or(0)
}

fn app_updates(f: &Fakes) -> Vec<AppUpdate> {
    let pick = |e| match e {
        Event::AppUpdate(u) => Some(u),
        _ => None,
    };
    f.sink.events().into_iter().filter_map(pick).collect()
}

#[tokio::test]
async fn start_installs_tools_then_finished_items_are_recorded() {
    let f = Fakes::new();
    f.fs.put_dir(Path::new("/downloads"));
    for s in sources(paths().platform) {
        serve_ok(&f, &s);
    }
    let engine = Engine::start(f.ports(), paths()).await;
    wait_phase(&f, ToolsPhase::Ready).await;
    let checked = || {
        f.store
            .get("settings.json")
            .map(|v| v["ytdlpCheckedAt"].clone())
    };
    wait_until("checked_at saved", || checked() == Some(json!(T0))).await;
    for s in sources(paths().platform) {
        assert!(f.fs.is_executable(&bin(&s)), "{} installed", s.exe_name);
    }
    let calls = f.fs.calls();
    assert!(calls.contains(&("remove_dir_all", PathBuf::from("/app/tmp"))));
    assert!(calls.contains(&("remove_dir_all", PathBuf::from("/app/bin/.staging"))));

    f.runner.push(Script::new(0, &[]));
    f.runner.push(Script::new(0, &[]));
    let text = "https://youtu.be/a\nhello\nhttps://youtu.be/b\nhttps://youtu.be/a";
    let result = engine.enqueue(text, Format::Mp3).await.unwrap();
    assert_eq!(result.added.len(), 2);
    assert_eq!(result.remaining_text, "hello");
    assert_eq!((result.invalid_count, result.duplicate_count), (1, 1));

    wait_until("history saved", || saved_history_len(&f) == 2).await;
    let history = engine.history_list().await;
    let urls: Vec<&str> = history.iter().map(|h| h.url.as_str()).collect();
    assert_eq!(
        urls,
        ["https://youtu.be/b", "https://youtu.be/a"],
        "latest first"
    );
    assert!(history.iter().all(|h| h.ok && h.format == Format::Mp3));
    let boot = engine.bootstrap().await.unwrap();
    assert_eq!(boot.tools.phase, ToolsPhase::Ready);
    assert_eq!(boot.tools.ytdlp_checked_at, Some(T0));
    assert_eq!((boot.history.len(), boot.formats.len()), (2, 7));
    assert_eq!(boot.bin_dir, "/app/bin");
}

#[tokio::test]
async fn enqueue_rejected_while_tools_missing() {
    let f = Fakes::new();
    f.fs.put_dir(Path::new("/downloads"));
    let engine = Engine::start(f.ports(), paths()).await;
    wait_phase(&f, ToolsPhase::Failed).await;

    let err = engine.enqueue("https://youtu.be/a", Format::Best).await;
    assert_eq!(err.unwrap_err().code, "ToolsNotReady");
    assert!(engine.bootstrap().await.unwrap().queue.items.is_empty());
}

#[tokio::test]
async fn enqueue_rejected_when_save_dir_not_writable() {
    let f = Fakes::new();
    installed(&f);
    let downloads = Path::new("/downloads");
    f.fs.fail("check_writable", downloads, FsErrorKind::NotWritable);
    let engine = Engine::start(f.ports(), paths()).await;
    wait_phase(&f, ToolsPhase::Ready).await;

    let err = engine.enqueue("https://youtu.be/a", Format::Best).await;
    let err = err.unwrap_err();
    assert_eq!(err.code, "NotWritable");
    assert_eq!(err.detail.as_deref(), Some("/downloads"));
    assert!(engine.bootstrap().await.unwrap().queue.items.is_empty());
    assert!(f.runner.spawned().is_empty());
}

#[tokio::test]
async fn skipped_item_is_not_recorded() {
    let f = Fakes::new();
    installed(&f);
    let engine = Engine::start(f.ports(), paths()).await;
    wait_phase(&f, ToolsPhase::Ready).await;
    f.runner.push(Script::held(&[]));
    f.runner.push(Script::new(0, &[]));

    let text = "https://youtu.be/skip\nhttps://youtu.be/done";
    let added = engine.enqueue(text, Format::Best).await.unwrap().added;
    wait_until("first spawn", || f.runner.spawned().len() == 1).await;
    engine.skip(added[0]).unwrap();

    wait_until("history saved", || saved_history_len(&f) == 1).await;
    let history = engine.history_list().await;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].url, "https://youtu.be/done");
    let queue = engine.bootstrap().await.unwrap().queue;
    assert_eq!(queue.items[0].state, ItemState::Skipped);
}

#[tokio::test]
async fn history_requeue_enqueues_entry_url_and_format() {
    let f = Fakes::new();
    installed(&f);
    let engine = Engine::start(f.ports(), paths()).await;
    wait_phase(&f, ToolsPhase::Ready).await;
    f.runner.push(Script::new(0, &[]));
    f.runner.push(Script::new(0, &[]));
    let url = "https://youtu.be/a";
    engine.enqueue(url, Format::Mp3).await.unwrap();
    wait_until("history saved", || saved_history_len(&f) == 1).await;
    let id = engine.history_list().await[0].id.clone();

    let added = engine.history_requeue(&id).await.unwrap().added;
    let queue = engine.bootstrap().await.unwrap().queue;
    let item = queue.items.last().unwrap();
    assert_eq!((added, item.url.as_str()), (vec![item.id], url));
    assert_eq!(item.format, Format::Mp3);

    let err = engine.history_requeue("no-such-id").await.unwrap_err();
    assert_eq!(err.code, "NotFound");
}

#[tokio::test]
async fn shutdown_terminates_running_item_and_cleans_up() {
    let f = Fakes::new();
    installed(&f);
    let engine = Engine::start(f.ports(), paths()).await;
    wait_phase(&f, ToolsPhase::Ready).await;
    f.runner.push(Script::held(&[]));
    let id = engine
        .enqueue("https://youtu.be/a", Format::Best)
        .await
        .unwrap()
        .added[0];
    wait_until("spawn", || f.runner.spawned().len() == 1).await;
    assert!(engine.is_running().await.unwrap());

    engine.shutdown().await;

    assert_eq!(f.runner.terminations().len(), 1);
    let calls = f.fs.calls();
    let tmp = PathBuf::from(format!("/app/tmp/{}", id.0));
    assert!(calls.contains(&("remove_dir_all", tmp)));
    let staging = ("remove_dir_all", PathBuf::from("/app/bin/.staging"));
    assert_eq!(calls.last(), Some(&staging));
    assert_eq!(engine.is_running().await.unwrap_err().code, "QueueClosed");
    assert_eq!(saved_history_len(&f), 0, "shutdown skip is not recorded");
}

#[tokio::test]
async fn concurrent_duplicate_enqueue_adds_once() {
    let f = Fakes::new();
    installed(&f);
    let engine = Engine::start(f.ports(), paths()).await;
    wait_phase(&f, ToolsPhase::Ready).await;
    f.runner.push(Script::held(&[]));

    let url = "https://youtu.be/a";
    let (a, b) = tokio::join!(
        engine.enqueue(url, Format::Best),
        engine.enqueue(url, Format::Best)
    );
    let (a, b) = (a.unwrap(), b.unwrap());
    assert_eq!(a.added.len() + b.added.len(), 1);
    assert_eq!(a.duplicate_count + b.duplicate_count, 1);
    assert_eq!(engine.bootstrap().await.unwrap().queue.items.len(), 1);
}

/// history.json 저장만 늦추는 Store — 기록 저장이 진행 중일 때 shutdown 하는 상황을 만든다.
struct SlowHistoryStore(Arc<MemStore>);

#[async_trait]
impl Store for SlowHistoryStore {
    async fn load(&self, name: &str) -> Result<Loaded, StoreError> {
        self.0.load(name).await
    }

    async fn save(&self, name: &str, value: &Value) -> Result<(), StoreError> {
        if name == "history.json" {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        self.0.save(name, value).await
    }
}

#[tokio::test]
async fn shutdown_waits_for_history_save_in_flight() {
    let f = Fakes::new();
    installed(&f);
    let store = Arc::new(SlowHistoryStore(f.store.clone()));
    let engine = Engine::start(Ports { store, ..f.ports() }, paths()).await;
    wait_phase(&f, ToolsPhase::Ready).await;
    f.runner.push(Script::new(0, &[]));
    let url = "https://youtu.be/a";
    engine.enqueue(url, Format::Best).await.unwrap();
    let finished = || {
        let events = f.sink.events();
        events.iter().any(|e| matches!(e, Event::ItemFinished(_)))
    };
    wait_until("item:finished", finished).await;

    engine.shutdown().await;

    assert_eq!(saved_history_len(&f), 1, "saved before shutdown returns");
}

#[tokio::test]
async fn app_update_event_only_from_startup_check() {
    let f = Fakes::new();
    installed(&f);
    f.http.redirect(RELEASES_LATEST_URL, NEW_RELEASE);
    let engine = Engine::start(f.ports(), paths()).await;
    wait_until("app:update", || !app_updates(&f).is_empty()).await;
    let expected = AppUpdate {
        version: "99.0.0".into(),
        url: NEW_RELEASE.into(),
    };
    assert_eq!(app_updates(&f), std::slice::from_ref(&expected));

    let manual = engine.check_app_update(true).await.unwrap();
    assert_eq!(manual, Some(expected));
    assert_eq!(app_updates(&f).len(), 1, "manual check answers, no event");

    let err = HttpError::Timeout {
        url: RELEASES_LATEST_URL.into(),
    };
    f.http.fail(RELEASES_LATEST_URL, err);
    let failed = engine.check_app_update(true).await.unwrap_err();
    assert_eq!(failed.code, "Network");
}
