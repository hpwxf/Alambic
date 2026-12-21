//! A stress run of the settings flash, built only with the `settings-stress`
//! feature and never in the firmware a module normally runs (`TESTING.md`
//! 9.5c).
//!
//! At power-up, before the first tick, it saves the settings [`SAVES`] times
//! in a row, alternating between the stored settings and the same with the
//! contrast one step off, and reads each save back. That crosses many sector
//! boundaries, so it exercises on the real flash what the host tests only
//! show on a simulated one: sectors filling, being reclaimed and erased. The
//! last save is the stored settings again, so a completed run changes
//! nothing.
//!
//! Cutting the power during the run, which writes continuously for a few
//! seconds, almost certainly lands inside a write or an erase: the next
//! start must load either value, never fail.
//!
//! Progress shows on screen; the result is drawn at the end, written to the
//! USB log (read from the boot, it waits for a terminal), and shown as the
//! save confirmation.
//!
//! The audio path runs by then, since it sends the screen: each batch of
//! saves runs with the outputs at rest and the DAC's DMA paused, as a save
//! from the settings screen does (journal/D-033), and the path runs between
//! two batches, long enough for the progress to reach the screen
//! ([`show_progress`]).

use core::fmt::Write as _;

use oc_core::fmt::TextBuf;
use oc_core::gfx::Point;
use oc_core::platform::Display;
use oc_core::settings::{Settings, SettingsStore};
use oc_core::text::{self, TextStyle, fonts::FONT_5X8};
use oc_drivers::wait::{Reading, Runs, Ticks, Wait};

use cortex_m::peripheral::DWT;

use crate::flash_store::RomFlash;

/// Saves in one run: about twenty times what one 4 KiB sector holds, so the
/// four sectors are each reclaimed several times. Even, so the last save is
/// the original settings.
pub(crate) const SAVES: u32 = 300;

const _: () = assert!(
    SAVES.is_multiple_of(2),
    "the run must end on the original settings"
);

/// How the run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Report {
    /// Saves that were written and read back identical.
    pub(crate) passed: u32,
    /// Sectors erased during the run.
    pub(crate) erases: u32,
    /// Whether every save passed.
    pub(crate) ok: bool,
}

impl Report {
    /// One line for the log and the screen.
    pub(crate) fn line(&self) -> TextBuf<40> {
        let mut line = TextBuf::new();
        let verdict = if self.ok { "OK" } else { "FAILED" };
        let _ = write!(
            line,
            "STRESS {verdict} {}/{SAVES} {} ERASES",
            self.passed, self.erases
        );
        line
    }
}

/// Runs the stress test on `store`, starting from `original`, the settings
/// it holds; `between` runs after each batch of saves and the progress
/// drawn: it resumes the outputs, keeps the USB log alive and lets the
/// screen show the progress, then puts the outputs at rest again.
pub(crate) fn run(
    store: &mut SettingsStore<RomFlash>,
    original: Settings,
    display: &mut impl Display,
    between: &mut impl FnMut(),
) -> Report {
    let mut tweaked = original;
    tweaked.display.contrast ^= 1;
    let erases_before = store.flash().erase_count();
    let mut report = Report {
        passed: 0,
        erases: 0,
        ok: true,
    };

    for index in 1..=SAVES {
        let expected = if index.is_multiple_of(2) {
            original
        } else {
            tweaked
        };
        let verdict = store
            .save(&expected)
            .and_then(|()| store.load())
            .map(|loaded| loaded == Some(expected));
        if verdict != Ok(true) {
            match verdict {
                Ok(_) => log::warn!("stress: save {index} failed: read back different"),
                Err(error) => log::warn!("stress: save {index} failed: {}", error.word()),
            }
            report.ok = false;
            break;
        }
        report.passed = index;
        if index.is_multiple_of(10) {
            report.erases = store.flash().erase_count() - erases_before;
            show(display, &report.line());
            log::info!("{}", report.line().as_str());
            between();
        }
    }
    report.erases = store.flash().erase_count() - erases_before;
    show(display, &report.line());
    log::info!("{}", report.line().as_str());
    between();
    report
}

/// How long the audio path runs between two batches at most, for the
/// progress to reach the screen: a frame takes a few milliseconds.
const SHOW_MICROS: u32 = 50_000;

/// Lets the audio path, resumed, send the frame [`show`] presented: waits
/// for one whole frame to go out, at most [`SHOW_MICROS`], calling `poll`
/// meanwhile. The previous batch's frame went out before its saves, so the
/// next frame done is this one.
pub(crate) fn show_progress(poll: &mut impl FnMut()) {
    let now = || Reading {
        counter: oc_realtime::totals().frames,
        clock: DWT::cycle_count(),
    };
    let _ = Wait::new(now(), Runs(1), Ticks(SHOW_MICROS * crate::CYCLES_PER_MICRO)).run(|| {
        poll();
        now()
    });
}

/// Draws one line on an otherwise blank screen.
fn show(display: &mut impl Display, line: &TextBuf<40>) {
    let frame = display.frame_mut();
    frame.clear();
    text::draw(
        frame,
        line.as_str(),
        Point::new(0, 28),
        TextStyle::lit(&FONT_5X8),
    );
    display.present();
}
