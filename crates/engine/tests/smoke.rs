//! Engine 조립 확인(로드맵 3단계 골격).

mod support;

use support::{Fakes, T0, paths};
use ytd_engine::Engine;

#[tokio::test]
async fn engine_start_keeps_injected_paths_and_ports() {
    let fakes = Fakes::new();
    let engine = Engine::start(fakes.ports(), paths()).await;

    assert_eq!(engine.paths(), &paths());
    fakes.clock.advance(1);
    assert_eq!(engine.ports().clock.now(), T0 + 1);
}
