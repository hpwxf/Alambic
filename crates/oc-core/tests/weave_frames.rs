//! `WEAVE`'s frames through the engine: a layout to redo is laid out a
//! voice a tick before the frame is drawn, the frame waiting for it at most
//! [`MAX_PREPARE_TICKS`] (journal/D-071, D-new-weave).

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::AppId;
use oc_core::apps::param::ParamValue;
use oc_core::apps::weave::Setting;
use oc_core::engine::MAX_PREPARE_TICKS;
use oc_core::screensaver;
use oc_core::testing::{MockEngine, mock_engine};

/// Ticks between two frames.
const INTERVAL: u32 = 20;

/// `WEAVE` in front, a frame due every [`INTERVAL`] ticks.
fn weave() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Weave);
    engine.set_render_interval(INTERVAL);
    engine
}

/// Sets `WEAVE`'s `setting` to `value`.
fn set(engine: &mut MockEngine, setting: Setting, value: ParamValue) {
    let index = Setting::ALL.iter().position(|&each| each == setting);
    let app = engine.apps_mut().at_mut(0).unwrap();
    app.set(index.unwrap(), value).unwrap();
}

/// The ticks, from 1, on which a frame was drawn among the next `ticks`,
/// `between` run before each.
fn frames(
    engine: &mut MockEngine,
    ticks: u32,
    mut between: impl FnMut(&mut MockEngine, u32),
) -> Vec<u32> {
    (1..=ticks)
        .filter(|&tick| {
            between(engine, tick);
            engine.clock().advance(1_000);
            engine.tick().rendered
        })
        .collect()
}

#[test]
fn a_layout_to_redo_is_laid_out_a_voice_a_tick_before_its_frame() {
    let mut engine = weave();
    // Its first frame lays the four voices out first, a tick each; the
    // next ones, nothing changed, come on time.
    let drawn = frames(&mut engine, 3 * INTERVAL + 4, |_, _| {});
    assert_eq!(drawn, [INTERVAL + 4, 2 * INTERVAL + 4, 3 * INTERVAL + 4]);
}

#[test]
fn a_layout_that_never_settles_delays_its_frame_a_bounded_time() {
    let mut engine = weave();
    // What the layout is drawn from changes on every tick: the frame is
    // drawn anyway, after the longest wait.
    let drawn = frames(&mut engine, INTERVAL + MAX_PREPARE_TICKS, |engine, tick| {
        let variation = if tick % 2 == 0 { 80 } else { 81 };
        set(engine, Setting::Variation, ParamValue::Number(variation));
    });
    assert_eq!(drawn, [INTERVAL + MAX_PREPARE_TICKS]);
}

#[test]
fn an_applet_with_nothing_to_prepare_is_drawn_on_time() {
    let mut engine = mock_engine(0);
    engine.set_render_interval(INTERVAL);
    let drawn = frames(&mut engine, 2 * INTERVAL, |_, _| {});
    assert_eq!(drawn, [INTERVAL, 2 * INTERVAL]);
}

#[test]
fn a_screensaver_started_mid_preparation_keeps_its_load_rule() {
    let mut engine = weave();
    // The frame due, its layout being prepared.
    let drawn = frames(&mut engine, INTERVAL + 2, |_, _| {});
    assert!(drawn.is_empty(), "{drawn:?}");
    // The screensaver comes in then, on ticks already half used: its
    // steps are put off as on any other loaded tick (journal/D-070), the
    // preparation left behind with the applet's screen.
    engine.start_screensaver_from_host().unwrap();
    engine.clock().set_read_cost(500);
    for _ in 0..3 {
        engine.clock().advance(1_000);
        assert!(!engine.tick().rendered);
    }
    // The load gone, its first frame takes all its steps: none was done
    // on a loaded tick, its preparation (step 0) included.
    engine.clock().set_read_cost(0);
    let ticks = (1..=2 * u32::from(screensaver::STEPS))
        .find(|_| {
            engine.clock().advance(1_000);
            engine.tick().rendered
        })
        .unwrap();
    assert_eq!(ticks, u32::from(screensaver::STEPS));
}
