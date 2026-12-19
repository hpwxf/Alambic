//! The `SUPERSAW` applet's inputs on the mock engine (journal/D-037, revision
//! of 2026-11-18): each setting but `STEREO` takes the input its submenu
//! assigns, and an input nobody assigned moves nothing.

use oc_core::apps::AppId;
use oc_core::apps::supersaw::SupersawApp;
use oc_core::apps::supersaw::dsp::FULL;
use oc_core::apps::supersaw::{DEFAULT_AMOUNT, DEFAULT_LEVEL_MV, Setting};
use oc_core::modulation::{AssignLine, Effect};
use oc_core::platform::{Button, CvChannel};
use oc_core::testing::{MockEngine, adc_reading, mock_engine_at_boot};

/// An engine running `SUPERSAW`, past the splash.
fn supersaw() -> MockEngine {
    let mut engine = mock_engine_at_boot(0);
    engine.select_app(AppId::Supersaw);
    engine.skip_splash();
    engine
}

/// One tick.
fn step(engine: &mut MockEngine) {
    engine.clock().advance(1_000);
    engine.tick();
}

/// Turns encoder `index` by `detents`, one tick.
fn turn(engine: &mut MockEngine, index: usize, detents: i8) {
    engine.parts_mut().3.turn(index, detents);
    step(engine);
}

/// Picks `setting` with the left encoder.
fn select(engine: &mut MockEngine, setting: Setting) {
    let position = |setting| Setting::ALL.iter().position(|&s| s == setting);
    while engine.app::<SupersawApp>().selected() != setting {
        let towards = if position(engine.app::<SupersawApp>().selected()) < position(setting) {
            1
        } else {
            -1
        };
        turn(engine, 0, towards);
    }
}

/// Clicks the right encoder, whose switch opens the input submenu.
fn click(engine: &mut MockEngine) {
    press(engine, Button::RightEncoder);
}

/// Clicks the left encoder, whose switch closes the input submenu.
fn close(engine: &mut MockEngine) {
    press(engine, Button::LeftEncoder);
}

/// Presses `button` and releases it.
fn press(engine: &mut MockEngine, button: Button) {
    for down in [true, true, true, true, false, false, false, false] {
        engine.parts_mut().3.hold(button, down);
        step(engine);
    }
}

/// In the open submenu, picks `line` and turns it by `detents`.
fn turn_line(engine: &mut MockEngine, line: AssignLine, detents: i8) {
    while engine.app::<SupersawApp>().assigning() != Some(line) {
        turn(engine, 0, 1);
    }
    turn(engine, 1, detents);
}

/// Assigns input `cv` (0 for none, 1 to 4) to `setting` with `effect`, from
/// what it takes now, through the submenu.
fn assign(engine: &mut MockEngine, setting: Setting, cv: i8, effect: Effect) {
    select(engine, setting);
    click(engine);
    assert_eq!(
        engine.app::<SupersawApp>().assigning(),
        Some(AssignLine::Input)
    );
    // Down to none, then up to the input wanted.
    turn_line(engine, AssignLine::Input, -4);
    turn_line(engine, AssignLine::Input, cv);
    // From the first, whatever it was before: SET, ADD, MUL.
    let picked = match effect {
        Effect::Set => 0,
        Effect::Add => 1,
        Effect::Mul => 2,
    };
    turn_line(engine, AssignLine::Effect, -2);
    turn_line(engine, AssignLine::Effect, picked);
    close(engine);
    assert_eq!(engine.app::<SupersawApp>().assigning(), None);
}

/// A few millivolts either side of 0 V, as an unplugged input reads on the
/// module.
const NOISE_MV: [i32; 6] = [7, -12, -22, 12, -17, 2];

#[test]
fn an_input_nobody_assigned_moves_nothing() {
    let mut engine = supersaw();
    select(&mut engine, Setting::Detune);
    turn(&mut engine, 1, 60);
    for millivolts in NOISE_MV {
        for channel in CvChannel::ALL {
            engine.parts_mut().0.patch(channel, millivolts);
        }
        step(&mut engine);
        let played = engine.params().as_supersaw().unwrap().saw;
        assert_eq!(played.frequency, 110_000, "{millivolts} mV");
        assert_eq!(played.detune, FULL, "{millivolts} mV");
        assert_eq!(played.mix, DEFAULT_AMOUNT, "{millivolts} mV");
        assert_eq!(played.amplitude, DEFAULT_LEVEL_MV, "{millivolts} mV");
    }
}

#[test]
fn the_note_takes_cv1_at_one_volt_per_octave_until_it_is_removed() {
    let mut engine = supersaw();
    assign(&mut engine, Setting::Note, 1, Effect::Add);
    engine.parts_mut().0.patch(CvChannel::One, 1_000);
    step(&mut engine);
    let octave_up = engine.params().as_supersaw().unwrap().saw.frequency;
    assign(&mut engine, Setting::Note, 0, Effect::Add);
    assert!(
        engine
            .app::<SupersawApp>()
            .assign(Setting::Note, &engine.assigned::<SupersawApp>())
            .unwrap()
            .input
            .is_none()
    );
    step(&mut engine);
    let alone = engine.params().as_supersaw().unwrap().saw.frequency;
    assert_eq!(alone, 110_000, "A2, CV1 ignored");
    // The input as the converter reads it, a few hertz from 220.
    assert!(octave_up.abs_diff(220_000) < 1_000, "{octave_up}");
}

#[test]
fn an_input_assigned_to_the_detune_adds_twenty_percent_a_volt() {
    let mut engine = supersaw();
    assign(&mut engine, Setting::Detune, 2, Effect::Add);
    engine.parts_mut().0.patch(CvChannel::Two, 1_000);
    step(&mut engine);
    let reading = adc_reading(1_000);
    let expected = i32::from(DEFAULT_AMOUNT) + reading / 5;
    assert_eq!(
        i32::from(engine.params().as_supersaw().unwrap().saw.detune),
        expected
    );
    assert_eq!(
        engine.app::<SupersawApp>().detune(),
        DEFAULT_AMOUNT,
        "the panel keeps its value"
    );
}

#[test]
fn an_envelope_multiplying_the_level_makes_a_vca() {
    let mut engine = supersaw();
    assign(&mut engine, Setting::Level, 4, Effect::Mul);
    // The inputs read up to about 6.7 V: an envelope peaks at 5 V.
    for (envelope, level) in [
        (0, 0),
        (2_500, DEFAULT_LEVEL_MV / 2),
        (5_000, DEFAULT_LEVEL_MV),
    ] {
        engine.parts_mut().0.patch(CvChannel::Four, envelope);
        step(&mut engine);
        let reading = adc_reading(envelope);
        let expected = (i64::from(DEFAULT_LEVEL_MV) * i64::from(reading) + 2_500) / 5_000;
        let played = engine.params().as_supersaw().unwrap().saw.amplitude;
        assert_eq!(i64::from(played), expected.clamp(0, 3_000), "{envelope} mV");
        assert!(played.abs_diff(level) < 10, "{envelope} mV: {played}");
    }
}

#[test]
fn stereo_takes_no_input() {
    let mut engine = supersaw();
    select(&mut engine, Setting::Stereo);
    click(&mut engine);
    assert_eq!(engine.app::<SupersawApp>().assigning(), None);
    assert!(
        engine
            .app::<SupersawApp>()
            .assign(Setting::Stereo, &engine.assigned::<SupersawApp>())
            .is_none()
    );
}
