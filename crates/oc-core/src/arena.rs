//! The arena: one large block of samples an applet borrows for what does not
//! fit in its own state, a CV recording (journal/D-038, option I; D-062).
//!
//! Its size is fixed here, the same on the module, the simulator and Rack,
//! so that an applet behaves alike on all three. The backend owns it and
//! lends it to the engine a tick at a time ([`crate::engine::Engine::tick_with`]),
//! as the patch store sits beside the engine (journal/D-060): the firmware
//! keeps it in OCRAM, the hosts in a boxed slice. The host of the applets
//! lends it whole to one instance, the first that asks ([`Memory`]), until
//! that instance is replaced: a single lease, refused to any other.

/// Words in the arena: 256 KiB of `i16`, half of the OCRAM (journal/D-038).
pub const ARENA_WORDS: usize = 128 * 1024;

/// What an applet that asks for the arena gets on a tick.
#[derive(Debug)]
pub enum Memory<'a> {
    /// The whole arena, as the backend lent it: empty on a backend that has
    /// none. Its contents are what this instance left there, and garbage
    /// before it first wrote: an applet keeps its own account of what it
    /// holds.
    Granted(&'a mut [i16]),
    /// Another instance holds the lease.
    Busy,
}
