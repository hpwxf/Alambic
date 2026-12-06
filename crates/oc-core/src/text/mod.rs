//! Text laid straight into the framebuffer's page layout, in any of the
//! monospace fonts of [`fonts`] (journal/D-009).
//!
//! `embedded-graphics` stores a font row by row, one bit per pixel, and sets
//! every glyph pixel on its own when it draws: about forty steps for one 5x8
//! character. The framebuffer is stored column by column, eight rows to a
//! byte, so a [`ColumnFont`] holds each glyph as columns of
//! `ceil(height / 8)` bytes and [`draw`] lays a column a byte at a time. On the
//! module that cut the diagnostic screen's drawing from about 646 to 88 us
//! (indicative, one module).
//!
//! Nothing here ties an applet to a font, a size or a grid: the font is part
//! of the [`TextStyle`], the position is any pixel, on or off the page grid (a
//! column off the grid is laid as two shifted halves). The pixels are the
//! ones `embedded-graphics` draws, alignment, baseline, line breaks and the
//! replacement glyph included; `tests/fonts.rs` checks that for every font,
//! glyph and placement. [`TextStyle::proportional`] alone departs from it,
//! on request, to space a list's labels evenly (journal/D-009). `embedded-graphics` is only a test dependency: the
//! reference these fonts and rules are checked against.

pub mod fonts;

use crate::framebuffer::FrameBuffer;
use crate::gfx::{Ink, Point};

/// Which end of a line its position marks, as in `embedded-graphics`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Alignment {
    /// The first column.
    Left,
    /// The middle column, rounded left.
    Center,
    /// The last column.
    Right,
}

/// Which row of the glyphs a position marks, as in `embedded-graphics`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Baseline {
    /// The top row.
    Top,
    /// The bottom row.
    Bottom,
    /// The middle row, rounded up.
    Middle,
    /// The row letters stand on.
    Alphabetic,
}

/// A monospace font as glyph columns: glyph `g`, column `c`, band `b` (rows
/// `8b` to `8b + 7`, the top one in bit 0) is byte
/// `(g * width + c) * bands + b` of the table.
///
/// The tables in [`fonts`] are extracted from `embedded-graphics` fonts; the
/// glyphs cover one contiguous range of characters, as its ASCII fonts do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnFont {
    width: i32,
    height: i32,
    spacing: i32,
    baseline: i32,
    /// Bytes per column.
    bands: usize,
    /// Bytes per glyph.
    glyph_bytes: usize,
    glyphs: usize,
    first: u32,
    replacement: usize,
    /// Blank columns between two letters of a word: the cell's advance less
    /// the ink of `H`, what [`TextStyle::proportional`] leaves after each
    /// glyph's ink.
    letter_gap: i32,
    columns: &'static [u8],
}

impl ColumnFont {
    /// A font of `size` = (width, height) glyphs, `spacing` columns apart,
    /// whose alphabetic baseline is row `baseline`; `range` = (first,
    /// replacement): `columns` holds the glyphs from `first` on, and
    /// `replacement` is drawn for any character outside them.
    ///
    /// # Panics
    ///
    /// If `columns` does not hold whole glyphs or `replacement` is outside
    /// them; at compile time for the constants of [`fonts`].
    // `From` is not callable in a `const fn`; every cast widens a `u8`, or a
    // character code below the table's few hundred bytes.
    #[allow(clippy::cast_lossless, clippy::cast_possible_truncation)]
    #[must_use]
    pub const fn new(
        size: (u8, u8),
        spacing: u8,
        baseline: u8,
        range: (char, char),
        columns: &'static [u8],
    ) -> Self {
        assert!(size.0 > 0 && size.1 > 0, "a glyph has pixels");
        let bands = (size.1 as usize).div_ceil(8);
        let glyph_bytes = size.0 as usize * bands;
        assert!(
            columns.len().is_multiple_of(glyph_bytes),
            "whole glyphs only"
        );
        let glyphs = columns.len() / glyph_bytes;
        let first = range.0 as u32;
        let replacement = (range.1 as u32).wrapping_sub(first) as usize;
        assert!(
            replacement < glyphs,
            "the replacement glyph is in the table"
        );
        let letter_gap = letter_gap(columns, (size.0 as usize, bands), glyphs, first, spacing);
        Self {
            width: size.0 as i32,
            height: size.1 as i32,
            spacing: spacing as i32,
            baseline: baseline as i32,
            bands,
            glyph_bytes,
            glyphs,
            first,
            replacement,
            letter_gap,
            columns,
        }
    }

    /// Glyph width in pixels.
    #[must_use]
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Glyph height in pixels, and the distance between two lines.
    #[must_use]
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Distance from one glyph to the next, in pixels: usable in a `const`,
    /// where a layout checks at compile time that its labels fit.
    #[must_use]
    pub const fn advance(&self) -> i32 {
        self.width + self.spacing
    }

    /// Width of `line` in pixels, as `embedded-graphics` measures it.
    #[must_use]
    pub fn width_of(&self, line: &str) -> i32 {
        let count = i32::try_from(line.chars().count()).unwrap_or(i32::MAX);
        count
            .saturating_mul(self.advance())
            .saturating_sub(self.spacing)
            .max(0)
    }

    /// The columns of the glyph that draws `character`.
    fn glyph(&self, character: char) -> &'static [u8] {
        let index = u32::from(character)
            .checked_sub(self.first)
            .and_then(|offset| usize::try_from(offset).ok())
            .filter(|&offset| offset < self.glyphs)
            .unwrap_or(self.replacement);
        let start = index * self.glyph_bytes;
        &self.columns[start..start + self.glyph_bytes]
    }

    /// The first and last lit columns of `character`'s glyph, `None` for a
    /// blank one.
    fn ink(&self, character: char) -> Option<(usize, usize)> {
        let lit = |column: &[u8]| column.iter().any(|&bits| bits != 0);
        let mut columns = self.glyph(character).chunks_exact(self.bands);
        let first = columns.clone().position(lit)?;
        let last = columns.rposition(lit)?;
        Some((first, last))
    }

    /// How far a glyph moves the next one in a proportional line: its ink
    /// and the letter gap, a whole cell for a blank one.
    fn proportional_advance(&self, character: char) -> i32 {
        self.ink(character).map_or(self.advance(), |(first, last)| {
            i32::try_from(last - first + 1).unwrap_or(self.width) + self.letter_gap
        })
    }

    /// Width of `line` in pixels when drawn proportional, as
    /// [`Self::width_of`] measures a monospace one.
    fn proportional_width_of(&self, line: &str) -> i32 {
        line.chars()
            .map(|character| self.proportional_advance(character))
            .sum::<i32>()
            .saturating_sub(self.letter_gap)
            .max(0)
    }

    /// Rows between the top of a glyph and the row a baseline names.
    const fn baseline_offset(&self, baseline: Baseline) -> i32 {
        match baseline {
            Baseline::Top => 0,
            Baseline::Bottom => self.height - 1,
            Baseline::Middle => (self.height - 1) / 2,
            Baseline::Alphabetic => self.baseline,
        }
    }
}

/// Blank columns between two letters of a word in a table of `glyphs`
/// glyphs from `first` on, `shape` = (width, bands): the advance less the
/// ink of `H`, the letter type designers space a font by; `spacing` alone if
/// the table has no `H`.
// Every cast widens a character code or a column count below the table's
// few hundred bytes.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
const fn letter_gap(
    columns: &[u8],
    shape: (usize, usize),
    glyphs: usize,
    first: u32,
    spacing: u8,
) -> i32 {
    let (width, bands) = shape;
    let letter = 'H' as u32;
    if letter < first || (letter - first) as usize >= glyphs {
        return spacing as i32;
    }
    let start = (letter - first) as usize * width * bands;
    let mut lit_first = width;
    let mut lit_last = 0;
    let mut column = 0;
    while column < width {
        let mut band = 0;
        while band < bands {
            if columns[start + column * bands + band] != 0 {
                if column < lit_first {
                    lit_first = column;
                }
                lit_last = column;
            }
            band += 1;
        }
        column += 1;
    }
    if lit_first == width {
        return spacing as i32;
    }
    (width + spacing as usize - (lit_last - lit_first + 1)) as i32
}

/// How a text is drawn: font, ink, and what its position marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextStyle {
    /// The font.
    pub font: &'static ColumnFont,
    /// What the glyph pixels get: lit, darkened (text over a lit area) or
    /// inverted; the pixels between strokes are left as they are.
    pub color: Ink,
    /// Which end of the text the position marks.
    pub alignment: Alignment,
    /// Which row of the glyphs the position marks.
    pub baseline: Baseline,
    /// Whether each glyph takes its ink's width rather than its cell's
    /// ([`Self::proportional`]).
    pub proportional: bool,
}

impl TextStyle {
    /// Lit text in `font`, whose position is its top-left corner.
    #[must_use]
    pub const fn lit(font: &'static ColumnFont) -> Self {
        Self {
            font,
            color: Ink::Lit,
            alignment: Alignment::Left,
            baseline: Baseline::Top,
            proportional: false,
        }
    }

    /// Dark text in `font`, for a lit background, otherwise as [`Self::lit`].
    #[must_use]
    pub const fn dark(font: &'static ColumnFont) -> Self {
        Self {
            color: Ink::Dark,
            ..Self::lit(font)
        }
    }

    /// The same style with another alignment.
    #[must_use]
    pub const fn aligned(self, alignment: Alignment) -> Self {
        Self { alignment, ..self }
    }

    /// The same style, each glyph taking its ink's width and the font's
    /// letter gap rather than a whole cell: `I`, `T`, `0` and `1`, which 5x8
    /// centres in their cell, no longer leave a hole before them (`BIAS`),
    /// nor push a list's label a pixel right of the others, and `Y`, `m`,
    /// `w`, which fill it, no longer touch the next letter. For a label: a
    /// number, a value that changes or a text whose characters line up with
    /// other lines keeps its cells.
    #[must_use]
    pub const fn proportional(self) -> Self {
        Self {
            proportional: true,
            ..self
        }
    }

    /// The same style with another baseline.
    #[must_use]
    pub const fn with_baseline(self, baseline: Baseline) -> Self {
        Self { baseline, ..self }
    }
}

/// Draws `text` at `position`, one line per `\n`, a font height apart.
pub fn draw(frame: &mut FrameBuffer, text: &str, position: Point, style: TextStyle) {
    let font = style.font;
    let bands = font.bands;
    let ink = style.color;
    let mut top = position.y - font.baseline_offset(style.baseline);
    for line in text.split('\n') {
        // Where `embedded-graphics` puts the left edge: the position marks
        // the last pixel for a right alignment, the middle one (rounded
        // left) when centred. It measures the line before dropping a `\r`
        // ending, so the same is done here.
        let last = if style.proportional {
            font.proportional_width_of(line.strip_suffix('\r').unwrap_or(line)) - 1
        } else {
            font.width_of(line) - 1
        };
        let line = line.strip_suffix('\r').unwrap_or(line);
        let mut x = match style.alignment {
            Alignment::Left => position.x,
            Alignment::Center => position.x - last / 2,
            Alignment::Right => position.x - last,
        };
        for character in line.chars() {
            if style.proportional {
                x = draw_proportional(frame, font, character, (x, top), ink);
                continue;
            }
            let glyph = font.glyph(character);
            if bands == 1 {
                // Fonts up to eight rows: one byte per column.
                for &bits in glyph {
                    frame.paint_column(x, top, bits, ink);
                    x += 1;
                }
            } else {
                for column in glyph.chunks_exact(bands) {
                    let mut band_top = top;
                    for &bits in column {
                        frame.paint_column(x, band_top, bits, ink);
                        band_top += 8;
                    }
                    x += 1;
                }
            }
            x += font.spacing;
        }
        top += font.height;
    }
}

/// Draws `character`'s ink alone at `at` = (x, top), and returns where the
/// next glyph starts: past the ink and the letter gap, or a whole cell on
/// for a blank glyph.
fn draw_proportional(
    frame: &mut FrameBuffer,
    font: &ColumnFont,
    character: char,
    at: (i32, i32),
    ink: Ink,
) -> i32 {
    let (mut x, top) = at;
    let Some((first, last)) = font.ink(character) else {
        return x + font.advance();
    };
    let glyph = font.glyph(character);
    for column in glyph.chunks_exact(font.bands).take(last + 1).skip(first) {
        let mut band_top = top;
        for &bits in column {
            frame.paint_column(x, band_top, bits, ink);
            band_top += 8;
        }
        x += 1;
    }
    x + font.letter_gap
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::fonts::{FONT_4X6, FONT_5X8, FONT_6X10, FONT_7X13, FONT_9X15, FONT_10X20};
    use super::{TextStyle, draw};
    use crate::framebuffer::FrameBuffer;
    use crate::gfx::Point;

    /// The columns lit by `text` drawn at x = 10 in 5x8, proportional or
    /// not.
    fn lit_columns(text: &str, proportional: bool) -> Vec<i32> {
        let mut frame = FrameBuffer::new();
        let style = TextStyle::lit(&FONT_5X8);
        let style = if proportional {
            style.proportional()
        } else {
            style
        };
        draw(&mut frame, text, Point::new(10, 0), style);
        (0..128)
            .filter(|&x| (0..8).any(|y| frame.pixel(x, y)))
            .collect()
    }

    /// The widths of the blank runs between the lit columns.
    fn gaps(columns: &[i32]) -> Vec<i32> {
        columns
            .windows(2)
            .map(|pair| pair[1] - pair[0] - 1)
            .filter(|&gap| gap > 0)
            .collect()
    }

    #[test]
    fn each_font_knows_the_gap_between_its_letters() {
        assert_eq!(FONT_4X6.letter_gap, 1);
        assert_eq!(FONT_5X8.letter_gap, 1);
        assert_eq!(FONT_6X10.letter_gap, 1);
        assert_eq!(FONT_7X13.letter_gap, 1);
        assert_eq!(FONT_9X15.letter_gap, 2);
        assert_eq!(FONT_10X20.letter_gap, 2);
        assert_eq!(FONT_5X8.ink('T'), Some((1, 3)));
        assert_eq!(FONT_5X8.ink(' '), None);
    }

    #[test]
    fn a_proportional_line_spaces_its_letters_evenly() {
        assert_eq!(
            gaps(&lit_columns("BIAS", false)),
            [2, 1, 1],
            "a hole before I"
        );
        assert_eq!(gaps(&lit_columns("BIAS", true)), [1, 1, 1]);
        assert_eq!(lit_columns("TRIG", false)[0], 11, "T centred in its cell");
        assert_eq!(lit_columns("TRIG", true)[0], 10);
        assert_eq!(gaps(&lit_columns("DLY", true)), [1, 1]);
        assert_eq!(gaps(&lit_columns("YA", false)), [], "Y touches A");
        assert_eq!(gaps(&lit_columns("YA", true)), [1]);
    }

    #[test]
    fn a_proportional_line_aligns_on_its_ink() {
        let mut frame = FrameBuffer::new();
        let style = TextStyle::lit(&FONT_5X8)
            .proportional()
            .aligned(super::Alignment::Right);
        draw(&mut frame, "BIT", Point::new(100, 0), style);
        let last = (0..128).rfind(|&x| (0..8).any(|y| frame.pixel(x, y)));
        assert_eq!(last, Some(100));
    }

    #[test]
    fn widths_count_characters_not_bytes() {
        assert_eq!(FONT_5X8.width_of(""), 0);
        assert_eq!(FONT_5X8.width_of("SETUP"), 25);
        assert_eq!(FONT_5X8.width_of("\u{e9}t\u{e9}"), 15);
        assert_eq!(FONT_10X20.width_of("ab"), 20);
    }

    #[test]
    fn a_tall_font_takes_several_bytes_per_column() {
        assert_eq!(FONT_5X8.bands, 1);
        assert_eq!(FONT_10X20.bands, 3);
        assert_eq!(FONT_10X20.glyph('A').len(), 30);
    }
}
