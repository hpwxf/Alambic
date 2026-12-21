//! The encoders' chord (journal/D-075): both switches held together on an
//! applet's screen open the page `SETUP`'s `ENC CHORD` names, and the left
//! switch leaves it for the applet. The chord is the panel's: the applet
//! sees neither click, which is why its left switch acts on the release.
//!
//! Each test drives the engine as the backends do: a tick per millisecond,
//! a switch released some ticks after its press.

use oc_core::apps::AppId;
use oc_core::apps::contour::ContourApp;
use oc_core::apps::melody::MelodyApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::patch::{PatchDirectory, PatchName, PatchSlot, SlotContent};
use oc_core::platform::Button;
use oc_core::settings::{ChordPage, Settings};
use oc_core::system::Line;
use oc_core::testing::{MockEngine, mock_engine};

/// Ticks a switch stays down, and then up: past the debounce, short of a
/// long press.
const CLICK_TICKS: u32 = 5;

/// Runs `ticks` ticks: the highest level A carried.
fn run(engine: &mut MockEngine, ticks: u32) -> i32 {
    let mut highest = i32::MIN;
    for _ in 0..ticks {
        engine.clock().advance(1_000);
        highest = highest.max(engine.tick().cv_out[0]);
    }
    highest
}

/// Holds `first`, then the other switch too, then lets both go: the highest
/// level A carried meanwhile.
fn chord(engine: &mut MockEngine, first: Button) -> i32 {
    let second = match first {
        Button::LeftEncoder => Button::RightEncoder,
        _ => Button::LeftEncoder,
    };
    let mut highest = i32::MIN;
    for (button, held) in [
        (first, true),
        (second, true),
        (first, false),
        (second, false),
    ] {
        engine.parts_mut().3.hold(button, held);
        highest = highest.max(run(engine, CLICK_TICKS));
    }
    highest
}

fn left(engine: &mut MockEngine) {
    for held in [true, false] {
        engine.parts_mut().3.hold(Button::LeftEncoder, held);
        run(engine, CLICK_TICKS);
    }
}

/// `id` running, the chord set to open `page`.
fn running(id: AppId, page: ChordPage) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.apply_settings(Settings {
        encoder_chord: page,
        ..Settings::DEFAULT
    });
    engine.select_app(id);
    run(&mut engine, 1);
    engine
}

/// Whether the page the chord opens is shown.
fn shown(engine: &MockEngine, page: ChordPage) -> bool {
    match page {
        ChordPage::Routing => engine.routing_is_open(),
        ChordPage::Global => engine.global_is_open(),
        ChordPage::ClockCells => engine.clock_cells_is_open(),
        ChordPage::Screensaver => engine.screensaver_is_on(),
        ChordPage::Patches => engine.patches_is_open(),
    }
}

/// Whether the applet with the focus has the screen.
fn on_the_applet(engine: &MockEngine) -> bool {
    !(engine.menu_is_open()
        || engine.routing_is_open()
        || engine.global_is_open()
        || engine.clock_cells_is_open()
        || engine.patches_is_open()
        || engine.system_is_open()
        || engine.screensaver_is_on())
}

#[test]
fn the_chord_opens_the_page_setup_names_and_the_left_switch_comes_back() {
    for page in ChordPage::ALL {
        for first in [Button::LeftEncoder, Button::RightEncoder] {
            let mut engine = running(AppId::Ratchet, page);
            chord(&mut engine, first);
            assert!(shown(&engine, page), "{page:?} from {first:?}");
            left(&mut engine);
            assert!(on_the_applet(&engine), "{page:?}: left for the applet");
            assert_eq!(engine.current_app(), AppId::Ratchet, "{page:?}");
        }
    }
}

#[test]
fn the_chord_reaches_no_applet() {
    for first in [Button::LeftEncoder, Button::RightEncoder] {
        // A burst by hand, or the submenu.
        let mut engine = running(AppId::Ratchet, ChordPage::Global);
        chord(&mut engine, first);
        let ratchet = engine.app::<RatchetApp>();
        assert_eq!(ratchet.assigning(), None, "{first:?}");
        assert_eq!(ratchet.repeats_sent(), None, "{first:?}: a burst");
        // The step editor.
        let mut engine = running(AppId::Melody, ChordPage::Global);
        chord(&mut engine, first);
        assert!(!engine.app::<MelodyApp>().assigning(), "{first:?}");
        assert_eq!(engine.app::<MelodyApp>().editing(), None, "{first:?}");
    }
    // A gate by hand follows the switch held: the right one first, none.
    let mut engine = running(AppId::Contour, ChordPage::Global);
    let rest = run(&mut engine, 1);
    assert_eq!(chord(&mut engine, Button::RightEncoder), rest);
    assert_eq!(engine.app::<ContourApp>().assigning(), None);
}

#[test]
fn the_left_switch_acts_on_the_applet_at_its_release() {
    let mut engine = running(AppId::Ratchet, ChordPage::Global);
    engine.parts_mut().3.hold(Button::LeftEncoder, true);
    run(&mut engine, CLICK_TICKS);
    assert_eq!(
        engine.app::<RatchetApp>().repeats_sent(),
        None,
        "held: the chord may still form"
    );
    engine.parts_mut().3.hold(Button::LeftEncoder, false);
    run(&mut engine, CLICK_TICKS);
    assert!(
        engine.app::<RatchetApp>().repeats_sent().is_some(),
        "a burst"
    );

    let mut engine = running(AppId::Melody, ChordPage::Global);
    left(&mut engine);
    assert!(engine.app::<MelodyApp>().editing().is_some(), "the editor");
}

#[test]
fn the_chord_opens_nothing_but_from_the_applet() {
    // On a page, each switch keeps its role: the chord leaves the global
    // page as its left click does, and opens nothing.
    let mut engine = running(AppId::Ratchet, ChordPage::Patches);
    engine.parts_mut().3.hold(Button::Down, true);
    run(&mut engine, oc_core::buttons::LONG_PRESS_TICKS + 5);
    engine.parts_mut().3.hold(Button::Down, false);
    run(&mut engine, CLICK_TICKS);
    assert!(engine.global_is_open());
    chord(&mut engine, Button::LeftEncoder);
    assert!(on_the_applet(&engine));
    assert_eq!(engine.app::<RatchetApp>().assigning(), None, "no submenu");
}

/// The chord made again to leave the page it opened, as a long `up` or
/// `down` leaves theirs: neither switch reaches the applet, nor does a
/// patch load or save under the right one.
#[test]
fn the_chord_again_on_its_page_reaches_neither_the_page_nor_the_applet() {
    for page in ChordPage::ALL {
        for first in [Button::LeftEncoder, Button::RightEncoder] {
            let mut engine = running(AppId::Ratchet, page);
            let mut directory = PatchDirectory::EMPTY;
            directory.set(
                PatchSlot::ALL[0],
                SlotContent::Patch(PatchName::from_text("KEPT")),
            );
            engine.set_patch_directory(directory);
            chord(&mut engine, Button::LeftEncoder);
            assert!(shown(&engine, page), "{page:?}");
            chord(&mut engine, first);
            let ratchet = engine.app::<RatchetApp>();
            assert_eq!(ratchet.assigning(), None, "{page:?}, {first:?}: no submenu");
            assert_eq!(
                ratchet.repeats_sent(),
                None,
                "{page:?}, {first:?}: no burst"
            );
            assert_eq!(engine.take_patch_request(), None, "{page:?}, {first:?}");
        }
    }
}

#[test]
fn setup_walks_the_pages_the_chord_may_open() {
    let engine = running(AppId::Ratchet, ChordPage::Routing);
    let mut screen = oc_core::system::SystemScreen::new();
    screen.open(*engine.settings(), Line::Chord);
    let mut seen = Vec::new();
    for _ in 0..=ChordPage::ALL.len() {
        seen.push(screen.draft().encoder_chord);
        screen.update(&oc_core::buttons::ButtonEvents::default(), [0, 1]);
    }
    let mut expected = ChordPage::ALL.to_vec();
    expected.push(ChordPage::ALL[ChordPage::ALL.len() - 1]);
    assert_eq!(seen, expected, "stopping at the last (journal/D-069)");
    screen.update(&oc_core::buttons::ButtonEvents::default(), [0, -100]);
    assert_eq!(
        screen.draft().encoder_chord,
        ChordPage::ALL[0],
        "and the first"
    );
}
