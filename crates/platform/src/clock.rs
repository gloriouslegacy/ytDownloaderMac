//! SystemClock: 실제 시계로 `core::ports::Clock` 구현(F2 마지막 확인 시각).

use std::time::{SystemTime, UNIX_EPOCH};

use ytd_core::dto::UnixMillis;
use ytd_core::ports::Clock;

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    /// 1970 이전으로 맞춰진 시계는 음수 밀리초로 돌려준다(UnixMillis 는 i64).
    fn now(&self) -> UnixMillis {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(e) => -(e.duration().as_millis() as i64),
        }
    }
}
