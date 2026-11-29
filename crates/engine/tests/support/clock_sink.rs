//! FixedClock(테스트가 조절하는 시계)·RecordingSink(발행 이벤트 기록).

use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};

use ytd_core::dto::{Event, UnixMillis};
use ytd_core::ports::{Clock, EventSink};

use super::lock;

pub struct FixedClock(AtomicI64);

impl FixedClock {
    pub fn new(now: UnixMillis) -> Self {
        Self(AtomicI64::new(now))
    }

    pub fn set(&self, now: UnixMillis) {
        self.0.store(now, Ordering::SeqCst);
    }

    pub fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> UnixMillis {
        self.0.load(Ordering::SeqCst)
    }
}

/// 발행된 이벤트를 순서대로 모은다.
#[derive(Default)]
pub struct RecordingSink(Mutex<Vec<Event>>);

impl RecordingSink {
    pub fn events(&self) -> Vec<Event> {
        lock(&self.0).clone()
    }

    /// 이벤트 이름(`Event::name`) 순서.
    pub fn names(&self) -> Vec<&'static str> {
        lock(&self.0).iter().map(Event::name).collect()
    }
}

impl EventSink for RecordingSink {
    fn emit(&self, event: Event) {
        lock(&self.0).push(event);
    }
}
