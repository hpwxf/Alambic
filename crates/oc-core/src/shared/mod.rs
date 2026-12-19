//! The shared sources (journal/D-new-shared-sources): what belongs to the
//! module rather than to an applet, and any input can read. The clock,
//! `CLK`, and its reset, `RST`, read by a trigger input
//! ([`crate::apps::InputSource`]).
//!
//! The host keeps them and moves them on before the applets, so that what
//! they give reaches every applet within the tick; what they read of an
//! applet's port is as the last tick left it.

use crate::apps::InputSource;

pub mod clock;
pub mod page;

/// A shared source with settings of its own, which a page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedId {
    /// The clock, read as `CLK` or `RST`.
    Clock,
}

impl SharedId {
    /// Its name, wherever it is listed.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clock => "CLK",
        }
    }

    /// The shared source `input` reads, `None` for a jack, a port or
    /// nothing.
    #[must_use]
    pub const fn of(input: InputSource) -> Option<Self> {
        if input.is_clock() {
            Some(Self::Clock)
        } else {
            None
        }
    }
}
