//! An input that reads another instance's port (journal/D-048): `SUPERSAW`
//! playing the notes of `MELODY` without a cable, assigned in the submenu
//! as a CV jack would be, and the ports that are not offered.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::AppId;
use oc_core::apps::common::note::frequency_from;
use oc_core::apps::melody::{MelodyApp, Setting as MelodySetting};
use oc_core::apps::supersaw::{Setting, SupersawApp};
use oc_core::modulation::{AssignLine, Effect, Source};
use oc_core::platform::{Button, CvChannel, TriggerChannel};
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond, `TR1` as given.
fn tick(engine: &mut MockEngine, clock: bool) {
    engine.parts_mut().2.set(TriggerChannel::One, clock);
    engine.clock().advance(1_000);
    engine.tick();
}

/// A clock of 5 ms, then 45 ms low.
fn clock(engine: &mut MockEngine) {
    for high in (0..50).map(|ms| ms < 5) {
        tick(engine, high);
    }
}

/// Turns encoder `index` by `detents`, one tick.
fn turn(engine: &mut MockEngine, index: usize, detents: i8) {
    engine.parts_mut().3.turn(index, detents);
    tick(engine, false);
}

/// Clicks the right encoder: it opens and closes the input submenu.
fn click(engine: &mut MockEngine) {
    for down in [true, true, true, true, false, false, false, false] {
        engine.parts_mut().3.hold(Button::RightEncoder, down);
        tick(engine, false);
    }
}

/// `MELODY` in the first slot, on A to D; `SUPERSAW` in the second, with
/// the focus and no jack left.
fn melody_and_supersaw() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Melody);
    assert!(engine.select_app_at(1, AppId::Supersaw));
    assert!(engine.apps_mut().set_focus(1));
    tick(&mut engine, false);
    engine
}

/// In the focused applet's open submenu, picks `INPUT` and turns it by
/// `detents`.
fn turn_input(engine: &mut MockEngine, detents: i8) {
    while engine.app::<SupersawApp>().assigning() != Some(AssignLine::Input) {
        turn(engine, 0, 1);
    }
    turn(engine, 1, detents);
}

#[test]
fn supersaw_plays_the_notes_of_melody_through_its_note_input() {
    let mut engine = melody_and_supersaw();
    // NOTE, the first setting, takes CV1 at start: four detents further,
    // past CV2 to CV4, the first port of the instance in slot 1.
    click(&mut engine);
    turn_input(&mut engine, 4);
    click(&mut engine);
    let assign = engine
        .app::<SupersawApp>()
        .assign(Setting::Note, &engine.assigned::<SupersawApp>())
        .unwrap();
    assert_eq!(assign.input, Some(Source::Lane { slot: 0, port: 0 }));

    let mut heard = Vec::new();
    for _ in 0..8 {
        clock(&mut engine);
        let note = engine.app::<MelodyApp>().outputs()[0];
        let supersaw = engine.app::<SupersawApp>();
        let frequency = supersaw.frequency(&engine.assigned::<SupersawApp>());
        assert_eq!(
            frequency,
            frequency_from(supersaw.note(), note, Effect::Set),
            "MELODY's pitch itself: assigned, C4 at 0 V, to the millivolt"
        );
        heard.push(frequency);
    }
    heard.dedup();
    assert!(heard.len() > 1, "the pitch follows the steps: {heard:?}");
}

/// Assigns the focused `SUPERSAW`'s `NOTE` to the first port of slot
/// `slot`, `MELODY`'s.
fn note_from(engine: &mut MockEngine, slot: usize) {
    let note = engine
        .apps()
        .focused()
        .param_specs()
        .iter()
        .position(|spec| spec.name == "NOTE")
        .unwrap();
    let focus = engine.apps().focus();
    let mut assign = engine.apps().assign(focus, note).unwrap();
    assign.input = Source::lane(slot, 0);
    engine.apps_mut().set_assign(focus, note, assign).unwrap();
}

/// Clocks `MELODY` until a tick moves its note: `SUPERSAW` plays the new
/// one on that very tick (journal/D-048, revision of 2026-12-05).
fn assert_heard_in_the_same_tick(engine: &mut MockEngine) {
    for _ in 0..5 {
        clock(engine);
    }
    let level = engine.app::<MelodyApp>().outputs()[0];
    tick(engine, true);
    let after = engine.app::<MelodyApp>().outputs()[0];
    assert_ne!(level, after, "a step taken");
    let supersaw = engine.app::<SupersawApp>();
    assert_eq!(
        supersaw.frequency(&engine.assigned::<SupersawApp>()),
        frequency_from(supersaw.note(), after, Effect::Set),
        "the step's level on its own tick"
    );
}

#[test]
fn a_port_routed_nowhere_still_feeds_an_input_on_the_same_tick() {
    let mut engine = melody_and_supersaw();
    engine.apps_mut().set_route(0, 0, None).unwrap();
    note_from(&mut engine, 0);
    assert_heard_in_the_same_tick(&mut engine);
}

#[test]
fn a_reader_left_of_its_source_hears_it_on_the_same_tick() {
    // SUPERSAW in slot 0, MELODY in slot 1: the order follows the link,
    // not the slots.
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    assert!(engine.select_app_at(1, AppId::Melody));
    tick(&mut engine, false);
    note_from(&mut engine, 1);
    assert_heard_in_the_same_tick(&mut engine);
}

#[test]
fn an_applet_is_never_offered_its_own_ports_nor_an_audio_one() {
    let mut engine = melody_and_supersaw();
    // MELODY's TRANSPOSE: past CV4 there is only SUPERSAW, whose ports
    // carry sound, and MELODY's own.
    assert!(engine.apps_mut().set_focus(0));
    // Back to the first field, where the paged list stops, then on.
    turn(&mut engine, 0, -64);
    while engine.app::<MelodyApp>().selected() != MelodySetting::Transpose {
        turn(&mut engine, 0, 1);
    }
    click(&mut engine);
    turn(&mut engine, 1, 20);
    assert_eq!(
        engine
            .app::<MelodyApp>()
            .assign(MelodySetting::Transpose, &engine.assigned::<MelodyApp>())
            .unwrap()
            .input,
        Some(Source::Jack(CvChannel::Four)),
        "stops at CV4"
    );

    // What the submenu offers, as a host sees it.
    let bus = engine.apps().bus(Some(0));
    assert!(!bus.offers(0, 0), "its own");
    assert!(!bus.offers(1, 0), "SUPERSAW's L/MONO");
    assert!(engine.apps().bus(Some(1)).offers(0, 3), "MELODY's GATE");
}

/// Holds `button` for `ticks`, then lets it go.
fn hold(engine: &mut MockEngine, button: Button, ticks: u32) {
    engine.parts_mut().3.hold(button, true);
    for _ in 0..ticks {
        tick(engine, false);
    }
    engine.parts_mut().3.hold(button, false);
    for _ in 0..4 {
        tick(engine, false);
    }
}

#[test]
fn melody_steps_on_ratchets_thru_once_its_clock_reads_it() {
    use oc_core::apps::{InputKind, InputSource};
    use oc_core::buttons::LONG_PRESS_TICKS;

    // RATCHET in the first slot copies TR1 to THRU; MELODY in the second,
    // with the focus, would read TR1 itself.
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Ratchet);
    assert!(engine.select_app_at(1, AppId::Melody));
    assert!(engine.apps_mut().set_focus(1));
    // Its routing page (a long up): CLOCK is the first input, after its four
    // outputs; past TR4 comes RATCHET's first port, THRU.
    hold(&mut engine, Button::Up, LONG_PRESS_TICKS + 10);
    assert!(engine.routing_is_open());
    turn(&mut engine, 0, 4);
    turn(&mut engine, 1, 4);
    let plugged = engine
        .apps()
        .inputs_at(1)
        .unwrap()
        .source(InputKind::Trigger, 0);
    assert_eq!(plugged, InputSource::lane(0, 0), "CLOCK <- 1:THRU");
    hold(&mut engine, Button::Up, LONG_PRESS_TICKS + 10);
    assert!(!engine.routing_is_open());

    // Each clock on TR1 reaches MELODY through RATCHET, one tick late.
    let position = |engine: &MockEngine| engine.app::<MelodyApp>().sequence().position();
    let before = position(&engine);
    for _ in 0..3 {
        clock(&mut engine);
    }
    assert_ne!(position(&engine), before, "MELODY stepped on THRU");

    // RATCHET gone: nothing clocks MELODY any more.
    engine.select_app_at(0, AppId::Nothing);
    let held = position(&engine);
    clock(&mut engine);
    assert_eq!(position(&engine), held, "the port reads 0 V, low");
}

#[test]
fn an_input_off_reads_nothing_and_leaves_its_jack_to_others() {
    use oc_core::apps::InputSource;

    let mut engine = mock_engine(0);
    engine.select_app(AppId::Melody);
    tick(&mut engine, false);
    for _ in 0..3 {
        clock(&mut engine);
    }
    let position = |engine: &MockEngine| engine.app::<MelodyApp>().sequence().position();
    let played = position(&engine);
    // RESET, its second input, on OFF: TR2, high, arms nothing.
    engine.apps_mut().set_input(0, 1, InputSource::Off).unwrap();
    engine.parts_mut().2.set(TriggerChannel::Two, true);
    tick(&mut engine, false);
    engine.parts_mut().2.set(TriggerChannel::Two, false);
    clock(&mut engine);
    assert_ne!(position(&engine), Some(0), "no reset: the loop goes on");
    assert_ne!(position(&engine), played, "a step further");
}
