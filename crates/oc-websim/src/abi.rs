//! The functions the page's audio worklet calls (journal/D-064).
//!
//! The ABI is raw on purpose: the worklet's scope has no `TextDecoder`, which
//! `wasm-bindgen`'s glue needs to load, so the module imports nothing and
//! exports functions over integers. Buffers cross the boundary by address:
//! a function returns where its result lies in the module's memory, and
//! JavaScript reads it there before the next call (a call may grow the
//! memory, which detaches every view JavaScript holds on it). Bytes go in
//! the same way: [`oc_sim_inbox`] gives an address, JavaScript writes the
//! bytes there, then the function that reads them is called.
//!
//! No pointer received from JavaScript is ever dereferenced: the state is
//! one [`WebSim`] in a thread-local cell, which every export borrows. The
//! `no_mangle` attribute is the only `unsafe` of the crate, hence the
//! module-level allowance below. A call before [`oc_sim_start`] does nothing
//! and returns zero or null, but for the constants ([`oc_sim_cv_min`],
//! [`oc_sim_cv_max`]).
//!
//! A panic traps: the worklet catches the trap, reads the message
//! ([`oc_sim_panic`]), and drops the instance; it drops the gestures sent
//! until the page boots a new one, which only the user's *Restart* does.

#![expect(
    unsafe_code,
    reason = "`#[unsafe(no_mangle)]` on the exports, which the page calls by name; \
              no other unsafe operation"
)]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::ptr;

use oc_core::calibration::{CV_IN_MAX_MV, CV_IN_MIN_MV};
use oc_core::patch::store::Started;
use oc_core::platform::{BUTTONS, CV_CHANNELS, MilliVolts, TRIGGER_CHANNELS};
use oc_core::settings::LoadOutcome;
use oc_core::testing::{MEMORY_FLASH_BYTES, PATCH_MEMORY_FLASH_BYTES};

use crate::inputs::{Clock, CvSource, Lfo, Shape, TriggerSource};
use crate::monitor::Route;
use crate::signals::SIGNALS_LEN;
use crate::sim::WebSim;

/// The most bytes [`oc_sim_inbox`] makes room for: the largest flash image
/// the page can hand over. A larger file is none of them, and making room
/// for it first could run the module out of memory.
pub const INBOX_MAX: usize = if MEMORY_FLASH_BYTES > PATCH_MEMORY_FLASH_BYTES {
    MEMORY_FLASH_BYTES
} else {
    PATCH_MEMORY_FLASH_BYTES
};

/// The length of [`oc_sim_status`]'s block, in `i32`.
///
/// Layout: the outputs' last samples (4, mV), the CV inputs (4, mV), the
/// trigger inputs (4, 0 or 1), the buttons held (4, 0 or 1), the ticks run
/// (low and high 31 bits), the applet with the focus ([`STATUS_APP`]),
/// whether the app menu is open ([`STATUS_MENU`]).
pub const STATUS_LEN: usize = 2 * CV_CHANNELS + TRIGGER_CHANNELS + BUTTONS + 4;

/// Where [`oc_sim_status`]'s block holds the applet with the focus, by its
/// index in `AppId::ALL`: the page shows its guide (journal/D-064,
/// R3).
pub const STATUS_APP: usize = STATUS_LEN - 2;

/// Where [`oc_sim_status`]'s block says whether the app menu is open (1)
/// or not (0): the page then shows the list of guides, the applets the
/// menu offers (journal/D-064, R3).
pub const STATUS_MENU: usize = STATUS_LEN - 1;

thread_local! {
    static SIM: RefCell<Option<WebSim>> = const { RefCell::new(None) };
    static INBOX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTBOX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static STATUS: RefCell<[i32; STATUS_LEN]> = const { RefCell::new([0; STATUS_LEN]) };
    static SIGNALS: RefCell<[i32; SIGNALS_LEN]> = const { RefCell::new([0; SIGNALS_LEN]) };
    static PANIC: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Runs `body` on the simulator, `fallback` before [`oc_sim_start`].
fn with_sim<R>(fallback: R, body: impl FnOnce(&mut WebSim) -> R) -> R {
    SIM.with_borrow_mut(|sim| sim.as_mut().map_or(fallback, body))
}

/// An index from the page, out of range when it does not fit.
fn index(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Puts `bytes` in the outbox, for [`oc_sim_outbox`]; returns their length.
fn post(bytes: &[u8]) -> u32 {
    OUTBOX.with_borrow_mut(|outbox| {
        outbox.clear();
        outbox.extend_from_slice(bytes);
    });
    u32::try_from(bytes.len()).unwrap_or(0)
}

/// Starts a module freshly powered on, its outputs played at `rate_hz`
/// (taken as at least 8 kHz), replacing any running one; returns the rate
/// used.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_start(rate_hz: u32) -> u32 {
    std::panic::set_hook(Box::new(|info| {
        let _ = PANIC.try_with(|message| {
            if let Ok(mut message) = message.try_borrow_mut() {
                message.clear();
                let _ = write!(message, "{info}");
            }
        });
    }));
    let mut sim = WebSim::new(rate_hz);
    // Shown under the version on the splash (journal/D-025).
    sim.simulator().set_build_id(env!("OC_BUILD_ID"));
    let rate = sim.rate_hz();
    SIM.with_borrow_mut(|slot| *slot = Some(sim));
    rate
}

/// Renders `frames` samples, at most [`crate::sim::MAX_FRAMES`], and
/// returns where they lie: left and right interleaved, `2 ×`
/// [`oc_sim_rendered`] `f32`.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_render(frames: u32) -> *const f32 {
    with_sim(ptr::null(), |sim| sim.render(index(frames)).as_ptr())
}

/// How many frames the last [`oc_sim_render`] gave: fewer than asked when
/// asked more than [`crate::sim::MAX_FRAMES`], so the worklet renders a
/// longer block in parts rather than read past the samples.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_rendered() -> u32 {
    with_sim(0, |sim| u32::try_from(sim.rendered()).unwrap_or(0))
}

/// The lowest level a CV input reads, in millivolts: the page's sliders
/// reach it, rather than copy a value that drifts from the core's.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_cv_min() -> MilliVolts {
    CV_IN_MIN_MV
}

/// The highest level a CV input reads, in millivolts; see
/// [`oc_sim_cv_min`].
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_cv_max() -> MilliVolts {
    CV_IN_MAX_MV
}

/// Presses (`down` non-zero) or releases button `index`: 0 the left
/// encoder, 1 the right encoder, 2 `up`, 3 `down`.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_button(button: u32, down: u32) {
    with_sim((), |sim| sim.button(index(button), down != 0));
}

/// Presses button `button` (as [`oc_sim_button`]) long enough for its
/// long action, then releases it.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_long_press(button: u32) {
    with_sim((), |sim| sim.long_press(index(button)));
}

/// Turns encoder `encoder` (0 left, 1 right) by `detents`, clockwise when
/// positive.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_turn(encoder: u32, detents: i32) {
    with_sim((), |sim| sim.turn(index(encoder), detents));
}

/// Presses `up` and `down` together, briefly: the app menu.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_chord() {
    with_sim((), WebSim::chord);
}

/// Raises trigger `channel` briefly.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_pulse(channel: u32) {
    with_sim((), |sim| sim.pulse(index(channel)));
}

/// Holds trigger `channel` high (`high` non-zero) or low.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_gate(channel: u32, high: u32) {
    with_sim((), |sim| sim.gate(index(channel), high != 0));
}

/// Sets CV input `channel` by hand, to `millivolts`.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_cv_hand(channel: u32, millivolts: i32) {
    with_sim((), |sim| {
        sim.set_cv(index(channel), CvSource::Hand(millivolts));
    });
}

/// Drives CV input `channel` by an oscillator: `shape` 0 sine, 1 triangle,
/// 2 saw, 3 square, 4 random; returns 0 for an unknown shape, which changes
/// nothing.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_cv_lfo(
    channel: u32,
    shape: u32,
    millihertz: u32,
    amplitude: i32,
    offset: i32,
) -> u32 {
    let Some(shape) = Shape::from_index(shape) else {
        return 0;
    };
    with_sim(0, |sim| {
        sim.set_cv(
            index(channel),
            CvSource::Lfo(Lfo {
                shape,
                millihertz,
                amplitude,
                offset,
            }),
        );
        1
    })
}

/// Gives trigger `channel` back to the hand, low.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_trigger_hand(channel: u32) {
    with_sim((), |sim| {
        sim.set_trigger(index(channel), TriggerSource::Hand);
    });
}

/// Drives trigger `channel` by a clock at `decibpm` tenths of a beat per
/// minute, high for `width_percent` of the period.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_trigger_clock(channel: u32, decibpm: u32, width_percent: u32) {
    with_sim((), |sim| {
        sim.set_trigger(
            index(channel),
            TriggerSource::Clock(Clock {
                decibpm,
                width_percent,
            }),
        );
    });
}

/// Sends output `output` to `route`: 0 off, 1 left, 2 right, 3 both;
/// returns 0 for an unknown route, which changes nothing.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_route(output: u32, route: u32) -> u32 {
    let Some(route) = Route::from_index(route) else {
        return 0;
    };
    with_sim(0, |sim| {
        sim.set_route(index(output), route);
        1
    })
}

/// Sets the monitor's gain in thousandths, 1 000 for full scale at 5 V
/// (at most 10 000).
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_gain(permille: u32) {
    let permille = u16::try_from(permille.min(10_000)).unwrap_or(10_000);
    with_sim((), |sim| sim.set_gain(f32::from(permille) / 1_000.0));
}

/// Restarts the module as if freshly powered on.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_reset() {
    with_sim((), WebSim::reset);
}

/// The screen, 128 × 64 bytes, row by row, 1 for a lit pixel.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_pixels() -> *const u8 {
    with_sim(ptr::null(), |sim| sim.pixels().as_ptr())
}

/// The levels and counters, [`STATUS_LEN`] `i32` laid out as its
/// documentation says.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_status() -> *const i32 {
    let Some(status) = with_sim(None, |sim| {
        let mut status = [0; STATUS_LEN];
        let ticks = sim.ticks();
        let app = i32::try_from(sim.simulator().current_app().index()).unwrap_or_default();
        let menu = i32::from(sim.simulator().menu_is_open());
        let fields = sim
            .played()
            .into_iter()
            .chain(sim.cv_in())
            .chain(sim.triggers_in().map(i32::from))
            .chain(sim.buttons_held().map(i32::from))
            .chain(
                [ticks, ticks >> 31]
                    .map(|part| i32::try_from(part & 0x7FFF_FFFF).unwrap_or_default()),
            )
            .chain([app, menu]);
        for (slot, value) in status.iter_mut().zip(fields) {
            *slot = value;
        }
        Some(status)
    }) else {
        return ptr::null();
    };
    STATUS.with_borrow_mut(|block| {
        *block = status;
        block.as_ptr()
    })
}

/// What every source of the patch carried on the last tick, and how many
/// times each rose since the last call: [`SIGNALS_LEN`] `i32`, laid out as
/// [`crate::signals`] says. The page lights its map with them.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_signals() -> *const i32 {
    let Some(signals) = with_sim(None, |sim| Some(sim.signals())) else {
        return ptr::null();
    };
    SIGNALS.with_borrow_mut(|block| {
        *block = signals;
        block.as_ptr()
    })
}

/// The outputs' scopes, each over its span ([`oc_sim_scope_span`]): for
/// each output in turn, 128 pairs of the lowest and the highest level, in
/// the order they came, in millivolts (`i16`).
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_scope() -> *const i16 {
    with_sim(ptr::null(), |sim| sim.scope().as_ptr())
}

/// Shows the last `millis` milliseconds of output `output` in its scope,
/// from 1 ms to 10 s; an output outside `0..4` is ignored.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_scope_span(output: u32, millis: u32) {
    with_sim((), |sim| sim.set_scope_span(index(output), millis));
}

/// Makes room for `len` bytes the page writes next, and returns where;
/// null, the inbox emptied, for more than [`INBOX_MAX`]: the page then
/// writes nothing, and the function it calls next refuses the size.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_inbox(len: u32) -> *mut u8 {
    INBOX.with_borrow_mut(|inbox| {
        inbox.clear();
        let len = index(len);
        if len > INBOX_MAX {
            *inbox = Vec::new();
            return ptr::null_mut();
        }
        inbox.resize(len, 0);
        inbox.as_mut_ptr()
    })
}

/// The inbox's first `len` bytes, `None` when `len` is zero.
fn inbox(len: u32) -> Option<Vec<u8>> {
    (len != 0).then(|| INBOX.with_borrow(|inbox| inbox[..index(len).min(inbox.len())].to_vec()))
}

/// Keeps the settings in the flash image of the inbox's first `len` bytes
/// (none when `len` is zero), and applies them. Returns 0 loaded, 1 empty
/// (the defaults), 2 unreadable (the defaults), 3 loaded with the factory
/// calibration in place of one no module has, 4 a format this build does
/// not read (the defaults), -1 an image of the wrong size (nothing
/// changed), -2 no module.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_keep_settings(len: u32) -> i32 {
    let image = inbox(len);
    with_sim(-2, |sim| {
        match sim.simulator().keep_settings_image(image.as_deref()) {
            Ok(LoadOutcome::Loaded) => 0,
            Ok(LoadOutcome::Empty) => 1,
            Ok(LoadOutcome::Failed(_)) => 2,
            Ok(LoadOutcome::FactoryCalibration) => 3,
            Ok(LoadOutcome::Unread(_)) => 4,
            Err(_) => -1,
        }
    })
}

/// Keeps the patches in the flash image of the inbox's first `len` bytes
/// (none when `len` is zero), and loads the last one, as at power-up.
/// Returns what [`patches_verdict`] makes of it, -1 for an image of the wrong
/// size (nothing changed), -2 for no module.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_keep_patches(len: u32) -> i32 {
    let image = inbox(len);
    with_sim(-2, |sim| {
        match sim.simulator().keep_patches_image(image.as_deref()) {
            Ok(started) => patches_verdict(started),
            Err(_) => -1,
        }
    })
}

/// Loads the patch file (TOML, UTF-8) of the inbox's first `len` bytes into
/// what the module runs, as `cargo probe load` does; its patch slots are
/// left as they are. Puts a note in the outbox, what was passed over or
/// why nothing was loaded, the items apart by `; `; returns 0 loaded, 1 loaded
/// but for what the note lists, -1 not a patch file (nothing changed), -3
/// stopped part-way, -2 no module.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_load_patch_file(len: u32) -> i32 {
    let bytes = inbox(len).unwrap_or_default();
    let Ok(text) = String::from_utf8(bytes) else {
        post(b"not text in UTF-8");
        return -1;
    };
    let outcome = with_sim(None, |sim| {
        Some(crate::patch_file::load(sim.simulator(), &text))
    });
    match outcome {
        None => {
            post(b"");
            -2
        }
        Some(Ok(skipped)) => {
            post(skipped.join("; ").as_bytes());
            i32::from(!skipped.is_empty())
        }
        Some(Err(crate::patch_file::Refused::NotAPatch(why))) => {
            post(why.as_bytes());
            -1
        }
        Some(Err(crate::patch_file::Refused::Stopped(why))) => {
            post(why.as_bytes());
            -3
        }
    }
}

/// What the page is told of the patches a module started with: 0 none, 1 the
/// last one loaded, 2 the store unreadable, 3 the last one alone, kept in its
/// slot: another version's, most likely (journal/D-060).
const fn patches_verdict(started: Started) -> i32 {
    match started {
        Started::Fresh => 0,
        Started::Loaded(_, outcome) if outcome.loaded() => 1,
        Started::Loaded(..) => 3,
        Started::Failed(_) => 2,
    }
}

/// Which images changed since the last call: bit 0 the settings, bit 1 the
/// patches.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_take_unsaved() -> u32 {
    with_sim(0, |sim| {
        let unsaved = sim.take_unsaved();
        u32::from(unsaved.settings) | (u32::from(unsaved.patches) << 1)
    })
}

/// Puts the settings image in the outbox; returns its length, 0 when the
/// settings are not kept.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_settings_image() -> u32 {
    with_sim(None, |sim| {
        sim.simulator().settings_image().map(|image| post(image))
    })
    .unwrap_or(0)
}

/// Puts the patches image in the outbox; returns its length.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_patches_image() -> u32 {
    with_sim(0, |sim| post(sim.simulator().patches_image()))
}

/// Puts the last note about a save in the outbox (UTF-8); returns its
/// length, 0 when there is none.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_take_note() -> u32 {
    with_sim(None, |sim| sim.simulator().take_settings_note())
        .map_or(0, |note| post(note.as_bytes()))
}

/// Starts recording the inputs (`on` non-zero), or stops and puts the
/// scenario in the outbox, as `cargo sim replay` reads it; returns its
/// length, 0 when starting or when nothing was recorded.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_record(on: u32) -> u32 {
    with_sim(0, |sim| {
        if on != 0 {
            sim.start_recording();
            return 0;
        }
        sim.stop_recording()
            .map_or(0, |scenario| post(scenario.to_string().as_bytes()))
    })
}

/// Puts the map of the patch the simulator runs in the outbox, a Mermaid
/// flowchart (UTF-8); returns its length, 0 before a start.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_patch_map() -> u32 {
    with_sim(0, |sim| {
        crate::map::patch_map(sim.simulator()).map_or(0, |map| post(map.as_bytes()))
    })
}

/// Puts the message of the last panic in the outbox (UTF-8); returns its
/// length. Callable after the trap the panic caused.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_panic() -> u32 {
    let message = PANIC.with_borrow(Clone::clone);
    post(message.as_bytes())
}

/// How many bytes the outbox holds: for a function that returns something
/// else than their length ([`oc_sim_load_patch_file`]).
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_outbox_len() -> u32 {
    OUTBOX.with_borrow(|outbox| u32::try_from(outbox.len()).unwrap_or(0))
}

/// Where the outbox's bytes lie.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_outbox() -> *const u8 {
    OUTBOX.with_borrow(Vec::as_ptr)
}

#[cfg(test)]
mod tests {
    use oc_core::patch::{PatchOutcome, PatchSlot};

    use super::*;
    use crate::sim::MAX_FRAMES;

    /// The bytes the outbox holds, as the page reads them.
    fn outbox(len: u32) -> Vec<u8> {
        OUTBOX.with_borrow(|outbox| outbox[..index(len)].to_vec())
    }

    #[test]
    fn nothing_happens_before_the_start() {
        SIM.with_borrow_mut(|sim| *sim = None);
        assert!(oc_sim_render(128).is_null());
        assert!(oc_sim_pixels().is_null());
        assert_eq!(oc_sim_keep_settings(0), -2);
        oc_sim_button(2, 1);
    }

    /// The page takes the inputs' range from the module: the core's, the
    /// rails a hand level reaches (issue #85).
    #[test]
    fn the_cv_range_is_the_cores() {
        use oc_core::calibration::{CV_IN_MAX_MV, CV_IN_MIN_MV};

        assert_eq!(oc_sim_cv_min(), CV_IN_MIN_MV);
        assert_eq!(oc_sim_cv_max(), CV_IN_MAX_MV);
        assert_eq!(oc_sim_start(48_000), 48_000);
        oc_sim_cv_hand(0, oc_sim_cv_min());
        oc_sim_cv_hand(1, oc_sim_cv_max());
        let _ = oc_sim_render(128);
        let _ = oc_sim_status();
        let status = STATUS.with_borrow(|block| *block);
        assert_eq!(status[4..6], [CV_IN_MIN_MV, CV_IN_MAX_MV]);
    }

    /// A block longer than one render gives says how much it gave, so the
    /// worklet never reads past it (issue #85).
    #[test]
    fn a_render_says_how_many_frames_it_gave() {
        assert_eq!(oc_sim_start(48_000), 48_000);
        let too_many = u32::try_from(MAX_FRAMES).unwrap() + 1;
        assert!(!oc_sim_render(too_many).is_null());
        assert_eq!(oc_sim_rendered(), too_many - 1);
        let _ = oc_sim_render(128);
        assert_eq!(oc_sim_rendered(), 128);
    }

    /// No image is larger than [`INBOX_MAX`]: a larger import is refused
    /// before any room is made for it (issue #85).
    #[test]
    fn an_inbox_larger_than_any_image_is_refused() {
        assert_eq!(oc_sim_start(48_000), 48_000);
        let largest = u32::try_from(INBOX_MAX).unwrap();
        assert!(!oc_sim_inbox(largest).is_null());
        assert!(oc_sim_inbox(largest + 1).is_null());
        assert!(INBOX.with_borrow(Vec::is_empty));
        assert_eq!(oc_sim_keep_patches(largest + 1), -1);
        assert_eq!(oc_sim_keep_settings(largest + 1), -1);
    }

    /// The page shows the guide of the applet with the focus: the status
    /// block names it by its index in `AppId::ALL`, which the guides' map
    /// built with the page reads (journal/D-064, R3).
    #[test]
    fn the_status_names_the_applet_with_the_focus() {
        use oc_core::apps::AppId;

        assert_eq!(oc_sim_start(48_000), 48_000);
        let _ = oc_sim_render(128);
        let first = with_sim(AppId::Diagnostic, |sim| sim.simulator().current_app());
        let _ = oc_sim_status();
        let status = STATUS.with_borrow(|block| *block);
        assert_eq!(status[STATUS_APP], i32::try_from(first.index()).unwrap());

        with_sim((), |sim| {
            sim.simulator().engine_mut().select_app(AppId::Tone);
        });
        let _ = oc_sim_render(128);
        let _ = oc_sim_status();
        let status = STATUS.with_borrow(|block| *block);
        assert_eq!(
            status[STATUS_APP],
            i32::try_from(AppId::Tone.index()).unwrap()
        );
    }

    /// While the app menu is open the page shows the list of guides
    /// rather than the focused applet's (journal/D-064, R3).
    #[test]
    fn the_status_says_when_the_app_menu_is_open() {
        assert_eq!(oc_sim_start(48_000), 48_000);
        let _ = oc_sim_render(128);
        let _ = oc_sim_status();
        assert_eq!(STATUS.with_borrow(|block| block[STATUS_MENU]), 0);

        // The splash takes no gesture.
        with_sim((), |sim| sim.simulator().skip_splash());
        oc_sim_chord();
        for _ in 0..40 {
            let _ = oc_sim_render(128);
        }
        assert!(with_sim(false, |sim| sim.simulator().menu_is_open()));
        let _ = oc_sim_status();
        assert_eq!(STATUS.with_borrow(|block| block[STATUS_MENU]), 1);
    }

    /// The scripts read the block with the module's own layout: a field
    /// added here and not there would be read short, or at the wrong place.
    #[test]
    fn the_scripts_read_the_status_as_laid_out() {
        let worklet = include_str!("../../../web/sim/worklet.js");
        assert!(
            worklet.contains(&format!("const STATUS_LEN = {STATUS_LEN};")),
            "worklet.js: STATUS_LEN is {STATUS_LEN}"
        );
        assert!(
            worklet.contains(&format!("const SIGNALS_LEN = {SIGNALS_LEN};")),
            "worklet.js: SIGNALS_LEN is {SIGNALS_LEN}"
        );
        let page = include_str!("../../../web/sim/sim.js");
        let sources = crate::signals::SOURCES;
        assert!(
            page.contains(&format!("const SIGNAL_SOURCES = {sources};")),
            "sim.js: SIGNAL_SOURCES is {sources}"
        );
        let beats = crate::sim::BEATS_A_BAR;
        assert!(
            page.contains(&format!("const BEATS_A_BAR = {beats};")),
            "sim.js: BEATS_A_BAR is {beats}"
        );
        let high = crate::signals::HIGH_MV;
        assert!(
            page.contains(&format!("const FULL_MV = {high};")),
            "sim.js: FULL_MV is {high}"
        );
        let parts = crate::signals::BAR_PARTS;
        assert!(
            page.contains(&format!("const BAR_PARTS = {parts};")),
            "sim.js: BAR_PARTS is {parts}"
        );
        assert!(
            page.contains(&format!("const STATUS_APP = {STATUS_APP};")),
            "sim.js: STATUS_APP is {STATUS_APP}"
        );
        assert!(
            page.contains(&format!("const STATUS_MENU = {STATUS_MENU};")),
            "sim.js: STATUS_MENU is {STATUS_MENU}"
        );
    }

    #[test]
    fn a_last_patch_that_does_not_read_is_said_on_the_page() {
        let slot = PatchSlot::ALL[0];
        let started = |outcome| patches_verdict(Started::Loaded(slot, outcome));
        assert_eq!(patches_verdict(Started::Fresh), 0);
        assert_eq!(started(PatchOutcome::Loaded), 1);
        assert_eq!(started(PatchOutcome::Partial), 1);
        assert_eq!(started(PatchOutcome::Unreadable), 3);
        let page = include_str!("../../../web/sim/sim.js");
        let line = page.lines().find(|line| line.starts_with("  patches: {"));
        assert!(line.expect("the verdicts").contains(" 3: \""), "said there");
    }

    #[test]
    fn a_session_through_the_exports() {
        assert_eq!(oc_sim_start(44_100), 44_100);
        assert!(!oc_sim_render(128).is_null());
        assert_eq!(oc_sim_keep_settings(0), 1);
        assert_eq!(oc_sim_keep_patches(0), 0);
        assert_eq!(oc_sim_cv_lfo(0, 9, 1_000, 1_000, 0), 0);
        assert_eq!(oc_sim_route(0, 3), 1);
        oc_sim_scope_span(1, 2_000);
        oc_sim_scope_span(7, 2_000);
        oc_sim_cv_hand(3, 2_500);
        let _ = oc_sim_record(1);
        oc_sim_button(3, 1);
        for _ in 0..40 {
            let _ = oc_sim_render(128);
        }
        let status = oc_sim_status();
        assert!(!status.is_null());
        let status = STATUS.with_borrow(|block| *block);
        assert_eq!(status[7], 2_500, "CV4 reads the hand's level");
        assert_eq!(status[15], 1, "down is held");
        assert!(status[16] > 100, "ticks run: {}", status[16]);
        assert!(!oc_sim_scope().is_null());
        assert_eq!(
            with_sim(None, |sim| sim.scope_span(1)),
            Some(2_000),
            "B's scope keeps its own span"
        );

        let len = oc_sim_patch_map();
        let map = String::from_utf8(outbox(len)).unwrap();
        assert!(map.starts_with("flowchart LR\n"), "{map}");

        // The clock runs once the splash is over, at 120 BPM: two beats a
        // second.
        for _ in 0..(44_100 * 2) / 128 {
            let _ = oc_sim_render(128);
        }
        assert!(!oc_sim_signals().is_null(), "read once, counted from here");
        for _ in 0..(44_100 * 2) / 128 {
            let _ = oc_sim_render(128);
        }
        assert!(!oc_sim_signals().is_null());
        let signals = SIGNALS.with_borrow(|block| *block);
        let beat = oc_core::apps::InputSource::Clock(oc_core::shared::clock::Ratio::ONE);
        let clock = crate::signals::SourceIndex::of(beat).unwrap().get();
        let beats = signals[crate::signals::SOURCES + clock];
        assert!((3..=5).contains(&beats), "{beats} beats in 2 s");

        let len = oc_sim_record(0);
        let text = String::from_utf8(outbox(len)).unwrap();
        assert!(text.starts_with("# oc-sim scenario v1"), "{text}");
        assert!(text.contains("button down down"), "{text}");

        let len = oc_sim_settings_image();
        let image = outbox(len);
        assert_eq!(image.len(), oc_core::testing::MEMORY_FLASH_BYTES);
        let inbox = oc_sim_inbox(len);
        assert!(!inbox.is_null());
        INBOX.with_borrow_mut(|inbox| inbox.copy_from_slice(&image));
        assert_eq!(oc_sim_keep_settings(len), 1);
        assert_eq!(oc_sim_keep_settings(3), -1);

        let file = b"format = 3\nfocus = 1\n\n[[slot]]\nslot = 1\napp = \"MORTAR\"\n";
        let len = u32::try_from(file.len()).unwrap();
        assert!(!oc_sim_inbox(len).is_null());
        INBOX.with_borrow_mut(|inbox| inbox.copy_from_slice(file));
        assert_eq!(oc_sim_load_patch_file(len), 0);
        let map = String::from_utf8(outbox(oc_sim_patch_map())).unwrap();
        assert!(map.contains("@1 MORTAR"), "{map}");
        let len = u32::try_from(b"[[slot]\n".len()).unwrap();
        assert!(!oc_sim_inbox(len).is_null());
        INBOX.with_borrow_mut(|inbox| inbox.copy_from_slice(b"[[slot]\n"));
        assert_eq!(oc_sim_load_patch_file(len), -1);
        assert!(oc_sim_outbox_len() > 0, "the note says why");
    }
}
