//! Marks beside a setting's value: seven short bars standing where the
//! setting puts values drawn evenly, so that its effect shows at a glance
//! (journal/D-058). They sit at a fixed place on their row, centred between
//! the label and the widest value the setting shows.
//!
//! Three shapes cover every setting that has marks, each a function of one
//! amount: [`spread`], gathered on the middle or spread over the width
//! (`SPREAD`, `VARIATION`); [`shift`], a window half as wide slid round the
//! middle (`CENTER`); [`crowd`], bent by a power towards one side (`SKEW`,
//! `BIAS`).

use crate::apps::common::note::text_end;
use crate::fixed::{ONE, exp2, log2};
use crate::framebuffer::FrameBuffer;
use crate::gfx::{self, Ink};

/// How many bars: values drawn evenly, the lowest first.
pub const MARKS: usize = 7;

/// The width the bars spread over: three pixels between two when evenly
/// spaced over it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "`MARKS` is 7"
)]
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
    let permille = permille.clamp(0, 1_000);
    core::array::from_fn(|mark| {
        let mark = i32::try_from(mark).unwrap_or(0);
        MIDDLE + (2 * mark - LAST) * MIDDLE * permille / (LAST * 1_000)
    })
}

/// The marks' last rank, `MARKS - 1`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "`MARKS` is 7"
)]
const LAST: i32 = MARKS as i32 - 1;

/// Columns evenly spaced over a window half the width, its middle
/// `permille` thousandths of a half width right of the middle: centred on
/// it at 0, starting on it at 1000, ending on it at −1000.
#[must_use]
pub fn shift(permille: i32) -> [i32; MARKS] {
    let permille = permille.clamp(-1_000, 1_000);
    // In half columns, rounded at the end: the window is MIDDLE wide.
    let start = 2 * MIDDLE - MIDDLE + MIDDLE * permille / 1_000;
    core::array::from_fn(|mark| {
        let mark = i32::try_from(mark).unwrap_or(0);
        (start + 2 * mark * MIDDLE / LAST + 1) / 2
    })
}

/// Columns of values drawn evenly bent by `x^(2^o)`, `o` in thousandths of
/// an octave: evenly spaced at 0, crowded to the left above (towards 0),
/// to the right below; the ends stay put.
#[must_use]
pub fn crowd(octaves_permille: i32) -> [i32; MARKS] {
    let one = i64::from(ONE);
    let exponent = exp2(i64::from(octaves_permille) * one / 1_000);
    core::array::from_fn(|mark| {
        let u = i64::try_from(mark).unwrap_or(0) * one / i64::from(LAST);
        let bent = match log2(u) {
            Some(log) if u < one => exp2(log * exponent / one).clamp(0, one),
            Some(_) => one,
            None => 0,
        };
        i32::try_from((bent * i64::from(WIDTH - 1) + one / 2) / one).unwrap_or(0)
    })
}

#[cfg(test)]
mod tests {
    use super::{MIDDLE, WIDTH, crowd, shift, spread};

    #[test]
    fn shift_slides_a_half_window_round_the_middle() {
        assert_eq!(shift(0)[0], 5, "centred: from a quarter");
        assert_eq!(shift(1_000)[0], MIDDLE, "starting on the middle");
        assert_eq!(shift(1_000)[6], WIDTH - 1);
        assert_eq!(shift(-1_000), [0, 2, 3, 5, 6, 8, 9], "ending on it");
    }

    #[test]
    fn crowd_bends_towards_one_side() {
        assert_eq!(crowd(0), [0, 3, 6, 9, 12, 15, 18], "evenly");
        let sum = |marks: [i32; 7]| marks.iter().sum::<i32>();
        assert!(sum(crowd(2_000)) < sum(crowd(0)), "to the left");
        assert!(sum(crowd(-2_000)) > sum(crowd(0)), "to the right");
        assert_eq!((crowd(2_000)[0], crowd(2_000)[6]), (0, 18), "ends put");
    }

    #[test]
    fn spread_runs_from_the_middle_to_the_whole_width() {
        assert_eq!(spread(0), [MIDDLE; 7]);
        assert_eq!(spread(1_000), [0, 3, 6, 9, 12, 15, 18]);
        assert_eq!(WIDTH, 19);
    }
}
