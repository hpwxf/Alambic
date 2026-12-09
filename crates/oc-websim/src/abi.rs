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
//! and returns zero or null.
//!
//! A panic traps: the worklet catches the trap, reads the message
//! ([`oc_sim_panic`]), and starts a new instance.

#![expect(
    unsafe_code,
    reason = "`#[unsafe(no_mangle)]` on the exports, which the page calls by name; \
              no other unsafe operation"
)]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::ptr;

use oc_core::patch::store::Started;
use oc_core::platform::{BUTTONS, CV_CHANNELS, TRIGGER_CHANNELS};
use oc_core::settings::LoadOutcome;

use crate::inputs::{Clock, CvSource, Lfo, Shape, TriggerSource};
use crate::monitor::Route;
use crate::sim::WebSim;

/// The length of [`oc_sim_status`]'s block, in `i32`.
///
/// Layout: the outputs' last samples (4, mV), the CV inputs (4, mV), the
/// trigger inputs (4, 0 or 1), the buttons held (4, 0 or 1), the ticks run
/// (low and high 31 bits).
pub const STATUS_LEN: usize = 2 * CV_CHANNELS + TRIGGER_CHANNELS + BUTTONS + 2;

thread_local! {
    static SIM: RefCell<Option<WebSim>> = const { RefCell::new(None) };
    static INBOX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTBOX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static STATUS: RefCell<[i32; STATUS_LEN]> = const { RefCell::new([0; STATUS_LEN]) };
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

/// Renders `frames` samples (at most [`crate::sim::MAX_FRAMES`]) and returns
/// where they lie: `2 × frames` `f32`, left and right interleaved.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_render(frames: u32) -> *const f32 {
    with_sim(ptr::null(), |sim| sim.render(index(frames)).as_ptr())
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
        let fields = sim
            .played()
            .into_iter()
            .chain(sim.cv_in())
            .chain(sim.triggers_in().map(i32::from))
            .chain(sim.buttons_held().map(i32::from))
            .chain(
                [ticks, ticks >> 31]
                    .map(|part| i32::try_from(part & 0x7FFF_FFFF).unwrap_or_default()),
            );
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

/// The outputs' scopes over the last `window` samples: for each output in
/// turn, 128 pairs of a low and a high level, in millivolts (`i16`).
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_scope(window: u32) -> *const i16 {
    with_sim(ptr::null(), |sim| sim.scope(index(window)).as_ptr())
}

/// Makes room for `len` bytes the page writes next, and returns where.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_inbox(len: u32) -> *mut u8 {
    INBOX.with_borrow_mut(|inbox| {
        inbox.clear();
        inbox.resize(index(len), 0);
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
/// calibration in place of one no module has, -1 an image of the wrong
/// size (nothing changed), -2 no module.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_keep_settings(len: u32) -> i32 {
    let image = inbox(len);
    with_sim(-2, |sim| {
        match sim.simulator().keep_settings_image(image.as_deref()) {
            Ok(LoadOutcome::Loaded) => 0,
            Ok(LoadOutcome::Empty) => 1,
            Ok(LoadOutcome::Failed(_)) => 2,
            Ok(LoadOutcome::FactoryCalibration) => 3,
            Err(_) => -1,
        }
    })
}

/// Keeps the patches in the flash image of the inbox's first `len` bytes
/// (none when `len` is zero), and loads the last one, as at power-up.
/// Returns 0 none, 1 loaded, 2 unreadable, -1 an image of the wrong size
/// (nothing changed), -2 no module.
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_keep_patches(len: u32) -> i32 {
    let image = inbox(len);
    with_sim(-2, |sim| {
        match sim.simulator().keep_patches_image(image.as_deref()) {
            Ok(Started::Fresh) => 0,
            Ok(Started::Loaded(..)) => 1,
            Ok(Started::Failed(_)) => 2,
            Err(_) => -1,
        }
    })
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

/// Puts the message of the last panic in the outbox (UTF-8); returns its
/// length. Callable after the trap the panic caused.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_panic() -> u32 {
    let message = PANIC.with_borrow(Clone::clone);
    post(message.as_bytes())
}

/// Where the outbox's bytes lie.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_sim_outbox() -> *const u8 {
    OUTBOX.with_borrow(Vec::as_ptr)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_session_through_the_exports() {
        assert_eq!(oc_sim_start(44_100), 44_100);
        assert!(!oc_sim_render(128).is_null());
        assert_eq!(oc_sim_keep_settings(0), 1);
        assert_eq!(oc_sim_keep_patches(0), 0);
        assert_eq!(oc_sim_cv_lfo(0, 9, 1_000, 1_000, 0), 0);
        assert_eq!(oc_sim_route(0, 3), 1);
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
    }
}
