//! What `MORTAR`'s control part must do, tick by tick
//! (journal/D-new-mortar-applet).

extern crate std;

use std::vec::Vec;

use super::dsp::Model;
use super::picture::COLUMNS;
use super::{
    DEFAULT_NOTE, MortarApp, PAGES, PARAM_SPECS, SETTLE_MICROS, Setting, VALUE_RIGHT, sweep,
};
use crate::apps::param::ParamValue;
use crate::apps::{App, InputSnapshot, TickContext};
use crate::framebuffer::FrameBuffer;
use crate::modulation::slots::slot_of;
use crate::testing::Standalone;

/// A tick of a millisecond with `TRIG` and `ACC` as given.
fn tick(trigger: bool, accent: bool) -> InputSnapshot {
    InputSnapshot {
        triggers: [trigger, accent, false, false],
        elapsed_micros: 1_000,
        ..InputSnapshot::default()
    }
}

fn turn(left: i8, right: i8) -> InputSnapshot {
    let mut input = InputSnapshot::default();
    input.controls.encoder_delta = [left, right];
    input
}

/// Updates until the picture is complete, at most a second of ticks.
fn draw_whole(app: &mut Standalone<MortarApp>) {
    for _ in 0..1_000 {
        if app.picture().complete() {
            return;
        }
        app.update(&tick(false, false));
    }
    panic!("the picture is never complete");
}

#[test]
fn every_parameter_is_its_setting() {
    for (index, spec) in PARAM_SPECS.iter().enumerate() {
        let setting = Setting::ALL[index];
        assert_eq!(spec.name, setting.label(), "{index}");
        assert_eq!(
            slot_of(&PARAM_SPECS, index),
            setting.input_slot(),
            "{index}"
        );
        assert_eq!(spec.assignable, sweep(setting).is_some(), "{index}");
        assert_eq!(
            spec.assignable,
            setting.names().is_none(),
            "{index}: the names alone take no input"
        );
    }
    assert_eq!(PAGES, 3);
}

#[test]
fn every_value_fits_its_column() {
    use crate::gfx::controls::LIST_LEFT;
    use crate::text::fonts::FONT_5X8;
    let models = (0..)
        .zip(Model::ALL)
        .map(|(index, _)| (Setting::Model, index));
    let widest = [
        (Setting::Instrument, 0),
        (Setting::Note, 108),
        (Setting::Level, -3_000),
        (Setting::Decay, 999),
        (Setting::Decay, 4_000),
        (Setting::Sweep, 48),
        (Setting::Bend, 200),
        (Setting::Tone, 1_000),
        (Setting::Click, 1_000),
        (Setting::Drive, 1_000),
        (Setting::Accent, 1_000),
    ];
    for (setting, value) in models.chain(widest) {
        let text = MortarApp::value_text(setting, value);
        let text = text.as_str();
        assert!(!text.contains('?'), "{setting:?}: {text}");
        // A pixel apart at least: the label's end, the value's start.
        let label_end = LIST_LEFT + 1 + FONT_5X8.proportional_width_of(setting.label());
        let value_start = VALUE_RIGHT - FONT_5X8.width_of(text);
        assert!(
            label_end < value_start,
            "{setting:?}: {text} starts at {value_start}, its label ends at {label_end}"
        );
    }
}

#[test]
fn it_starts_as_an_808_on_g1_silent() {
    let mut app = Standalone::new(MortarApp::new());
    let mortar = app
        .update(&InputSnapshot::default())
        .as_mortar()
        .copied()
        .unwrap();
    assert_eq!(app.value(Setting::Note), i32::from(DEFAULT_NOTE));
    assert_eq!(mortar.frequency, 49_000, "G1");
    assert_eq!(mortar.model, Model::Sine);
    assert_eq!(mortar.hit.strike, 0, "no hit struck");
    assert!(app.assigned().assign(0).input.is_none(), "nothing assigned");
}

#[test]
fn a_trig_strikes_the_voice() {
    let mut app = Standalone::new(MortarApp::new());
    app.update(&tick(true, false));
    assert_eq!(app.hit().strike, 1);
    app.update(&tick(true, false));
    assert_eq!(app.hit().strike, 1, "a held trigger strikes once");
    app.update(&tick(false, false));
    let mortar = app.update(&tick(true, false)).as_mortar().copied().unwrap();
    assert_eq!(mortar.hit.strike, 2, "the voice takes the strike");
    assert!(!mortar.hit.accented);
}

#[test]
fn the_strike_count_skips_zero() {
    // Zero is a fresh applet's, no hit: a count that wraps goes on at one.
    let mut app = Standalone::new(MortarApp::new());
    for _ in 0..300 {
        app.update(&tick(true, false));
        assert_ne!(app.hit().strike, 0);
        app.update(&tick(false, false));
    }
}

#[test]
fn acc_accents_the_strike() {
    let mut app = Standalone::new(MortarApp::new());
    app.update(&tick(true, true));
    assert!(app.hit().accented, "high at the strike");
    app.update(&tick(false, false));
    app.update(&tick(true, false));
    assert!(!app.hit().accented, "a new hit, not accented");
    app.update(&tick(false, true));
    assert!(app.hit().accented, "a millisecond late still counts");
    app.update(&tick(false, false));
    app.update(&tick(true, false));
    for _ in 0..(SETTLE_MICROS / 1_000) {
        app.update(&tick(false, false));
    }
    app.update(&tick(false, true));
    assert!(!app.hit().accented, "too late: the next hit's");
}

#[test]
fn the_encoders_pick_and_change_and_the_names_stop_at_their_ends() {
    let mut app = Standalone::new(MortarApp::new());
    app.update(&turn(1, 12));
    assert_eq!(app.selected(), Setting::Model);
    assert_eq!(
        app.model(),
        Model::Bridged,
        "a name a detent, held at the last"
    );
    app.update(&turn(0, -1));
    assert_eq!(app.model(), Model::Filtered);
    app.update(&turn(-1, 3));
    assert_eq!(app.value(Setting::Instrument), 0, "KICK alone");
    app.update(&turn(5, 4));
    assert_eq!(app.selected(), Setting::Sweep);
    assert_eq!(app.page(), 1);
    assert_eq!(app.value(Setting::Sweep), 11, "a semitone a detent");
    app.update(&turn(20, 0));
    assert_eq!(app.selected(), Setting::Accent, "stopping at the end");
    assert_eq!(app.page(), 2);
}

#[test]
fn the_parameters_reach_the_voice() {
    let mut app = Standalone::new(MortarApp::new());
    for (setting, value) in [
        (Setting::Decay, 1_500),
        (Setting::Sweep, 30),
        (Setting::Bend, 12),
        (Setting::Tone, 700),
        (Setting::Click, 600),
        (Setting::Drive, 250),
        (Setting::Accent, 900),
        (Setting::Level, 3_000),
    ] {
        app.set(setting as usize, ParamValue::Number(value))
            .unwrap();
    }
    app.set(Setting::Model as usize, ParamValue::Choice(2))
        .unwrap();
    let mortar = app
        .update(&InputSnapshot::default())
        .as_mortar()
        .copied()
        .unwrap();
    assert_eq!(mortar.model, Model::Fm);
    assert_eq!(
        (mortar.decay_ms, mortar.sweep, mortar.bend_ms),
        (1_500, 30, 12)
    );
    assert_eq!(
        (mortar.tone, mortar.click, mortar.drive, mortar.accent),
        (700, 600, 250, 900)
    );
    assert_eq!(mortar.amplitude, 3_000);
    assert_eq!(
        app.set(Setting::Model as usize, ParamValue::Choice(9)),
        Err(crate::apps::param::Refused::OutOfRange)
    );
}

#[test]
fn the_picture_redraws_when_a_setting_changes() {
    let mut app = Standalone::new(MortarApp::new());
    app.set(Setting::Decay as usize, ParamValue::Number(200))
        .unwrap();
    draw_whole(&mut app);
    let first: Vec<_> = app.picture().columns().to_vec();
    assert_eq!(first.len(), COLUMNS);
    // A hit, its accent and the level leave it as it is.
    app.update(&tick(true, true));
    app.set(Setting::Level as usize, ParamValue::Number(500))
        .unwrap();
    app.update(&tick(false, false));
    assert!(app.picture().complete());
    assert_eq!(app.picture().columns(), first.as_slice());
    // A setting that shapes the hit draws it again.
    app.set(Setting::Tone as usize, ParamValue::Number(1_000))
        .unwrap();
    app.update(&tick(false, false));
    assert!(!app.picture().complete(), "drawn again from the start");
    draw_whole(&mut app);
    assert_ne!(app.picture().columns(), first.as_slice());
}

#[test]
fn the_picture_shows_the_sweep() {
    let mut app = Standalone::new(MortarApp::new());
    for (setting, value) in [
        (Setting::Decay, 200),
        (Setting::Sweep, 24),
        (Setting::Bend, 15),
        (Setting::Click, 0),
    ] {
        app.set(setting as usize, ParamValue::Number(value))
            .unwrap();
    }
    draw_whole(&mut app);
    // Where a column's middle changes sign, the sine crossed zero.
    let middles: Vec<i32> = app
        .picture()
        .columns()
        .iter()
        .map(|&[low, high]| i32::from(low) + i32::from(high))
        .collect();
    let crossings = |part: &[i32]| {
        part.windows(2)
            .filter(|pair| (pair[0] < 0) != (pair[1] < 0))
            .count()
    };
    let (early, late) = middles.split_at(COLUMNS / 2);
    assert!(
        crossings(early) > crossings(late),
        "{} then {}",
        crossings(early),
        crossings(late)
    );
}

#[test]
fn the_screen_shows_the_hit_and_its_playhead() {
    let mut app = Standalone::new(MortarApp::new());
    draw_whole(&mut app);
    let context = TickContext::default();
    let mut quiet = FrameBuffer::new();
    app.render(&mut quiet, &context);
    app.update(&tick(true, true));
    let mut struck = FrameBuffer::new();
    app.render(&mut struck, &context);
    assert_ne!(quiet.as_bytes(), struck.as_bytes(), "a playhead");
    let picture_lit = (41..64)
        .flat_map(|y| (0..128).map(move |x| (x, y)))
        .filter(|&(x, y)| quiet.pixel(x, y))
        .count();
    assert!(
        picture_lit > 200,
        "{picture_lit} pixels lit under the settings"
    );
}

#[test]
fn the_picture_completes_under_an_input_that_never_rests() {
    use crate::modulation::{Assign, Source};
    use crate::platform::CvChannel;
    let mut app = Standalone::new(MortarApp::new());
    let on_cv1 = Assign {
        input: Some(Source::Jack(CvChannel::One)),
        ..Assign::NONE
    };
    app.set_assign(Setting::Tone as usize, on_cv1).unwrap();
    // A slow ramp on TONE, a new value every tick.
    let mut completed = 0;
    for tick in 0..2_000 {
        let input = InputSnapshot {
            cv: [tick, 0, 0, 0],
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        app.update(&input);
        completed += usize::from(app.picture().complete());
    }
    assert!(completed > 0, "the drawing never completes");
    assert!(completed < 2_000, "and is drawn again as TONE moves");
}
