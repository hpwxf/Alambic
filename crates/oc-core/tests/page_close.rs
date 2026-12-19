//! A page of the engine that closes on a click gives the panel back to the
//! applet without that click (journal/D-021): its release is not a tap,
//! nor its hold a long press, for the applet shown after it (issue #78).
//!
//! Each test drives the engine as the backends do: one tick per
//! millisecond, a patch request served after the tick that made it, and the
//! switch released some ticks after the press that closed the page. The
//! applet under it is one that answers a release: `RATCHET` opens its CV
//! submenu on a right tap, `DIAGNOSTIC` changes mode on a left tap.
//!
//! The pages that close on no click are left out: the routing page and the
//! global page from it close on a long press, whose release fires nothing,
//! and the chord leaves every page with `up` and `down`, which it takes
//! whole. A patch reset closes the global page on a click too, but on empty
//! slots, with no applet to reach.
//!
//! Two hand-overs come from no click but find one held all the same: a host
//! (the probe) launching an applet over the open menu, and the boot splash
//! ending. The button held then is not the applet's either.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::AppId;
use oc_core::apps::diagnostic::DiagnosticApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::global::GlobalLine;
use oc_core::patch::{
    PatchBuffers, PatchName, PatchOutcome, PatchRequest, PatchSlot, PatchStore, serve,
};
use oc_core::platform::Button;
use oc_core::splash::DURATION_MICROS;
use oc_core::system::Line;
use oc_core::testing::{MockEngine, PatchMemoryFlash, mock_engine, mock_engine_at_boot};
use oc_core::wizard::Step;

type Store = PatchStore<PatchMemoryFlash, Box<PatchBuffers>>;

/// Ticks a switch stays down, and then up: past the debounce, short of a
/// long press.
const CLICK_TICKS: usize = 5;

/// An engine running `id` in the slot with the focus.
fn running(id: AppId) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(id);
    run_ticks(&mut engine, 1, None);
    engine
}

/// Runs `count` ticks of a millisecond, each followed, as on every backend,
/// by serving what the patch page asked for from `store`.
fn run_ticks(engine: &mut MockEngine, count: usize, mut store: Option<&mut Store>) {
    for _ in 0..count {
        engine.clock().advance(1_000);
        engine.tick();
        if let Some(store) = store.as_deref_mut() {
            let _ = serve(engine, Some(store));
        }
    }
}

/// Presses `button`, then releases it on a later tick.
fn click(engine: &mut MockEngine, button: Button, mut store: Option<&mut Store>) {
    for down in [true, false] {
        engine.parts_mut().3.hold(button, down);
        run_ticks(engine, CLICK_TICKS, store.as_deref_mut());
    }
}

/// Turns encoder `index` by `detents`, one tick.
fn turn(engine: &mut MockEngine, index: usize, detents: i8) {
    engine.parts_mut().3.turn(index, detents);
    run_ticks(engine, 1, None);
}

/// Opens the global page with a long `down`.
fn open_global(engine: &mut MockEngine) {
    engine.parts_mut().3.hold(Button::Down, true);
    run_ticks(engine, usize::try_from(LONG_PRESS_TICKS).unwrap() + 1, None);
    engine.parts_mut().3.hold(Button::Down, false);
    run_ticks(engine, CLICK_TICKS, None);
    assert!(engine.global_is_open());
}

/// Moves the global page's highlight to `line`.
fn go_to_global(engine: &mut MockEngine, line: GlobalLine) {
    while engine.global_page().line() != line {
        turn(engine, 0, 1);
    }
}

/// Opens the global page's `line` with a right click.
fn open_from_global(engine: &mut MockEngine, line: GlobalLine) {
    open_global(engine);
    go_to_global(engine, line);
    click(engine, Button::RightEncoder, None);
}

/// Whether `RATCHET`'s CV submenu stayed shut: nothing reached it.
fn ratchet_untouched(engine: &MockEngine) {
    assert_eq!(
        engine.app::<RatchetApp>().assigning(),
        None,
        "the release of the click that closed the page reached the applet"
    );
}

#[test]
fn the_click_that_launches_from_the_menu_stays_the_menu_s() {
    let mut engine = running(AppId::Ratchet);
    for down in [true, false] {
        engine.parts_mut().3.hold(Button::Up, down);
        engine.parts_mut().3.hold(Button::Down, down);
        run_ticks(&mut engine, CLICK_TICKS, None);
    }
    assert!(engine.menu_is_open());
    click(&mut engine, Button::RightEncoder, None);
    assert!(!engine.menu_is_open());
    assert_eq!(engine.current_app(), AppId::Ratchet);
    ratchet_untouched(&engine);
}

#[test]
fn the_click_that_leaves_the_global_page_stays_the_page_s() {
    let mut engine = running(AppId::Ratchet);
    open_from_global(&mut engine, GlobalLine::Exit);
    assert!(!engine.global_is_open());
    ratchet_untouched(&engine);

    let mut engine = running(AppId::Diagnostic);
    let mode = engine.app::<DiagnosticApp>().mode();
    open_global(&mut engine);
    click(&mut engine, Button::LeftEncoder, None);
    assert!(!engine.global_is_open());
    assert_eq!(
        engine.app::<DiagnosticApp>().mode(),
        mode,
        "the left tap that closed the page changed the applet's mode"
    );
}

#[test]
fn the_click_that_loads_a_patch_from_the_patch_page_stays_the_page_s() {
    let mut store = Store::new(PatchMemoryFlash::erased(), Box::default());
    let mut engine = running(AppId::Ratchet);
    let slot = PatchSlot::ALL[0];
    engine.request_patch(PatchRequest::Save(slot, PatchName::from_text("R")));
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        Some(PatchOutcome::Saved)
    );
    open_from_global(&mut engine, GlobalLine::Patches);
    assert!(engine.patches_is_open());
    assert_eq!(engine.patch_page().slot(), Some(slot));

    // The slot holds a patch: `LOAD` is its first action.
    click(&mut engine, Button::RightEncoder, Some(&mut store));
    assert!(!engine.patches_is_open(), "a load goes back to the applet");
    ratchet_untouched(&engine);
}

#[test]
fn the_click_that_leaves_setup_stays_the_settings_screen_s() {
    for line in [Line::Save, Line::Exit] {
        let mut engine = running(AppId::Ratchet);
        open_from_global(&mut engine, GlobalLine::Setup);
        assert!(engine.system_is_open());
        while engine.system().line() != line {
            turn(&mut engine, 0, 1);
        }
        click(&mut engine, Button::RightEncoder, None);
        assert!(!engine.system_is_open(), "{line:?} closes the screen");
        ratchet_untouched(&engine);
    }
    let mut engine = running(AppId::Diagnostic);
    let mode = engine.app::<DiagnosticApp>().mode();
    open_from_global(&mut engine, GlobalLine::Setup);
    click(&mut engine, Button::LeftEncoder, None);
    assert!(!engine.system_is_open());
    click(&mut engine, Button::LeftEncoder, None);
    assert!(!engine.global_is_open(), "back to the applet, page by page");
    assert_eq!(
        engine.app::<DiagnosticApp>().mode(),
        mode,
        "a left tap that left a page changed the applet's mode"
    );
}

#[test]
fn the_click_on_the_wizard_s_finish_stays_the_wizard_s() {
    for keep in [true, false] {
        let mut engine = running(AppId::Ratchet);
        open_from_global(&mut engine, GlobalLine::Calibrate);
        assert!(engine.calibration_is_open());
        while engine.wizard().step() != Step::Finish {
            click(&mut engine, Button::Down, None);
        }
        if !keep {
            // The right encoder turns `KEEP` into `DISCARD`.
            turn(&mut engine, 1, 1);
        }
        click(&mut engine, Button::RightEncoder, None);
        assert!(!engine.calibration_is_open(), "keep {keep}: closed");
        ratchet_untouched(&engine);
    }
}

#[test]
fn a_button_held_when_a_host_launches_over_the_menu_stays_the_menu_s() {
    // `up` acts on its release, the left switch's release is DIAGNOSTIC's
    // tap: neither may act once the menu has gone.
    for button in [Button::Up, Button::LeftEncoder] {
        let mut engine = running(AppId::Diagnostic);
        let mode = engine.app::<DiagnosticApp>().mode();
        let focus = engine.apps().focus();
        for down in [true, false] {
            engine.parts_mut().3.hold(Button::Up, down);
            engine.parts_mut().3.hold(Button::Down, down);
            run_ticks(&mut engine, CLICK_TICKS, None);
        }
        assert!(engine.menu_is_open());

        engine.parts_mut().3.hold(button, true);
        run_ticks(&mut engine, CLICK_TICKS, None);
        // As the probe's server does, between two ticks.
        engine.select_app(AppId::Diagnostic);
        assert!(!engine.menu_is_open());
        engine.parts_mut().3.hold(button, false);
        run_ticks(&mut engine, CLICK_TICKS, None);

        assert_eq!(engine.apps().focus(), focus, "{button:?} moved the focus");
        assert_eq!(
            engine.app::<DiagnosticApp>().mode(),
            mode,
            "{button:?} changed the applet's mode"
        );
    }
}

#[test]
fn a_button_held_as_the_splash_ends_is_not_the_applet_s() {
    let splash_ticks = usize::try_from(DURATION_MICROS / 1_000).unwrap();
    for button in [Button::Up, Button::RightEncoder] {
        let mut engine = mock_engine_at_boot(0);
        engine.select_app(AppId::Ratchet);
        let focus = engine.apps().focus();
        run_ticks(&mut engine, splash_ticks - 100, None);
        engine.parts_mut().3.hold(button, true);
        run_ticks(&mut engine, 200, None);
        assert!(!engine.calibration_is_open() && !engine.system_is_open());
        assert_eq!(engine.current_app(), AppId::Ratchet, "past the splash");
        engine.parts_mut().3.hold(button, false);
        run_ticks(&mut engine, CLICK_TICKS, None);

        assert_eq!(engine.apps().focus(), focus, "{button:?} moved the focus");
        ratchet_untouched(&engine);
    }
}
