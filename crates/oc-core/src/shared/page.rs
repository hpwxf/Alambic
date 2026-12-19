//! The page `SHARED` (journal/D-new-shared-sources): the shared sources, a
//! line each, and the settings of one at a time.
//!
//! Opened on its list from the global page, or straight on the settings of
//! the source an input reads, from wherever that source is named
//! ([`crate::routing`]): the right encoder's switch closes what the left
//! one's opened and goes back to the very place it was opened from.
//!
//! Like the menu, a screen of the engine that owns the display without
//! owning the outputs: every applet keeps running behind it. The left
//! encoder picks a line, the right one turns its value.

use core::fmt::Write as _;

use super::SharedId;
use super::clock::{ClockSettings, MAX_BPM, MIN_BPM, PulsesPerBeat};
use crate::acceleration::Turn;
use crate::apps::param::{ParamSpec, Unit};
use crate::apps::{AppHost, InputKind, InputSnapshot, InputSource};
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, draw_title, row_highlight, scroll_track};
use crate::gfx::{Ink, Point, fill_rect};
use crate::platform::Button;
use crate::routing::{Choices, source_text};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// Title of the list, at the left of the top row.
const TITLE: &str = "SHARED";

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
    /// Every line, in screen order.
    pub const ALL: [Self; 2] = [Self::Source(SharedId::Clock), Self::Exit];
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

/// Where the page was opened from, for the right switch to go back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The global page.
    Global,
    /// The routing page, on the row that reads the source shown.
    Routing,
}

/// The page `SHARED`.
#[derive(Debug, Clone, Copy)]
pub struct SharedPage {
    /// The source whose settings are shown, `None` for the list.
    shown: Option<SharedId>,
    /// The line picked on the list.
    line: usize,
    /// The setting picked on a source's page.
    setting: usize,
    origin: Origin,
}

impl SharedPage {
    /// The list, its first line picked, opened from the global page.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            shown: None,
            line: 0,
            setting: 0,
            origin: Origin::Global,
        }
    }

    /// Opens on the list, from the global page.
    pub const fn open(&mut self) {
        *self = Self::new();
    }

    /// Opens on the settings of `source`, from `origin`.
    pub const fn open_on(&mut self, source: SharedId, origin: Origin) {
        *self = Self {
            shown: Some(source),
            line: 0,
            setting: 0,
            origin,
        };
    }

    /// The source whose settings are shown, `None` for the list.
    #[must_use]
    pub const fn shown(&self) -> Option<SharedId> {
        self.shown
    }

    /// The line picked on the list.
    #[must_use]
    pub const fn line(&self) -> SharedLine {
        SharedLine::ALL[self.line]
    }

    /// The setting picked on the clock's page.
    #[must_use]
    pub const fn clock_line(&self) -> ClockLine {
        ClockLine::ALL[self.setting]
    }

    /// Feeds one tick of panel input: where to go back to once the page is
    /// closed.
    pub fn update(&mut self, input: &InputSnapshot, host: &mut AppHost) -> Option<Origin> {
        match self.shown {
            None => self.update_list(input, host),
            Some(SharedId::Clock) => self.update_clock(input, host),
        }
    }

    /// The list: the left encoder picks a line, its switch opens it; the
    /// right one turns the line's main value, its switch closes the page.
    fn update_list(&mut self, input: &InputSnapshot, host: &mut AppHost) -> Option<Origin> {
        if input.buttons.pressed(Button::RightEncoder) {
            return Some(self.origin);
        }
        // On one screen: round, `EXIT` a detent back from the first line
        // (journal/D-069).
        self.line =
            Walk::round(SharedLine::ALL.len()).moved(self.line, i32::from(input.controls.delta(0)));
        match self.line() {
            SharedLine::Source(source) => {
                let turn = input.turn(1);
                if !turn.is_still() {
                    turn_clock(host, ClockLine::Bpm, turn);
                }
                if input.buttons.pressed(Button::LeftEncoder) {
                    self.shown = Some(source);
                    self.setting = 0;
                }
                None
            }
            SharedLine::Exit => input
                .buttons
                .pressed(Button::LeftEncoder)
                .then_some(self.origin),
        }
    }

    /// The clock's settings: the left encoder picks one, the right one turns
    /// it, its switch goes back to the list or to where the page was opened
    /// from.
    fn update_clock(&mut self, input: &InputSnapshot, host: &mut AppHost) -> Option<Origin> {
        if input.buttons.pressed(Button::RightEncoder) {
            self.shown = None;
            return (self.origin != Origin::Global).then_some(self.origin);
        }
        self.setting = Walk::round(ClockLine::ALL.len())
            .moved(self.setting, i32::from(input.controls.delta(0)));
        let turn = input.turn(1);
        if !turn.is_still() {
            turn_clock(host, self.clock_line(), turn);
        }
        None
    }

    /// Draws the list, or the settings of the source shown.
    pub fn render(&self, frame: &mut FrameBuffer, host: &AppHost) {
        frame.clear();
        match self.shown {
            None => self.render_list(frame, host),
            Some(SharedId::Clock) => self.render_clock(frame, host),
        }
    }

    /// Draws the title and a line per source: its name, what it is, its main
    /// value.
    fn render_list(&self, frame: &mut FrameBuffer, host: &AppHost) {
        draw_title(frame, TITLE);
        track(frame, SharedLine::ALL.len());
        for (row, (index, line)) in (1..).zip(SharedLine::ALL.into_iter().enumerate()) {
            let top = row * ROW_HEIGHT;
            let style = row_style(frame, top, index == self.line);
            let at = Point::new(TEXT_INSET, top);
            let SharedLine::Source(source) = line else {
                text::draw(frame, "EXIT", at, style.proportional());
                continue;
            };
            text::draw(frame, source.name(), at, style);
            let mut kind = TextBuf::<16>::new();
            clock_source(host, &mut kind);
            text::draw(frame, kind.as_str(), Point::new(KIND_COLUMN, top), style);
            text::draw(
                frame,
                tempo(host).as_str(),
                Point::new(WIDTH_I32 - 2, top),
                style.aligned(Alignment::Right),
            );
        }
    }

    /// Draws the clock's settings under its tempo, a square beating with it.
    fn render_clock(&self, frame: &mut FrameBuffer, host: &AppHost) {
        draw_title(frame, SharedId::Clock.name());
        let clock = host.clock();
        let tempo = tempo(host);
        let right = WIDTH_I32 - 1;
        text::draw(
            frame,
            tempo.as_str(),
            Point::new(right, 0),
            TextStyle::lit(&FONT_5X8).aligned(Alignment::Right),
        );
        if clock.is_on_beat() {
            let left = right - FONT_5X8.width_of(tempo.as_str()) - 2 * BEAT_SIDE;
            fill_rect(frame, left, 1, BEAT_SIDE, BEAT_SIDE, Ink::Lit);
        }
        track(frame, ClockLine::ALL.len());
        for (row, (index, line)) in (1..).zip(ClockLine::ALL.into_iter().enumerate()) {
            let top = row * ROW_HEIGHT;
            let style = row_style(frame, top, index == self.setting);
            text::draw(
                frame,
                line.label(),
                Point::new(TEXT_INSET, top),
                style.proportional(),
            );
            let mut value = TextBuf::<16>::new();
            clock_value(host, line, &mut value);
            text::draw(frame, value.as_str(), Point::new(VALUE_COLUMN, top), style);
        }
    }
}

impl Default for SharedPage {
    fn default() -> Self {
        Self::new()
    }
}

/// Draws the track left of `lines` lines, all on the screen.
fn track(frame: &mut FrameBuffer, lines: usize) {
    let lines = i32::try_from(lines).unwrap_or(1);
    scroll_track(frame, 0, ROW_HEIGHT, SCROLL_WIDTH, lines * ROW_HEIGHT);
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
fn tempo(host: &AppHost) -> TextBuf<8> {
    let mut out = TextBuf::new();
    let clock = host.clock();
    let _ = match clock.bpm() {
        _ if !clock.settings().run => out.write_str("OFF"),
        Some(bpm) => write!(out, "{bpm}"),
        None => out.write_str("--"),
    };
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
