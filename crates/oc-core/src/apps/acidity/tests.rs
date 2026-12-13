//! What `ACIDITY`'s control part must do, tick by tick (journal/D-051).

use super::dsp::{FULL, HIGHEST_CUTOFF_HZ, LOWEST_CUTOFF_HZ, SQUARE_WIDTH};
use super::{AcidityApp, DEFAULT_NOTE, PAGE_ROWS, SETTLE_MICROS, Setting, cutoff_hertz, sweep};
use crate::apps::param::ParamValue;
use crate::apps::{App, InputSnapshot, Sourced, TickContext};
use crate::framebuffer::FrameBuffer;
use crate::testing::Standalone;

/// A tick of a millisecond with the triggers as given: gate, accent, slide,
/// and `STRIKE` on the gate, as its default route plugs both into `TR1`.
fn tick(gate: bool, accent: bool, slide: bool) -> InputSnapshot {
    InputSnapshot {
        triggers: [gate, accent, slide, gate],
        elapsed_micros: 1_000,
        ..InputSnapshot::default()
    }
}

fn turn(left: i8, right: i8) -> InputSnapshot {
    let mut input = InputSnapshot::default();
    input.controls.encoder_delta = [left, right];
    input
}

#[test]
fn it_starts_on_c2_silent_with_cv1_on_the_note() {
    let mut app = Standalone::new(AcidityApp::new());
    let params = app.update(&InputSnapshot::default());
    let acidity = params.as_acidity().copied().unwrap();
    assert_eq!(app.value(Setting::Note), i32::from(DEFAULT_NOTE));
    assert_eq!(acidity.frequency, 65_406, "C2");
    assert_eq!(acidity.width, SQUARE_WIDTH);
    assert!(
        !acidity.note.gate && acidity.note.strike == 0,
        "no note struck"
    );
    assert!(app.legato());
    let one_volt = InputSnapshot {
        cv: [1_000, 0, 0, 0],
        ..InputSnapshot::default()
    };
    let acidity = app.update(&one_volt).as_acidity().copied().unwrap();
    assert_eq!(
        acidity.frequency,
        crate::apps::common::note::frequency(DEFAULT_NOTE + 12, 0),
        "one volt, one octave"
    );
}

#[test]
fn a_rising_gate_strikes_and_latches_the_accent() {
    let mut app = Standalone::new(AcidityApp::new());
    app.update(&tick(true, true, false));
    assert_eq!(app.note().strike, 1);
    assert!(app.note().gate && app.note().accented);
    app.update(&tick(true, false, false));
    assert_eq!(app.note().strike, 1, "a held gate strikes once");
    assert!(app.note().accented, "the accent stays the note's");
    app.update(&tick(false, false, false));
    assert!(!app.note().gate);
    app.update(&tick(true, false, false));
    assert_eq!(app.note().strike, 2);
    assert!(!app.note().accented, "a new note, not accented");
}

#[test]
fn an_accent_a_millisecond_late_still_counts() {
    let mut app = Standalone::new(AcidityApp::new());
    app.update(&tick(true, false, false));
    assert!(!app.note().accented);
    app.update(&tick(true, true, false));
    assert!(app.note().accented, "within the settling time");
    app.update(&tick(false, false, false));
    app.update(&tick(true, false, false));
    for _ in 0..(SETTLE_MICROS / 1_000) {
        app.update(&tick(true, false, false));
    }
    app.update(&tick(true, true, false));
    assert!(!app.note().accented, "too late: the next note's");
}

#[test]
fn a_held_gate_slides_with_legato_once_settled() {
    let mut app = Standalone::new(AcidityApp::new());
    app.update(&tick(true, false, false));
    assert!(!app.note().glide, "a struck note jumps");
    app.update(&tick(true, false, false));
    assert!(!app.note().glide, "still settling");
    app.update(&tick(true, false, false));
    assert!(app.note().glide, "a tie slides to whatever comes");
    app.update(&tick(false, false, false));
    assert!(!app.note().glide);
    // Without `LEGATO`, a held gate is a tie that does not slide.
    let legato = Setting::Legato as usize;
    app.set(legato, ParamValue::Toggle(false)).unwrap();
    for _ in 0..5 {
        app.update(&tick(true, false, false));
    }
    assert!(!app.note().glide);
}

#[test]
fn sliding_shows_only_while_a_new_pitch_is_on_its_way() {
    let mut app = Standalone::new(AcidityApp::new());
    let note = Setting::Note as usize;
    let play = |app: &mut Standalone<AcidityApp>, ticks: u32| {
        for _ in 0..ticks {
            app.update(&tick(true, false, false));
        }
    };
    play(&mut app, 10);
    assert!(app.note().glide, "LEGATO ON: held past 2 ms");
    assert!(!app.sliding(&app.assigned()), "but nothing to slide to");
    // A tie to a new pitch slides for `SLIDE`'s 60 ms.
    app.set(note, ParamValue::Number(i32::from(DEFAULT_NOTE) + 7))
        .unwrap();
    play(&mut app, 60);
    assert!(
        app.sliding(&app.assigned()),
        "the tick it moved, then 59 ms"
    );
    play(&mut app, 1);
    assert!(!app.sliding(&app.assigned()), "there");
    // A note struck at a new pitch jumps, though `LEGATO` soon holds it.
    app.update(&tick(false, false, false));
    app.set(note, ParamValue::Number(i32::from(DEFAULT_NOTE)))
        .unwrap();
    play(&mut app, 10);
    assert!(app.note().glide && !app.sliding(&app.assigned()));
}

#[test]
fn slide_high_slides_whatever_the_gate() {
    let mut app = Standalone::new(AcidityApp::new());
    let legato = Setting::Legato as usize;
    app.set(legato, ParamValue::Toggle(false)).unwrap();
    app.update(&tick(true, false, true));
    assert!(app.note().glide, "even on a struck note");
    app.update(&tick(false, false, true));
    assert!(app.note().glide);
    app.update(&tick(false, false, false));
    assert!(!app.note().glide);
}

#[test]
fn the_encoders_pick_and_change_and_the_pages_hold_four() {
    let mut app = Standalone::new(AcidityApp::new());
    app.update(&turn(4, 10));
    assert_eq!(app.selected(), Setting::Cutoff);
    assert_eq!(app.page(), 1);
    assert_eq!(app.value(Setting::Cutoff), 500, "a percent a detent");
    app.update(&turn(0, 100));
    assert_eq!(app.value(Setting::Cutoff), i32::from(FULL));
    app.update(&turn(3, 1));
    assert_eq!(app.selected(), Setting::Decay);
    assert_eq!(app.value(Setting::Decay), 420, "20 ms a detent");
    app.update(&turn(4, 1));
    assert_eq!(app.selected(), Setting::Legato);
    assert_eq!(app.page(), 2);
    assert!(!app.legato(), "any detent flips it");
    app.update(&turn(1, 1));
    assert_eq!(app.selected(), Setting::VcaDecay);
    assert_eq!(app.page(), Setting::ALL.len().div_ceil(PAGE_ROWS) - 1);
    assert_eq!(
        app.value(Setting::VcaDecay),
        3_100,
        "a tenth a detent, to HOLD"
    );
    assert_eq!(
        app.acidity(&app.assigned()).vca_decay_ms,
        super::dsp::VCA_HOLD_MS
    );
    app.update(&turn(-20, 0));
    assert_eq!(app.selected(), Setting::Note);
}

#[test]
fn with_nothing_to_strike_vca_decay_shows_open_and_the_panel_leaves_it() {
    let mut app = Standalone::new(AcidityApp::new());
    let index = Setting::VcaDecay as usize;
    app.update(&turn(20, 0));
    assert_eq!(app.selected(), Setting::VcaDecay);
    assert_eq!(app.value_text(Setting::VcaDecay, 3_000).as_str(), "3.0 S");
    // `STRIKE` reads nothing, so neither does `GATE`.
    app.set_sourced(Sourced {
        triggers: [false, true, true, false],
        ..Sourced::default()
    });
    assert!(!app.param_active(index) && app.param_active(Setting::Decay as usize));
    assert_eq!(app.value_text(Setting::VcaDecay, 3_000).as_str(), "OPEN");
    app.update(&turn(0, -5));
    assert_eq!(app.value(Setting::VcaDecay), 3_000, "the encoder leaves it");
    assert!(app.acidity(&app.assigned()).vca_open);
    // The probe still sets it, for when it acts again.
    assert_eq!(
        app.set(index, ParamValue::Number(1_000)),
        Ok(ParamValue::Number(1_000))
    );
    app.set_sourced(Sourced {
        triggers: [true; 4],
        ..Sourced::default()
    });
    assert!(app.param_active(index));
    assert!(!app.acidity(&app.assigned()).vca_open);
    app.update(&turn(0, -5));
    assert_eq!(app.value(Setting::VcaDecay), 500);
}

#[test]
fn every_setting_but_legato_takes_an_input() {
    let app = Standalone::new(AcidityApp::new());
    for (index, setting) in Setting::ALL.into_iter().enumerate() {
        let takes = setting != Setting::Legato;
        assert_eq!(app.assign(index).is_some(), takes, "{setting:?}");
        assert_eq!(sweep(setting).is_some(), takes, "{setting:?}");
    }
    let assignable = super::PARAM_SPECS
        .iter()
        .filter(|spec| spec.assignable)
        .count();
    assert_eq!(assignable, Setting::ALL.len() - 1);
}

#[test]
fn the_cutoff_follows_its_input_at_a_volt_an_octave() {
    // 7.64 octaves over the course: 131 thousandths a volt.
    let (low, high) = sweep(Setting::Cutoff).unwrap();
    assert_eq!(low, 0);
    assert!((7_630..=7_640).contains(&high), "{high} mV");
    assert_eq!(cutoff_hertz(0), u32::from(LOWEST_CUTOFF_HZ));
    let top = cutoff_hertz(i32::from(FULL));
    assert!(top.abs_diff(u32::from(HIGHEST_CUTOFF_HZ)) <= 20, "{top} Hz");
    let octave_up = cutoff_hertz(131);
    assert!((99..=101).contains(&octave_up), "{octave_up} Hz");
}

#[test]
fn the_parameters_reach_the_voice() {
    let mut app = Standalone::new(AcidityApp::new());
    for (setting, value) in [
        (Setting::Shape, 700),
        (Setting::Resonance, 900),
        (Setting::Decay, 1_200),
        (Setting::Slide, 120),
        (Setting::Drive, 300),
        (Setting::Level, 2_000),
    ] {
        app.set(setting as usize, ParamValue::Number(value))
            .unwrap();
    }
    let acidity = app.params(&app.assigned()).as_acidity().copied().unwrap();
    assert_eq!(
        (
            acidity.shape,
            acidity.resonance,
            acidity.decay_ms,
            acidity.slide_ms
        ),
        (700, 900, 1_200, 120)
    );
    assert_eq!((acidity.drive, acidity.amplitude), (300, 2_000));
    assert!(
        app.set(Setting::Decay as usize, ParamValue::Number(100))
            .is_err()
    );
}

#[test]
fn the_screen_shows_the_lamps_of_the_note() {
    let mut app = Standalone::new(AcidityApp::new());
    let lamps = |app: &Standalone<AcidityApp>| {
        let mut frame = FrameBuffer::new();
        app.render(&mut frame, &TickContext::default());
        // The gate's round, right of its label.
        let x = super::TRACE_LEFT + crate::text::fonts::FONT_4X6.width_of("GATE") + 3;
        frame.pixel(x, super::LAMPS_TOP + 3)
    };
    assert!(!lamps(&app), "an empty round");
    app.update(&tick(true, false, false));
    assert!(lamps(&app), "filled while the gate is high");
}

#[test]
fn shape_and_width_are_supersaws() {
    use crate::apps::common::shape::{SHAPE_SPEC, WIDTH_SPEC};
    let specs = &super::PARAM_SPECS;
    assert_eq!(Setting::Shape.label(), "SHAPE");
    assert_eq!(specs[Setting::Shape as usize], SHAPE_SPEC);
    assert_eq!(specs[Setting::Width as usize], WIDTH_SPEC);
    let supersaw = &crate::apps::supersaw::PARAM_SPECS;
    assert!(supersaw.contains(&SHAPE_SPEC) && supersaw.contains(&WIDTH_SPEC));
}

#[test]
fn shape_shows_the_waveform_played() {
    use crate::apps::common::shape::{ICON_LEFT, ICON_WIDTH};
    use crate::framebuffer::ROW_HEIGHT;
    let screen = |shape: i32| {
        let mut app = Standalone::new(AcidityApp::new());
        app.set(Setting::Shape as usize, ParamValue::Number(shape))
            .unwrap();
        let mut frame = FrameBuffer::new();
        app.render(&mut frame, &TickContext::default());
        frame
    };
    let (saw, square) = (screen(0), screen(i32::from(FULL)));
    // `SHAPE` is the second row of the first page.
    let top = 2 * ROW_HEIGHT;
    let icon = ICON_LEFT..ICON_LEFT + ICON_WIDTH;
    let lit = icon
        .clone()
        .flat_map(|x| (top..top + ROW_HEIGHT).map(move |y| (x, y)))
        .filter(|&(x, y)| saw.pixel(x, y))
        .count();
    assert!(lit > 0, "a waveform beside SHAPE");
    let changed = icon
        .flat_map(|x| (top..top + ROW_HEIGHT).map(move |y| (x, y)))
        .filter(|&(x, y)| saw.pixel(x, y) != square.pixel(x, y))
        .count();
    assert!(changed > 0, "it follows the shape");
}

#[test]
fn a_settings_slot_is_its_rank_among_the_assignable_parameters() {
    use crate::modulation::slots::slot_of;
    for setting in Setting::ALL {
        assert_eq!(
            setting.input_slot(),
            slot_of(&super::PARAM_SPECS, setting as usize),
            "{setting:?}"
        );
    }
}
