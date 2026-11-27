//! The Melody applet on the mock engine (journal/D-047): what reaches the
//! outputs for the clocks and resets it receives, and what the panel does to
//! its settings and its steps.

use oc_core::apps::melody::scale::{Chord, Pitch, Scale, chord};
use oc_core::apps::melody::{GATE_MV, MelodyApp, Setting, UNKNOWN_GATE_MICROS};
use oc_core::apps::{App, AppId};
use oc_core::modulation::{Assign, Source};
use oc_core::platform::{Button, CvChannel, MilliVolts, TriggerChannel};
use oc_core::settings::Settings;
use oc_core::testing::{MockEngine, mock_engine_at_boot};

/// An engine running Melody, past the splash.
fn melody() -> MockEngine {
    let mut engine = mock_engine_at_boot(0);
    let mut settings = Settings::DEFAULT;
    settings.startup_app = AppId::Melody;
    engine.apply_settings(settings);
    engine.skip_splash();
    engine
}

fn app(engine: &MockEngine) -> &MelodyApp {
    engine.app::<MelodyApp>()
}

/// One millisecond with `TR1` and `TR2` as given.
fn tick(engine: &mut MockEngine, clock: bool, reset: bool) {
    let triggers = &mut *engine.parts_mut().2;
    triggers.set(TriggerChannel::One, clock);
    triggers.set(TriggerChannel::Two, reset);
    engine.clock().advance(1_000);
    engine.tick();
}

/// A clock of 5 ms, then `rest` ms low.
fn clock(engine: &mut MockEngine, rest: u32) {
    for _ in 0..5 {
        tick(engine, true, false);
    }
    for _ in 0..rest {
        tick(engine, false, false);
    }
}

/// A reset of 5 ms, the clock low.
fn reset(engine: &mut MockEngine) {
    for high in [true, true, true, true, true, false] {
        tick(engine, false, high);
    }
}

/// Turns encoder `index` by `detents`, one tick.
fn turn(engine: &mut MockEngine, index: usize, detents: i8) {
    engine.parts_mut().3.turn(index, detents);
    tick(engine, false, false);
}

/// Presses and releases `button`.
fn press(engine: &mut MockEngine, button: Button) {
    for down in [true, true, true, true, false, false, false, false] {
        engine.parts_mut().3.hold(button, down);
        tick(engine, false, false);
    }
}

/// Turns the panel to `setting`, then it by `turns` detents.
fn set(engine: &mut MockEngine, setting: Setting, turns: i8) {
    while app(engine).selected() != setting {
        turn(engine, 0, 1);
    }
    turn(engine, 1, turns);
}

/// Semitones from C4 at one volt per octave, rounded.
fn millivolts(semitones: i32) -> MilliVolts {
    let product = semitones * 1_000;
    (product + product.signum() * 6) / 12
}

/// What step `step` plays now, in semitones from C4: the root is C, and a
/// quantised scale plays whole semitones.
fn played(engine: &MockEngine, step: usize) -> i32 {
    let pitch = app(engine).played_note(step, &engine.assigned::<MelodyApp>());
    assert_eq!(pitch.cents % 100, 0, "{pitch:?} quantised");
    pitch.nearest_semitone()
}

/// `chord` on a whole semitone, in semitones.
fn chord_of(scale: Scale, note: i32, kind: Chord) -> [i32; 2] {
    chord(scale, Pitch::semitones(note), kind, 0).map(Pitch::nearest_semitone)
}

/// The window's bounds in `scale`, in semitones.
fn bounds(engine: &MockEngine, scale: Scale) -> (i32, i32) {
    let (lowest, highest) = app(engine)
        .window(&engine.assigned::<MelodyApp>())
        .bounds(scale);
    (lowest.nearest_semitone(), highest.nearest_semitone())
}

#[test]
fn melody_keeps_its_place_in_the_list() {
    assert_eq!(AppId::Melody.index(), 7, "persisted: never moves");
    assert_eq!(AppId::Melody.name(), "MELODY");
}

#[test]
fn each_clock_plays_the_next_step_on_a_and_loops() {
    let mut engine = melody();
    assert_eq!(app(&engine).sequence().position(), None, "armed");
    for expected in [0, 1, 2, 3, 4, 5, 6, 7, 0, 1] {
        clock(&mut engine, 20);
        assert_eq!(app(&engine).sequence().position(), Some(expected));
        assert_eq!(
            engine.outputs()[0],
            millivolts(played(&engine, expected)),
            "step {expected}"
        );
    }
}

#[test]
fn a_reset_arms_the_first_step_for_the_next_clock() {
    let mut engine = melody();
    for _ in 0..5 {
        clock(&mut engine, 20);
    }
    let playing = engine.outputs();
    reset(&mut engine);
    assert_eq!(app(&engine).sequence().position(), None, "armed, not moved");
    assert_eq!(
        engine.outputs()[..3],
        playing[..3],
        "the note held until the clock"
    );
    clock(&mut engine, 20);
    assert_eq!(app(&engine).sequence().position(), Some(0));

    // Both on the same tick: the first step.
    clock(&mut engine, 20);
    tick(&mut engine, true, true);
    assert_eq!(app(&engine).sequence().position(), Some(0));
}

#[test]
fn b_and_c_carry_the_chord_stacked_in_the_scale() {
    let mut engine = melody();
    clock(&mut engine, 20);
    let note = played(&engine, 0);
    let tones = chord_of(Scale::Major, note, Chord::Triad);
    assert_eq!(
        engine.outputs()[1..3],
        tones.map(millivolts),
        "the third and the fifth"
    );
    set(&mut engine, Setting::Chord, 1);
    let tones = chord_of(Scale::Major, note, Chord::Seventh);
    assert_eq!(engine.outputs()[1..3], tones.map(millivolts), "at once");
}

#[test]
fn d_carries_a_gate_of_the_clocks_period() {
    let mut engine = melody();
    let high = |engine: &MockEngine| engine.outputs()[3] == GATE_MV;
    // Before the rate is known: the default length, closed well before the
    // next clock.
    clock(&mut engine, 95);
    assert!(!high(&engine), "closed again after 10 ms");
    const { assert!(UNKNOWN_GATE_MICROS < 95_000) };
    // 100 ms a clock now, a gate of 50 %.
    let mut ticks = 0;
    for _ in 0..5 {
        tick(&mut engine, true, false);
        ticks += u32::from(high(&engine));
    }
    while high(&engine) {
        tick(&mut engine, false, false);
        ticks += u32::from(high(&engine));
    }
    assert!(
        (50..=51).contains(&ticks),
        "half the period, within a tick: {ticks}"
    );
}

#[test]
fn the_routing_page_sends_the_gate_elsewhere_or_nowhere() {
    let mut engine = melody();
    let ports: Vec<&str> = app(&engine)
        .output_ports()
        .iter()
        .map(|port| port.name)
        .collect();
    assert_eq!(
        ports,
        ["NOTE", "CH1", "CH2", "GATE"],
        "no setting picks D's"
    );
    // The gate nowhere: D free, at 0 V while the clock runs.
    engine.apps_mut().set_route(0, 3, None).unwrap();
    tick(&mut engine, true, false);
    assert_eq!(engine.outputs()[3], 0);
    // CH2 nowhere, the gate on C.
    engine.apps_mut().set_route(0, 2, None).unwrap();
    engine
        .apps_mut()
        .set_route(0, 3, Some(CvChannel::Three))
        .unwrap();
    for _ in 0..30 {
        tick(&mut engine, false, false);
    }
    clock(&mut engine, 0);
    assert_eq!(engine.outputs()[2], GATE_MV, "the gate on C");
}

#[test]
fn no_chance_loops_the_same_notes() {
    let mut engine = melody();
    let first = *app(&engine).sequence().places();
    for _ in 0..24 {
        clock(&mut engine, 5);
    }
    assert_eq!(*app(&engine).sequence().places(), first);
    set(&mut engine, Setting::Chance, 100);
    for _ in 0..8 {
        clock(&mut engine, 5);
    }
    assert_ne!(*app(&engine).sequence().places(), first, "all drawn anew");
}

#[test]
fn reroll_draws_the_whole_sequence_anew() {
    let mut engine = melody();
    let first = *app(&engine).sequence().places();
    set(&mut engine, Setting::Reroll, 0);
    press(&mut engine, Button::RightEncoder);
    assert_ne!(*app(&engine).sequence().places(), first);
    assert!(!app(&engine).assigning(), "an action, not a submenu");
}

#[test]
fn the_left_switch_edits_the_steps_on_the_screen() {
    let mut engine = melody();
    press(&mut engine, Button::LeftEncoder);
    assert_eq!(app(&engine).editing(), Some(0));
    turn(&mut engine, 0, 2);
    assert_eq!(app(&engine).editing(), Some(2), "the left encoder: a step");
    let before = played(&engine, 2);
    let (_, highest) = bounds(&engine, Scale::Major);
    turn(&mut engine, 1, 1);
    assert_eq!(
        played(&engine, 2),
        Scale::Major.step(before, 1).min(highest),
        "the right encoder: the next note of the scale, within the window"
    );
    turn(&mut engine, 0, -3);
    assert_eq!(app(&engine).editing(), Some(7), "round the loop");
    assert_eq!(
        app(&engine).selected(),
        Setting::Length,
        "settings untouched"
    );
    press(&mut engine, Button::LeftEncoder);
    assert_eq!(app(&engine).editing(), None);
}

#[test]
fn the_editor_frames_the_first_and_the_last_step_on_the_screen() {
    let mut engine = melody();
    press(&mut engine, Button::LeftEncoder);
    for _ in 0..30 {
        tick(&mut engine, false, false);
    }
    // The first step's frame: its left edge on the first column.
    let left_edge = (41..63).all(|y| engine.frame().pixel(0, y));
    assert!(left_edge, "the first step's frame starts on the screen");
    turn(&mut engine, 0, -1);
    for _ in 0..30 {
        tick(&mut engine, false, false);
    }
    assert_eq!(app(&engine).editing(), Some(7));
    let right_edge = (41..63).all(|y| engine.frame().pixel(127, y));
    assert!(right_edge, "the last step's frame ends on the screen");
}

#[test]
fn the_length_changes_the_loop_at_once() {
    let mut engine = melody();
    set(&mut engine, Setting::Length, -5);
    assert_eq!(app(&engine).sequence().length(), 3);
    for expected in [0, 1, 2, 0] {
        clock(&mut engine, 5);
        assert_eq!(app(&engine).sequence().position(), Some(expected));
    }
}

#[test]
fn an_input_given_to_transpose_moves_it_a_volt_an_octave() {
    let mut engine = melody();
    clock(&mut engine, 5);
    let untransposed = engine.outputs()[0];
    engine.parts_mut().0.patch(CvChannel::One, 1_000);
    for _ in 0..8 {
        clock(&mut engine, 5);
    }
    assert_eq!(
        engine.outputs()[0],
        untransposed,
        "no input at start: CV1 moves nothing"
    );
    assert!(
        app(&engine)
            .assign(Setting::Transpose, &engine.assigned::<MelodyApp>())
            .unwrap()
            .input
            .is_none()
    );
    let transpose = Setting::ALL
        .iter()
        .position(|&setting| setting == Setting::Transpose)
        .unwrap();
    engine
        .apps_mut()
        .set_assign(
            0,
            transpose,
            Assign {
                input: Some(Source::Jack(CvChannel::One)),
                ..Assign::NONE
            },
        )
        .unwrap();
    for _ in 0..8 {
        clock(&mut engine, 5);
    }
    assert_eq!(app(&engine).sequence().position(), Some(0));
    assert_eq!(
        engine.outputs()[0],
        untransposed + 1_000,
        "an octave up, still in the scale"
    );
}

#[test]
fn a_scale_quantises_without_changing_what_the_steps_hold() {
    let mut engine = melody();
    let places = *app(&engine).sequence().places();
    set(&mut engine, Setting::Scale, 8);
    assert_eq!(app(&engine).settings().scale, Scale::PentaMajor);
    clock(&mut engine, 5);
    let note = played(&engine, 0);
    assert!(Scale::PentaMajor.contains(note), "{note}");
    assert_eq!(engine.outputs()[0], millivolts(note));
    set(&mut engine, Setting::Scale, -8);
    assert_eq!(*app(&engine).sequence().places(), places);
}

#[test]
fn free_plays_the_window_to_the_cent_without_a_root() {
    let mut engine = melody();
    let places = *app(&engine).sequence().places();
    // A root of D, which `FREE` leaves aside but keeps.
    set(&mut engine, Setting::Root, 2);
    set(&mut engine, Setting::Scale, -2);
    assert_eq!(app(&engine).settings().scale, Scale::Free, "the last");
    let octave = i32::from(app(&engine).settings().octave);
    let pitches_of = |engine: &MockEngine| {
        (0..8)
            .map(|step| app(engine).played_note(step, &engine.assigned::<MelodyApp>()))
            .collect::<Vec<_>>()
    };
    let pitches = pitches_of(&engine);
    assert!(
        pitches.iter().any(|pitch| pitch.cents % 100 != 0),
        "{pitches:?}: between the semitones"
    );
    for step in 0..8 {
        clock(&mut engine, 5);
        assert_eq!(app(&engine).sequence().position(), Some(step));
        let pitch = app(&engine).played_note(step, &engine.assigned::<MelodyApp>());
        // From C, not D: a hundredth of a twelfth of a volt a cent.
        let product = (pitch.cents + 1_200 * octave) * 10;
        let expected = (product + product.signum() * 6) / 12;
        assert_eq!(engine.outputs()[0], expected, "step {step}");
    }
    set(&mut engine, Setting::Root, 3);
    assert_eq!(app(&engine).settings().root, 2, "no root to turn");
    set(&mut engine, Setting::Scale, 1);
    assert_eq!(app(&engine).settings().scale, Scale::Chromatic);
    set(&mut engine, Setting::Scale, 1);
    assert_eq!(app(&engine).settings().scale, Scale::Major);
    assert_eq!(*app(&engine).sequence().places(), places, "the steps kept");
}

#[test]
fn the_window_bends_the_loop_at_once_and_back() {
    let mut engine = melody();
    clock(&mut engine, 5);
    let places = *app(&engine).sequence().places();
    let notes =
        |engine: &MockEngine| -> Vec<i32> { (0..8).map(|step| played(engine, step)).collect() };
    let wide = notes(&engine);
    let output = engine.outputs()[0];
    // Twelve semitones narrower, without a clock.
    set(&mut engine, Setting::Spread, -12);
    assert_eq!(
        app(&engine).window(&engine.assigned::<MelodyApp>()).spread,
        12
    );
    let narrow = notes(&engine);
    let (lowest, highest) = bounds(&engine, Scale::Major);
    assert!(
        (lowest, highest) == (-7, 5),
        "{lowest}..{highest}, quantised"
    );
    assert!(
        narrow.iter().all(|note| (lowest..=highest).contains(note)),
        "{narrow:?}"
    );
    assert_ne!(engine.outputs()[0], output, "A follows at once");
    for i in 0..8 {
        for j in 0..8 {
            if wide[i] < wide[j] {
                assert!(narrow[i] <= narrow[j], "the contour kept: {i}, {j}");
            }
        }
    }
    set(&mut engine, Setting::Spread, 12);
    assert_eq!(notes(&engine), wide, "back: the same melody");
    assert_eq!(
        *app(&engine).sequence().places(),
        places,
        "the steps untouched"
    );
}

#[test]
fn the_center_moves_the_window_round_the_root() {
    let mut engine = melody();
    let above = |engine: &MockEngine| (0..8).all(|step| played(engine, step) >= 0);
    assert!(!above(&engine), "centred on the root at start: some below");
    set(&mut engine, Setting::Center, 100);
    assert_eq!(
        app(&engine).window(&engine.assigned::<MelodyApp>()).center,
        100
    );
    assert!(above(&engine), "starting on the root: none below");
    let below = (0..8).all(|step| played(&engine, step) <= 24);
    assert!(below, "two octaves at most above");
}

/// Sets parameter `setting` of the first slot's `MELODY`, as the probe would.
fn set_param(engine: &mut MockEngine, setting: Setting, value: i32) {
    let index = Setting::ALL
        .iter()
        .position(|&each| each == setting)
        .unwrap();
    engine
        .apps_mut()
        .at_mut(0)
        .unwrap()
        .set(index, oc_core::apps::param::ParamValue::Number(value))
        .unwrap();
}

#[test]
fn no_density_keeps_the_gate_shut_and_the_note_held() {
    let mut engine = melody();
    clock(&mut engine, 50);
    let held = engine.outputs()[..3].to_vec();
    set_param(&mut engine, Setting::Density, 0);
    for _ in 0..6 {
        for _ in 0..5 {
            tick(&mut engine, true, false);
            assert_eq!(engine.outputs()[3], 0, "no gate on a silent step");
        }
        for _ in 0..45 {
            tick(&mut engine, false, false);
        }
        assert_eq!(engine.outputs()[..3], held[..], "the last note held");
    }
}

#[test]
fn a_tied_step_keeps_the_gate_open_across_the_clock() {
    let mut engine = melody();
    set_param(&mut engine, Setting::Legato, 100);
    // Every step ties to the one before: the gate opens once and stays.
    clock(&mut engine, 95);
    clock(&mut engine, 95);
    for _ in 0..4 {
        for _ in 0..5 {
            tick(&mut engine, true, false);
            assert_eq!(engine.outputs()[3], GATE_MV, "no new edge at a tie");
        }
        for _ in 0..95 {
            tick(&mut engine, false, false);
            assert_eq!(engine.outputs()[3], GATE_MV, "held to the next clock");
        }
    }
    // Back to no legato: the next step opens a new gate, a tick low first.
    set_param(&mut engine, Setting::Legato, 0);
    tick(&mut engine, true, false);
    assert_eq!(engine.outputs()[3], 0, "the edge shows: a tick low");
    tick(&mut engine, true, false);
    assert_eq!(engine.outputs()[3], GATE_MV, "then the new gate");
}

#[test]
fn the_editor_toggles_a_gate_and_redraws_a_note_on_a_long_press() {
    let mut engine = melody();
    press(&mut engine, Button::LeftEncoder);
    turn(&mut engine, 0, 3);
    assert_eq!(app(&engine).editing(), Some(3));
    let rhythm = oc_core::apps::melody::sequence::Rhythm::DEFAULT;
    assert!(app(&engine).sequence().beat(3).plays(rhythm));
    press(&mut engine, Button::RightEncoder);
    assert!(
        !app(&engine).sequence().beat(3).plays(rhythm),
        "a short click: silent"
    );
    press(&mut engine, Button::RightEncoder);
    assert!(app(&engine).sequence().beat(3).plays(rhythm), "and back");

    let place = app(&engine).sequence().place(3);
    for _ in 0..1_100 {
        engine.parts_mut().3.hold(Button::RightEncoder, true);
        tick(&mut engine, false, false);
    }
    engine.parts_mut().3.hold(Button::RightEncoder, false);
    for _ in 0..8 {
        tick(&mut engine, false, false);
    }
    assert_ne!(
        app(&engine).sequence().place(3),
        place,
        "a long press: a new note"
    );
    assert!(
        app(&engine).sequence().beat(3).plays(rhythm),
        "the long press leaves the gate"
    );
}

/// Sets `setting`, a choice, to `index`.
fn set_choice(engine: &mut MockEngine, setting: Setting, index: u8) {
    let position = Setting::ALL
        .iter()
        .position(|&each| each == setting)
        .unwrap();
    engine
        .apps_mut()
        .at_mut(0)
        .unwrap()
        .set(position, oc_core::apps::param::ParamValue::Choice(index))
        .unwrap();
}

/// `clocks` clocks of 100 ms: when each step started, in ms from the first
/// clock, and which; and when the gate rose.
fn starts(engine: &mut MockEngine, clocks: u32) -> (Vec<(u32, usize)>, Vec<u32>) {
    let mut started = Vec::new();
    let mut rises = Vec::new();
    let mut position = app(engine).sequence().position();
    let mut high = engine.outputs()[3] == GATE_MV;
    for at in 0..clocks * 100 {
        tick(engine, at % 100 < 5, false);
        let now = app(engine).sequence().position();
        if now != position {
            started.push((at, now.unwrap()));
            position = now;
        }
        let gate = engine.outputs()[3] == GATE_MV;
        if gate && !high {
            rises.push(at);
        }
        high = gate;
    }
    (started, rises)
}

#[test]
fn without_variation_a_group_plays_a_step_a_clock() {
    let mut engine = melody();
    starts(&mut engine, 8);
    let (started, _) = starts(&mut engine, 8);
    let expected: Vec<_> = (0..8).map(|step| (step * 100, step as usize)).collect();
    assert_eq!(started, expected);
}

#[test]
fn variation_moves_the_steps_inside_a_group_that_ends_on_the_clock() {
    let mut engine = melody();
    set_param(&mut engine, Setting::Variation, 100);
    // Eighths of a group of four clocks: 1/32 for a clock of sixteenths.
    set_choice(&mut engine, Setting::Grid, 4);
    starts(&mut engine, 8);
    let (started, _) = starts(&mut engine, 16);
    assert!(
        started.iter().all(|&(at, _)| at % 50 == 0),
        "on the grid: {started:?}"
    );
    assert!(
        started.iter().any(|&(at, _)| at % 100 != 0),
        "some step between two clocks: {started:?}"
    );
    for group in 0..4 {
        let from = group * 400;
        let steps: Vec<_> = started
            .iter()
            .filter(|&&(at, _)| (from..from + 400).contains(&at))
            .collect();
        let first = (group as usize % 2) * 4;
        assert_eq!(steps[0].0, from, "the group starts on its clock: {steps:?}");
        assert!(
            steps
                .iter()
                .all(|&&(_, step)| (first..first + 4).contains(&step))
        );
        assert!(
            steps.windows(2).all(|pair| pair[0].1 < pair[1].1),
            "{steps:?}"
        );
    }
}

#[test]
fn a_coarse_grid_absorbs_steps_and_one_group_step_stays_on_the_clock() {
    let mut engine = melody();
    set_param(&mut engine, Setting::Variation, 100);
    // Eighths: two units in a group of four sixteenths.
    set_choice(&mut engine, Setting::Grid, 0);
    starts(&mut engine, 8);
    let (_, rises) = starts(&mut engine, 16);
    for group in 0..4 {
        let from = group * 400;
        let gates = rises
            .iter()
            .filter(|&&at| (from..from + 400).contains(&at))
            .count();
        assert!((1..=2).contains(&gates), "two notes at most: {rises:?}");
    }
    assert!(
        rises.iter().all(|&at| at % 200 <= 1),
        "on the eighths: {rises:?}"
    );

    set_param(&mut engine, Setting::Group, 1);
    starts(&mut engine, 4);
    let (_, rises) = starts(&mut engine, 4);
    assert_eq!(rises.len(), 4, "a group of one: a gate a clock: {rises:?}");
}

#[test]
fn the_skew_reshapes_the_durations_and_keeps_the_groups_on_the_clock() {
    let run = |skew| {
        let mut engine = melody();
        set_param(&mut engine, Setting::Variation, 100);
        set_param(&mut engine, Setting::Skew, skew);
        set_choice(&mut engine, Setting::Grid, 6);
        starts(&mut engine, 8);
        starts(&mut engine, 8).0
    };
    let (straight, short) = (run(0), run(100));
    assert_ne!(straight, short, "other durations");
    for started in [&straight, &short, &run(-100)] {
        for from in [0, 400] {
            assert!(
                started.iter().any(|&(at, _)| at == from),
                "a group on its clock: {started:?}"
            );
        }
    }
}
