//! The page `VERSION` and the notice after the splash
//! (journal/D-076): the global page's last line opens the page,
//! whose right click saves settings stored in an older format; anything
//! stored in an older format shows the notice once the splash ends, whose
//! right click opens the page.
//!
//! Each test drives the engine as the backends do: a tick per millisecond,
//! a switch released some ticks after its press.

use oc_core::apps::AppId;
use oc_core::apps::melody::MelodyApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::global::GlobalLine;
use oc_core::patch::{PatchDirectory, PatchSlot};
use oc_core::platform::Button;
use oc_core::splash::DURATION_MICROS;
use oc_core::testing::{MockEngine, mock_engine, mock_engine_at_boot};
use oc_core::toast::SaveOutcome;
use oc_core::version::StoredFormats;
use oc_core::{patch, settings};

/// Ticks a switch stays down, and then up: past the debounce, short of a
/// long press.
const CLICK_TICKS: u32 = 5;

fn run(engine: &mut MockEngine, ticks: u32) {
    for _ in 0..ticks {
        engine.clock().advance(1_000);
        engine.tick();
    }
}

fn press(engine: &mut MockEngine, button: Button, down: u32) {
    for (held, ticks) in [(true, down), (false, CLICK_TICKS)] {
        engine.parts_mut().3.hold(button, held);
        run(engine, ticks);
    }
}

fn right(engine: &mut MockEngine) {
    press(engine, Button::RightEncoder, CLICK_TICKS);
}

fn left(engine: &mut MockEngine) {
    press(engine, Button::LeftEncoder, CLICK_TICKS);
}

/// Opens the global page by a long `down`, then the page `VERSION`.
fn open_version(engine: &mut MockEngine) {
    press(engine, Button::Down, LONG_PRESS_TICKS + 5);
    assert!(engine.global_is_open());
    while engine.global_page().line() != GlobalLine::Version {
        engine.parts_mut().3.turn(0, 1);
        run(engine, 1);
    }
    right(engine);
    assert!(engine.version_is_open());
}

/// A directory whose first slot holds a record of `format`.
fn directory_of(format: u8) -> PatchDirectory {
    let mut directory = PatchDirectory::EMPTY;
    directory.read(PatchSlot::ALL[0], Some(&[format, 0, 0]));
    directory
}

/// An engine at boot whose store holds `stored`, run past its splash.
fn booted(stored: StoredFormats) -> MockEngine {
    let mut engine = mock_engine_at_boot(0);
    engine.set_stored_settings_format(stored.settings);
    if let Some(format) = stored.patches {
        engine.set_patch_directory(directory_of(format));
    }
    run(&mut engine, DURATION_MICROS / 1_000 + 10);
    engine
}

fn on_the_applet(engine: &MockEngine) -> bool {
    !(engine.global_is_open()
        || engine.version_is_open()
        || engine.notice_is_open()
        || engine.patches_is_open()
        || engine.system_is_open())
}

#[test]
fn the_global_page_opens_the_version_page_and_the_left_switch_comes_back() {
    let mut engine = mock_engine(0);
    run(&mut engine, 1);
    open_version(&mut engine);
    left(&mut engine);
    assert!(engine.global_is_open(), "back where it was opened from");
}

#[test]
fn the_engine_tells_what_its_backend_found() {
    let mut engine = mock_engine(0);
    assert_eq!(engine.stored_formats(), StoredFormats::default());
    engine.set_stored_settings_format(Some(5));
    engine.set_patch_directory(directory_of(1));
    engine.set_protocol_version(23);
    assert_eq!(
        engine.stored_formats(),
        StoredFormats {
            settings: Some(5),
            patches: Some(1),
        }
    );
    assert_eq!(engine.about().protocol, Some(23));
    // A host's reset keeps what the backend set, as the build id.
    engine.reset();
    assert_eq!(engine.about().protocol, Some(23));
    assert_eq!(engine.stored_formats().settings, Some(5));
}

#[test]
fn older_settings_or_patches_show_the_notice_after_the_splash() {
    for stored in [
        StoredFormats {
            settings: Some(settings::FORMAT - 1),
            patches: None,
        },
        StoredFormats {
            settings: Some(settings::FORMAT),
            patches: Some(patch::FORMAT - 1),
        },
    ] {
        let mut engine = booted(stored);
        assert!(engine.notice_is_open(), "{stored:?}");
        right(&mut engine);
        assert!(engine.version_is_open(), "{stored:?}");
        left(&mut engine);
        assert!(on_the_applet(&engine), "back to the applet: {stored:?}");
    }
}

#[test]
fn the_notice_left_switch_goes_on_to_the_applet() {
    let mut engine = booted(StoredFormats {
        settings: Some(settings::FORMAT - 1),
        patches: None,
    });
    left(&mut engine);
    assert!(on_the_applet(&engine));
    assert!(!engine.take_save_request(), "nothing migrated");
}

#[test]
fn nothing_older_and_no_notice() {
    for stored in [
        StoredFormats::default(),
        StoredFormats {
            settings: Some(settings::FORMAT),
            patches: Some(patch::FORMAT),
        },
        // A later firmware's patch is not older.
        StoredFormats {
            settings: None,
            patches: Some(patch::FORMAT + 1),
        },
    ] {
        let engine = booted(stored);
        assert!(on_the_applet(&engine), "{stored:?}");
    }
}

/// The settings of the format before, written in development after
/// v0.8.0 and read with its feature `formats-0.8` (journal/D-077).
#[cfg(feature = "formats-0.8")]
#[test]
fn the_right_click_on_the_page_migrates_older_settings() {
    let mut engine = mock_engine(0);
    engine.set_stored_settings_format(Some(settings::FORMAT - 1));
    run(&mut engine, 1);
    open_version(&mut engine);
    right(&mut engine);
    assert!(engine.take_save_request(), "a save of the settings");
    assert!(engine.version_is_open(), "the page stays");
    engine.report_save(SaveOutcome::Stored);
    assert_eq!(engine.stored_formats().settings, Some(settings::FORMAT));
    right(&mut engine);
    assert!(!engine.take_save_request(), "nothing left to migrate");
}

#[test]
fn settings_too_old_to_read_are_not_migrated_by_the_right_click() {
    let mut engine = mock_engine(0);
    engine.set_stored_settings_format(Some(1));
    run(&mut engine, 1);
    open_version(&mut engine);
    assert_eq!(
        engine.about().call_to_action(),
        Some("TOO OLD: SAVE IN SETUP")
    );
    right(&mut engine);
    assert!(!engine.take_save_request(), "nothing read to migrate");
    assert!(engine.version_is_open());
}

#[test]
fn a_failed_save_leaves_the_settings_older() {
    let mut engine = mock_engine(0);
    engine.set_stored_settings_format(Some(settings::FORMAT - 1));
    engine.report_save(SaveOutcome::Failed);
    assert_eq!(engine.stored_formats().settings, Some(settings::FORMAT - 1));
    engine.report_save(SaveOutcome::WithDocument);
    assert_eq!(engine.stored_formats().settings, Some(settings::FORMAT));
}

#[test]
fn the_right_click_migrates_nothing_when_the_settings_are_current() {
    let mut engine = mock_engine(0);
    engine.set_stored_settings_format(Some(settings::FORMAT));
    engine.set_patch_directory(directory_of(patch::FORMAT - 1));
    run(&mut engine, 1);
    open_version(&mut engine);
    right(&mut engine);
    assert!(!engine.take_save_request());
    assert!(engine.version_is_open());
}

/// Held a while, as a hand does, short of a long press.
const HELD: u32 = 300;

/// `MELODY` at boot, its settings older: past the splash, on the notice.
fn melody_on_the_notice() -> MockEngine {
    let mut engine = mock_engine_at_boot(0);
    engine.select_app(AppId::Melody);
    engine.set_stored_settings_format(Some(settings::FORMAT - 1));
    run(&mut engine, DURATION_MICROS / 1_000 + 10);
    assert!(engine.notice_is_open());
    engine
}

#[test]
fn the_notice_and_the_page_keep_the_panel_from_the_applet() {
    // The click that leaves the notice: no step editor behind it.
    let mut engine = melody_on_the_notice();
    press(&mut engine, Button::LeftEncoder, HELD);
    assert!(on_the_applet(&engine));
    assert_eq!(engine.app::<MelodyApp>().editing(), None, "notice");
    // Through the page: the click that leaves it neither.
    let mut engine = melody_on_the_notice();
    right(&mut engine);
    assert!(engine.version_is_open());
    press(&mut engine, Button::LeftEncoder, HELD);
    assert!(on_the_applet(&engine));
    assert_eq!(engine.app::<MelodyApp>().editing(), None, "page");

    // Turns and clicks on the page reach no applet.
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Ratchet);
    run(&mut engine, 1);
    open_version(&mut engine);
    let line = engine.app::<RatchetApp>().selected();
    let settings = *engine.app::<RatchetApp>().settings();
    for encoder in [0, 1] {
        engine.parts_mut().3.turn(encoder, 3);
        run(&mut engine, 1);
    }
    right(&mut engine);
    let ratchet = engine.app::<RatchetApp>();
    assert_eq!(ratchet.selected(), line, "the left turn");
    assert_eq!(ratchet.assigning(), None, "the right click");
    assert_eq!(*ratchet.settings(), settings, "the right turn");
}

#[test]
fn a_power_up_gesture_comes_before_the_notice_and_leaves_it_out() {
    let mut engine = mock_engine_at_boot(0);
    engine.set_stored_settings_format(Some(settings::FORMAT - 1));
    engine.parts_mut().3.hold(Button::Up, true);
    engine.parts_mut().3.hold(Button::Down, true);
    run(&mut engine, DURATION_MICROS / 1_000 + 10);
    assert!(engine.system_is_open(), "SETUP, held over the splash");
    assert!(!engine.notice_is_open());
}

#[test]
fn a_long_commit_is_cut_to_its_short_hash() {
    let mut engine = mock_engine(0);
    engine.set_build_id("0123456789abcdef0123456789abcdef01234567-dirty");
    assert_eq!(engine.about().rows()[0].value.as_str(), "0123456-dirty");
    engine.set_build_id("0123456789abcdef0123456789abcdef01234567");
    assert_eq!(engine.about().rows()[0].value.as_str(), "0123456");
    engine.set_build_id("a1b2c3d");
    assert_eq!(engine.about().rows()[0].value.as_str(), "a1b2c3d");
}

#[test]
fn a_record_starting_with_zero_is_no_format() {
    let mut directory = PatchDirectory::EMPTY;
    directory.read(PatchSlot::ALL[0], Some(&[0, 1, 2]));
    assert_eq!(directory.oldest_format(), None, "damaged, not older");
    directory.read(PatchSlot::ALL[1], Some(&[patch::FORMAT, 1, 2]));
    assert_eq!(directory.oldest_format(), Some(patch::FORMAT));
}

#[test]
fn setup_shows_its_title_alone_the_version_being_the_pages() {
    let mut engine = mock_engine(0);
    engine.set_build_id("a1b2c3d-dirty");
    press(&mut engine, Button::Down, LONG_PRESS_TICKS + 5);
    while engine.global_page().line() != GlobalLine::Setup {
        engine.parts_mut().3.turn(0, 1);
        run(&mut engine, 1);
    }
    right(&mut engine);
    assert!(engine.system_is_open());
    let title_end =
        oc_core::gfx::controls::TITLE_LEFT + oc_core::text::fonts::FONT_5X8.width_of("SETUP");
    let frame = engine.frame();
    let lit = (title_end + 1..128)
        .flat_map(|x| (0..7).map(move |y| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y))
        .count();
    assert_eq!(lit, 0, "nothing beside SETUP");
}
