//! The routing page of the applet with the focus (journal/D-046): where each
//! of its output ports goes, and which jack each input it reads by itself
//! comes from. Opened by a long press of `up`, closed the same way or by
//! the menu chord; a short press of `up` or `down` moves to the next
//! applet's page. A long press of `down` is kept for the applet's
//! options page, to come.
//!
//! Like the menu, a screen of the engine that owns the display without
//! owning the outputs: every applet keeps running behind it. The left
//! encoder picks a row, the right one turns it: an output steps through
//! `OFF` and `A` to `D`, skipping the jacks another port holds, an input
//! through the four jacks of its kind, which any applet may share, then, for
//! a trigger, the module's clock and its reset (`CLK`, `RST`,
//! journal/D-new-shared-sources), the module's cells that give a level, then
//! the instances' ports, and last the first free cell (`G3:NEW`). The right
//! encoder stops at the ends rather than wrapping round, so a quick turn
//! down always lands on `OFF`, first, and one up on the last free jack.
//!
//! Under a row that reads the clock (`CLKx4`) comes a line for its ratio
//! (`RATIO x4`), as on a cell's page. The right switch opens the own page of
//! the clock or of the cell the row reads ([`crate::shared::page`]), the left
//! one leaves (journal/D-new-encoder-switches).
//!
//! Each row starts with a pictogram of the signal its port carries: a sine
//! for a sound, a staircase for a control voltage, a pulse for a trigger
//! (revision of 2026-12-06 of journal/D-046).

use core::fmt::Write as _;

use crate::apps::{
    AppHost, InputKind, InputPort, InputSource, MAX_INSTANCES, Port, PortSignal, Rest,
};
use crate::buttons::ButtonEvents;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, ROWS};
use crate::gfx::controls::{
    LIST_LEFT, SCROLL_WIDTH, draw_title, row_highlight, scroll_track, scroll_window,
};
use crate::gfx::pictogram::Pictogram;
use crate::gfx::{Ink, Point};
use crate::modulation::Source;
use crate::platform::{Button, CV_CHANNELS, CvChannel};
use crate::shared::SharedId;
use crate::shared::cell::CELLS;
use crate::shared::clock::Ratio;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, TextStyle};
use crate::walk::Walk;

/// First screen row of the list, right under the title.
const FIRST_ROW: i32 = 1;

/// Rows of the list under the title.
const VISIBLE: usize = (ROWS - FIRST_ROW) as usize;

/// Where a row's pictogram starts, right of the scroll bar.
const PICTOGRAM_INSET: i32 = LIST_LEFT + 2;

/// Where a row's name starts, right of its pictogram.
const TEXT_INSET: i32 = PICTOGRAM_INSET + Pictogram::WIDTH + 3;

/// The row under a pictogram's last, as under the text's capitals: the
/// descenders' row.
const BASELINE: i32 = ROW_HEIGHT - 1;

/// The gap between a row's columns, in pixels.
const COLUMN_GAP: i32 = 4;

/// The arrow between a port and its jack.
const ARROW_WIDTH: i32 = 10;

/// The jacks' names, by kind and index.
const OUTPUTS: [&str; CV_CHANNELS] = ["A", "B", "C", "D"];
const CV_INPUTS: [&str; CV_CHANNELS] = ["CV1", "CV2", "CV3", "CV4"];
const TRIGGER_INPUTS: [&str; CV_CHANNELS] = ["TR1", "TR2", "TR3", "TR4"];

/// One row of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteRow {
    /// Output port `n` of the applet.
    Output(usize),
    /// Input port `n` of the applet.
    Input(usize),
    /// The ratio at which input port `n` reads the module's clock: there only
    /// while it does.
    Ratio(usize),
}

/// What a click asks the engine to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingOutcome {
    /// Open the page of the shared source the row picked reads.
    Open(SharedId),
    /// Close the page, back to the applet.
    Close,
}

/// The routing page.
#[derive(Debug, Clone, Copy)]
pub struct RoutingPage {
    /// The port picked, its outputs first.
    cursor: usize,
    /// Whether the line picked is the ratio under the port's, while it reads
    /// the clock, rather than the port's own.
    on_ratio: bool,
    /// The ratio the row picked last read the clock at, for it to come back
    /// to when the right encoder passes over the clock.
    ratio: Ratio,
}

impl RoutingPage {
    /// A page with its first row picked.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cursor: 0,
            on_ratio: false,
            ratio: Ratio::ONE,
        }
    }

    /// Opens on the first row.
    pub const fn open(&mut self) {
        *self = Self::new();
    }

    /// How many rows the applet with the focus has: its outputs, then its
    /// inputs.
    fn len(host: &AppHost) -> usize {
        let app = host.focused();
        app.output_ports().len() + app.input_ports().len()
    }

    /// The row at `index`.
    fn row(host: &AppHost, index: usize) -> RouteRow {
        let outputs = host.focused().output_ports().len();
        if index < outputs {
            RouteRow::Output(index)
        } else {
            RouteRow::Input(index - outputs)
        }
    }

    /// The row picked.
    #[must_use]
    pub fn selected(&self, host: &AppHost) -> RouteRow {
        let row = Self::row(host, self.cursor);
        if self.on_ratio {
            Self::under(host, row).unwrap_or(row)
        } else {
            row
        }
    }

    /// What input port `port` of the applet with the focus reads.
    fn source(host: &AppHost, port: usize) -> Option<InputSource> {
        let spec = host.focused().input_ports().get(port)?;
        host.inputs_at(host.focus())?.source(spec.kind, spec.lane)
    }

    /// The ratio input port `port` reads the clock at, if it reads it.
    fn ratio(host: &AppHost, port: usize) -> Option<Ratio> {
        match Self::source(host, port)? {
            InputSource::Clock(ratio) => Some(ratio),
            _ => None,
        }
    }

    /// The line under `row`: its ratio, if it reads the clock.
    fn under(host: &AppHost, row: RouteRow) -> Option<RouteRow> {
        match row {
            RouteRow::Input(port) => Self::ratio(host, port).map(|_| RouteRow::Ratio(port)),
            RouteRow::Output(_) | RouteRow::Ratio(_) => None,
        }
    }

    /// The lines of the page: a row per port, the ratio of one that reads the
    /// clock under it.
    fn lines(host: &AppHost) -> impl Iterator<Item = RouteRow> + '_ {
        (0..Self::len(host)).flat_map(|index| {
            let row = Self::row(host, index);
            [Some(row), Self::under(host, row)].into_iter().flatten()
        })
    }

    /// Feeds one tick of the encoders' switches: the left one closes the
    /// page, the right one opens the shared source the row picked reads.
    #[must_use]
    pub fn press(&self, buttons: &ButtonEvents, host: &AppHost) -> Option<RoutingOutcome> {
        if buttons.pressed(Button::LeftEncoder) {
            return Some(RoutingOutcome::Close);
        }
        let (RouteRow::Input(port) | RouteRow::Ratio(port)) = self.selected(host) else {
            return None;
        };
        Self::source(host, port)
            .and_then(SharedId::of)
            .filter(|_| buttons.pressed(Button::RightEncoder))
            .map(RoutingOutcome::Open)
    }

    /// Moves a line down, or up, round (journal/D-069). Kept as a port and
    /// the line of it rather than a place among the lines: these come and go
    /// as a host plugs the inputs.
    fn walk(&mut self, step: i32, host: &AppHost) {
        let down = step > 0;
        let has_ratio = |port| Self::under(host, Self::row(host, port)).is_some();
        if self.on_ratio == down || !has_ratio(self.cursor) {
            self.cursor = Walk::round(Self::len(host)).moved(self.cursor, step);
            self.ratio = Ratio::ONE;
            // A port is entered by its last line from below.
            self.on_ratio = !down && has_ratio(self.cursor);
        } else {
            self.on_ratio = down;
        }
    }

    /// Feeds one tick of encoder movement: the left one picks a line,
    /// wrapping; the right one turns it by as many steps.
    pub fn update(&mut self, deltas: [i8; 2], host: &mut AppHost) {
        if Self::len(host) == 0 {
            return;
        }
        for _ in 0..deltas[0].unsigned_abs() {
            self.walk(i32::from(deltas[0].signum()), host);
        }
        let turns = deltas[1];
        if turns == 0 {
            return;
        }
        match self.selected(host) {
            RouteRow::Output(port) => {
                for _ in 0..turns.unsigned_abs() {
                    Self::step_output(host, port, i32::from(turns.signum()));
                }
            }
            RouteRow::Input(port) => {
                self.on_ratio = false;
                Self::step_input(host, port, i32::from(turns), &mut self.ratio);
            }
            RouteRow::Ratio(port) => {
                if let Some(ratio) = Self::ratio(host, port) {
                    let turned = InputSource::Clock(ratio.stepped(i32::from(turns)));
                    let _ = host.set_input(host.focus(), port, turned);
                }
            }
        }
    }

    /// Moves output port `port` to the next jack in `step`'s direction
    /// through `OFF` and `A` to `D`, skipping the jacks others hold, and
    /// stays put at either end: `OFF`, first, is always free.
    fn step_output(host: &mut AppHost, port: usize, step: i32) {
        let position = host.focus();
        let Some(route) = host.route_at(position) else {
            return;
        };
        // `OFF` first, then `A` to `D`.
        let places = i32::try_from(CV_CHANNELS).unwrap_or(4) + 1;
        let current = route
            .output(port)
            .map_or(0, |jack| i32::try_from(jack.index()).unwrap_or(0) + 1);
        let mut place = current + step;
        while (0..places).contains(&place) {
            let output = usize::try_from(place - 1)
                .ok()
                .and_then(CvChannel::from_index);
            if host.set_route(position, port, output).is_ok() {
                return;
            }
            place += step;
        }
    }

    /// Moves input port `port` by `steps` through what it can read, staying put
    /// at the first and the last ([`Choices::for_port`]); `ratio` as
    /// [`Choices::stepped_at`] keeps it.
    fn step_input(host: &mut AppHost, port: usize, steps: i32, ratio: &mut Ratio) {
        let position = host.focus();
        let Some(spec) = host.focused().input_ports().get(port).copied() else {
            return;
        };
        let Some(inputs) = host.inputs_at(position) else {
            return;
        };
        let current = inputs.source(spec.kind, spec.lane);
        let next = Choices::for_port(host, spec.kind).stepped_at(current, steps, ratio);
        let _ = host.set_input(position, port, next);
    }

    /// First of `len` lines shown, so that `picked` stays on screen.
    const fn first_visible(picked: usize, len: usize) -> usize {
        let last_start = len.saturating_sub(VISIBLE);
        let first = picked.saturating_sub(VISIBLE - 1);
        if first < last_start {
            first
        } else {
            last_start
        }
    }

    /// The pictogram of the signal the port of `row` carries, none for a
    /// ratio: a setting of the line over it.
    fn pictogram(host: &AppHost, row: RouteRow) -> Option<Pictogram> {
        let app = host.focused();
        match row {
            RouteRow::Output(port) => Some(
                app.output_ports()
                    .get(port)
                    .map_or(PortSignal::Cv, Port::signal)
                    .pictogram(),
            ),
            RouteRow::Input(port) => Some(
                app.input_ports()
                    .get(port)
                    .map_or(InputKind::Cv, |port| port.kind)
                    .pictogram(),
            ),
            RouteRow::Ratio(_) => None,
        }
    }

    /// The name, the arrow and the value of `row`.
    fn texts(host: &AppHost, row: RouteRow) -> (&'static str, &'static str, TextBuf<16>) {
        let app = host.focused();
        match row {
            RouteRow::Output(port) => {
                let route = host.route_at(host.focus());
                let jack = route
                    .and_then(|route| route.output(port))
                    .map_or("OFF", |jack| OUTPUTS[jack.index()]);
                (app.output_ports()[port].name(), "->", text_of(jack))
            }
            RouteRow::Input(port) => {
                let ports = app.input_ports();
                let spec = ports[port];
                let text = match Self::source(host, port) {
                    Some(InputSource::Off) => rest_text(ports, &spec),
                    source => source_text(host, spec.kind, source),
                };
                (spec.name, "<-", text)
            }
            RouteRow::Ratio(port) => {
                let mut text = TextBuf::new();
                if let Some(ratio) = Self::ratio(host, port) {
                    let _ = write!(text, "{ratio}");
                }
                (RATIO_NAME, "", text)
            }
        }
    }

    /// Draws the title, the applet's name, and a line per port: the
    /// pictogram of its signal, its name, then where it goes or where it
    /// comes from; under one that reads the clock, its ratio.
    pub fn render(&self, frame: &mut FrameBuffer, host: &AppHost) {
        frame.clear();
        let app = host.focused();
        let mut title = TextBuf::<24>::new();
        let _ = core::fmt::Write::write_fmt(&mut title, format_args!("ROUTE {}", app.name()));
        draw_title(frame, title.as_str());

        let selected = self.selected(host);
        let len = Self::lines(host).count();
        let picked = Self::lines(host)
            .position(|row| row == selected)
            .unwrap_or(0);
        let first = Self::first_visible(picked, len);
        let rows = i32::try_from(VISIBLE).unwrap_or(1);
        if len > VISIBLE {
            scroll_window(
                frame,
                0,
                FIRST_ROW * ROW_HEIGHT,
                SCROLL_WIDTH,
                rows * ROW_HEIGHT,
                first,
                VISIBLE,
                len,
            );
        } else {
            let shown = i32::try_from(len.max(1)).unwrap_or(1);
            scroll_track(
                frame,
                0,
                FIRST_ROW * ROW_HEIGHT,
                SCROLL_WIDTH,
                shown * ROW_HEIGHT,
            );
        }
        // The arrows and the jacks in two columns right of the longest
        // name, so that every row reads the same way whatever the names.
        let longest = app
            .output_ports()
            .iter()
            .map(Port::name)
            .chain(app.input_ports().iter().map(|port| port.name))
            // Counted before there is one, so that the columns stay put as a
            // trigger input is turned past the clock.
            .chain(
                app.input_ports()
                    .iter()
                    .any(|port| port.kind == InputKind::Trigger)
                    .then_some(RATIO_NAME),
            )
            .map(|name| FONT_5X8.width_of(name))
            .max()
            .unwrap_or(0);
        let arrow_column = TEXT_INSET + longest + COLUMN_GAP;
        let jack_column = arrow_column + ARROW_WIDTH + COLUMN_GAP;
        let shown = Self::lines(host).skip(first).take(VISIBLE);
        for (slot, row) in (FIRST_ROW..).zip(shown) {
            let top = slot * ROW_HEIGHT;
            let (style, ink) = if row == selected {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
                (TextStyle::dark(&FONT_5X8), Ink::Dark)
            } else {
                (TextStyle::lit(&FONT_5X8), Ink::Lit)
            };
            if let Some(pictogram) = Self::pictogram(host, row) {
                pictogram.draw(
                    frame,
                    Point::new(PICTOGRAM_INSET, top + BASELINE - pictogram.height()),
                    ink,
                );
            }
            let (name, arrow, value) = Self::texts(host, row);
            let name_style = style.proportional();
            text::draw(frame, name, Point::new(TEXT_INSET, top), name_style);
            text::draw(frame, arrow, Point::new(arrow_column, top), style);
            text::draw(frame, value.as_str(), Point::new(jack_column, top), style);
        }
    }
}

impl Default for RoutingPage {
    fn default() -> Self {
        Self::new()
    }
}

/// How the clock is named, its ratio after it.
const CLOCK_NAME: &str = "CLK";

/// The name of the line under a row that reads the clock, as on a cell's
/// page ([`crate::shared::cell::CellLine::Ratio`]).
const RATIO_NAME: &str = crate::shared::cell::CellLine::Ratio.label();

/// The most an input can read: nothing, the four jacks of its kind, the
/// clock and its reset, every lane of every instance, and every cell.
const MAX_CHOICES: usize = 1 + CV_CHANNELS + 2 + MAX_INSTANCES * CV_CHANNELS + CELLS;

/// What an input can read, in the order the right encoder turns them.
pub(crate) struct Choices {
    list: [InputSource; MAX_CHOICES],
    count: usize,
}

impl Choices {
    /// What an input port of `kind`, or the setting of a cell that reads as one
    /// does, can read: `OFF` first, as an output's (a
    /// quick turn down frees every jack), the four jacks of its kind, the
    /// clock and its reset for a trigger, the cells that give a level, then
    /// the ports the instances offer, its own included, slot by slot
    /// (journal/D-048), and last the first free cell, to be made from there.
    pub(crate) fn for_port(host: &AppHost, kind: InputKind) -> Self {
        Self::of(host, kind == InputKind::Trigger)
    }

    /// What the clock itself can follow, or be reset by: a trigger input's
    /// choices but its own pulses.
    pub(crate) fn for_clock(host: &AppHost) -> Self {
        Self::of(host, false)
    }

    /// `OFF`, the jacks, the clock and its reset if `clock`, the cells in
    /// use, the ports, the first free cell.
    fn of(host: &AppHost, clock: bool) -> Self {
        let mut choices = Self {
            list: [InputSource::Off; MAX_CHOICES],
            count: 1,
        };
        for jack in (0..CV_CHANNELS).filter_map(InputSource::jack) {
            choices.offer(jack);
        }
        if clock {
            choices.offer(InputSource::Clock(Ratio::ONE));
            choices.offer(InputSource::ClockReset);
        }
        let bus = host.bus();
        for cell in bus.cells_in_use(false) {
            choices.offer(InputSource::Global(cell));
        }
        for source in bus.sources() {
            if let Source::Lane { slot, port } = source {
                choices.offer(InputSource::Lane { slot, port });
            }
        }
        if let Some(cell) = bus.free_cell() {
            choices.offer(InputSource::Global(cell));
        }
        choices
    }

    /// Adds `choice` after the others.
    const fn offer(&mut self, choice: InputSource) {
        if self.count < MAX_CHOICES {
            self.list[self.count] = choice;
            self.count += 1;
        }
    }

    /// The choice `steps` after `current`, stopping at the ends; from the
    /// first for one that is no longer among them. The clock keeps its
    /// place whatever its ratio.
    pub(crate) fn stepped(&self, current: Option<InputSource>, steps: i32) -> InputSource {
        let current = match current {
            Some(InputSource::Clock(_)) => Some(InputSource::Clock(Ratio::ONE)),
            other => other,
        };
        let choices = &self.list[..self.count];
        let at = choices
            .iter()
            .position(|&choice| Some(choice) == current)
            .unwrap_or(0);
        choices[Walk::stopping(choices.len()).moved(at, steps)]
    }

    /// The same, the clock at `ratio`, the one it was last read at: an encoder
    /// that passes over it and comes back finds it as it was.
    pub(crate) fn stepped_at(
        &self,
        current: Option<InputSource>,
        steps: i32,
        ratio: &mut Ratio,
    ) -> InputSource {
        if let Some(InputSource::Clock(read)) = current {
            *ratio = read;
        }
        match self.stepped(current, steps) {
            InputSource::Clock(_) => InputSource::Clock(*ratio),
            next => next,
        }
    }
}

/// What `port`, routed nowhere, shows: what it reads then (revision of
/// 2026-12-04 of journal/D-046), `OFF` when that is nothing, `OPEN` when it
/// reads high, `=GATE` when it follows port `GATE`'s source.
fn rest_text(ports: &[InputPort], port: &InputPort) -> TextBuf<16> {
    if port.kind == InputKind::Cv {
        return text_of("OFF");
    }
    match port.rest {
        Rest::Low => text_of("OFF"),
        Rest::High => text_of("OPEN"),
        Rest::Follows(lane) => {
            let mut out = TextBuf::<16>::new();
            let name = ports
                .iter()
                .find(|other| other.kind == InputKind::Trigger && other.lane == usize::from(lane))
                .map_or("--", |other| other.name);
            let _ = write!(out, "={name}");
            out
        }
    }
}

/// What an input of `kind` reading `source` shows: its jack (`TR2`), the
/// slot and name of the port it reads (`1:BRST`, journal/D-048), the clock
/// and its ratio (`CLKx4`), `RST`, a cell and what it does (`G1:ENV`), or
/// `OFF`.
pub(crate) fn source_text(
    host: &AppHost,
    kind: InputKind,
    source: Option<InputSource>,
) -> TextBuf<16> {
    let mut out = TextBuf::<16>::new();
    let names = match kind {
        InputKind::Cv => &CV_INPUTS,
        InputKind::Trigger => &TRIGGER_INPUTS,
    };
    match source {
        Some(InputSource::Jack(jack)) => {
            return text_of(names.get(usize::from(jack)).copied().unwrap_or("--"));
        }
        Some(InputSource::Lane { slot, port }) => {
            let name = host
                .bus()
                .port(usize::from(slot), usize::from(port))
                .map(|port| port.name());
            Source::Lane { slot, port }.write_name(&mut out, name);
        }
        Some(InputSource::Off) => return text_of("OFF"),
        Some(InputSource::Clock(ratio)) => {
            let _ = write!(out, "{CLOCK_NAME}{ratio}");
        }
        Some(InputSource::ClockReset) => return text_of("RST"),
        Some(InputSource::Global(cell)) => {
            let kind = host.cells().settings(cell).kind;
            let _ = write!(out, "{cell}:{}", kind.offer());
        }
        None => return text_of("--"),
    }
    out
}

/// `text`, in a buffer of a row's width.
fn text_of(text: &str) -> TextBuf<16> {
    let mut out = TextBuf::<16>::new();
    let _ = out.write_str(text);
    out
}

#[cfg(test)]
mod tests {
    use super::{RouteRow, RoutingPage};
    use crate::apps::{AppHost, AppId};
    use crate::audio::Route;
    use crate::framebuffer::FrameBuffer;
    use crate::platform::CvChannel;
    use crate::shared::cell::CellId;

    fn supersaw_and_ratchet() -> AppHost {
        let mut host = AppHost::new();
        host.select(AppId::Supersaw);
        host.select_at(1, AppId::Ratchet);
        host
    }

    #[test]
    fn the_rows_are_the_outputs_then_the_inputs() {
        let mut host = supersaw_and_ratchet();
        let mut page = RoutingPage::new();
        assert_eq!(page.selected(&host), RouteRow::Output(0));
        page.update([2, 0], &mut host);
        assert_eq!(page.selected(&host), RouteRow::Output(2), "SUB");
        host.set_focus(1);
        page.open();
        page.update([-1, 0], &mut host);
        assert_eq!(page.selected(&host), RouteRow::Input(0), "RATCHET's CLOCK");
    }

    #[test]
    fn an_output_steps_past_the_jacks_others_hold() {
        let mut host = supersaw_and_ratchet();
        let mut page = RoutingPage::new();
        // SUB on C: one step down skips B and A, SUPERSAW's own, to OFF;
        // one more stays there; one up skips them again, back to C.
        page.update([2, -1], &mut host);
        assert_eq!(host.route().output(2), None, "C -> OFF");
        page.update([0, -1], &mut host);
        assert_eq!(host.route().output(2), None, "OFF is the end");
        page.update([0, 1], &mut host);
        assert_eq!(host.route().output(2), Some(CvChannel::Three), "OFF -> C");
        // Up again: D is RATCHET's, so C is the last free.
        page.update([0, 3], &mut host);
        assert_eq!(
            host.route().output(2),
            Some(CvChannel::Three),
            "C, the last free"
        );
        // Down again: SUB back to OFF, which frees C.
        page.update([0, -1], &mut host);
        assert_eq!(host.route().output(2), None);
        // RATCHET's B, on nothing (SUPERSAW held A to C, its A took D): a
        // step up from OFF skips A and B, SUPERSAW's, to C, now free.
        host.set_focus(1);
        page.open();
        page.update([1, 1], &mut host);
        assert_eq!(
            host.route().output(1),
            Some(CvChannel::Three),
            "OFF -> A, B taken: C"
        );
        assert_ne!(host.route(), Route::OFF);
    }

    #[test]
    fn a_quick_turn_down_lands_on_off() {
        let mut host = AppHost::new();
        host.select(AppId::Supersaw);
        let mut page = RoutingPage::new();
        assert_eq!(host.route().output(0), Some(CvChannel::One), "A on A");
        page.update([0, -20], &mut host);
        assert_eq!(host.route().output(0), None, "past every jack: OFF");
        page.update([0, 20], &mut host);
        assert_eq!(
            host.route().output(0),
            Some(CvChannel::Four),
            "back up: the last free jack"
        );
    }

    #[test]
    fn an_input_routed_nowhere_says_what_it_reads_then() {
        use crate::apps::{InputKind, InputPort, InputSource, Rest};
        let ports = [
            InputPort::new("GATE", InputKind::Trigger, 0).resting(Rest::High),
            InputPort::new("STRIKE", InputKind::Trigger, 3)
                .reading(InputSource::Off)
                .resting(Rest::Follows(0)),
            InputPort::new("RESET", InputKind::Trigger, 1),
            InputPort::new("IN", InputKind::Cv, 0).resting(Rest::High),
        ];
        for (port, expected) in ports.iter().zip(["OPEN", "=GATE", "OFF", "OFF"]) {
            assert_eq!(super::rest_text(&ports, port).as_str(), expected);
        }
    }

    #[test]
    fn an_input_steps_through_off_and_the_jacks_of_its_kind() {
        let mut host = supersaw_and_ratchet();
        host.set_focus(1);
        let mut page = RoutingPage::new();
        page.update([2, 1], &mut host);
        assert_eq!(page.selected(&host), RouteRow::Input(0));
        let inputs = host.inputs_at(1).unwrap();
        assert_eq!(
            inputs.jack(crate::apps::InputKind::Trigger, 0),
            Some(1),
            "TR2"
        );
        page.update([0, -1], &mut host);
        let inputs = host.inputs_at(1).unwrap();
        assert_eq!(
            inputs.jack(crate::apps::InputKind::Trigger, 0),
            Some(0),
            "TR1"
        );
        page.update([0, -5], &mut host);
        let inputs = host.inputs_at(1).unwrap();
        assert_eq!(
            inputs.source(crate::apps::InputKind::Trigger, 0),
            Some(crate::apps::InputSource::Off),
            "OFF, the first: no wrapping round"
        );
        page.update([0, 4], &mut host);
        let inputs = host.inputs_at(1).unwrap();
        assert_eq!(
            inputs.jack(crate::apps::InputKind::Trigger, 0),
            Some(3),
            "TR4"
        );
        // Past the jacks, RATCHET's own two ports: SUPERSAW's carry sound.
        page.update([0, 9], &mut host);
        let inputs = host.inputs_at(1).unwrap();
        assert_eq!(
            inputs.source(crate::apps::InputKind::Trigger, 0),
            Some(crate::apps::InputSource::Global(CellId::ALL[0])),
            "a free cell, the last"
        );
        page.update([0, -1], &mut host);
        let inputs = host.inputs_at(1).unwrap();
        assert_eq!(
            inputs.source(crate::apps::InputKind::Trigger, 0),
            crate::apps::InputSource::lane(1, 1),
            "its own BRST"
        );
    }

    #[test]
    fn each_row_shows_the_signal_of_its_port() {
        use crate::gfx::pictogram::Pictogram;
        let mut host = AppHost::new();
        host.select(AppId::Entropic);
        let rows = [
            (RouteRow::Output(0), Pictogram::AUDIO, "OUT"),
            (RouteRow::Output(1), Pictogram::CV, "RAND"),
            (RouteRow::Input(0), Pictogram::TRIGGER, "TRIG"),
        ];
        for (row, pictogram, name) in rows {
            assert_eq!(
                RoutingPage::pictogram(&host, row),
                Some(pictogram),
                "{name}"
            );
        }
    }

    #[test]
    fn the_page_draws_a_row_per_port() {
        let host = supersaw_and_ratchet();
        let mut frame = FrameBuffer::new();
        RoutingPage::new().render(&mut frame, &host);
        assert!(frame.lit_pixels() > 0);
    }
}
