//! Replacing an applet that has links (journal/D-048, revision
//! R5): the menu's click opens the page `REPLACE`, which lists
//! the links and keeps them, unplugs them, or changes nothing.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::{AppId, End, InputKind, InputSource, Other, Wire};
use oc_core::menu::MenuEntry;
use oc_core::modulation::{Assign, Source};
use oc_core::platform::Button;
use oc_core::replace::Choice;
use oc_core::shared::SharedId;
use oc_core::shared::clock::ClockSettings;
use oc_core::testing::{MockEngine, mock_engine};

/// Runs `count` ticks of one millisecond.
fn run_ticks(engine: &mut MockEngine, count: usize) {
    for _ in 0..count {
        engine.clock().advance(1_000);
        engine.tick();
    }
}

/// Holds or releases a button without running a tick.
fn hold(engine: &mut MockEngine, button: Button, down: bool) {
    engine.parts_mut().3.hold(button, down);
}

/// Presses a button and releases it, long enough for its action to fire.
fn tap(engine: &mut MockEngine, button: Button) {
    hold(engine, button, true);
    run_ticks(engine, 5);
    hold(engine, button, false);
    run_ticks(engine, 5);
}

/// Turns `encoder` by `detents` and runs a tick.
fn turn(engine: &mut MockEngine, encoder: usize, detents: i8) {
    engine.parts_mut().3.turn(encoder, detents);
    run_ticks(engine, 1);
}

/// Holds `up` and `down` together, then releases both: the menu chord.
fn chord(engine: &mut MockEngine) {
    hold(engine, Button::Up, true);
    run_ticks(engine, 40);
    hold(engine, Button::Down, true);
    run_ticks(engine, 10);
    hold(engine, Button::Up, false);
    hold(engine, Button::Down, false);
    run_ticks(engine, 10);
}

/// Opens the menu and clicks `id` in it.
fn pick(engine: &mut MockEngine, id: AppId) {
    chord(engine);
    assert!(engine.menu_is_open());
    for _ in 0..AppId::ALL.len() {
        if engine.menu_selection() == MenuEntry::App(id) {
            break;
        }
        tap(engine, Button::Down);
    }
    assert_eq!(engine.menu_selection(), MenuEntry::App(id));
    tap(engine, Button::RightEncoder);
}

/// `SUPERSAW`'s `NOTE` reading port `port` of slot 0.
fn note_from(port: u8) -> Assign {
    Assign::starting(Some(Source::Lane { slot: 0, port }))
}

/// `RATCHET` in slot 0, with the focus; `MELODY` in slot 1, clocked by
/// `RATCHET`'s `BURST`; `SUPERSAW` in slot 2, its `NOTE` set by
/// `RATCHET`'s `THRU`.
fn linked() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Ratchet);
    assert!(engine.select_app_at(1, AppId::Melody));
    assert!(engine.select_app_at(2, AppId::Supersaw));
    let apps = engine.apps_mut();
    apps.set_input(1, 0, InputSource::Lane { slot: 0, port: 1 })
        .unwrap();
    apps.set_assign(2, 0, note_from(0)).unwrap();
    assert!(apps.set_focus(0));
    run_ticks(&mut engine, 1);
    engine
}

/// What `MELODY`'s `CLOCK`, in slot 1, reads.
fn melody_clock(engine: &MockEngine) -> Option<InputSource> {
    engine
        .apps()
        .inputs_at(1)
        .unwrap()
        .source(InputKind::Trigger, 0)
}

/// What `SUPERSAW`'s `NOTE`, in slot 2, takes.
fn supersaw_note(engine: &MockEngine) -> Assign {
    engine.apps().assign(2, 0).unwrap()
}

#[test]
fn the_host_lists_every_link_of_a_slot_both_ways() {
    let mut engine = linked();
    // And `RATCHET`'s own `CLOCK` reading `MELODY`'s `GATE`.
    engine
        .apps_mut()
        .set_input(0, 0, InputSource::Lane { slot: 1, port: 3 })
        .unwrap();
    let wires: Vec<Wire> = engine.apps().wires(0).collect();
    assert_eq!(
        wires,
        [
            Wire {
                other: Other::Slot(1),
                own: End::Port(1),
                theirs: End::Input(0)
            },
            Wire {
                other: Other::Slot(1),
                own: End::Input(0),
                theirs: End::Port(3)
            },
            Wire {
                other: Other::Slot(2),
                own: End::Port(0),
                theirs: End::Param(0)
            },
        ],
        "slot by slot: what the other reads of it, then what it reads"
    );
    assert_eq!(engine.apps().wires(3).count(), 0, "an empty slot, unread");
}

#[test]
fn picking_another_applet_for_a_linked_slot_asks_first() {
    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    assert!(engine.replace_is_open(), "the page opens");
    assert_eq!(engine.replace_page().target(), AppId::Tone);
    assert_eq!(
        engine.replace_page().choice(),
        Choice::Cancel,
        "a second click by habit changes nothing"
    );
    assert_eq!(engine.current_app(), AppId::Ratchet, "nothing replaced yet");
    run_ticks(&mut engine, 20);
    assert!(engine.replace_is_open(), "it waits for a choice");
}

#[test]
fn cancel_changes_nothing() {
    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    tap(&mut engine, Button::RightEncoder);
    assert!(!engine.replace_is_open());
    assert!(!engine.menu_is_open());
    assert_eq!(engine.current_app(), AppId::Ratchet);
    assert_eq!(
        melody_clock(&engine),
        Some(InputSource::Lane { slot: 0, port: 1 })
    );
    assert_eq!(supersaw_note(&engine), note_from(0));
}

#[test]
fn the_chord_cancels_too() {
    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    chord(&mut engine);
    assert!(!engine.replace_is_open());
    assert!(!engine.menu_is_open(), "back to the applet, not the menu");
    assert_eq!(engine.current_app(), AppId::Ratchet);
}

#[test]
fn keep_replaces_and_leaves_the_others_reading_the_slot() {
    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    turn(&mut engine, 1, -2);
    assert_eq!(engine.replace_page().choice(), Choice::Keep);
    tap(&mut engine, Button::RightEncoder);
    assert!(!engine.replace_is_open());
    assert_eq!(engine.current_app(), AppId::Tone);
    assert_eq!(
        melody_clock(&engine),
        Some(InputSource::Lane { slot: 0, port: 1 }),
        "still plugged into slot 0's second port"
    );
    assert_eq!(supersaw_note(&engine), note_from(0));
}

#[test]
fn unplug_replaces_and_unplugs_the_others() {
    let mut engine = linked();
    let used = engine.apps().assigns_used();
    pick(&mut engine, AppId::Tone);
    turn(&mut engine, 1, -1);
    assert_eq!(engine.replace_page().choice(), Choice::Unplug);
    tap(&mut engine, Button::RightEncoder);
    assert!(!engine.replace_is_open());
    assert_eq!(engine.current_app(), AppId::Tone);
    assert_eq!(melody_clock(&engine), Some(InputSource::Off));
    assert_eq!(supersaw_note(&engine), Assign::NONE);
    assert_eq!(
        engine.apps().assigns_used(),
        used - 1,
        "the assignment's entry freed, and `TONE` assigns nothing"
    );
    assert_eq!(engine.apps().wires(0).count(), 0);
}

#[test]
fn the_right_encoder_stops_at_the_ends() {
    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    turn(&mut engine, 1, 5);
    assert_eq!(engine.replace_page().choice(), Choice::Cancel);
    turn(&mut engine, 1, -9);
    assert_eq!(engine.replace_page().choice(), Choice::Keep);
}

#[test]
fn a_slot_without_links_is_replaced_at_once() {
    let mut engine = linked();
    assert!(engine.apps_mut().set_focus(3));
    pick(&mut engine, AppId::Tone);
    assert!(!engine.replace_is_open());
    assert_eq!(engine.current_app(), AppId::Tone);
}

#[test]
fn the_same_applet_picked_again_asks_nothing() {
    let mut engine = linked();
    pick(&mut engine, AppId::Ratchet);
    assert!(!engine.replace_is_open());
    assert_eq!(engine.current_app(), AppId::Ratchet);
    assert_eq!(
        melody_clock(&engine),
        Some(InputSource::Lane { slot: 0, port: 1 })
    );
}

#[test]
fn a_host_replacing_the_applet_closes_the_page() {
    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    engine.select_app(AppId::Scope);
    assert!(
        !engine.replace_is_open(),
        "its choice would undo the host's"
    );
    assert_eq!(engine.current_app(), AppId::Scope);

    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    assert!(engine.select_app_at(3, AppId::Scope));
    assert!(engine.replace_is_open(), "another slot: the page stays");
    assert!(engine.select_app_at(0, AppId::Scope));
    assert!(!engine.replace_is_open());
}

#[test]
fn a_trigger_port_that_follows_a_linked_lane_is_listed_too() {
    let mut engine = linked();
    // `ACIDITY` in slot 3, its `GATE` on `RATCHET`'s `BURST`: its `STRIKE`,
    // at `OFF`, follows `GATE`, so strikes from `BURST` too.
    assert!(engine.select_app_at(3, AppId::Acidity));
    engine
        .apps_mut()
        .set_input(3, 0, InputSource::Lane { slot: 0, port: 1 })
        .unwrap();
    let theirs: Vec<End> = engine
        .apps()
        .wires(0)
        .filter(|wire| wire.other == Other::Slot(3))
        .map(|wire| wire.theirs)
        .collect();
    assert_eq!(theirs, [End::Input(0), End::Input(1)], "GATE, then STRIKE");
    engine.apps_mut().unplug(0);
    assert_eq!(
        engine
            .apps()
            .wires(0)
            .filter(|w| w.other == Other::Slot(3))
            .count(),
        0
    );
}

#[test]
fn a_clock_that_follows_the_slot_is_listed_and_unplugged() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Ratchet);
    let port = |port| InputSource::Lane { slot: 0, port };
    let settings = ClockSettings {
        source: port(0),
        reset: port(1),
        ..ClockSettings::DEFAULT
    };
    engine.apps_mut().set_clock(settings).unwrap();
    let wires: Vec<Wire> = engine.apps().wires(0).collect();
    let wire = |own, name| Wire {
        other: Other::Shared(SharedId::Clock),
        own: End::Port(own),
        theirs: End::Setting(name),
    };
    assert_eq!(wires, [wire(0, "SOURCE"), wire(1, "RESET")]);
    pick(&mut engine, AppId::Tone);
    assert!(
        engine.replace_is_open(),
        "asks, though no instance reads it"
    );
    turn(&mut engine, 1, -1);
    tap(&mut engine, Button::RightEncoder);
    assert_eq!(engine.current_app(), AppId::Tone);
    let clock = engine.apps().clock().settings();
    assert_eq!(*clock, ClockSettings::DEFAULT, "internal again, no reset");
}

#[test]
fn an_applet_that_reads_only_itself_is_replaced_at_once() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Ratchet);
    let apps = engine.apps_mut();
    apps.set_input(0, 0, InputSource::Lane { slot: 0, port: 1 })
        .unwrap();
    apps.set_assign(0, 0, note_from(0)).unwrap();
    assert_eq!(engine.apps().wires(0).count(), 0);
    pick(&mut engine, AppId::Tone);
    assert!(!engine.replace_is_open());
    assert_eq!(engine.current_app(), AppId::Tone);
}

#[test]
fn emptying_a_linked_slot_asks_too() {
    let mut engine = linked();
    pick(&mut engine, AppId::Nothing);
    assert!(engine.replace_is_open());
    assert_eq!(engine.replace_page().target(), AppId::Nothing);
}

#[test]
fn the_page_is_drawn() {
    let mut engine = linked();
    pick(&mut engine, AppId::Tone);
    run_ticks(&mut engine, 40);
    assert!(engine.replace_is_open());
    assert!(engine.frame().lit_pixels() > 0, "the page is on screen");
}
