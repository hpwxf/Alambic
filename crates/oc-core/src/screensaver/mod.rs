//! The screensaver (journal/D-070): a close-up of the bottom of
//! the still's gourd, the liquid boiling in it, the fire licking the glass
//! from under it. How it is computed, and why it is split as it is, is
//! explained with figures in `docs/screensaver/`, beside the Python
//! prototype it was ported from.
//!
//! Started from the global page, it takes the screen until a button is
//! pressed or an encoder turned; the applets play on behind it. The picture
//! is a pure function of the frame's rank in a loop of 24 seconds at 20
//! frames a second, so its state is that rank and the time waited for the
//! next frame: nothing is kept while it is off, and nothing between two
//! frames but those. A frame is drawn over [`STEPS`] ticks: a preparation,
//! then each band of four rows, from the bottom up, its fire stamped in
//! [`STAMPS`] ticks and its pixels drawn in one more.

use crate::framebuffer::FrameBuffer;
mod scene;

pub use scene::Memo;

/// Microseconds between two frames: twenty a second, the rate the
/// animation was designed at.
pub const FRAME_MICROS: u32 = 50_000;

/// Frames in a loop of the animation, which then starts again.
pub const FRAMES: u32 = scene::FRAMES;

/// Bands in a frame, each stamped over [`STAMPS`] ticks and drawn in one
/// more.
pub const BANDS: u8 = scene::BANDS;

/// Calls of [`stamp`] a band's fire takes, a tick each.
pub const STAMPS: u8 = scene::STAMPS;

/// Ticks a frame takes: its preparation, then each band's stamps and shade.
pub const STEPS: u8 = (STAMPS + 1) * BANDS + 1;

/// The screensaver while it shows: the frame under way, the step of it
/// done next, and how long it has waited for the next frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screensaver {
    /// The rank in the loop of the frame under way, or of the next one.
    frame: u16,
    /// The step of that frame done next, its preparation then its bands
    /// from the bottom up; zero between two frames.
    step: u8,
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
            step: 0,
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

    /// Whether it has a step to do on this tick: a frame is under way,
    /// or the next one is due.
    #[must_use]
    pub const fn busy(&self) -> bool {
        self.step > 0 || self.waited >= FRAME_MICROS
    }

    /// The rank in the loop of the frame under way, or of the next one.
    #[must_use]
    pub const fn frame(&self) -> u32 {
        self.frame as u32
    }

    /// Does the next step of a frame, starting the next frame if none is
    /// under way, whether due or not: its preparation, then each band's
    /// fire stamped and the band drawn into `target`; `true` when that band
    /// ends the frame, which is then whole in `target`. A frame takes
    /// [`STEPS`] calls, a tick each: none takes half a period of the loop,
    /// and the engine puts a step off on a tick that is already loaded
    /// (journal/D-070).
    ///
    /// `memo` carries what a step hands on to the next, in the engine's
    /// render cache: the bands are drawn from the bottom up.
    pub fn render(&mut self, target: &mut FrameBuffer, memo: &mut Memo) -> bool {
        if self.step == 0 {
            self.waited = self.waited.saturating_sub(FRAME_MICROS);
            scene::prepare(self.frame(), memo);
        } else {
            let step = self.step - 1;
            let band = BANDS - 1 - step / (STAMPS + 1);
            let part = step % (STAMPS + 1);
            if part < STAMPS {
                scene::stamp(self.frame(), band, part, memo);
            } else {
                scene::shade(self.frame(), band, target.as_mut_bytes(), memo);
            }
        }
        self.step += 1;
        if self.step < STEPS {
            return false;
        }
        self.step = 0;
        self.frame = u16::try_from((self.frame() + 1) % FRAMES).unwrap_or(0);
        true
    }
}

/// Draws frame `frame` of the loop into `target`, every pixel of it: its
/// bands from the bottom up, as the screensaver does over its steps.
pub fn draw(frame: u32, target: &mut FrameBuffer) {
    let mut memo = Memo::new();
    scene::prepare(frame, &mut memo);
    for band in (0..BANDS).rev() {
        draw_band(frame, band, target, &mut memo);
    }
}

/// Readies `memo` for frame `frame`'s bands.
pub fn prepare(frame: u32, memo: &mut Memo) {
    scene::prepare(frame, memo);
}

/// Stamps part `part` of the fire of band `band` of frame `frame` into
/// `memo`, for its [`shade`].
pub fn stamp(frame: u32, band: u8, part: u8, memo: &mut Memo) {
    scene::stamp(frame, band, part, memo);
}

/// Draws band `band` of frame `frame` into `target` from what its
/// [`stamp`] left in `memo`.
pub fn shade(frame: u32, band: u8, target: &mut FrameBuffer, memo: &mut Memo) {
    scene::shade(frame, band, target.as_mut_bytes(), memo);
}

/// Draws band `band` of frame `frame` into `target`, every pixel of its
/// rows and none outside them, `memo` handed on from the band below it, or
/// from [`prepare`] for the bottom one.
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
            (1..=super::STEPS)
                .all(|step| saver.render(&mut frame, &mut memo) == (step == super::STEPS))
        };
        assert!(saver.busy(), "the first at once");
        assert!(draw(&mut saver), "a step a call, the last ends the frame");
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
