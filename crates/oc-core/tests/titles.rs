//! Every applet's title, and every page's of the engine, drawn
//! proportional (journal/D-009): `ACIDITY`'s `I` without a hole before
//! and after it, `CATALYST`'s `Y` clear of the `S`, as the app menu lists
//! them.

use oc_core::apps::AppId;
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::framebuffer::{FrameBuffer, ROW_HEIGHT};
use oc_core::gfx::Point;
use oc_core::gfx::controls::TITLE_LEFT;
use oc_core::global::GlobalLine;
use oc_core::platform::Button;
use oc_core::testing::{MockEngine, mock_engine};
use oc_core::text::fonts::FONT_5X8;
use oc_core::text::{self, TextStyle};

/// Runs a few ticks of a millisecond, enough for a frame to be drawn.
fn settle(engine: &mut MockEngine) {
    for _ in 0..40 {
        engine.clock().advance(1_000);
        engine.tick();
    }
}

/// Whether the title row of `frame` shows `title` proportional from
/// [`TITLE_LEFT`], nothing else lit over the columns its cells would take.
fn shows_proportional(frame: &FrameBuffer, title: &str) -> bool {
    shows_proportional_at(frame, title, TITLE_LEFT)
}

/// As [`shows_proportional`], from column `left`.
fn shows_proportional_at(frame: &FrameBuffer, title: &str, left: i32) -> bool {
    let mut expected = FrameBuffer::new();
    text::draw(
        &mut expected,
        title,
        Point::new(left, 0),
        TextStyle::lit(&FONT_5X8).proportional(),
    );
    let right = left + FONT_5X8.width_of(title);
    (left..right).all(|x| (0..ROW_HEIGHT).all(|y| frame.pixel(x, y) == expected.pixel(x, y)))
}

#[test]
fn every_applet_draws_its_title_proportional() {
    for id in AppId::ALL {
        let title = match id {
            // A reading on its title row rather than a title, or none.
            AppId::Diagnostic | AppId::Nothing => continue,
            AppId::Gfx => "GFX/FONTS",
            AppId::Scope => "SCOPE CV1",
            _ => id.name(),
        };
        let mut engine = mock_engine(0);
        engine.select_app(id);
        settle(&mut engine);
        assert!(
            shows_proportional(engine.frame(), title),
            "{id:?}: {title} not drawn proportional"
        );
    }
}

/// Holds `buttons` together for `ticks` ticks, then releases them.
fn hold(engine: &mut MockEngine, buttons: &[Button], ticks: u32) {
    for down in [true, false] {
        for &button in buttons {
            engine.parts_mut().3.hold(button, down);
        }
        for _ in 0..ticks {
            engine.clock().advance(1_000);
            engine.tick();
        }
    }
    settle(engine);
}

#[test]
fn the_engine_s_pages_draw_their_titles_proportional() {
    let long = LONG_PRESS_TICKS + 10;
    let pages: [(&[Button], u32, &str); 3] = [
        (&[Button::Up, Button::Down], 5, "SELECT APP"),
        (&[Button::Up], long, "ROUTE ACIDITY"),
        (&[Button::Down], long, "GLOBAL"),
    ];
    for (buttons, ticks, title) in pages {
        let mut engine = mock_engine(0);
        engine.select_app(AppId::Acidity);
        settle(&mut engine);
        hold(&mut engine, buttons, ticks);
        assert!(
            shows_proportional(engine.frame(), title),
            "{title} not drawn proportional"
        );
    }
}

#[test]
fn the_pages_of_the_global_page_draw_their_titles_proportional() {
    let lines = [
        (GlobalLine::Patches, "PATCHES"),
        (GlobalLine::Shared, "CLOCK & PARAMETERS"),
        (GlobalLine::Setup, "SETUP"),
        (GlobalLine::Calibrate, "CALIBRATE"),
    ];
    for (line, title) in lines {
        let mut engine = mock_engine(0);
        engine.select_app(AppId::Acidity);
        settle(&mut engine);
        hold(&mut engine, &[Button::Down], LONG_PRESS_TICKS + 10);
        assert!(engine.global_is_open());
        while engine.global_page().line() != line {
            engine.parts_mut().3.turn(0, 1);
            settle(&mut engine);
        }
        hold(&mut engine, &[Button::RightEncoder], 5);
        assert!(
            engine.patches_is_open()
                || engine.shared_is_open()
                || engine.system_is_open()
                || engine.calibration_is_open(),
            "{title} opened"
        );
        // SETUP and the wizard have no slot marks: their titles start at
        // the left edge.
        let left = if matches!(line, GlobalLine::Patches | GlobalLine::Shared) {
            TITLE_LEFT
        } else {
            0
        };
        assert!(
            shows_proportional_at(engine.frame(), title, left),
            "{title} not drawn proportional"
        );
    }
}
