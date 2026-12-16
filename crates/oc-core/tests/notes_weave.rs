//! `WEAVE` clocking `NOTES` through the host (journal/D-058): `TRIG` on
//! `CLOCK`, `LOOP` on `RESET`, `GATE` on `GATE`, the two updated in the
//! order of that link (journal/D-048, revision of 2026-12-05).

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::melody::MelodyApp;
use oc_core::apps::notes::NotesApp;
use oc_core::apps::param::ParamValue;
use oc_core::apps::weave::{Setting, WeaveApp};
use oc_core::apps::{AppId, InputSource};
use oc_core::platform::TriggerChannel;
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond, `TR1` as given.
fn tick(engine: &mut MockEngine, clock: bool) {
    engine.parts_mut().2.set(TriggerChannel::One, clock);
    engine.clock().advance(1_000);
    engine.tick();
}

/// `WEAVE` in slot 0, `NOTES` in slot 1 clocked, reset and gated by it.
fn pair() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Weave);
    assert!(engine.select_app_at(1, AppId::Notes));
    let apps = engine.apps_mut();
    for (input, port) in [(0, 0), (1, 3), (2, 1)] {
        apps.set_input(1, input, InputSource::lane(0, port).unwrap())
            .unwrap();
    }
    engine
}

/// Sets `WEAVE`'s `setting` to `value`.
fn set(engine: &mut MockEngine, setting: Setting, value: ParamValue) {
    let index = Setting::ALL.iter().position(|&each| each == setting);
    let app = engine.apps_mut().at_mut(0).unwrap();
    app.set(index.unwrap(), value).unwrap();
}

/// What the pair plays on each of `ticks` ticks, a clock of 20 ms (5 ms
/// high): `NOTES`'s note and gate, and `WEAVE`'s `TRIG`.
fn run(engine: &mut MockEngine, ticks: usize) -> Vec<(i32, i32, i32)> {
    (0..ticks)
        .map(|ms| {
            tick(engine, ms % 20 < 5);
            let notes = engine.app::<NotesApp>().outputs();
            let rhythm = engine.app::<WeaveApp>().outputs();
            (notes[0], notes[3], rhythm[0])
        })
        .collect()
}

#[test]
fn with_default_settings_the_pair_plays_what_melody_plays() {
    let mut melody = mock_engine(0);
    melody.select_app(AppId::Melody);
    let mut engine = pair();
    for ms in 0..2_000 {
        let high = ms % 20 < 5;
        tick(&mut melody, high);
        tick(&mut engine, high);
        let [note, _, _, gate] = melody.app::<MelodyApp>().outputs();
        let notes = engine.app::<NotesApp>().outputs();
        assert_eq!((notes[0], notes[3]), (note, gate), "at {ms} ms");
    }
}

#[test]
fn the_pitch_changes_on_the_tick_of_the_trigger() {
    let mut engine = pair();
    let played = run(&mut engine, 400);
    let mut changes = 0;
    for pair in played.windows(2) {
        let [(before, ..), (after, _, trig)] = [pair[0], pair[1]];
        if after != before {
            changes += 1;
            assert!(trig > 0, "a new note only with a trigger");
        }
    }
    assert!(changes > 5, "the steps move: {changes}");
}

#[test]
fn a_rest_sends_neither_trigger_nor_gate() {
    let mut engine = pair();
    set(&mut engine, Setting::Density, ParamValue::Number(0));
    let played = run(&mut engine, 400);
    assert!(played.iter().all(|&(_, gate, trig)| gate == 0 && trig == 0));
    assert_eq!(
        engine.app::<NotesApp>().sequence().position(),
        None,
        "NOTES is never clocked"
    );
}

#[test]
fn notes_moves_only_on_the_steps_that_play() {
    let mut engine = pair();
    set(&mut engine, Setting::Density, ParamValue::Number(50));
    let played = run(&mut engine, 800);
    // Rising edges: a trigger stays high as long as the clock does.
    let trigs = played
        .windows(2)
        .filter(|pair| pair[1].2 > 0 && pair[0].2 == 0)
        .count();
    // Forty steps reached, a clock each. With `GATE` under 100 % and no
    // legato, as at start, a trigger never comes in a gate's tick-low gap.
    assert!((1..40).contains(&trigs), "some steps play: {trigs}");
    for (ms, &(_, gate, trig)) in played.iter().enumerate() {
        assert!(trig == 0 || gate > 0, "a trigger with its gate, at {ms} ms");
    }
}

#[test]
fn a_legato_holds_one_gate_across_two_notes() {
    let mut engine = pair();
    set(&mut engine, Setting::Legato, ParamValue::Number(100));
    let played = run(&mut engine, 800);
    // Past the first step, the gate never falls: each played step ties.
    let gates = &played[40..];
    assert!(gates.iter().all(|&(_, gate, _)| gate > 0));
    let notes = gates.iter().map(|&(note, ..)| note);
    assert!(
        notes.clone().zip(notes.skip(1)).any(|(a, b)| a != b),
        "notes change under the held gate"
    );
}

#[test]
fn an_absorbed_step_is_realigned_by_loop() {
    let mut engine = pair();
    // Eighths on a clock of sixteenths, the weights at full contrast: some
    // steps get no unit and are absorbed, so NOTES falls behind.
    set(&mut engine, Setting::Variation, ParamValue::Number(100));
    set(&mut engine, Setting::Grid, ParamValue::Choice(0));
    let mut behind = false;
    let mut realigned = 0;
    for ms in 0..4_000 {
        tick(&mut engine, ms % 20 < 5);
        let rhythm = engine.app::<WeaveApp>();
        let notes = engine.app::<NotesApp>().sequence().position();
        if rhythm.outputs()[3] > 0 {
            assert_eq!(notes, Some(0), "LOOP brings NOTES back to its first step");
            realigned += 1;
        } else if notes != rhythm.pattern().position() {
            behind = true;
        }
    }
    assert!(behind, "some step absorbed");
    assert!(realigned > 3);
}
