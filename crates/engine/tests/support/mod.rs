//! engine 통합 테스트 공용 가짜 포트 6종(baseline.md D2·추가 결정). 테스트 파일에서 `mod support;`.
//! `Fakes::new()` 로 한 벌을 만들고 `ports()` 를 `Engine::start` 에 넘긴 뒤 각 가짜로 대본·실패를 정한다.
// 테스트 파일마다 이 모듈의 일부만 쓴다.
#![allow(dead_code, unused_imports)]

mod clock_sink;
mod fs;
mod http;
mod runner;
mod store;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ytd_core::dto::UnixMillis;
use ytd_core::tools::{Arch, Os, Platform};
use ytd_engine::{Paths, Ports};

pub use clock_sink::{FixedClock, RecordingSink};
pub use fs::{FakeFs, fake_sha256};
pub use http::FakeHttp;
pub use runner::{FakeRunner, Script, TERMINATED};
pub use store::MemStore;

/// `Fakes::new()` 의 시계 시작 시각(2025-11-30T00:00:00Z).
pub const T0: UnixMillis = 1_764_460_800_000;

/// 포트 6종 가짜 한 벌. `FakeHttp` 의 download 는 같은 `fs` 에 파일을 만든다.
pub struct Fakes {
    pub runner: Arc<FakeRunner>,
    pub http: Arc<FakeHttp>,
    pub store: Arc<MemStore>,
    pub fs: Arc<FakeFs>,
    pub clock: Arc<FixedClock>,
    pub sink: Arc<RecordingSink>,
}

impl Fakes {
    pub fn new() -> Self {
        let fs = Arc::new(FakeFs::default());
        Self {
            runner: Arc::default(),
            http: Arc::new(FakeHttp::new(fs.clone())),
            store: Arc::default(),
            fs,
            clock: Arc::new(FixedClock::new(T0)),
            sink: Arc::default(),
        }
    }

    pub fn ports(&self) -> Ports {
        Ports {
            runner: self.runner.clone(),
            http: self.http.clone(),
            store: self.store.clone(),
            fs: self.fs.clone(),
            clock: self.clock.clone(),
            sink: self.sink.clone(),
        }
    }
}

/// 테스트 경로: 앱 데이터 `/app`, 저장 폴더 `/downloads`, macOS arm64.
pub fn paths() -> Paths {
    Paths {
        app_data: PathBuf::from("/app"),
        download_dir: PathBuf::from("/downloads"),
        platform: Platform {
            os: Os::MacOs,
            arch: Arch::Arm64,
        },
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().expect("fake port mutex poisoned")
}

/// 비동기 태스크(액터·작업)가 `cond` 를 참으로 만들 때까지 5ms 간격으로 기다린다. 5초 넘으면 패닉.
pub async fn wait_until(what: &str, cond: impl Fn() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !cond() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {what}"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
