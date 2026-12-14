//! The arena the applets borrow (journal/D-038, option I; D-062), in OCRAM,
//! and beside it the patch store's buffers (journal/D-038, D-060).
//!
//! The ITCM and the DTCM share the 512 KiB of `FlexRAM`: every bank the
//! DTCM needs is one the code cannot have. The dedicated OCRAM has room.
//! A static goes there when only the loop touches it and seldom enough that
//! the data cache in front of the OCRAM costs nothing that matters
//! (`cargo xtask size` maps what the DTCM still holds).
//!
//! Each is a `static` in `.uninit`, which `imxrt-rt`'s script puts in OCRAM
//! as `NOLOAD`: nothing is copied or zeroed at boot. Its function writes it
//! once, in place, and hands it out for the rest of the run; a flag in
//! `.bss` makes a second call return `None`.
//!
//! Only the processor reads and writes them: the OCRAM sits behind the data
//! cache, so no DMA may ever be given a part of one (journal/D-038).
//!
//! One of the few modules allowed `unsafe` (AGENTS.md): a mutable `static`
//! turned into a reference, which no safe wrapper does without placing its
//! own state in the same uninitialised section.

#![expect(
    unsafe_code,
    reason = "statics in OCRAM made references: the arena (journal/D-062), the patch buffers (journal/D-038)"
)]

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicBool, Ordering};

use oc_core::arena::ARENA_WORDS;
use oc_core::patch::PatchBuffers;

/// The arena itself, never touched but through [`take`].
#[unsafe(link_section = ".uninit.arena")]
static mut ARENA: MaybeUninit<[i16; ARENA_WORDS]> = MaybeUninit::uninit();

/// Whether [`take`] has handed the arena out; in `.bss`, zeroed at boot.
static ARENA_TAKEN: AtomicBool = AtomicBool::new(false);

/// The patch store's buffers (journal/D-060), never touched but through
/// [`patch_buffers`]: used only while a patch is saved, loaded, renamed or
/// deleted, and at start-up, never by the audio interrupt.
#[unsafe(link_section = ".uninit.patch_buffers")]
static mut PATCH_BUFFERS: MaybeUninit<PatchBuffers> = MaybeUninit::uninit();

/// Whether [`patch_buffers`] has handed them out; in `.bss`, zeroed at boot.
static PATCH_BUFFERS_TAKEN: AtomicBool = AtomicBool::new(false);

/// The arena, zeroed: once. `None` on a second call.
pub(crate) fn take() -> Option<&'static mut [i16]> {
    if ARENA_TAKEN.swap(true, Ordering::AcqRel) {
        return None;
    }
    let words = (&raw mut ARENA).cast::<i16>();
    // SAFETY: `ARENA_TAKEN` lets this block run once, so the slice made
    // here is the only reference to `ARENA` there will ever be: nothing
    // else names the static. The pointer is to a `static` of `ARENA_WORDS`
    // `i16`s, aligned for `i16`; its bytes are written with zeros before
    // the slice is made, so every element is an initialised `i16`. No
    // interrupt handler touches it.
    unsafe {
        core::ptr::write_bytes(words, 0, ARENA_WORDS);
        Some(core::slice::from_raw_parts_mut(words, ARENA_WORDS))
    }
}

/// The patch store's buffers, zeroed in place: once. `None` on a second
/// call. Written from the constant, as the `ConstStaticCell` they replace
/// was, so that their 7 KiB never cross the stack (journal/D-038).
pub(crate) fn patch_buffers() -> Option<&'static mut PatchBuffers> {
    if PATCH_BUFFERS_TAKEN.swap(true, Ordering::AcqRel) {
        return None;
    }
    let buffers = (&raw mut PATCH_BUFFERS).cast::<PatchBuffers>();
    // SAFETY: `PATCH_BUFFERS_TAKEN` lets this block run once, so the
    // reference made here is the only one to `PATCH_BUFFERS` there will
    // ever be: nothing else names the static. The pointer is to a `static`
    // of one `PatchBuffers`, aligned for it; the whole value is written
    // before the reference is made. No interrupt handler touches it.
    unsafe {
        buffers.write(PatchBuffers::new());
        Some(&mut *buffers)
    }
}
