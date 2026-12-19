//! The page `SHARED PARAMETERS` (journal/D-new-shared-sources): the shared
//! sources, a line each, and the settings of one at a time.
//!
//! Opened on its list from the global page, or straight on the settings of
//! the source an input reads, from wherever that source is named: a row of
//! the routing page ([`crate::routing`]), the submenu of an assignment
//! ([`crate::modulation::editor`]), or a source that reads another. The left
//! encoder's switch closes what the right one's opened and goes back to the
//! very place it was opened from (journal/D-new-encoder-switches).
//!
//! Like the menu, a screen of the engine that owns the display without
//! owning the outputs: every applet keeps running behind it. The left
//! encoder picks a line, the right one turns its value.

use core::fmt::Write as _;

use super::SharedId;
use super::cell::{CellId, CellLine};
use super::clock::{ClockSettings, MAX_BPM, MIN_BPM, PulsesPerBeat, Ratio};
use crate::acceleration::Turn;
use crate::apps::param::{ParamSpec, Unit};
use crate::apps::{AppHost, InputKind, InputSnapshot, InputSource};
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, ROWS, WIDTH_I32};
use crate::gfx::controls::{
    LIST_LEFT, SCROLL_WIDTH, draw_title, row_highlight, scroll_track, scroll_window,
};
use crate::gfx::{Ink, Point, fill_rect};
use crate::modulation::write_volts;
use crate::platform::Button;
use crate::routing::{Choices, source_text};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// Title of the list, at the left of the top row.
const TITLE: &str = "SHARED PARAMETERS";

/// Rows of a list under the title.
const VISIBLE: usize = (ROWS - 1) as usize;

/// Where a line's name starts, right of the scroll track.
const TEXT_INSET: i32 = LIST_LEFT + 2;

/// Where a setting's value starts, right of the longest name.
const VALUE_COLUMN: i32 = 52;

/// Where what a source is starts on its line of the list, right of its name.
const KIND_COLUMN: i32 = 30;

/// The side of the square that beats with the clock, in its page's title.
const BEAT_SIDE: i32 = 5;

/// The clock's tempo, as the right encoder turns it.
const BPM: ParamSpec = ParamSpec::number("BPM", (MIN_BPM as i32, MAX_BPM as i32), 1, 0, Unit::Bpm);

/// One line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedLine {
    /// A shared source.
    Source(SharedId),
    /// Closes the page, back to the global one.
    Exit,
}

impl SharedLine {
    /// How many there are.
    pub const COUNT: usize = SharedId::COUNT + 1;

    /// The one at `index`, in screen order: the sources, then `EXIT`.
    #[must_use]
    pub fn at(index: usize) -> Self {
        SharedId::new(index).map_or(Self::Exit, Self::Source)
    }
}

/// One setting of the clock, in screen order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockLine {
    /// What it follows, `INT` for itself.
    Source,
    /// Its tempo when internal.
    Bpm,
    /// How many pulses of an external clock make a beat.
    Ppb,
    /// Whether it runs.
    Run,
    /// What starts it again from its first beat.
    Reset,
}

impl ClockLine {
    /// Every setting, in screen order.
    pub const ALL: [Self; 5] = [Self::Source, Self::Bpm, Self::Ppb, Self::Run, Self::Reset];

    /// Its name on the page.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Source => "SOURCE",
            Self::Bpm => "BPM",
            Self::Ppb => "PPB",
            Self::Run => "RUN",
            Self::Reset => "RESET",
        }
    }

    /// Whether it does anything with `settings`: a tempo is the internal
    /// clock's, a count of pulses the external one's.
    fn is_live(self, settings: &ClockSettings) -> bool {
        match self {
            Self::Bpm => !settings.is_external(),
            Self::Ppb => settings.is_external(),
            Self::Source | Self::Run | Self::Reset => true,
        }
    }
}

/// Where the page was opened from, for the left switch to go back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The global page.
    Global,
    /// The routing page, on the row that reads the source shown.
    Routing,
    /// The applet with the focus, the submenu of an assignment that reads the
    /// cell shown still open on it.
    Submenu,
}

/// The settings of a source, opened, and the one picked on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    source: SharedId,
    line: u8,
}

/// The page `SHARED PARAMETERS`.
#[derive(Debug, Clone, Copy)]
pub struct SharedPage {
    /// The line picked on the list.
    line: usize,
    /// The sources opened one from another, the last the one shown: each once,
    /// so that they always fit.
    path: [Place; SharedId::COUNT],
    /// How many of them are, none for the list.
    depth: usize,
    /// The ratio the setting picked last read the clock at, for it to come
    /// back to when the right encoder passes over the clock.
    ratio: Ratio,
    origin: Origin,
}

impl SharedPage {
    /// The list, its first line picked, opened from the global page.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            line: 0,
            path: [Place {
                source: SharedId::Clock,
                line: 0,
            }; SharedId::COUNT],
            depth: 0,
            ratio: Ratio::ONE,
            origin: Origin::Global,
        }
    }

    /// Opens on the list, from the global page.
    pub const fn open(&mut self) {
        *self = Self::new();
    }

    /// Opens on the settings of `source`, from `origin`.
    pub fn open_on(&mut self, source: SharedId, origin: Origin) {
        *self = Self {
            origin,
            ..Self::new()
        };
        self.enter(source);
    }

    /// Shows the settings of `source`, over those shown. One they were opened
    /// from comes back as it was left rather than again.
    fn enter(&mut self, source: SharedId) {
        self.ratio = Ratio::ONE;
        let opened = self.path[..self.depth]
            .iter()
            .position(|place| place.source == source);
        if let Some(at) = opened {
            self.depth = at + 1;
        } else if let Some(place) = self.path.get_mut(self.depth) {
            *place = Place { source, line: 0 };
            self.depth += 1;
        }
    }

    /// Where the settings shown are, `None` for the list.
    fn place(&self) -> Option<Place> {
        self.path[..self.depth].last().copied()
    }

    /// The source whose settings are shown, `None` for the list.
    #[must_use]
    pub fn shown(&self) -> Option<SharedId> {
        self.place().map(|place| place.source)
    }

    /// The line picked on the list.
    #[must_use]
    pub fn line(&self) -> SharedLine {
        SharedLine::at(self.line)
    }

    /// The name of the setting picked on the page of the source shown.
    #[must_use]
    pub fn setting(&self, host: &AppHost) -> Option<&'static str> {
        let place = self.place()?;
        Some(Setting::of(host, place).label())
    }

    /// Feeds one tick of panel input: where to go back to once the page is
    /// closed.
    pub fn update(&mut self, input: &InputSnapshot, host: &mut AppHost) -> Option<Origin> {
        match self.place() {
            None => self.update_list(input, host),
            Some(place) => self.update_settings(place, input, host),
        }
    }

    /// The list: the left encoder picks a line, its switch closes the page;
    /// the right one turns the line's main value, its switch opens the line.
    fn update_list(&mut self, input: &InputSnapshot, host: &mut AppHost) -> Option<Origin> {
        if input.buttons.pressed(Button::LeftEncoder) {
            return Some(self.origin);
        }
        // One list scrolling on one screen: round, `EXIT` a detent back from
        // the first line (journal/D-069).
        self.line =
            Walk::round(SharedLine::COUNT).moved(self.line, i32::from(input.controls.delta(0)));
        let opens = input.buttons.pressed(Button::RightEncoder);
        let SharedLine::Source(source) = self.line() else {
            return opens.then_some(self.origin);
        };
        let turn = input.turn(1);
        if !turn.is_still()
            && let Some(setting) = Setting::main(host, source)
        {
            setting.turn(host, turn, &mut self.ratio);
        }
        if opens {
            self.enter(source);
        }
        None
    }

    /// The settings of a source, `place` the one picked: the left encoder
    /// picks another, its switch goes back to where the page was opened from,
    /// the right one turns it, its switch opens the source it reads.
    fn update_settings(
        &mut self,
        place: Place,
        input: &InputSnapshot,
        host: &mut AppHost,
    ) -> Option<Origin> {
        if input.buttons.pressed(Button::LeftEncoder) {
            self.depth -= 1;
            self.ratio = Ratio::ONE;
            let closed = self.depth == 0 && self.origin != Origin::Global;
            return closed.then_some(self.origin);
        }
        // Round, whether or not they scroll (journal/D-069).
        let lines = Setting::count(host, place.source);
        let steps = i32::from(input.controls.delta(0));
        if steps != 0 {
            self.ratio = Ratio::ONE;
        }
        let picked = Walk::round(lines).moved(usize::from(place.line), steps);
        let place = Place {
            line: u8::try_from(picked).unwrap_or(0),
            ..place
        };
        self.path[self.depth - 1] = place;
        let setting = Setting::of(host, place);
        let turn = input.turn(1);
        if !turn.is_still() {
            setting.turn(host, turn, &mut self.ratio);
        }
        if input.buttons.pressed(Button::RightEncoder)
            && let Some(read) = setting.source(host).and_then(SharedId::of)
        {
            self.enter(read);
        }
        None
    }

    /// Draws the list, or the settings of the source shown.
    pub fn render(&self, frame: &mut FrameBuffer, host: &AppHost) {
        frame.clear();
        match self.place() {
            None => self.render_list(frame, host),
            Some(place) => Self::render_settings(place, frame, host),
        }
    }

    /// Draws the title and a line per source: its name, what it is, its main
    /// value.
    fn render_list(&self, frame: &mut FrameBuffer, host: &AppHost) {
        draw_title(frame, TITLE);
        for (top, index) in rows(frame, self.line, SharedLine::COUNT) {
            let style = row_style(frame, top, index == self.line);
            let at = Point::new(TEXT_INSET, top);
            let SharedLine::Source(source) = SharedLine::at(index) else {
                text::draw(frame, "EXIT", at, style.proportional());
                continue;
            };
            text::draw(frame, source.name(), at, style);
            let mut kind = TextBuf::<16>::new();
            match source {
                SharedId::Clock => clock_source(host, &mut kind),
                SharedId::Cell(cell) => {
                    let _ = kind.write_str(host.cells().settings(cell).kind.name());
                }
            }
            text::draw(frame, kind.as_str(), Point::new(KIND_COLUMN, top), style);
            let value = match source {
                SharedId::Clock => tempo(host),
                SharedId::Cell(_) => {
                    Setting::main(host, source).map_or_default(|setting| setting.value(host))
                }
            };
            text::draw(
                frame,
                value.as_str(),
                Point::new(WIDTH_I32 - 2, top),
                style.aligned(Alignment::Right),
            );
        }
    }

    /// Draws the settings of a source, `place` the one picked, under its name
    /// and what it gives now.
    fn render_settings(place: Place, frame: &mut FrameBuffer, host: &AppHost) {
        draw_title(frame, place.source.name());
        let now = match place.source {
            SharedId::Clock => tempo(host),
            SharedId::Cell(cell) => cell_now(host, cell),
        };
        let right = WIDTH_I32 - 1;
        text::draw(
            frame,
            now.as_str(),
            Point::new(right, 0),
            TextStyle::lit(&FONT_5X8).aligned(Alignment::Right),
        );
        // A square that beats with the clock.
        if place.source == SharedId::Clock && host.clock().is_on_beat() {
            let left = right - FONT_5X8.width_of(now.as_str()) - 2 * BEAT_SIDE;
            fill_rect(frame, left, 1, BEAT_SIDE, BEAT_SIDE, Ink::Lit);
        }
        let picked = usize::from(place.line);
        for (top, index) in rows(frame, picked, Setting::count(host, place.source)) {
            let style = row_style(frame, top, index == picked);
            let setting = Setting::of(
                host,
                Place {
                    line: u8::try_from(index).unwrap_or(0),
                    ..place
                },
            );
            text::draw(
                frame,
                setting.label(),
                Point::new(TEXT_INSET, top),
                style.proportional(),
            );
            text::draw(
                frame,
                setting.value(host).as_str(),
                Point::new(VALUE_COLUMN, top),
                style,
            );
        }
    }
}

impl Default for SharedPage {
    fn default() -> Self {
        Self::new()
    }
}

/// One setting of a shared source.
#[derive(Debug, Clone, Copy)]
enum Setting {
    Clock(ClockLine),
    Cell(CellId, CellLine),
}

impl Setting {
    /// How many `source` has now.
    fn count(host: &AppHost, source: SharedId) -> usize {
        match source {
            SharedId::Clock => ClockLine::ALL.len(),
            SharedId::Cell(cell) => host.cells().settings(cell).lines().len(),
        }
    }

    /// The one picked at `place`, the first past the last.
    fn of(host: &AppHost, place: Place) -> Self {
        let line = usize::from(place.line);
        match place.source {
            SharedId::Clock => Self::Clock(
                ClockLine::ALL
                    .get(line)
                    .copied()
                    .unwrap_or(ClockLine::Source),
            ),
            SharedId::Cell(cell) => {
                let lines = host.cells().settings(cell).lines();
                Self::Cell(cell, lines.get(line).copied().unwrap_or(CellLine::Kind))
            }
        }
    }

    /// The main one of `source`, `None` for a free cell.
    fn main(host: &AppHost, source: SharedId) -> Option<Self> {
        match source {
            SharedId::Clock => Some(Self::Clock(ClockLine::Bpm)),
            SharedId::Cell(cell) => {
                let line = host.cells().settings(cell).main_line()?;
                Some(Self::Cell(cell, line))
            }
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Clock(line) => line.label(),
            Self::Cell(_, line) => line.label(),
        }
    }

    /// What it reads, if it reads a source.
    fn source(self, host: &AppHost) -> Option<InputSource> {
        match self {
            Self::Clock(line) => {
                let settings = host.clock().settings();
                match line {
                    ClockLine::Source => Some(settings.source),
                    ClockLine::Reset => Some(settings.reset),
                    ClockLine::Bpm | ClockLine::Ppb | ClockLine::Run => None,
                }
            }
            Self::Cell(cell, line) => host.cells().settings(cell).source(line),
        }
    }

    /// Its value as the page shows it.
    fn value(self, host: &AppHost) -> TextBuf<16> {
        let mut out = TextBuf::new();
        match self {
            Self::Clock(line) => clock_value(host, line, &mut out),
            Self::Cell(cell, line) => {
                let settings = host.cells().settings(cell);
                if let Some(source) = settings.source(line) {
                    return source_text(host, line.reads(), Some(source));
                }
                settings.write(line, &mut out);
            }
        }
        out
    }

    /// Turns it by `turn`, `ratio` as [`Choices::stepped_at`] keeps it.
    fn turn(self, host: &mut AppHost, turn: Turn, ratio: &mut Ratio) {
        match self {
            Self::Clock(line) => turn_clock(host, line, turn),
            Self::Cell(cell, line) => {
                let mut settings = *host.cells().settings(cell);
                if let Some(source) = settings.source(line) {
                    let choices = Choices::for_port(host, line.reads());
                    let next = choices.stepped_at(Some(source), turn.detents(), ratio);
                    settings.plug(line, next);
                } else {
                    settings.turn(line, turn);
                }
                // What the list above offers, the cell takes.
                let _ = host.set_cell(cell, settings);
            }
        }
    }
}

/// Draws the scroll bar of `lines` lines, `picked` the one picked, its track
/// alone if they all show, and gives the top and the index of each in view.
fn rows(
    frame: &mut FrameBuffer,
    picked: usize,
    lines: usize,
) -> impl Iterator<Item = (i32, usize)> + use<> {
    let shown = lines.min(VISIBLE);
    let first = picked.saturating_sub(VISIBLE - 1).min(lines - shown);
    let height = i32::try_from(shown).unwrap_or(1) * ROW_HEIGHT;
    if lines > shown {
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
        scroll_track(frame, 0, ROW_HEIGHT, SCROLL_WIDTH, height);
    }
    (1..).map(|row| row * ROW_HEIGHT).zip(first..first + shown)
}

/// The style of a line at `top`, its band drawn in inverse video if `picked`.
fn row_style(frame: &mut FrameBuffer, top: i32, picked: bool) -> TextStyle {
    if picked {
        row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
        TextStyle::dark(&FONT_5X8)
    } else {
        TextStyle::lit(&FONT_5X8)
    }
}

/// Turns setting `line` of the clock of `host`; one that does nothing with
/// the others as they are stays as it is.
fn turn_clock(host: &mut AppHost, line: ClockLine, turn: Turn) {
    let mut settings = *host.clock().settings();
    if !line.is_live(&settings) {
        return;
    }
    let detents = turn.detents();
    match line {
        ClockLine::Source => {
            settings.source = Choices::for_clock(host).stepped(Some(settings.source), detents);
        }
        ClockLine::Reset => {
            settings.reset = Choices::for_clock(host).stepped(Some(settings.reset), detents);
        }
        ClockLine::Bpm => {
            let turned = BPM.turned(i32::from(settings.bpm), turn);
            settings.bpm = u16::try_from(turned).unwrap_or(settings.bpm);
        }
        ClockLine::Ppb => {
            let at = PulsesPerBeat::ALL
                .iter()
                .position(|&ppb| ppb == settings.ppb)
                .unwrap_or(0);
            let walk = Walk::stopping(PulsesPerBeat::ALL.len());
            settings.ppb = PulsesPerBeat::ALL[walk.moved(at, detents)];
        }
        ClockLine::Run => settings.run = detents > 0,
    }
    // What the lists above offer, the clock takes.
    let _ = host.set_clock(settings);
}

/// Writes what the clock of `host` follows: `INT`, `TR1`, `1:BURST`.
fn clock_source(host: &AppHost, out: &mut TextBuf<16>) {
    let source = host.clock().settings().source;
    let _ = if source == InputSource::Off {
        out.write_str("INT")
    } else {
        out.write_str(source_text(host, InputKind::Trigger, Some(source)).as_str())
    };
}

/// The tempo of the clock of `host`: `120`, `--` until an external clock has
/// told it, `OFF` while it does not run.
fn tempo(host: &AppHost) -> TextBuf<16> {
    let mut out = TextBuf::new();
    let clock = host.clock();
    let _ = match clock.bpm() {
        _ if !clock.settings().run => out.write_str("OFF"),
        Some(bpm) => write!(out, "{bpm}"),
        None => out.write_str("--"),
    };
    out
}

/// What `cell` gives now: its number, or its level in volts; nothing for a
/// free one.
fn cell_now(host: &AppHost, cell: CellId) -> TextBuf<16> {
    let mut out = TextBuf::new();
    let reading = host.cells().reading(cell);
    if let Some(number) = reading.number() {
        let _ = write!(out, "{number}");
    } else if reading.is_level() {
        write_volts(&mut out, reading.level(), 2);
        let _ = out.write_str("V");
    }
    out
}

/// Writes the value of setting `line` of the clock of `host`, `-` for one
/// that does nothing now.
fn clock_value(host: &AppHost, line: ClockLine, out: &mut TextBuf<16>) {
    let settings = host.clock().settings();
    let _ = match line {
        _ if !line.is_live(settings) => out.write_str("-"),
        ClockLine::Source => {
            clock_source(host, out);
            Ok(())
        }
        ClockLine::Bpm => write!(out, "{}", settings.bpm),
        ClockLine::Ppb => write!(out, "{}", settings.ppb.get()),
        ClockLine::Run => out.write_str(if settings.run { "ON" } else { "OFF" }),
        ClockLine::Reset => {
            out.write_str(source_text(host, InputKind::Trigger, Some(settings.reset)).as_str())
        }
    };
}
