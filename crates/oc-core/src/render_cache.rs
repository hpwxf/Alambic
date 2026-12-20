//! The render cache (journal/D-071): what the drawing of the
//! screen in front hands on from one tick to the next, within a frame
//! drawn over several ticks or from one frame to the next.
//!
//! One block for whichever screen is in front, the running applet's, a
//! page or the screensaver; the audio interrupt and the applets' updates
//! never use it, and the applets playing behind keep their own state, and
//! their buffers in the arena (journal/D-062). A user that finds the block
//! another's resets it; one that finds its own part reuses from it only
//! what it knows to be valid, data that never changes or data marked with
//! what it was computed for, and checked: the part may come from an
//! earlier session of the same screen, the engine emptying the block only
//! on reset. Each user has a variant of [`RenderCache`], so that it stays
//! typed with no `unsafe`; the block is as large as the largest, within
//! [`BUDGET`].

use crate::apps::weave;
use crate::modulation::trace;
use crate::screensaver;

/// The most the render cache may take, in bytes.
pub const BUDGET: usize = 2_048;

/// The render cache, as the screen that used it last left it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "one block for whichever user, as large as the largest: boxing is not an option"
)]
pub enum RenderCache {
    /// Nobody's.
    #[default]
    Empty,
    /// The screensaver's: what a frame's steps hand each other
    /// (journal/D-070).
    Screensaver(screensaver::Memo),
    /// `WEAVE`'s, whichever instance is in front: where its steps' screen
    /// puts each voice's steps (journal/D-073).
    Weave(weave::Layout),
    /// The submenu's of an assignment, over whichever applet: the signal of
    /// its input over the last seconds (journal/D-035).
    Trace(trace::Trace),
}

const _: () = assert!(size_of::<RenderCache>() <= BUDGET);

impl RenderCache {
    /// The screensaver's part, taken over from whoever had the render cache.
    pub fn screensaver(&mut self) -> &mut screensaver::Memo {
        if !matches!(self, Self::Screensaver(_)) {
            *self = Self::Screensaver(screensaver::Memo::new());
        }
        match self {
            Self::Screensaver(memo) => memo,
            _ => unreachable!("the screensaver's part was set just above"),
        }
    }

    /// `WEAVE`'s part, taken over from whoever had the render cache.
    pub fn weave(&mut self) -> &mut weave::Layout {
        if !matches!(self, Self::Weave(_)) {
            *self = Self::Weave(weave::Layout::new());
        }
        match self {
            Self::Weave(layout) => layout,
            _ => unreachable!("WEAVE's part was set just above"),
        }
    }

    /// The submenu's part, taken over from whoever had the render cache.
    pub fn trace(&mut self) -> &mut trace::Trace {
        if !matches!(self, Self::Trace(_)) {
            *self = Self::Trace(trace::Trace::new());
        }
        match self {
            Self::Trace(trace) => trace,
            _ => unreachable!("the submenu's part was set just above"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BUDGET, RenderCache};

    #[test]
    fn a_user_takes_it_over() {
        let mut render_cache = RenderCache::Empty;
        render_cache.screensaver();
        assert!(matches!(render_cache, RenderCache::Screensaver(_)));
        render_cache.weave();
        assert!(matches!(render_cache, RenderCache::Weave(_)));
        render_cache.trace();
        assert!(matches!(render_cache, RenderCache::Trace(_)));
        render_cache.screensaver();
        assert!(matches!(render_cache, RenderCache::Screensaver(_)));
        assert!(size_of::<RenderCache>() <= BUDGET);
    }
}
