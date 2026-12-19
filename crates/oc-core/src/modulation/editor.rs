//! The page that edits an [`Assign`] (journal/D-035, D-036): a frame over the
//! whole screen, its top edge carrying the parameter and its value now; the
//! input with a gauge of its signal and of the parameter it moves, what it
//! does to the parameter, then a line for each operation the signal goes
//! through, and a blank one to add the next.
//!
//! Panel: the left encoder picks a line, the right one turns it. On an
//! operation the right encoder's click goes to its value, the left one's
//! comes back to its kind; from any other place the left one's closes the
//! page (`down` is the panel's, journal/D-046). On the input, the right one's
//! opens the page of the cell it reads (journal/D-new-shared-sources).
//! Opening the page is the applet's, by the right encoder's click on a
//! setting (journal/D-new-encoder-switches).

use core::fmt::Write as _;

use super::{ASSIGN_RANGE_MV, Assign, AssignLine, Window};
use crate::apps::InputSnapshot;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::{self, Ink, Point};
use crate::platform::{Button, MilliVolts};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// The top edge of the page's frame, through the middle of its title.
const FRAME_TOP: i32 = 3;

/// Top of the first line, under the title.
const LINES_TOP: i32 = 8;

/// From a line to the next: the input, the effect and four operations fill
/// the frame.
const LINE_PITCH: i32 = ROW_HEIGHT + 1;

/// Left edge of the lines.
const LEFT: i32 = 4;

/// Left edge of the values, after `MODE` and the operations' names.
const VALUE_LEFT: i32 = 34;

/// Left edge of the gauge, after the longest input, `G8:VOLT`.
const GAUGE_LEFT: i32 = 46;

/// Right edge of the gauge, inside the frame.
const GAUGE_RIGHT: i32 = WIDTH_I32 - 6;

/// The gauge's axis: the input's signal above, the parameter under.
const GAUGE_AXIS: i32 = LINES_TOP + ROW_HEIGHT / 2;

/// The range the input's half spans, either side of 0 V.
const SIGNAL_MV: MilliVolts = ASSIGN_RANGE_MV;

/// What the page shows of the parameter it edits, given by the applet at
/// each drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param<'a> {
    /// Its name, in the frame's top edge.
    pub name: &'a str,
    /// Its value now, inputs applied, in the frame's top edge.
    pub now: &'a str,
    /// Where its half of the gauge marks zero, in thousandths of its range:
    /// 500 for a bipolar parameter, 0 for the others.
    pub zero_permille: i32,
    /// Where the panel's value sits in its range, in thousandths.
    pub panel_permille: i32,
    /// Where its value now sits in its range, in thousandths.
    pub now_permille: i32,
}

/// The page open on one parameter: where the cursor is, the input's range
/// seen lately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignEditor {
    line: AssignLine,
    seen: Window,
}

impl AssignEditor {
    /// Opened on the input, nothing seen yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            line: AssignLine::Input,
            seen: Window::new(),
        }
    }

    /// What the right encoder turns.
    #[must_use]
    pub const fn line(&self) -> AssignLine {
        self.line
    }

    /// The lowest and highest reading of the input over the last
    /// [`super::WINDOW_MICROS`] to twice that, `None` before the first.
    #[must_use]
    pub fn range(&self) -> Option<(MilliVolts, MilliVolts)> {
        self.seen.range()
    }

    /// Follows the panel for `assign`, whose parameter takes `numbers` or not;
    /// returns whether the page stays open.
    pub fn follow(&mut self, assign: &mut Assign, input: &InputSnapshot, numbers: bool) -> bool {
        // The operations may have changed from afar.
        let ops = &assign.ops;
        self.line = match self.line {
            AssignLine::Value(at) if ops.get(at.into()).is_none() => AssignLine::Op(at),
            line => line,
        };
        if self.line.row() >= AssignLine::HEAD + ops.lines() {
            self.line = AssignLine::Input;
        }
        // On its release: the applet under the page never sees the switch
        // down once it is closed (`CONTOUR`'s gate by hand).
        if input.buttons.tapped(Button::LeftEncoder) {
            let AssignLine::Value(at) = self.line else {
                assign.ops.close_up();
                return false;
            };
            self.line = AssignLine::Op(at);
        } else if input.buttons.tapped(Button::RightEncoder)
            && let AssignLine::Op(at) = self.line
            && ops.get(at.into()).is_some()
        {
            self.line = AssignLine::Value(at);
        }
        let picks = i32::from(input.controls.delta(0));
        if picks != 0 {
            self.pick(assign, picks);
        }
        let turn = input.turn(1);
        if !turn.is_still() {
            let before = assign.input;
            assign.turn(self.line, turn, &input.bus, numbers);
            if assign.input != before {
                self.seen = Window::new();
            }
        }
        true
    }

    /// Moves `picks` lines down, all of them on one screen: round
    /// (journal/D-069). An operation left blank on the way out is closed up,
    /// those under it one line higher.
    fn pick(&mut self, assign: &mut Assign, picks: i32) {
        let row = self.line.row();
        let mut next = Walk::round(AssignLine::HEAD + assign.ops.lines()).moved(row, picks);
        let blank = matches!(self.line, AssignLine::Op(at) if assign.ops.get(at.into()).is_none());
        if blank && next > row {
            next -= 1;
        }
        assign.ops.close_up();
        self.line = AssignLine::at(next);
    }

    /// Adds `reading`, what the input reads now, to the range seen,
    /// `elapsed` after the last.
    pub fn observe(&mut self, reading: MilliVolts, elapsed: u32) {
        self.seen.add(reading, elapsed);
    }

    /// Draws the page for `assign`, its input reading `reading`, or `number`,
    /// through its operations, from a cell that gives one; `port_name` names
    /// the port it reads, if it reads one (`1:NOTE`), `None` for one gone
    /// (`1:--`), or what the cell it reads does.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        assign: &Assign,
        reading: MilliVolts,
        number: Option<i32>,
        port_name: Option<&str>,
        param: &Param<'_>,
    ) {
        render_frame(frame, param.name, param.now);
        let source = input_text(assign, port_name);
        self.render_field(frame, AssignLine::Input, LEFT, source.as_str());
        match number {
            Some(number) => render_number(frame, number),
            None => self.render_gauge(frame, assign, reading, param),
        }
        let lit = TextStyle::lit(&FONT_5X8);
        let mode = AssignLine::Mode;
        text::draw(frame, "MODE", Point::new(LEFT, top_of(mode)), lit);
        self.render_field(frame, mode, VALUE_LEFT, assign.effect.label());
        for at in 0..assign.ops.lines() {
            let op = assign.ops.get(at);
            let at = u8::try_from(at).unwrap_or(0);
            let kind = op.map_or("--", |op| op.kind.label());
            self.render_field(frame, AssignLine::Op(at), LEFT, kind);
            if let Some(op) = op {
                let value = op.value(number.is_some());
                self.render_field(frame, AssignLine::Value(at), VALUE_LEFT, value.as_str());
            }
        }
    }

    /// Writes `value`, what `line` holds, from `left`: in a lit box where the
    /// cursor is.
    fn render_field(&self, frame: &mut FrameBuffer, line: AssignLine, left: i32, value: &str) {
        let top = top_of(line);
        let style = if line == self.line {
            let width = FONT_5X8.width_of(value);
            gfx::fill_rect(frame, left - 2, top, width + 4, ROW_HEIGHT, Ink::Lit);
            TextStyle::dark(&FONT_5X8)
        } else {
            TextStyle::lit(&FONT_5X8)
        };
        text::draw(frame, value, Point::new(left, top), style);
    }

    /// The gauge beside the input: above the axis its signal once through the
    /// operations, as the parameter receives it, −10 V to +10 V, under it the
    /// parameter over its whole range. Each half
    /// marks its ends and its zero, and has a cursor; the axis is drawn only
    /// over the signal's swing, the range seen lately. The parameter's half
    /// marks the panel's value too, unless the input sets it.
    fn render_gauge(
        &self,
        frame: &mut FrameBuffer,
        assign: &Assign,
        reading: MilliVolts,
        param: &Param<'_>,
    ) {
        let width = GAUGE_RIGHT - GAUGE_LEFT;
        // A shaped signal stays within ±`SIGNAL_MV`.
        let of_signal =
            |shaped: MilliVolts| GAUGE_LEFT + (shaped + SIGNAL_MV) * width / (2 * SIGNAL_MV);
        let of_param = |permille: i32| GAUGE_LEFT + permille.clamp(0, 1_000) * width / 1_000;
        for end in [GAUGE_LEFT, GAUGE_RIGHT] {
            gfx::vline(frame, end, GAUGE_AXIS - 3, 7, Ink::Lit);
        }
        gfx::vline(frame, of_signal(0), GAUGE_AXIS - 2, 2, Ink::Lit);
        gfx::vline(
            frame,
            of_param(param.zero_permille),
            GAUGE_AXIS + 1,
            2,
            Ink::Lit,
        );
        if assign.input.is_some() {
            if let Some((low, high)) = self.seen.range() {
                // An operation may turn the signal over, its ends with it.
                let ends = [low, high].map(|end| of_signal(assign.shape(end)));
                let (left, right) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
                gfx::hline(frame, left, GAUGE_AXIS, right - left + 1, Ink::Lit);
            }
            gfx::fill_rect(
                frame,
                of_signal(assign.shape(reading)) - 1,
                GAUGE_AXIS - 4,
                3,
                4,
                Ink::Lit,
            );
            if !assign.sets() {
                let panel = of_param(param.panel_permille);
                gfx::vline(frame, panel, GAUGE_AXIS + 1, 4, Ink::Lit);
            }
        }
        let now = of_param(param.now_permille);
        gfx::fill_rect(frame, now - 1, GAUGE_AXIS + 1, 3, 4, Ink::Lit);
    }
}

impl Default for AssignEditor {
    fn default() -> Self {
        Self::new()
    }
}

/// The number the input gives through its operations, in the gauge's place.
fn render_number(frame: &mut FrameBuffer, number: i32) {
    let mut result = TextBuf::<16>::new();
    let _ = write!(result, "={number}");
    text::draw(
        frame,
        result.as_str(),
        Point::new(GAUGE_RIGHT, LINES_TOP),
        TextStyle::lit(&FONT_5X8).aligned(Alignment::Right),
    );
}

/// The input as the page writes it: `CV1`, or a port by its slot and name,
/// `1:NOTE` (journal/D-048), `1:--` for a port that is no more, or a cell and
/// what it does, `G1:LFO`; `--` for none.
fn input_text(assign: &Assign, port_name: Option<&str>) -> TextBuf<16> {
    let mut out = TextBuf::<16>::new();
    match assign.input {
        Some(source) => source.write_name(&mut out, port_name),
        None => {
            let _ = write!(out, "--");
        }
    }
    out
}

/// Top of `line` on the screen.
fn top_of(line: AssignLine) -> i32 {
    LINES_TOP + i32::try_from(line.row()).unwrap_or(0) * LINE_PITCH
}

/// Writes `FULL` in reverse in the page's bottom right corner: the change
/// just asked for found no room in the pool of assignments (journal/D-056).
pub(crate) fn render_full(frame: &mut FrameBuffer) {
    let label = "FULL";
    let width = FONT_5X8.width_of(label);
    let right = WIDTH_I32 - 6;
    let top = HEIGHT_I32 - ROW_HEIGHT;
    let left = right - width - 2;
    gfx::fill_rect(frame, left, top, width + 4, ROW_HEIGHT, Ink::Lit);
    text::draw(
        frame,
        label,
        Point::new(right, top),
        TextStyle::dark(&FONT_5X8).aligned(Alignment::Right),
    );
}

/// Clears the screen and draws the page's frame, `label` and `now` each in a
/// gap of its top edge, a pixel clear either side.
fn render_frame(frame: &mut FrameBuffer, label: &str, now: &str) {
    gfx::fill_rect(frame, 0, 0, WIDTH_I32, HEIGHT_I32, Ink::Dark);
    let height = HEIGHT_I32 - FRAME_TOP;
    gfx::rect(frame, 0, FRAME_TOP, WIDTH_I32, height, Ink::Lit);
    let right = WIDTH_I32 - 6;
    for (text, left) in [(label, 6), (now, right - FONT_5X8.width_of(now))] {
        let width = FONT_5X8.width_of(text) + 4;
        gfx::fill_rect(frame, left - 2, 0, width, ROW_HEIGHT - 1, Ink::Dark);
        text::draw(frame, text, Point::new(left, 0), TextStyle::lit(&FONT_5X8));
    }
}
