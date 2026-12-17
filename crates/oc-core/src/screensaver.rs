//! The screensaver (journal/D-new-screensaver): a close-up of the bottom of
//! the still's gourd, the liquid boiling in it, the fire licking the glass
//! from under it.
//!
//! Started from the global page, it takes the screen until a button is
//! pressed; the applets play on behind it. The picture is a pure function
//! of the frame's rank in a loop of 24 seconds at 20 frames a second, so
//! its state is that rank and the time waited for the next frame: nothing
//! is kept while it is off, and nothing between two frames but those. A
//! frame is drawn a band of sixteen rows a tick, by `oc_dsp::screensaver`,
//! which the release profile compiles for speed.

use crate::framebuffer::{FrameBuffer, HEIGHT, LEN, WIDTH};
use oc_dsp::screensaver as scene;

pub use scene::Memo;

/// Microseconds between two frames: twenty a second, the rate the
/// animation was designed at.
pub const FRAME_MICROS: u32 = 50_000;

/// Frames in a loop of the animation, which then starts again.
pub const FRAMES: u32 = scene::FRAMES;

/// Bands in a frame, a tick each.
pub const BANDS: u8 = scene::BANDS;

// The scene draws into the framebuffer's bytes, laid out as the screen's.
const _: () = assert!(scene::WIDTH == WIDTH && scene::HEIGHT == HEIGHT && scene::LEN == LEN);

/// The screensaver while it shows: the frame under way, the band of it
/// drawn next, and how long it has waited for the next frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screensaver {
    /// The rank in the loop of the frame under way, or of the next one.
    frame: u16,
    /// The band of that frame drawn next; zero between two frames.
    band: u8,
    /// Microseconds since the last frame was due.
    waited: u32,
}

impl Default for Screensaver {
    fn default() -> Self {
        Self::new()
    }
}

impl Screensaver {
    /// The screensaver at the start of its loop, its first frame due at
    /// once.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            frame: 0,
            band: 0,
            waited: FRAME_MICROS,
        }
    }

    /// Lets `micros` pass. Time owed is kept up to two frames: a late frame
    /// is drawn at once, any later one is dropped rather than caught up.
    pub const fn advance(&mut self, micros: u32) {
        self.waited = self.waited.saturating_add(micros);
        if self.waited > 2 * FRAME_MICROS {
            self.waited = 2 * FRAME_MICROS;
        }
    }

    /// Whether it has a band to draw on this tick: a frame is under way,
    /// or the next one is due.
    #[must_use]
    pub const fn busy(&self) -> bool {
        self.band > 0 || self.waited >= FRAME_MICROS
    }

    /// The rank in the loop of the frame under way, or of the next one.
    #[must_use]
    pub const fn frame(&self) -> u32 {
        self.frame as u32
    }

    /// Draws the next band into `target`, starting the next frame if none
    /// is under way, whether due or not; `true` when that band ends the
    /// frame, which is then whole in `target`. A frame takes [`BANDS`]
    /// calls, a tick each: none outlasts a period of the loop
    /// (journal/D-new-screensaver).
    ///
    /// `memo` carries what a band hands on to the next, in the engine's
    /// cache: the bands are drawn from the bottom up.
    pub fn render(&mut self, target: &mut FrameBuffer, memo: &mut Memo) -> bool {
        if self.band == 0 {
            self.waited = self.waited.saturating_sub(FRAME_MICROS);
        }
        scene::draw_band(
            self.frame(),
            BANDS - 1 - self.band,
            target.as_mut_bytes(),
            memo,
        );
        self.band += 1;
        if self.band < BANDS {
            return false;
        }
        self.band = 0;
        self.frame = u16::try_from((self.frame() + 1) % FRAMES).unwrap_or(0);
        true
    }
}

/// Draws frame `frame` of the loop into `target`, every pixel of it: its
/// bands from the bottom up, as the screensaver does a tick each.
pub fn draw(frame: u32, target: &mut FrameBuffer) {
    let mut memo = Memo::new();
    for band in (0..BANDS).rev() {
        draw_band(frame, band, target, &mut memo);
    }
}

/// Draws band `band` of frame `frame` into `target`, every pixel of its
/// rows and none outside them, `memo` handed on from the band below it
/// (the bottom band's needs none).
pub fn draw_band(frame: u32, band: u8, target: &mut FrameBuffer, memo: &mut Memo) {
    scene::draw_band(frame, band, target.as_mut_bytes(), memo);
}

#[cfg(test)]
mod tests {
    use super::{FRAME_MICROS, Screensaver};

    #[test]
    fn a_frame_is_due_every_fifty_milliseconds() {
        let mut saver = Screensaver::new();
        let mut frame = crate::framebuffer::FrameBuffer::new();
        let mut draw = |saver: &mut Screensaver| {
            let mut memo = super::Memo::new();
            (1..=super::BANDS)
                .all(|band| saver.render(&mut frame, &mut memo) == (band == super::BANDS))
        };
        assert!(saver.busy(), "the first at once");
        assert!(draw(&mut saver), "a band a call, the last ends the frame");
        assert!(!saver.busy());
        saver.advance(FRAME_MICROS - 1);
        assert!(!saver.busy());
        saver.advance(1);
        assert!(saver.busy());
        saver.advance(10 * FRAME_MICROS);
        assert!(draw(&mut saver));
        assert!(draw(&mut saver));
        assert!(!saver.busy(), "a late frame is dropped, not caught up");
        assert_eq!(saver.frame(), 3);
    }
}
