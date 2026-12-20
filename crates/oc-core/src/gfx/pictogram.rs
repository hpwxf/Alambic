//! Small pictures drawn in a text row: a few pixels that name a kind of
//! signal, or tie a line to another, at a glance where a word would not fit,
//! or would read slower.
//!
//! A pictogram is a bitmap, row by row, at most [`Pictogram::WIDTH`] wide;
//! at this size a shape drawn pixel by pixel is sharper than one traced with
//! [`super::line`] or [`super::circle`].

use super::{Ink, Point, pixel};
use crate::framebuffer::FrameBuffer;

/// A bitmap of a few rows, each a byte whose highest bit is the leftmost
/// pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pictogram {
    rows: &'static [u8],
}

impl Pictogram {
    /// The widest a pictogram is, in pixels: a byte per row.
    pub const WIDTH: i32 = 8;

    /// How far right of a pictogram the name it heads starts.
    pub const ADVANCE: i32 = Self::WIDTH + 3;

    /// A sound: one period of a sine.
    pub const AUDIO: Self = Self {
        rows: &[0b0110_0000, 0b1001_0000, 0b0000_1001, 0b0000_0110],
    };

    /// A control voltage: a staircase, levels held from one change to the
    /// next.
    pub const CV: Self = Self {
        rows: &[
            0b0000_0111,
            0b0000_0100,
            0b0011_1100,
            0b0010_0000,
            0b1110_0000,
        ],
    };

    /// A trigger: one short pulse.
    pub const TRIGGER: Self = Self {
        rows: &[0b0001_1000, 0b0001_1000, 0b0001_1000, 0b1110_0111],
    };

    /// A line that belongs to the one over it: an elbow down from that one to
    /// the name at its right. As high as the text, its foot halfway down.
    pub const UNDER: Self = Self {
        rows: &[0b0010_0000, 0b0010_0000, 0b0010_0000, 0b0011_1111, 0, 0, 0],
    };

    /// Its rows, top first, each a byte whose highest bit is the leftmost
    /// pixel: for a page that draws it outside the framebuffer.
    #[must_use]
    pub const fn rows(&self) -> &'static [u8] {
        self.rows
    }

    /// How many rows it has.
    #[must_use]
    pub const fn height(&self) -> i32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_possible_wrap,
            reason = "a handful of rows"
        )]
        let height = self.rows.len() as i32;
        height
    }

    /// Draws it with `ink`, its top-left corner at `at`; the pixels it
    /// leaves clear are left as they are.
    pub fn draw(&self, frame: &mut FrameBuffer, at: Point, ink: Ink) {
        for (dy, bits) in (0..).zip(self.rows) {
            for dx in 0..Self::WIDTH {
                if bits & (0x80 >> dx) != 0 {
                    pixel(frame, at.x + dx, at.y + dy, ink);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Pictogram;
    use crate::framebuffer::FrameBuffer;
    use crate::gfx::{Ink, Point};

    #[test]
    fn a_pictogram_lights_its_bits_only() {
        let mut frame = FrameBuffer::new();
        Pictogram::TRIGGER.draw(&mut frame, Point::new(10, 20), Ink::Lit);
        // Two columns of three, and six pixels of baseline.
        assert_eq!(frame.lit_pixels(), 12);
        assert!(frame.pixel(13, 20));
        assert!(!frame.pixel(13, 23), "the pulse's foot is open");
        assert!(frame.pixel(10, 23));
    }
}
