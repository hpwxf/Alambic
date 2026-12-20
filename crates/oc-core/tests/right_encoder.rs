//! The right encoder's switch: a short press acts on its release, so that a
//! long one can be told from it. The step editors draw the step anew with a
//! long press; anywhere else on an applet's screen it does nothing.
//! `DIAGNOSTIC` apart, which shows the switch itself: it acts on the press,
//! however long (`tests/diagnostic.rs`).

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

/// `id` alone, its screen drawn on every tick, and the same beside it: one
/// to press, the other to leave alone meanwhile.
fn twins(id: AppId) -> [MockEngine; 2] {
    [(); 2].map(|()| {
        let mut engine = mock_engine(0);
        engine.select_app(id);
        engine.set_render_interval(1);
        tick(&mut engine, false);
        engine
    })
}

/// What a patch keeps of `engine`.
fn kept(engine: &MockEngine) -> Vec<u8> {
    let mut bytes = [0; 2_048];
    let len = engine.apps().capture(&PatchName::EMPTY, &mut bytes);
    bytes[..len.expect("a patch of one applet fits")].to_vec()
}

#[test]
fn a_long_press_outside_an_editor_changes_nothing() {
    for id in AppId::ALL {
        let [mut pressed, mut left_alone] = twins(id);
        // On several lines, each turned away from its default first.
        for line in 0..4 {
            for engine in [&mut pressed, &mut left_alone] {
                engine.parts_mut().3.turn(0, i8::from(line > 0));
                engine.parts_mut().3.turn(1, 3);
                tick(engine, false);
            }
            if id == AppId::Diagnostic {
                continue;
            }
            hold(&mut pressed, Button::RightEncoder, LONG_PRESS_TICKS + 10);
            for _ in 0..LONG_PRESS_TICKS + 14 {
                tick(&mut left_alone, false);
            }
            assert_eq!(kept(&pressed), kept(&left_alone), "{id:?}, line {line}");
            let [shown, expected] =
                [&mut pressed, &mut left_alone].map(|engine| *engine.frame().as_bytes());
            assert_eq!(shown, expected, "{id:?}, line {line}: another screen");
        }
        // The panel is still the applet's, and the module's.
        hold(&mut pressed, Button::Up, LONG_PRESS_TICKS + 10);
        assert!(pressed.routing_is_open(), "{id:?}: the routing page");
    }
}

#[test]
fn a_long_press_in_a_step_editor_draws_the_step_anew() {
    /// The step edited, the first, and what the applet holds for each.
    struct Case {
        id: AppId,
        editing: fn(&MockEngine) -> Option<usize>,
        drawn: fn(&MockEngine) -> Vec<[u16; 2]>,
    }
    let cases = [
        Case {
            id: AppId::Melody,
            editing: |engine| engine.app::<MelodyApp>().editing(),
            drawn: |engine| {
                let sequence = engine.app::<MelodyApp>().sequence();
                (0..8).map(|step| [sequence.place(step), 0]).collect()
            },
        },
        Case {
            id: AppId::Notes,
            editing: |engine| engine.app::<NotesApp>().editing(),
            drawn: |engine| {
                let sequence = engine.app::<NotesApp>().sequence();
                (0..8).map(|step| [sequence.place(step), 0]).collect()
            },
        },
        Case {
            id: AppId::Weave,
            editing: |engine| engine.app::<WeaveApp>().editing(),
            drawn: |engine| {
                let ranks = engine.app::<WeaveApp>().pattern().ranks();
                let ranks = ranks.plays.iter().zip(&ranks.weights);
                ranks
                    .map(|(&play, &weight)| [play, weight].map(u16::from))
                    .collect()
            },
        },
    ];
    for Case { id, editing, drawn } in cases {
        let mut engine = mock_engine(0);
        engine.select_app(id);
        tick(&mut engine, false);
        click(&mut engine, Button::LeftEncoder);
        assert_eq!(editing(&engine), Some(0), "{id:?}: in the editor");
        let before = drawn(&engine);
        let anew = (0..8).any(|_| {
            long_right(&mut engine);
            drawn(&engine)[0] != before[0]
        });
        assert!(anew, "{id:?}: a long press draws the step anew");
        assert_eq!(drawn(&engine)[1..], before[1..], "{id:?}: the other steps");
        assert_eq!(editing(&engine), Some(0), "{id:?}: still in the editor");
    }
}
