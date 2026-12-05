//! Encoder acceleration through the engine (journal/D-059): a fast spin of
//! the right encoder moves a long numeric setting by more than its detents,
//! a slow one by exactly them, and `ACCEL` at `OFF` never accelerates.

use oc_core::apps::AppId;
use oc_core::apps::supersaw::SupersawApp;
use oc_core::settings::Settings;
use oc_core::testing::{MockEngine, mock_engine};

/// `SUPERSAW` alone, its `NOTE` (85 values) highlighted, at acceleration
/// `strength`.
fn supersaw(strength: u8) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.apply_settings(Settings {
        encoder_acceleration: strength,
        ..Settings::DEFAULT
    });
    engine.select_app(AppId::Supersaw);
    for _ in 0..10 {
        engine.clock().advance(1_000);
        engine.tick();
    }
    engine
}

/// Turns the right encoder up `detents` times, one detent each
/// `interval_millis`; how far `NOTE` moved.
fn spin(engine: &mut MockEngine, detents: usize, interval_millis: u32) -> i32 {
    let before = i32::from(engine.app::<SupersawApp>().note());
    for _ in 0..detents {
        engine.parts_mut().3.turn(1, 1);
        for _ in 0..interval_millis {
            engine.clock().advance(1_000);
            engine.tick();
        }
    }
    i32::from(engine.app::<SupersawApp>().note()) - before
}

#[test]
fn a_fast_spin_moves_a_long_setting_further_than_its_detents() {
    let mut engine = supersaw(2);
    let moved = spin(&mut engine, 10, 15);
    assert!(moved > 10, "{moved}");
    assert!(moved <= 10 * 5, "capped at 85 / 16: {moved}");
}

#[test]
fn a_slow_turn_moves_one_value_a_detent() {
    let mut engine = supersaw(4);
    assert_eq!(spin(&mut engine, 10, 80), 10);
}

#[test]
fn acceleration_off_never_accelerates() {
    let mut engine = supersaw(0);
    assert_eq!(spin(&mut engine, 10, 15), 10);
}

#[test]
fn slowing_down_after_a_spin_is_fine_at_once() {
    let mut engine = supersaw(4);
    assert!(spin(&mut engine, 6, 10) > 6);
    // The next detent comes 80 ms after the last fast one: a fine step.
    for _ in 0..70 {
        engine.clock().advance(1_000);
        engine.tick();
    }
    assert_eq!(spin(&mut engine, 3, 80), 3);
}
