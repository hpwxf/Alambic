//! The page that edits an [`Assign`] (journal/D-035, D-036): a frame over the
//! whole screen, its top edge carrying the parameter and its value now. At
//! the left, the source, what it does to the parameter, and the list of the
//! operations the signal goes through, a blank line last to add the next. At
//! the right, the signal over the last seconds, before and after them, its
//! lowest and highest level, and where it puts the parameter.
//!
//! Panel: the left encoder picks a line, the right one turns it. On an
//! operation the right encoder's click goes to its value, the left one's
//! comes back to its kind; from any other place the left one's closes the
//! page (`down` is the panel's, journal/D-046). On the input, the right one's
//! opens the page of the cell it reads (journal/D-new-shared-sources).
//! Opening the page is the applet's, by the right encoder's click on a
//! setting (journal/D-new-encoder-switches).

use core::fmt::Write as _;

use super::trace::{COLUMNS, Readings, Swing, Trace};
use super::{Assign, AssignLine, Source};
use crate::apps::InputSnapshot;
use crate::fmt::{TextBuf, write_volts};
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::scroll_window;
use crate::gfx::{self, Ink, Point};
use crate::platform::{Button, MilliVolts};
use crate::text::fonts::{FONT_4X6, FONT_5X8, FONT_9X15};
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// The top edge of the page's frame, through the middle of its title.
const FRAME_TOP: i32 = 3;

/// Top of the first line, under the title.
const LINES_TOP: i32 = 8;

/// From a line to the next: the source, the mode, the list's name and three
/// of its lines fill the frame.
const LINE_PITCH: i32 = ROW_HEIGHT + 1;

/// Left edge of the lines.
const LEFT: i32 = 4;

/// Left edge of the list's lines, after its scroll bar.
const LIST_LEFT: i32 = 9;

/// Right edge of the values, excluded, one for every line: beside the signal,
/// the band of the line picked two pixels clear of it.
const VALUE_RIGHT: i32 = PANEL_LEFT - 3;

/// From a value to the mark before it: the tail of an arrow three columns
/// long, or the middle of the two that point up and down, five wide. Either
/// ends a column clear of the value's own band.
const MARK_DROP: i32 = 6;

/// Left edge of the list's scroll bar.
const BAR_LEFT: i32 = 3;

/// The width of the list's scroll bar.
const BAR_WIDTH: i32 = 3;

/// Top of the list's first line.
const LIST_TOP: i32 = LINES_TOP + 3 * LINE_PITCH;

/// The lines of the list on screen.
const LIST_ROWS: usize = 3;

/// Right edge of the signal's half of the page, excluded, a pixel clear of
/// the frame.
const PANEL_RIGHT: i32 = WIDTH_I32 - 4;

/// Columns of the signal's half: one per column of the trace.
const PANEL_WIDTH: i32 = 52;

const _: () = assert!(PANEL_WIDTH.unsigned_abs() as usize == COLUMNS);

/// Left edge of the signal's half.
const PANEL_LEFT: i32 = PANEL_RIGHT - PANEL_WIDTH;

/// Right edge of the lowest level, left of the highest's four characters.
const LOW_RIGHT: i32 = PANEL_RIGHT - 19;

/// The signal as it comes: its name and levels, then its trace.
const BEFORE: Place = Place {
    name: "IN",
    top: LINES_TOP + 1,
};

/// The signal once through the operations, as the parameter receives it.
const AFTER: Place = Place {
    name: "OUT",
    top: LINES_TOP + 25,
};

/// From the top of a name to the bottom row of the trace under it.
const TRACE_DROP: i32 = 21;

/// From the bottom row of a trace to its top one.
const TRACE_RISE: i32 = 14;

/// What either end of a [`Scale`] is a multiple of: a trace stays put while
/// the ends of its signal move a little.
const SCALE_STEP: MilliVolts = 500;

/// How far past a step a level still counts as on it, less than a row of the
/// smallest scale: a converter reads a steady 3 V a little either side.
const SCALE_SLACK: MilliVolts = 50;

const _: () = assert!(SCALE_SLACK * TRACE_RISE < 2 * SCALE_STEP);

/// Top of the parameter's course.
const COURSE_TOP: i32 = 57;

/// Rows of the parameter's course.
const COURSE_ROWS: i32 = 4;

/// A line of the left half of the page.
struct Line<'a> {
    /// The top left corner of its name.
    at: Point,
    name: &'a str,
    value: &'a str,
    picked: Picked,
    /// Whether the right encoder's click goes on to its value, or to the page
    /// of what it names.
    goes_on: bool,
}

/// Where the cursor is on a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Picked {
    /// On another.
    Nothing,
    /// On the line, in inverse video from end to end as in an applet's list.
    Line,
    /// On its value, alone in inverse video: the right encoder turns it.
    Value,
}

impl Picked {
    /// On the line, when the cursor `is_on` it.
    const fn line(is_on: bool) -> Self {
        if is_on { Self::Line } else { Self::Nothing }
    }
}

/// Where the page draws one of its two signals.
struct Place {
    name: &'static str,
    top: i32,
}

/// The levels the bottom and the top row of a trace stand for.
#[derive(Clone, Copy)]
struct Scale {
    low: MilliVolts,
    high: MilliVolts,
}

impl Scale {
    /// As close around `levels` as its steps allow, wherever 0 V is, and two
    /// steps at least, a volt, the levels about the middle: the noise of a
    /// steady one stays flat.
    fn around(levels: Swing) -> Self {
        let (low, high) = levels.ends().unwrap_or((0, 0));
        let under = (low + SCALE_SLACK).div_euclid(SCALE_STEP) * SCALE_STEP;
        let over = -(SCALE_SLACK - high).div_euclid(SCALE_STEP) * SCALE_STEP;
        if over - under < 2 * SCALE_STEP {
            let middle = rounded(low + high, 2 * SCALE_STEP) * SCALE_STEP;
            return Self {
                low: middle - SCALE_STEP,
                high: middle + SCALE_STEP,
            };
        }
        Self {
            low: under,
            high: over,
        }
    }

    /// How many rows above the bottom one `level` is drawn.
    fn rise(self, level: MilliVolts) -> i32 {
        let above = level.clamp(self.low, self.high) - self.low;
        rounded(above * TRACE_RISE, self.high - self.low)
    }
}

/// What the page shows of the input, as it comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal<'a> {
    /// No input.
    None,
    /// The levels it read over the last seconds.
    Level(&'a Trace),
    /// The number its cell gives.
    Number(i32),
}

/// What the page shows of the parameter it edits, given by the applet at
/// each drawing.
#[derive(Debug, Clone, Copy)]
pub struct Param {
    /// Its name, in the frame's top edge.
    pub name: &'static str,
    /// Its value now, inputs applied, in the frame's top edge.
    pub now: TextBuf<16>,
    /// Where its course marks zero, in thousandths of its range:
    /// 500 for a bipolar parameter, 0 for the others.
    pub zero_permille: i32,
    /// Where the panel's value sits in its range, in thousandths.
    pub panel_permille: i32,
    /// Where its value now sits in its range, in thousandths.
    pub now_permille: i32,
}

/// The page open on one parameter: where the cursor is, what the input read
/// that no frame has drawn yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignEditor {
    line: AssignLine,
    /// What `readings` are of, `None` for nothing that has a level.
    source: Option<Source>,
    readings: Readings,
}

impl AssignEditor {
    /// Opened on the input, nothing read yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            line: AssignLine::Input,
            source: None,
            readings: Readings::new(),
        }
    }

    /// What the right encoder turns.
    #[must_use]
    pub const fn line(&self) -> AssignLine {
        self.line
    }

    /// What the input read since it was picked, for the next frame's trace.
    #[must_use]
    pub const fn readings(&self) -> &Readings {
        &self.readings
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
            assign.turn(self.line, turn, &input.bus, numbers);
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

    /// Adds `reading`, the level `source` gives now, `elapsed` after the last.
    /// Another source than the last starts them anew, from the next tick:
    /// whoever picked it, the encoder here or the probe, the host may not have
    /// read it yet on this one.
    pub fn observe(&mut self, source: Option<Source>, reading: MilliVolts, elapsed: u32) {
        if source != self.source {
            self.source = source;
            self.readings = Readings::new();
        } else if source.is_some() {
            self.readings.add(reading, elapsed);
        }
    }

    /// Draws the page for `assign`, its input giving `signal`; `port_name`
    /// names the port it reads, if it reads one (`1:NOTE`), `None` for one
    /// gone (`1:--`), or what the cell it reads does, whose page the right
    /// encoder's click `opens` or not.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        assign: &Assign,
        signal: &Signal<'_>,
        port_name: Option<&str>,
        opens: bool,
        param: &Param,
    ) {
        render_frame(frame, param.name, param.now.as_str());
        let source = input_text(assign, port_name);
        let line = |row: i32, name, value, picked, goes_on| Line {
            at: Point::new(LEFT, LINES_TOP + row * LINE_PITCH),
            name,
            value,
            picked,
            goes_on,
        };
        let on = |line| Picked::line(line == self.line);
        let opens = opens && matches!(assign.input, Some(Source::Global(_)));
        let mode = assign.effect.label();
        for line in [
            line(0, "SRC", source.as_str(), on(AssignLine::Input), opens),
            line(1, "MODE", mode, on(AssignLine::Mode), false),
            line(2, "MODIFIERS:", "", Picked::Nothing, false),
        ] {
            draw_line(frame, &line);
        }
        self.render_list(frame, assign, matches!(signal, Signal::Number(_)));
        match *signal {
            Signal::None => {}
            Signal::Level(trace) => {
                render_trace(frame, &BEFORE, trace, &Assign::NONE);
                render_trace(frame, &AFTER, trace, assign);
            }
            Signal::Number(read) => {
                render_number(frame, &BEFORE, read);
                render_number(frame, &AFTER, assign.ops.number(read));
            }
        }
        // The panel's value counts unless the input takes its place.
        let panel = (assign.input.is_some() && !assign.sets()).then_some(param.panel_permille);
        render_course(frame, param, panel);
    }

    /// The operations, as many as the page has room for, scrolled to the one
    /// picked, their values in whole units when `units`.
    fn render_list(&self, frame: &mut FrameBuffer, assign: &Assign, units: bool) {
        let lines = assign.ops.lines();
        let picked = match self.line {
            AssignLine::Op(at) | AssignLine::Value(at) => usize::from(at),
            AssignLine::Input | AssignLine::Mode => 0,
        };
        let first = (picked + 1).saturating_sub(LIST_ROWS);
        let mut top = LIST_TOP;
        for line in first..lines.min(first + LIST_ROWS) {
            let op = assign.ops.get(line);
            let at = u8::try_from(line).unwrap_or(0);
            let value = op.map(|op| op.value(units));
            let line = Line {
                at: Point::new(LIST_LEFT, top),
                name: op.map_or("--", |op| op.kind.label()),
                value: value.as_ref().map_or("", TextBuf::as_str),
                picked: match self.line {
                    AssignLine::Value(line) if line == at => Picked::Value,
                    line => Picked::line(line == AssignLine::Op(at)),
                },
                goes_on: op.is_some(),
            };
            draw_line(frame, &line);
            top += LINE_PITCH;
        }
        scroll_window(
            frame,
            BAR_LEFT,
            LIST_TOP,
            BAR_WIDTH,
            HEIGHT_I32 - 3 - LIST_TOP,
            first,
            LIST_ROWS,
            lines,
        );
    }
}

impl Default for AssignEditor {
    fn default() -> Self {
        Self::new()
    }
}

/// Draws `line`, its value ending where every value does. The mark before it
/// says what the right encoder does next, on the line picked alone: an arrow
/// to the value where its click goes on from there, then, on the value, one up
/// and one down, for turning it.
fn draw_line(frame: &mut FrameBuffer, line: &Line<'_>) {
    let Point { x: left, y: top } = line.at;
    let value_left = VALUE_RIGHT - FONT_5X8.width_of(line.value);
    // Two pixels clear at the left, at the right one and the last letter's gap.
    let band = match line.picked {
        Picked::Nothing => VALUE_RIGHT + 1,
        Picked::Line => left - 2,
        Picked::Value => value_left - 2,
    };
    let width = VALUE_RIGHT + 1 - band;
    gfx::fill_rect(frame, band, top, width, ROW_HEIGHT, Ink::Lit);
    for (words, x) in [(line.name, left), (line.value, value_left)] {
        let style = if x < band {
            TextStyle::lit(&FONT_5X8)
        } else {
            TextStyle::dark(&FONT_5X8)
        };
        text::draw(frame, words, Point::new(x, top), style);
    }
    let mark = value_left - MARK_DROP;
    for step in 0..3 {
        match line.picked {
            Picked::Line if line.goes_on => {
                let height = 5 - 2 * step;
                gfx::vline(frame, mark + step, top + 1 + step, height, Ink::Dark);
            }
            Picked::Value => {
                for row in [step, 6 - step] {
                    gfx::hline(frame, mark - step, top + row, 2 * step + 1, Ink::Lit);
                }
            }
            Picked::Line | Picked::Nothing => {}
        }
    }
}

/// The signal `trace` holds at `place`, through `assign`'s operations: its
/// name, its lowest and highest level, and its columns under them, 0 V a
/// dotted line when it is in sight. Its scale is its own, so that it fills its
/// height whatever the other does: it follows an operation being turned and a
/// signal that widens at once, and narrows only once the wide levels are long
/// gone. Each column goes from its lowest to its highest level, and on to the
/// one before when they do not touch.
fn render_trace(frame: &mut FrameBuffer, place: &Place, trace: &Trace, assign: &Assign) {
    let scale = Scale::around(trace.reach().shaped(assign));
    let style = TextStyle::lit(&FONT_4X6);
    let name = Point::new(PANEL_LEFT, place.top);
    text::draw(frame, place.name, name, style);
    if let Some((low, high)) = trace.swing().shaped(assign).ends() {
        let style = style.aligned(Alignment::Right);
        for (level, right) in [(low, LOW_RIGHT), (high, PANEL_RIGHT)] {
            let at = Point::new(right, place.top);
            text::draw(frame, level_text(level).as_str(), at, style);
        }
    }
    let row = |level| place.top + TRACE_DROP - scale.rise(level);
    if (scale.low..=scale.high).contains(&0) {
        gfx::dotted_hline(frame, PANEL_LEFT, row(0), PANEL_WIDTH, 4, Ink::Lit);
    }
    let mut last: Option<(i32, i32)> = None;
    for (x, column) in (PANEL_LEFT..).zip(trace.columns()) {
        let ends = column.shaped(assign).ends();
        let rows = ends.map(|(low, high)| (row(high), row(low)));
        if let Some((mut top, mut bottom)) = rows {
            if let Some((above, under)) = last {
                top = top.min(under + 1);
                bottom = bottom.max(above - 1);
            }
            gfx::vline(frame, x, top, bottom - top + 1, Ink::Lit);
        }
        last = rows;
    }
}

/// `value / by`, to the nearest.
const fn rounded(value: i32, by: i32) -> i32 {
    (2 * value + value.signum() * by) / (2 * by)
}

/// `level` in volts, in four characters at most: `-3.2`, `+10`.
fn level_text(level: MilliVolts) -> TextBuf<16> {
    let mut out = TextBuf::<16>::new();
    let tenths = rounded(level, 100);
    let _ = if tenths.abs() < 100 {
        write_volts(&mut out, tenths * 100, 1)
    } else {
        write!(out, "{:+}", tenths / 10)
    };
    out
}

/// A number at `place`, under its name.
fn render_number(frame: &mut FrameBuffer, place: &Place, number: i32) {
    let name = Point::new(PANEL_LEFT, place.top);
    text::draw(frame, place.name, name, TextStyle::lit(&FONT_4X6));
    let mut digits = TextBuf::<16>::new();
    let _ = write!(digits, "{number}");
    text::draw(
        frame,
        digits.as_str(),
        Point::new(PANEL_RIGHT, place.top + ROW_HEIGHT - 2),
        TextStyle::lit(&FONT_9X15).aligned(Alignment::Right),
    );
}

/// The parameter over its whole course: a mark at either end and at its zero,
/// a stroke at `panel`, the panel's value when it counts, and a cursor at its
/// value now.
fn render_course(frame: &mut FrameBuffer, param: &Param, panel: Option<i32>) {
    let of = |permille: i32| PANEL_LEFT + permille.clamp(0, 1_000) * (PANEL_WIDTH - 1) / 1_000;
    let foot = COURSE_TOP + COURSE_ROWS - 1;
    gfx::dotted_hline(frame, PANEL_LEFT, foot, PANEL_WIDTH, 2, Ink::Lit);
    let stroke = |frame: &mut FrameBuffer, permille, rows| {
        gfx::vline(frame, of(permille), foot + 1 - rows, rows, Ink::Lit);
    };
    stroke(frame, param.zero_permille, 2);
    for at in [Some(0), panel, Some(1_000)].into_iter().flatten() {
        stroke(frame, at, COURSE_ROWS);
    }
    let now = of(param.now_permille);
    gfx::fill_rect(frame, now - 1, COURSE_TOP, 3, COURSE_ROWS, Ink::Lit);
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
