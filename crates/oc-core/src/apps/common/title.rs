//! What the title bars of the clocked applets share: the step reached in
//! the loop and the clock's tempo, written once here rather than formatted
//! in each applet's `render`.

use core::fmt::Write as _;

use crate::fmt::TextBuf;
use crate::framebuffer::FrameBuffer;
use crate::gfx::Point;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, TextStyle};

/// The step reached, from 0, in a loop of `length`, from `left` on the
/// title bar: `07/16`, or `--/16` when stopped (`NOTES`, `MELODY`, `WEAVE`,
/// `CATALYST`).
#[inline(never)]
pub fn draw_position(frame: &mut FrameBuffer, step: Option<usize>, length: u8, left: i32) {
    let mut at = TextBuf::<8>::new();
    let _ = match step {
        Some(step) => write!(at, "{:02}/{length:02}", step + 1),
        None => write!(at, "--/{length:02}"),
    };
    text::draw(
        frame,
        at.as_str(),
        Point::new(left, 0),
        TextStyle::lit(&FONT_5X8),
    );
}

/// The clock's tempo as the title bar writes it: `120 BPM`, or `--- BPM`
/// before a clock has been measured (`RATCHET`, `WEAVE`, `CATALYST`).
#[inline(never)]
#[must_use]
pub fn tempo(bpm: Option<u32>) -> TextBuf<12> {
    let mut text = TextBuf::new();
    let _ = match bpm {
        Some(bpm) => write!(text, "{bpm:>3} BPM"),
        None => write!(text, "--- BPM"),
    };
    text
}
