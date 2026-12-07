//! The arena the applets borrow (journal/D-038, option I; D-062), in OCRAM.
//!
//! [`ARENA_WORDS`] words in a `static` placed in `.uninit`, which
//! `imxrt-rt`'s script puts in OCRAM as `NOLOAD`: nothing is copied or zeroed
//! at boot, so 256 KiB cost neither flash nor start-up time. [`take`] zeroes
//! it once and hands it out as a plain slice, which the loop lends to the
//! engine on every tick ([`oc_core::Engine::tick_with`]).
//!
//! Only the processor reads and writes it: the OCRAM sits behind the data
//! cache, so no DMA may ever be given a part of it (journal/D-038).
//!
//! One of the few modules allowed `unsafe` (AGENTS.md): a mutable `static`
//! turned into a slice, which no safe wrapper does without placing its own
//! state in the same uninitialised section.

#![expect(
    unsafe_code,
    reason = "the arena's `static` in OCRAM made a slice (journal/D-062)"
)]

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicBool, Ordering};

use oc_core::arena::ARENA_WORDS;

/// The arena itself, never touched but through [`take`].
#[unsafe(link_section = ".uninit.arena")]
static mut ARENA: MaybeUninit<[i16; ARENA_WORDS]> = MaybeUninit::uninit();

/// Whether [`take`] has handed the arena out; in `.bss`, zeroed at boot.
static TAKEN: AtomicBool = AtomicBool::new(false);

/// The arena, zeroed: once. `None` on a second call.
pub(crate) fn take() -> Option<&'static mut [i16]> {
    if TAKEN.swap(true, Ordering::AcqRel) {
        return None;
    }
    let words = (&raw mut ARENA).cast::<i16>();
    // SAFETY: `TAKEN` lets this block run once, so the slice made here is
    // the only reference to `ARENA` there will ever be: nothing else names
    // the static. The pointer is to a `static` of `ARENA_WORDS` `i16`s,
    // aligned for `i16`; its bytes are written with zeros before the slice
    // is made, so every element is an initialised `i16`. No interrupt
    // handler touches it.
    unsafe {
        core::ptr::write_bytes(words, 0, ARENA_WORDS);
        Some(core::slice::from_raw_parts_mut(words, ARENA_WORDS))
    }
}
