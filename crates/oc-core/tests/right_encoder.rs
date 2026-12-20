//! The right encoder's switch: a short press acts on its release, so that a
//! long one can be told from it. The step editors draw the step anew with a
//! long press; anywhere else it does nothing.

use oc_core::apps::AppId;
use oc_core::apps::melody::MelodyApp;
use oc_core::apps::notes::NotesApp;
use oc_core::apps::supersaw::SupersawApp;
use oc_core::apps::weave::WeaveApp;
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::modulation::AssignLine;
use oc_core::patch::PatchName;
use oc_core::platform::{Button, TriggerChannel};
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond, `TR1` as given.
fn tick(engine: &mut MockEngine, clock: bool) {
    engine.parts_mut().2.set(TriggerChannel::One, clock);
    engine.clock().advance(1_000);
    engine.tick();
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

/// A long press of the right encoder, held past its long action.
fn long_right(engine: &mut MockEngine) {
    hold(engine, Button::RightEncoder, LONG_PRESS_TICKS + 10);
}

/// A short press of `button`.
fn click(engine: &mut MockEngine, button: Button) {
    hold(engine, button, 4);
}

/// `SUPERSAW` alone, its screen drawn on every tick.
fn supersaw() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    engine.set_render_interval(1);
    tick(&mut engine, false);
    engine
}

#[test]
fn a_short_right_click_acts_on_its_release_and_a_long_one_does_not() {
    let mut engine = supersaw();
    engine.parts_mut().3.hold(Button::RightEncoder, true);
    for _ in 0..10 {
        tick(&mut engine, false);
    }
    assert_eq!(
        engine.app::<SupersawApp>().assigning(),
        None,
        "nothing while held: it may become a long press"
    );
    engine.parts_mut().3.hold(Button::RightEncoder, false);
    for _ in 0..4 {
        tick(&mut engine, false);
    }
    assert_eq!(
        engine.app::<SupersawApp>().assigning(),
        Some(AssignLine::Input),
        "NOTE's input submenu, on the release"
    );
    click(&mut engine, Button::LeftEncoder);
    long_right(&mut engine);
    assert_eq!(
        engine.app::<SupersawApp>().assigning(),
        None,
        "a long press opens no submenu"
    );
}

#[test]
fn a_long_press_outside_an_editor_changes_nothing() {
    for id in AppId::ALL {
        let mut engine = mock_engine(0);
        engine.select_app(id);
        engine.set_render_interval(1);
        tick(&mut engine, false);
        let state = |engine: &MockEngine| {
            let mut bytes = [0; 2_048];
            let name = PatchName::EMPTY;
            let len = engine.apps().capture(&name, &mut bytes).unwrap();
            bytes[..len].to_vec()
        };
        let before = state(&engine);
        long_right(&mut engine);
        assert_eq!(state(&engine), before, "{id:?}");
        // The panel is still the applet's, and the module's.
        hold(&mut engine, Button::Up, LONG_PRESS_TICKS + 10);
        assert!(engine.routing_is_open(), "{id:?}: the routing page");
    }
}

#[test]
fn a_long_press_in_a_step_editor_draws_the_step_anew() {
    /// The step edited, and what the applet holds for it.
    struct Case {
        id: AppId,
        editing: fn(&MockEngine) -> bool,
        drawn: fn(&MockEngine) -> Vec<u16>,
    }
    let cases = [
        Case {
            id: AppId::Melody,
            editing: |engine| engine.app::<MelodyApp>().editing().is_some(),
            drawn: |engine| vec![engine.app::<MelodyApp>().sequence().place(0)],
        },
        Case {
            id: AppId::Notes,
            editing: |engine| engine.app::<NotesApp>().editing().is_some(),
            drawn: |engine| vec![engine.app::<NotesApp>().sequence().place(0)],
        },
        Case {
            id: AppId::Weave,
            editing: |engine| engine.app::<WeaveApp>().editing().is_some(),
            drawn: |engine| {
                let ranks = engine.app::<WeaveApp>().pattern().ranks();
                let ranks = ranks.plays.iter().chain(&ranks.weights);
                ranks.map(|&rank| u16::from(rank)).collect()
            },
        },
    ];
    for Case { id, editing, drawn } in cases {
        let mut engine = mock_engine(0);
        engine.select_app(id);
        tick(&mut engine, false);
        click(&mut engine, Button::LeftEncoder);
        assert!(editing(&engine), "{id:?}: in the editor");
        let anew = (0..8).any(|_| {
            let before = drawn(&engine);
            long_right(&mut engine);
            drawn(&engine) != before
        });
        assert!(anew, "{id:?}: a long press draws the step anew");
        assert!(editing(&engine), "{id:?}: still in the editor");
    }
}
