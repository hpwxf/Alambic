//! Marks beside a setting's value: seven short bars standing where the
//! setting puts values drawn evenly, so that its effect shows at a glance
//! (`RHYTHM`'s `SKEW` and `VARIATION`; `NOTES`' and `MELODY`'s `SPREAD`,
//! `CENTER` and `BIAS`, journal/D-058). They sit at a fixed place on their
//! row, centred between the label and the widest value the setting shows.

use crate::apps::common::note::text_end;
use crate::framebuffer::FrameBuffer;
use crate::gfx::{self, Ink};

/// How many bars: values drawn evenly, the lowest first.
pub const MARKS: usize = 7;

/// The width the bars spread over: three pixels between two when evenly
/// spaced over it.
// `MARKS` is 7.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
pub const WIDTH: i32 = 3 * (MARKS as i32 - 1) + 1;

/// The column halfway across.
pub const MIDDLE: i32 = (WIDTH - 1) / 2;

/// A bar's height: the row's text, its top pixel row left free as the
/// glyphs leave it, down to their baseline.
const ROWS: i32 = 6;

/// The left edge of the marks beside `label`, written from `label_left`,
/// centred between where it ends and where `widest`, the setting's widest
/// value, begins when it ends at `value_right`: fixed whatever the value
/// shown.
#[must_use]
pub const fn left(label_left: i32, label: &str, value_right: i32, widest: &str) -> i32 {
    let label_end = text_end(label_left, label);
    // `text_end` counts the spacing after the last glyph, a pixel more
    // than the value's width: the value begins a pixel further right.
    let value_left = value_right - text_end(0, widest) + 1;
    (label_end + value_left - WIDTH) / 2
}

/// Whether marks from `left` clear both the label and the widest value by a
/// pixel at least: what each layout asserts at compile time.
#[must_use]
pub const fn fit(left: i32, label_left: i32, label: &str, value_right: i32, widest: &str) -> bool {
    text_end(label_left, label) < left && left + WIDTH < value_right - text_end(0, widest)
}

/// Draws a bar at each of `columns` (0 to [`WIDTH`] − 1, clamped), from `x`
/// on the row from `top`.
pub fn draw(frame: &mut FrameBuffer, x: i32, top: i32, columns: [i32; MARKS], ink: Ink) {
    for column in columns {
        gfx::vline(frame, x + column.clamp(0, WIDTH - 1), top + 1, ROWS, ink);
    }
}

/// A fixed reference at `column`: a pixel above the bars and one below, so
/// that a bar on it still shows it (`CENTER`'s root).
pub fn reference(frame: &mut FrameBuffer, x: i32, top: i32, column: i32, ink: Ink) {
    let x = x + column.clamp(0, WIDTH - 1);
    gfx::hline(frame, x, top, 1, ink);
    gfx::hline(frame, x, top + ROWS + 1, 1, ink);
}

/// Columns evenly spaced around the middle, `spread` thousandths of the
/// whole width apart from the first to the last: all on the middle at 0,
/// three pixels apart at 1000.
#[must_use]
pub fn spread(permille: i32) -> [i32; MARKS] {
    let last = i32::try_from(MARKS).unwrap_or(1) - 1;
    let permille = permille.clamp(0, 1_000);
    core::array::from_fn(|mark| {
        let mark = i32::try_from(mark).unwrap_or(0);
        MIDDLE + (2 * mark - last) * MIDDLE * permille / (last * 1_000)
    })
}

#[cfg(test)]
mod tests {
    use super::{MIDDLE, WIDTH, spread};

    #[test]
    fn spread_runs_from_the_middle_to_the_whole_width() {
        assert_eq!(spread(0), [MIDDLE; 7]);
        assert_eq!(spread(1_000), [0, 3, 6, 9, 12, 15, 18]);
        assert_eq!(WIDTH, 19);
    }
}
