//! Controls: what an applet shows for a parameter (journal/D-030).
//!
//! The shapes follow the screens of Squares-and-Circles (a knob is a ring with
//! a pointer, a selected value sits in an inverted box, a caption in a small
//! font tops a value), drawn with the bases of [`super`] and [`crate::text`].
//! Every control takes its fonts from the caller's [`TextStyle`]s.

use super::Point;
use super::trig::{TURN, polar};
use super::{Ink, Ratio, circle, dotted_vline, fill_rect, hline, line, pixel, rect, vline};
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, ROWS, WIDTH_I32};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, Baseline, TextStyle};

/// Where a knob's pointer starts, at the bottom left (seven-thirty).
const KNOB_START: i32 = TURN * 5 / 8;

/// How far a knob's pointer turns from empty to full: three quarters.
const KNOB_SWEEP: i32 = TURN * 3 / 4;

/// A knob: a ring of `radius` around `center` and a pointer from the centre,
/// turned clockwise from seven-thirty (empty) to four-thirty (full).
pub fn knob(frame: &mut FrameBuffer, center: Point, radius: i32, value: Ratio, ink: Ink) {
    circle(frame, center, radius, ink);
    let angle = KNOB_START - value.of(KNOB_SWEEP);
    let tip = polar(center, radius - 1, angle);
    line(frame, center, tip, ink);
}

/// A knob followed by its label, centred on the knob's row, as S&C lays a
/// parameter: `at` is the knob's centre; returns the column after the label.
pub fn labelled_knob(
    frame: &mut FrameBuffer,
    at: Point,
    radius: i32,
    value: Ratio,
    label: &str,
    style: TextStyle,
) -> i32 {
    knob(frame, at, radius, value, ink_of(style));
    let x = at.x + radius + 3;
    text::draw(
        frame,
        label,
        Point::new(x, at.y),
        style.with_baseline(Baseline::Middle),
    );
    x + style.font.width_of(label)
}

/// A selector: an up-and-down arrow, then the selected `value`; `at` is the
/// top-left corner of the text, the arrow sits before it, centred on the
/// font's height. Returns the column after the value.
pub fn selector(frame: &mut FrameBuffer, at: Point, value: &str, style: TextStyle) -> i32 {
    let ink = ink_of(style);
    let middle = at.y + style.font.height() / 2;
    // Two three-column triangles, tip up above the middle row, tip down
    // below it.
    pixel(frame, at.x + 1, middle - 3, ink);
    hline(frame, at.x, middle - 2, 3, ink);
    hline(frame, at.x, middle, 3, ink);
    pixel(frame, at.x + 1, middle + 1, ink);
    let x = at.x + 5;
    text::draw(frame, value, Point::new(x, at.y), style);
    x + style.font.width_of(value)
}

/// `value` dark in a lit box one pixel wider all round, as S&C shows a
/// selected setting; `at` is the box's top-left corner. Returns its width.
pub fn value_box(frame: &mut FrameBuffer, at: Point, value: &str, style: TextStyle) -> i32 {
    let width = style.font.width_of(value) + 2;
    let height = style.font.height() + 2;
    fill_rect(frame, at.x, at.y, width, height, Ink::Lit);
    text::draw(
        frame,
        value,
        Point::new(at.x + 1, at.y + 1),
        TextStyle::dark(style.font),
    );
    width
}

/// A caption in a small font above a value: `at` is the caption's top-left
/// corner; the value starts on the row below the caption.
pub fn caption_value(
    frame: &mut FrameBuffer,
    at: Point,
    caption: &str,
    value: &str,
    caption_style: TextStyle,
    value_style: TextStyle,
) {
    text::draw(frame, caption, at, caption_style);
    let below = Point::new(at.x, at.y + caption_style.font.height());
    text::draw(frame, value, below, value_style);
}

/// A horizontal bar: an outline and, inside it, a fill from the left in
/// proportion to `value`.
pub fn hbar(frame: &mut FrameBuffer, x: i32, y: i32, width: i32, height: i32, value: Ratio) {
    rect(frame, x, y, width, height, Ink::Lit);
    fill_rect(
        frame,
        x + 1,
        y + 1,
        value.of(width - 2),
        height - 2,
        Ink::Lit,
    );
}

/// A vertical bar: an outline and a fill from the bottom.
pub fn vbar(frame: &mut FrameBuffer, x: i32, y: i32, width: i32, height: i32, value: Ratio) {
    rect(frame, x, y, width, height, Ink::Lit);
    let filled = value.of(height - 2);
    fill_rect(
        frame,
        x + 1,
        y + height - 1 - filled,
        width - 2,
        filled,
        Ink::Lit,
    );
}

/// A bipolar bar: a centre mark, and a fill from the centre towards the
/// right for a positive `value`, the left for a negative one, `value`
/// being within `-max..=max`.
pub fn bipolar_hbar(
    frame: &mut FrameBuffer,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    value: Ratio,
) {
    rect(frame, x, y, width, height, Ink::Lit);
    let centre = x + width / 2;
    vline(frame, centre, y - 1, height + 2, Ink::Lit);
    let half = width / 2 - 1;
    let length = Ratio::new(value.value.abs(), value.max).of(half);
    if value.value >= 0 {
        fill_rect(frame, centre + 1, y + 1, length, height - 2, Ink::Lit);
    } else {
        fill_rect(frame, centre - length, y + 1, length, height - 2, Ink::Lit);
    }
}

/// A row of answers or actions across the screen (`REPLACE`'s, the name
/// editor's): a cell of equal width each, its label centred and
/// proportional, the one `picked` in inverse video over its cell less a
/// pixel either side, so that two next to each other never touch.
pub fn choice_row(frame: &mut FrameBuffer, top: i32, labels: &[&str], picked: Option<usize>) {
    let cells = i32::try_from(labels.len()).unwrap_or(1).max(1);
    let cell = WIDTH_I32 / cells;
    for (index, (left, label)) in (0..).map(|at| at * cell).zip(labels).enumerate() {
        let style = if picked == Some(index) {
            fill_rect(frame, left + 1, top, cell - 2, ROW_HEIGHT, Ink::Lit);
            TextStyle::dark(&FONT_5X8)
        } else {
            TextStyle::lit(&FONT_5X8)
        };
        text::draw(
            frame,
            label,
            Point::new(left + cell / 2, top),
            style.proportional().aligned(Alignment::Center),
        );
    }
}

/// The row of a framed page's top edge: its labels sit in gaps cut into it,
/// over the rows above.
pub const FRAME_TOP: i32 = 3;

/// Clears the screen and draws the frame of a page that fills it (the
/// assignment page, `VERSION`): `left` and `right` each in a gap of its top
/// edge, a pixel clear either side; an empty one cuts no gap.
pub fn titled_frame(frame: &mut FrameBuffer, left: &str, right: &str) {
    use crate::framebuffer::HEIGHT_I32;
    fill_rect(frame, 0, 0, WIDTH_I32, HEIGHT_I32, Ink::Dark);
    rect(
        frame,
        0,
        FRAME_TOP,
        WIDTH_I32,
        HEIGHT_I32 - FRAME_TOP,
        Ink::Lit,
    );
    let edge = WIDTH_I32 - 6;
    for (label, x) in [(left, 6), (right, edge - FONT_5X8.width_of(right))] {
        if label.is_empty() {
            continue;
        }
        fill_rect(
            frame,
            x - 2,
            0,
            FONT_5X8.width_of(label) + 4,
            ROW_HEIGHT - 1,
            Ink::Dark,
        );
        text::draw(frame, label, Point::new(x, 0), TextStyle::lit(&FONT_5X8));
    }
}

/// Where every title starts on its top row, an applet's and a page's: right
/// of the column where the engine marks the instances running, a pixel
/// apart, where a list's rows start (journal/D-046), on the pages without
/// those marks too (`SETUP`, the calibration wizard).
pub const TITLE_LEFT: i32 = LIST_LEFT;

/// How every title is drawn: lit, in 5x8, proportional, so that a name's
/// `I` leaves no hole and its `Y` does not touch the next letter, as the
/// app menu lists it (journal/D-009, revision R8). A value drawn
/// after a title keeps its cells.
pub const TITLE_STYLE: TextStyle = TextStyle::lit(&FONT_5X8).proportional();

/// Draws `title` on the top row from [`TITLE_LEFT`] in [`TITLE_STYLE`], and
/// returns the column after its last lit one.
pub fn draw_title(frame: &mut FrameBuffer, title: &str) -> i32 {
    text::draw(frame, title, Point::new(TITLE_LEFT, 0), TITLE_STYLE);
    TITLE_LEFT + FONT_5X8.proportional_width_of(title)
}

/// The slots, one mark each down the left column of the top row, as wide
/// as a list's scroll bar ([`SCROLL_WIDTH`]) and in line with it: the one
/// with the focus across the whole width, the others that run an applet a
/// pixel on the bar's track, an empty one nothing. Drawn over an applet's
/// screen or its routing page, left of the title ([`TITLE_LEFT`])
/// (journal/D-046).
pub fn instance_marks<const N: usize>(frame: &mut FrameBuffer, occupied: [bool; N], focus: usize) {
    fill_rect(frame, 0, 0, SCROLL_WIDTH, ROW_HEIGHT, Ink::Dark);
    for (position, &running) in occupied.iter().enumerate().take(4) {
        let y = i32::try_from(position * 2).unwrap_or(0);
        if position == focus {
            fill_rect(frame, 0, y, SCROLL_WIDTH, 1, Ink::Lit);
        } else if running {
            fill_rect(frame, SCROLL_WIDTH / 2, y, 1, 1, Ink::Lit);
        }
    }
}

/// The title bar: `title` at the top left ([`TITLE_LEFT`]), one dot per page
/// at the right (the current one filled), a line under both. Returns the
/// first free row.
pub fn header(
    frame: &mut FrameBuffer,
    title: &str,
    page: usize,
    pages: usize,
    style: TextStyle,
) -> i32 {
    text::draw(frame, title, Point::new(TITLE_LEFT, 0), style);
    let height = style.font.height();
    let dot = 3;
    let mut x = WIDTH_I32 - 1 - dot / 2;
    for index in (0..pages).rev() {
        let center = Point::new(x, height / 2);
        if index == page {
            super::fill_circle(frame, center, dot / 2 + 1, Ink::Lit);
        } else {
            circle(frame, center, dot / 2 + 1, Ink::Lit);
        }
        x -= dot + 3;
    }
    hline(frame, 0, height + 1, WIDTH_I32, Ink::Lit);
    height + 3
}

/// Width of the scroll bar at the left edge of a list, the same on every
/// screen that has one so that their rows line up from one screen to the next.
pub const SCROLL_WIDTH: i32 = 3;

/// Left edge of a list's rows, right of the scroll bar and a gap.
pub const LIST_LEFT: i32 = SCROLL_WIDTH + 1;

/// The band over the selected row of a list, `height` high from `top`, from
/// [`LIST_LEFT`] to the right edge: the scroll bar stays outside it.
pub fn row_highlight(frame: &mut FrameBuffer, top: i32, height: i32, ink: Ink) {
    fill_rect(frame, LIST_LEFT, top, WIDTH_I32 - LIST_LEFT, height, ink);
}

/// Rows of a list under a page's title: the rest of the screen.
pub const LIST_ROWS: usize = (ROWS - 1) as usize;

/// The first of `lines` lines in view under a title, so that every line
/// down to `last` is: the picked one, or one under it that goes with it.
#[must_use]
pub const fn first_in_view(last: usize, lines: usize) -> usize {
    let first = last.saturating_sub(LIST_ROWS - 1);
    let last_start = lines.saturating_sub(LIST_ROWS);
    if first < last_start {
        first
    } else {
        last_start
    }
}

/// Draws the scroll bar of a list of `lines` lines under a page's title,
/// its track alone if they all show, so that every line down to `last` is
/// in view ([`first_in_view`]), and gives the top and the index of each
/// line in view: one way for every list of the engine's pages.
pub fn list_rows(frame: &mut FrameBuffer, last: usize, lines: usize) -> ListRows {
    let shown = lines.min(LIST_ROWS);
    let first = first_in_view(last, lines);
    if lines > shown {
        let height = i32::try_from(shown).unwrap_or(1) * ROW_HEIGHT;
        scroll_window(
            frame,
            0,
            ROW_HEIGHT,
            SCROLL_WIDTH,
            height,
            first,
            shown,
            lines,
        );
    } else {
        // An empty list keeps a row of track, in line with the others.
        let height = i32::try_from(shown.max(1)).unwrap_or(1) * ROW_HEIGHT;
        scroll_track(frame, 0, ROW_HEIGHT, SCROLL_WIDTH, height);
    }
    ListRows {
        top: ROW_HEIGHT,
        index: first,
        end: first + shown,
    }
}

/// The lines of a list in view, from [`list_rows`]: the top of each and its
/// index in the list.
#[derive(Debug, Clone)]
pub struct ListRows {
    /// The top of the next line.
    top: i32,
    /// The index of the next line.
    index: usize,
    /// The index past the last line in view.
    end: usize,
}

impl Iterator for ListRows {
    type Item = (i32, usize);

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.end {
            return None;
        }
        let line = (self.top, self.index);
        self.top += ROW_HEIGHT;
        self.index += 1;
        Some(line)
    }
}

/// The style of a list's line at `top`, its band drawn in inverse video if
/// `picked` ([`row_highlight`]). Kept out of line: inlined into each of the
/// lists that call it, it cost the firmware some 340 bytes of ITCM.
#[inline(never)]
pub fn row_style(frame: &mut FrameBuffer, top: i32, picked: bool) -> TextStyle {
    if picked {
        row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
        TextStyle::dark(&FONT_5X8)
    } else {
        TextStyle::lit(&FONT_5X8)
    }
}

/// The track of a [`scroll_bar`] without its thumb: the place of one on a
/// screen with a single page, so that it lines up with the screens that
/// scroll.
pub fn scroll_track(frame: &mut FrameBuffer, x: i32, y: i32, width: i32, height: i32) {
    dotted_vline(frame, x + width / 2, y, height, 2, Ink::Lit);
}

/// A scroll bar `width` pixels wide and `height` high from `(x, y)`, for a
/// list shown `pages` at a time: a dotted track down its middle, and a thumb
/// over the share of it that `page`, from 0, takes.
pub fn scroll_bar(
    frame: &mut FrameBuffer,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    page: usize,
    pages: usize,
) {
    scroll_window(frame, x, y, width, height, page, 1, pages.max(1));
}

/// A scroll bar for a list of `total` items of which `shown`, from `first`,
/// are on screen: the thumb's length is the share shown and its place the
/// share above it, so that a window sliding one item at a time reads as
/// such, not as a page. A window past the end is held at the last place.
#[expect(
    clippy::too_many_arguments,
    reason = "a box and a window: grouping either into a struct for its only callers would add a type without making a call any clearer"
)]
pub fn scroll_window(
    frame: &mut FrameBuffer,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    first: usize,
    shown: usize,
    total: usize,
) {
    let total = total.max(1);
    let shown = shown.clamp(1, total);
    let first = first.min(total - shown);
    let share = |items: usize| {
        let items = i32::try_from(items).unwrap_or(i32::MAX);
        let total = i32::try_from(total).unwrap_or(i32::MAX);
        items.saturating_mul(height) / total
    };
    scroll_track(frame, x, y, width, height);
    let top = y + share(first);
    let bottom = y + share(first + shown);
    fill_rect(frame, x, top, width, bottom - top, Ink::Lit);
}

/// The ink a text style draws with, for the shapes beside its text.
const fn ink_of(style: TextStyle) -> Ink {
    style.color
}

#[cfg(test)]
mod tests {
    use super::choice_row;
    use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};

    #[test]
    fn a_choice_row_inverts_the_cell_picked_alone() {
        let mut frame = FrameBuffer::new();
        let top = 2 * ROW_HEIGHT;
        choice_row(&mut frame, top, &["KEEP", "UNPLUG", "CANCEL"], Some(1));
        let cell = WIDTH_I32 / 3;
        // The picked cell's edges are lit, a pixel in; the others' dark.
        assert!(frame.pixel(cell + 1, top) && frame.pixel(2 * cell - 2, top));
        assert!(!frame.pixel(cell, top) && !frame.pixel(2 * cell - 1, top));
        assert!(!frame.pixel(1, top) && !frame.pixel(2 * cell + 1, top));
        // Each label centred in its cell: lit around the cell's middle.
        for at in 0..3 {
            let middle = at * cell + cell / 2;
            let lit = (middle - 6..middle + 6)
                .flat_map(|x| (top..top + ROW_HEIGHT).map(move |y| (x, y)))
                .filter(|&(x, y)| frame.pixel(x, y) != (at == 1))
                .count();
            assert!(lit > 0, "label {at}");
        }
    }
}
