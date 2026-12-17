//! The cache of the screen in front (journal/D-new-front-cache): what the
//! screen being drawn keeps from one tick to the next to draw faster, in a
//! form of its own.
//!
//! One block for whichever screen is in front, the running applet's, a
//! page or the screensaver; the applets playing behind it keep their own
//! state, and their buffers in the arena (journal/D-062). Its content is
//! volatile: a screen that takes it over finds anything, and rebuilds what
//! it needs before reading it. Each user has a variant of [`Cache`], so
//! that it stays typed with no `unsafe`; the block is as large as the
//! largest, within [`BUDGET`].

use crate::screensaver::Memo;

/// The most the cache may take, in bytes.
pub const BUDGET: usize = 2_048;

/// The cache, as the screen that uses it last left it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "one block for whichever user, as large as the largest: boxing is not an option"
)]
pub enum Cache {
    /// Nobody's.
    #[default]
    Empty,
    /// The screensaver's: how far a frame's bands have followed each
    /// flame (journal/D-new-screensaver).
    Screensaver(Memo),
}

const _: () = assert!(size_of::<Cache>() <= BUDGET);

impl Cache {
    /// The screensaver's part, taken over from whoever had the cache.
    pub fn screensaver(&mut self) -> &mut Memo {
        if !matches!(self, Self::Screensaver(_)) {
            *self = Self::Screensaver(Memo::new());
        }
        match self {
            Self::Screensaver(memo) => memo,
            Self::Empty => unreachable!("the screensaver's part was set just above"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BUDGET, Cache};

    #[test]
    fn a_user_takes_it_over() {
        let mut cache = Cache::Empty;
        cache.screensaver();
        assert!(matches!(cache, Cache::Screensaver(_)));
        assert!(size_of::<Cache>() <= BUDGET);
    }
}
