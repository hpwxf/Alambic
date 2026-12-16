//! A row of an applet's list of settings: its label, its value, its input,
//! the picked row standing out. Drawn once here for every applet with such a
//! list, not inlined into each one's `render`, where each copy cost the ITCM
//! its own few hundred bytes.

use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, row_highlight};
use crate::gfx::{Ink, Point};
use crate::modulation::pool::Assignments;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};

/// Right edge of a row's value, where most lists end it.
pub const VALUE_RIGHT: i32 = 98;

/// How a list lays its rows and shows the picked one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// Left edge of the labels.
    pub label_left: i32,
    /// Right edge of the values.
    pub value_right: i32,
    /// Right edge of the inputs' names.
    pub input_right: i32,
    /// The picked row on a lit band, its text dark; otherwise the row is
    /// inverted once drawn.
    pub banded: bool,
}

impl Look {
    /// The picked row inverted once drawn, extras included.
    pub const INVERTED: Self = Self {
        label_left: LIST_LEFT + 1,
        value_right: VALUE_RIGHT,
        input_right: WIDTH_I32 - 2,
        banded: false,
    };

    /// The picked row on a lit band, its text dark.
    pub const BANDED: Self = Self {
        label_left: LIST_LEFT + 2,
        value_right: VALUE_RIGHT,
        input_right: WIDTH_I32 - 3,
        banded: true,
    };
}

/// What one row shows.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    /// The setting's name, at the left.
    pub label: &'a str,
    /// Its value, right-aligned, or `None` where its input stands for it.
    pub value: Option<&'a TextBuf<16>>,
    /// The slot of its input, named at the right, if it has one.
    pub slot: Option<usize>,
    /// Whether it is the row picked.
    pub picked: bool,
}

/// Draws `row` from `top` as `look` lays it, its input from `assigned` (a
/// list without inputs has none). Anything else on the row (a curve,
/// marks) the applet draws itself: in lit ink before, under
/// [`Look::INVERTED`], so that the picked row's inversion takes it too; in
/// [`style`]'s ink after, under [`Look::BANDED`], over the band.
#[inline(never)]
pub fn draw(
    frame: &mut FrameBuffer,
    assigned: Option<&Assignments<'_>>,
    top: i32,
    row: &Row<'_>,
    look: Look,
) {
    let banded = look.banded && row.picked;
    if banded {
        row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
    }
    let style = style(look, row.picked);
    text::draw(
        frame,
        row.label,
        Point::new(look.label_left, top),
        style.proportional(),
    );
    if let Some(value) = row.value {
        text::draw(
            frame,
            value.as_str(),
            Point::new(look.value_right, top),
            style.aligned(Alignment::Right),
        );
    }
    if let (Some(slot), Some(assigned)) = (row.slot, assigned) {
        assigned.draw_input(frame, slot, look.input_right, top, style);
    }
    if row.picked && !look.banded {
        row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
    }
}

/// The style of a row's text: dark on the picked row's band, lit otherwise.
#[must_use]
pub fn style(look: Look, picked: bool) -> TextStyle {
    if look.banded && picked {
        TextStyle::dark(&FONT_5X8)
    } else {
        TextStyle::lit(&FONT_5X8)
    }
}
