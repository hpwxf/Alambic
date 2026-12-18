//! The Recorder applet (journal/D-062): records up to two CVs or gates into
//! the arena, then plays them back, free or following `CLOCK`.
//!
//! `REC` high records, from its rising edge to its falling one; `PLAY` high
//! plays, low pauses; `RESET` takes the playback to the start of the range.
//! The `TRANSPORT` row does the same from the panel: the right encoder picks
//! `REC` or `PLAY`, its click starts or stops it. `VOICES` voices record
//! together (`IN1`, `IN2`), at `RATE`, each a level or a gate (`n KIND`);
//! `OVERWRITE` starts a new take, `APPEND` goes on after the last one's end.
//! The playback goes at `SPEED`, a ratio, or `CLOCK`'s tempo against the
//! one recorded times `RATIO`; `SAMPLE CLOCK` holds the levels from an edge
//! of `CLOCK` to the next; `LOOP` loops over the range, `ONCE` stops at its
//! end.
//!
//! Panel: the left encoder picks a setting, the right one changes it. The
//! left switch edits the range: the left encoder moves its start, the right
//! one its end, the right switch plays or stops, and the left switch
//! leaves. Under the settings, the shape of
//! the recording, the range marked and the playhead. How to use it:
//! `README.md` beside this file.
//!
//! The recording lives in the arena, which the host lends to one instance
//! only: another `RECORDER` reads `MEM BUSY`. Neither it nor the range goes
//! into a patch; the settings do.

pub mod take;

use core::fmt::Write as _;

use self::take::{
    COLUMNS, COLUMNS_U32, Kind, MAX_VOICES, Position, Rate, Rebuild, Take, add_to_overview,
    clear_overview, column, overview,
};
use crate::acceleration::Turn;
use crate::apps::common::steps::HIGH_MV;
use crate::apps::fresh::{self, Blank, Unstarted};
use crate::apps::param::{Kind as ParamKind, ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputKind, InputPort, InputSnapshot, Port, TickContext};
use crate::arena::Memory;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{self, Ink};
use crate::modulation::pool::{Assignments, AssignmentsMut};
use crate::platform::{Button, CV_CHANNELS, MilliVolts};
use crate::render_cache::RenderCache;
use crate::tempo::Tempo;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// A voice of kind [`Kind::Gate`] reads high from 1 V, as a trigger input
/// does on an internal port (journal/D-048).
pub const GATE_THRESHOLD_MV: MilliVolts = 1_000;

/// The level the overview spans, bottom to top of a voice's band.
const SPAN_MV: (MilliVolts, MilliVolts) = (-5_000, 5_000);

/// Settings shown per page, under the title bar and above the overview.
const PAGE_ROWS: usize = 4;

/// Pages of settings.
const PAGES: usize = FIELDS.len().div_ceil(PAGE_ROWS);

/// Top of the overview, a pixel under the last setting.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "two rows; `From` is not `const`"
)]
const OVERVIEW_TOP: i32 = (PAGE_ROWS as i32 + 1) * ROW_HEIGHT + 1;

/// Pixels between the title and the transport's symbol.
const SYMBOL_GAP: i32 = 3;

/// The width of `text` in the title's font.
fn text_width(text: &str) -> i32 {
    i32::try_from(text.len()).unwrap_or(0) * FONT_5X8.advance()
}

/// Right edge of the values.
const VALUE_RIGHT: i32 = WIDTH_I32 - 3;

/// The speed ratios, playback to recording: (multiplier, divisor).
pub const RATIOS: [(u32, u32); 11] = [
    (1, 4),
    (1, 3),
    (1, 2),
    (2, 3),
    (3, 4),
    (1, 1),
    (4, 3),
    (3, 2),
    (2, 1),
    (3, 1),
    (4, 1),
];

/// [`RATIOS`] as the screen writes them.
pub const RATIO_NAMES: [&str; RATIOS.len()] = [
    "/4", "/3", "/2", "X2/3", "X3/4", "X1", "X4/3", "X3/2", "X2", "X3", "X4",
];

/// `SPEED`'s values: `CLOCK`, then [`RATIOS`].
pub const SPEED_NAMES: [&str; RATIOS.len() + 1] = [
    "CLOCK", "/4", "/3", "/2", "X2/3", "X3/4", "X1", "X4/3", "X3/2", "X2", "X3", "X4",
];

/// The rank of `X1` in [`RATIOS`].
const UNITY: u8 = 5;

/// `MODE`'s values.
const MODE_NAMES: [&str; 2] = ["OVERWRITE", "APPEND"];

/// `SAMPLE`'s values.
const SAMPLE_NAMES: [&str; 2] = ["FREE", "CLOCK"];

/// `LOOP`'s values.
const LOOP_NAMES: [&str; 2] = ["LOOP", "ONCE"];

/// A voice's kind as the screen writes it.
const KIND_NAMES: [&str; 2] = ["CV", "GATE"];

/// What the panel sets, one field each: the index of each but `TRANSPORT`
/// is its parameter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// Whether a new recording starts afresh or goes on after the last.
    Mode,
    /// Voices recorded.
    Voices,
    /// Frames a second.
    Rate,
    /// The playback's speed: a ratio, or `CLOCK`.
    Speed,
    /// The ratio to `CLOCK`'s tempo, with `SPEED CLOCK`.
    Ratio,
    /// Whether the levels play continuously or held between clocks.
    Sample,
    /// Whether the playback loops.
    Loop,
    /// What voice `n` carries, from 0.
    Kind(u8),
    /// Starts or stops recording or playing.
    Transport,
}

impl Setting {
    /// Every setting, in the order of the parameters, the action last.
    pub const ALL: [Self; 10] = [
        Self::Mode,
        Self::Voices,
        Self::Rate,
        Self::Speed,
        Self::Ratio,
        Self::Sample,
        Self::Loop,
        Self::Kind(0),
        Self::Kind(1),
        Self::Transport,
    ];

    /// Its parameter's index, `None` for `TRANSPORT`, an action.
    const fn param(self) -> Option<usize> {
        match self {
            Self::Mode => Some(0),
            Self::Voices => Some(1),
            Self::Rate => Some(2),
            Self::Speed => Some(3),
            Self::Ratio => Some(4),
            Self::Sample => Some(5),
            Self::Loop => Some(6),
            Self::Kind(voice) => Some(7 + voice as usize),
            Self::Transport => None,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Mode => "MODE",
            Self::Voices => "VOICES",
            Self::Rate => "RATE",
            Self::Speed => "SPEED",
            Self::Ratio => "RATIO",
            Self::Sample => "SAMPLE",
            Self::Loop => "LOOP",
            Self::Kind(voice) => PARAM_SPECS[7 + voice as usize].name,
            Self::Transport => "TRANSPORT",
        }
    }
}

/// The fields in the order the left encoder walks them, two a page: the
/// action, how a take records, how it plays, what each voice carries,
/// four a page.
pub const FIELDS: [Setting; 10] = [
    Setting::Transport,
    Setting::Mode,
    Setting::Voices,
    Setting::Rate,
    Setting::Speed,
    Setting::Ratio,
    Setting::Sample,
    Setting::Loop,
    Setting::Kind(0),
    Setting::Kind(1),
];

/// What `RECORDER` is set by (journal/D-043), in the order of
/// [`Setting::ALL`].
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "`MAX_VOICES` is 2; `From` is not `const`"
)]
pub const PARAM_SPECS: [ParamSpec; 9] = [
    ParamSpec::choice("MODE", &MODE_NAMES),
    ParamSpec::number("VOICES", (1, MAX_VOICES as i32), 1, 0, Unit::None),
    ParamSpec::choice("RATE", &Rate::NAMES),
    ParamSpec::choice("SPEED", &SPEED_NAMES),
    ParamSpec::choice("RATIO", &RATIO_NAMES),
    ParamSpec::choice("SAMPLE", &SAMPLE_NAMES),
    ParamSpec::choice("LOOP", &LOOP_NAMES),
    ParamSpec::choice("1 KIND", &KIND_NAMES),
    ParamSpec::choice("2 KIND", &KIND_NAMES),
];

/// What `RECORDER` can be read for: the take's length and where the
/// playback is in it, in milliseconds.
pub const OBSERVABLES: [ParamSpec; 2] = [
    ParamSpec::number("LENGTH", (0, i32::MAX), 1, 0, Unit::Milliseconds),
    ParamSpec::number("POSITION", (0, i32::MAX), 1, 0, Unit::Milliseconds),
];

/// What `RECORDER` can be asked to do, as `TRANSPORT` does.
pub const ACTIONS: [&str; 3] = ["REC", "PLAY", "STOP"];

/// What the panel sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// `APPEND` rather than `OVERWRITE`.
    pub append: bool,
    /// Voices a new take records, 1 to [`MAX_VOICES`].
    pub voices: u8,
    /// How often a new take writes a frame.
    pub rate: Rate,
    /// `SPEED`: 0 for `CLOCK`, else a rank in [`RATIOS`] plus one.
    pub speed: u8,
    /// `RATIO`: a rank in [`RATIOS`].
    pub ratio: u8,
    /// Levels held from an edge of `CLOCK` to the next.
    pub sample_clock: bool,
    /// The playback stops at the end of the range.
    pub once: bool,
    /// What each voice of a new take carries.
    pub kinds: [Kind; MAX_VOICES],
}

impl Settings {
    /// The settings at start: two levels at 1 kHz, played as recorded, in
    /// a loop.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "`MAX_VOICES` is 2; `From` is not `const`"
    )]
    pub const DEFAULT: Self = Self {
        append: false,
        voices: MAX_VOICES as u8,
        rate: Rate::Khz1,
        speed: UNITY + 1,
        ratio: UNITY,
        sample_clock: false,
        once: false,
        kinds: [Kind::Cv; MAX_VOICES],
    };
}

/// What the recorder is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// Neither recording nor playing.
    Stopped,
    /// Writing frames.
    Recording,
    /// Playing the range.
    Playing,
}

/// What `TRANSPORT`'s click does: the right encoder picks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// Starts or stops a recording.
    Rec,
    /// Starts or stops the playback.
    Play,
}

/// What the panel, a gate or the probe asked the transport for, done on the
/// next tick the arena is lent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Record,
    Play,
    Stop,
}

/// Why the recorder cannot record now, as the screen says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Another instance holds the arena.
    Busy,
    /// The backend lent no arena.
    NoMemory,
    /// The arena filled up and the recording stopped.
    Full,
}

/// The overview's state: how wide it is, and what is left to rebuild.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Overview {
    /// Frames across the screen's width.
    scale: u32,
    /// The part still to add, rebuilt a few frames a tick.
    rebuild: Option<Rebuild>,
    /// Whether it must be emptied before the next rebuild starts.
    dirty: bool,
}

/// Records CVs and gates into the arena and plays them back.
#[derive(Debug, Clone)]
pub struct RecorderApp {
    settings: Settings,
    take: Take,
    transport: Transport,
    /// A request waiting for the arena.
    request: Option<Request>,
    refusal: Option<Refusal>,
    /// Where the playback is.
    position: Position,
    /// Whether `ONCE` reached the end of the range.
    ended: bool,
    /// What the last steps of the playback left below a 16.16 frame, so
    /// that the playhead does not drift behind the rate.
    carry: u64,
    overview: Overview,
    /// Time since the last frame written.
    since_frame: u32,
    /// The gates seen high since the last frame written, a bit per voice.
    gates_seen: u8,
    /// Whether the range's end was the take's end when an `APPEND` began,
    /// so that it follows the new end.
    end_follows: bool,
    /// `CLOCK`'s rate.
    tempo: Tempo,
    /// `CLOCK`, `REC`, `PLAY` and `RESET` on the last tick.
    high: [bool; 4],
    /// The levels `SAMPLE CLOCK` holds.
    held: [MilliVolts; MAX_VOICES],
    outputs: [MilliVolts; CV_CHANNELS],
    /// Frames the arena holds in the layout of the next take, for the
    /// screen.
    capacity: u32,
    selected: usize,
    /// Whether the panel edits the range.
    editing: bool,
    pick: Pick,
}

impl RecorderApp {
    /// The default settings, nothing recorded.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// What [`Self::new`] starts from, not yet started (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                settings: Settings::DEFAULT,
                take: Take::EMPTY,
                transport: Transport::Stopped,
                request: None,
                refusal: None,
                position: Position(0),
                ended: false,
                carry: 0,
                overview: Overview {
                    scale: 1,
                    rebuild: None,
                    dirty: true,
                },
                since_frame: 0,
                gates_seen: 0,
                end_follows: false,
                tempo: Tempo::new(),
                high: [false; 4],
                held: [0; MAX_VOICES],
                outputs: [0; CV_CHANNELS],
                capacity: 0,
                selected: 0,
                editing: false,
                pick: Pick::Rec,
            },
            token,
        )
    }

    /// The settings as the panel set them.
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// What the arena holds.
    #[must_use]
    pub const fn take(&self) -> &Take {
        &self.take
    }

    /// What it is doing.
    #[must_use]
    pub const fn transport(&self) -> Transport {
        self.transport
    }

    /// Why it cannot record, if it cannot.
    #[must_use]
    pub const fn refusal(&self) -> Option<Refusal> {
        self.refusal
    }

    /// Where the playback is.
    #[must_use]
    pub const fn position(&self) -> Position {
        self.position
    }

    /// Whether the panel edits the range.
    #[must_use]
    pub const fn editing(&self) -> bool {
        self.editing
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        FIELDS[self.selected]
    }

    /// The page of settings on screen, from 0.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.selected / PAGE_ROWS
    }

    /// The levels of the four outputs now.
    #[must_use]
    pub const fn outputs(&self) -> [MilliVolts; CV_CHANNELS] {
        self.outputs
    }

    /// Whether the overview is complete.
    #[must_use]
    pub const fn overview_ready(&self) -> bool {
        self.overview.rebuild.is_none() && !self.overview.dirty
    }

    /// Runs one tick: the panel, the gates, then the recording or the
    /// playback in `memory`; `None` when the arena is not lent at all (the
    /// copy a freeze edits), which only follows the panel.
    pub fn update(
        &mut self,
        input: &InputSnapshot,
        memory: Option<Memory<'_>>,
    ) -> [MilliVolts; CV_CHANNELS] {
        let elapsed = input.elapsed_micros;
        self.tempo.advance(elapsed);
        self.follow_panel(input);
        let [clock, rec, play, reset] = [
            input.triggers[0],
            input.triggers[1],
            input.triggers[2],
            input.triggers[3],
        ];
        let rose = |now: bool, before: bool| now && !before;
        let [was_clock, was_rec, was_play, was_reset] = self.high;
        self.high = [clock, rec, play, reset];
        if rose(clock, was_clock) {
            self.tempo.edge();
        }
        if rose(rec, was_rec) {
            self.request = Some(Request::Record);
        } else if !rec && was_rec && self.transport == Transport::Recording {
            self.request = Some(Request::Stop);
        }
        if rose(play, was_play) {
            self.request = Some(Request::Play);
        } else if !play && was_play && self.transport == Transport::Playing {
            self.request = Some(Request::Stop);
        }

        let words = match memory {
            None => return self.outputs,
            Some(Memory::Busy) => {
                self.refuse_all(Refusal::Busy);
                return self.outputs;
            }
            Some(Memory::Granted(words)) => words,
        };
        if self.refusal == Some(Refusal::Busy) {
            self.refusal = None;
        }
        if words.is_empty() {
            self.refuse_all(Refusal::NoMemory);
            return self.outputs;
        }
        if rose(reset, was_reset) {
            self.rewind();
        }
        if let Some(request) = self.request.take() {
            self.serve(request, words);
        }
        let levels = self.read_inputs(input);
        if self.transport == Transport::Recording {
            self.record(words, levels, elapsed);
        }
        let playing = self.transport == Transport::Playing;
        if playing && rose(clock, was_clock) {
            self.held = core::array::from_fn(|voice| self.level_now(words, voice));
        }
        self.outputs = match self.transport {
            Transport::Recording => {
                core::array::from_fn(|voice| levels.get(voice).copied().unwrap_or(0))
            }
            Transport::Playing => self.played(words),
            // Held where it stopped, the gates shut.
            Transport::Stopped => core::array::from_fn(|voice| {
                if voice >= self.take.voice_count() || self.take.kinds[voice] == Kind::Gate {
                    0
                } else {
                    self.outputs[voice]
                }
            }),
        };
        // The playhead moves on after the outputs read it: the first tick of
        // a playback plays the first frame.
        if playing {
            self.play(elapsed);
        }
        self.follow_overview(words);
        // What the screen counts against: the take's room while it records,
        // the next one's otherwise.
        self.capacity = match self.transport {
            Transport::Recording => self.take,
            _ => self.layout(),
        }
        .capacity(words.len());
        self.outputs
    }

    /// The layout the next take records in, or the one recorded when
    /// `APPEND` goes on with it.
    const fn layout(&self) -> Take {
        if self.settings.append && !self.take.is_empty() {
            self.take
        } else {
            Take::new(
                self.settings.voices,
                self.settings.rate,
                self.settings.kinds,
            )
        }
    }

    /// Stops whatever was under way and silences the outputs, for a reason
    /// the screen gives.
    fn refuse_all(&mut self, refusal: Refusal) {
        self.refusal = Some(refusal);
        self.transport = Transport::Stopped;
        self.request = None;
        self.outputs = [0; CV_CHANNELS];
    }

    /// The playback at the start of the range, `ONCE` ready again.
    fn rewind(&mut self) {
        self.position = Position::at(self.take.start);
        self.ended = false;
        self.carry = 0;
    }

    /// Does what was asked of the transport.
    fn serve(&mut self, request: Request, words: &mut [i16]) {
        match request {
            Request::Record => self.begin_recording(words),
            Request::Play => {
                if self.transport == Transport::Recording {
                    self.end_recording(words);
                }
                if !self.take.is_empty() {
                    if self.ended {
                        self.rewind();
                    }
                    self.transport = Transport::Playing;
                    self.held = core::array::from_fn(|voice| self.level_now(words, voice));
                }
            }
            Request::Stop => match self.transport {
                Transport::Recording => self.end_recording(words),
                Transport::Playing | Transport::Stopped => self.transport = Transport::Stopped,
            },
        }
    }

    /// Starts a take, or goes on with the last one in `APPEND`.
    fn begin_recording(&mut self, words: &mut [i16]) {
        if self.transport == Transport::Recording {
            return;
        }
        self.refusal = None;
        let appending = self.settings.append && !self.take.is_empty();
        if !appending {
            self.take = self.layout();
        }
        if self.take.capacity(words.len()) <= self.take.frames {
            self.refusal = Some(Refusal::Full);
            return;
        }
        self.end_follows = !appending || self.take.end == self.take.frames;
        self.transport = Transport::Recording;
        self.since_frame = 0;
        self.gates_seen = 0;
        self.editing = false;
        // While it records, the overview spans the whole arena, the frames
        // already there rebuilt to that scale.
        self.overview = Overview {
            scale: self.take.capacity(words.len()),
            rebuild: None,
            dirty: true,
        };
        clear_overview(words);
        self.overview.dirty = false;
        if appending {
            self.overview.rebuild = Some(Rebuild {
                next: 0,
                end: self.take.frames,
            });
        }
    }

    /// Ends the take: its range, its tempo, its overview to its own scale.
    fn end_recording(&mut self, words: &mut [i16]) {
        self.transport = Transport::Stopped;
        let frames = self.take.frames;
        if self.end_follows {
            let start = if self.take.end == 0 {
                0
            } else {
                self.take.start
            };
            self.take.set_range(start, frames);
        }
        if let Some(period) = self.tempo.period_micros() {
            self.take.period_micros = Some(period);
        }
        self.rewind();
        self.rescale(words);
    }

    /// Rebuilds the overview to the take's own length, a few frames a tick.
    fn rescale(&mut self, words: &mut [i16]) {
        clear_overview(words);
        self.overview = Overview {
            scale: self.take.frames.max(1),
            rebuild: Some(Rebuild {
                next: 0,
                end: self.take.frames,
            }),
            dirty: false,
        };
    }

    /// The levels of the inputs as a frame records them: a gate compared to
    /// its threshold, or seen high since the last frame.
    fn read_inputs(&mut self, input: &InputSnapshot) -> [MilliVolts; MAX_VOICES] {
        let kinds = if self.transport == Transport::Recording {
            self.take.kinds
        } else {
            self.settings.kinds
        };
        core::array::from_fn(|voice| match kinds[voice] {
            Kind::Cv => input.cv[voice],
            Kind::Gate => {
                if input.cv[voice] >= GATE_THRESHOLD_MV {
                    self.gates_seen |= 1 << voice;
                    HIGH_MV
                } else {
                    0
                }
            }
        })
    }

    /// Writes the frames due after `elapsed`: a gate high if it was at any
    /// tick since the last frame. The arena full ends the take.
    fn record(&mut self, words: &mut [i16], levels: [MilliVolts; MAX_VOICES], elapsed: u32) {
        self.since_frame = self.since_frame.saturating_add(elapsed);
        let period = self.take.rate.frame_micros();
        while self.since_frame >= period {
            self.since_frame -= period;
            let frame: [MilliVolts; MAX_VOICES] = core::array::from_fn(|voice| {
                if self.take.kinds[voice] == Kind::Gate && self.gates_seen & (1 << voice) != 0 {
                    HIGH_MV
                } else {
                    levels[voice]
                }
            });
            self.gates_seen = 0;
            let written = self.take.frames;
            if !self.take.push(words, &frame) {
                self.end_recording(words);
                self.refusal = Some(Refusal::Full);
                return;
            }
            add_to_overview(words, &self.take, written, self.overview.scale);
        }
    }

    /// The playback's step for `elapsed`, in 16.16 frames: the take's rate
    /// times the speed, what is left below the last bit carried to the next.
    fn step(&mut self, elapsed: u32) -> u64 {
        let (multiplier, divisor) = match self.settings.speed {
            0 => RATIOS[usize::from(self.settings.ratio)],
            speed => RATIOS[usize::from(speed - 1)],
        };
        let (mut multiplier, mut divisor) = (u64::from(multiplier), u64::from(divisor));
        if self.settings.speed == 0
            && let (Some(recorded), Some(now)) =
                (self.take.period_micros, self.tempo.period_micros())
        {
            multiplier *= u64::from(recorded);
            divisor *= u64::from(now.max(1));
        }
        let frames = u64::from(elapsed) * u64::from(self.take.rate.hertz()) * multiplier;
        let divisor = divisor * 1_000_000;
        let total = (frames << take::FRACTION_BITS) + self.carry;
        self.carry = total % divisor;
        total / divisor
    }

    /// Moves the playback on by `elapsed`.
    fn play(&mut self, elapsed: u32) {
        if self.ended {
            return;
        }
        let looping = !self.settings.once;
        let step = self.step(elapsed);
        let (position, ended) = self.take.advance(self.position, step, looping);
        self.position = position;
        self.ended = ended;
    }

    /// Voice `voice` at the playhead.
    fn level_now(&self, words: &[i16], voice: usize) -> MilliVolts {
        if voice >= self.take.voice_count() {
            return 0;
        }
        self.take
            .level_at(words, self.position, voice, !self.settings.once)
    }

    /// What the outputs carry while playing.
    fn played(&self, words: &[i16]) -> [MilliVolts; CV_CHANNELS] {
        core::array::from_fn(|voice| {
            if voice >= self.take.voice_count() {
                0
            } else if self.settings.sample_clock && self.take.kinds[voice] == Kind::Cv {
                self.held[voice]
            } else {
                self.level_now(words, voice)
            }
        })
    }

    /// Rebuilds a few more frames of the overview.
    fn follow_overview(&mut self, words: &mut [i16]) {
        if self.overview.dirty {
            clear_overview(words);
            self.overview.dirty = false;
        }
        if let Some(rebuild) = self.overview.rebuild {
            self.overview.rebuild = rebuild.step(words, &self.take, self.overview.scale);
        }
    }

    fn follow_panel(&mut self, input: &InputSnapshot) {
        if input.buttons.pressed(Button::LeftEncoder) {
            self.editing = !self.editing && !self.take.is_empty();
        }
        if self.editing {
            self.edit_range(i32::from(input.controls.delta(0)), input.turn(1));
            // The right switch plays or stops, to hear the range being set.
            if input.buttons.tapped(Button::RightEncoder) {
                self.request = Some(if self.transport == Transport::Playing {
                    Request::Stop
                } else {
                    Request::Play
                });
            }
            return;
        }
        let picks = i32::from(input.controls.delta(0));
        if picks != 0 {
            self.selected = Walk::paged(FIELDS.len(), PAGES).moved(self.selected, picks);
        }
        if input.buttons.tapped(Button::RightEncoder) && self.selected() == Setting::Transport {
            self.request = Some(self.toggle());
        }
        let turn = input.turn(1);
        if !turn.is_still() {
            if self.selected() == Setting::Transport {
                self.pick = if turn.detents() > 0 {
                    Pick::Play
                } else {
                    Pick::Rec
                };
            } else {
                self.change(self.selected(), turn);
            }
        }
    }

    /// What `TRANSPORT`'s click asks for: start what is picked, or stop it
    /// while it runs.
    const fn toggle(&self) -> Request {
        match (self.pick, self.transport) {
            (Pick::Rec, Transport::Recording) | (Pick::Play, Transport::Playing) => Request::Stop,
            (Pick::Rec, _) => Request::Record,
            (Pick::Play, _) => Request::Play,
        }
    }

    /// Moves the range's start by `starts` detents and its end by `ends`: a
    /// column of the overview a detent, a frame at least.
    fn edit_range(&mut self, starts: i32, ends: Turn) {
        let column = i64::from((self.take.frames / COLUMNS_U32).max(1));
        let moved = |at: u32, detents: i64| {
            let at = i64::from(at) + detents * column;
            u32::try_from(at.max(0)).unwrap_or(u32::MAX)
        };
        let (start, end) = (self.take.start, self.take.end);
        let start = moved(start, i64::from(starts));
        let end = moved(end, i64::from(ends.over(COLUMNS_U32)));
        self.take.set_range(start.min(end.saturating_sub(1)), end);
        // The playback goes on where it is, unless the range left it out.
        if self.position < Position::at(self.take.start)
            || self.position >= Position::at(self.take.end)
        {
            self.rewind();
        }
    }

    /// Turns `setting` by `turn` within its bounds.
    fn change(&mut self, setting: Setting, turn: Turn) {
        let Some(index) = setting.param() else {
            return;
        };
        let value = match (self.get(index), PARAM_SPECS[index].kind) {
            (Some(ParamValue::Number(value)), ParamKind::Number { min, max, .. }) => {
                ParamValue::Number(value.saturating_add(turn.detents()).clamp(min, max))
            }
            (Some(ParamValue::Choice(choice)), ParamKind::Choice(names)) => {
                let last = i32::try_from(names.len()).unwrap_or(1) - 1;
                let moved = (i32::from(choice) + turn.detents()).clamp(0, last);
                ParamValue::Choice(u8::try_from(moved).unwrap_or(0))
            }
            _ => return,
        };
        let _ = self.set(index, value);
    }

    /// Milliseconds of `frames` frames of the take.
    fn millis(&self, frames: u32) -> i32 {
        let millis = u64::from(frames) * 1_000 / u64::from(self.take.rate.hertz());
        i32::try_from(millis).unwrap_or(i32::MAX)
    }

    /// `setting`'s value as its row shows it.
    fn value_text(&self, setting: Setting) -> TextBuf<16> {
        let mut out = TextBuf::<16>::new();
        let settings = &self.settings;
        let _ = match setting {
            Setting::Transport => out.write_str(match self.toggle() {
                Request::Stop => "STOP",
                Request::Record => "REC",
                Request::Play => "PLAY",
            }),
            Setting::Mode => out.write_str(MODE_NAMES[usize::from(settings.append)]),
            Setting::Voices => write!(out, "{}", settings.voices),
            Setting::Rate => out.write_str(Rate::NAMES[settings.rate.index()]),
            Setting::Speed => out.write_str(SPEED_NAMES[usize::from(settings.speed)]),
            Setting::Ratio => out.write_str(RATIO_NAMES[usize::from(settings.ratio)]),
            Setting::Sample => out.write_str(SAMPLE_NAMES[usize::from(settings.sample_clock)]),
            Setting::Loop => out.write_str(LOOP_NAMES[usize::from(settings.once)]),
            Setting::Kind(voice) => out.write_str(
                KIND_NAMES[usize::from(settings.kinds[usize::from(voice)] == Kind::Gate)],
            ),
        };
        out
    }

    /// Draws the title, the settings or the range, and the overview from
    /// `memory`, if lent.
    pub fn render(&self, frame: &mut FrameBuffer, memory: Option<&[i16]>) {
        frame.clear();
        self.render_title(frame);
        if self.editing {
            self.render_range(frame);
        } else {
            self.render_settings(frame);
        }
        if let Some(words) = memory {
            self.render_overview(frame, words);
        }
    }

    /// The title bar: the applet's name and, after it, what it does (a
    /// disc while it records, a triangle while it plays, a square once
    /// stopped with a take); at the right, the time at the playhead of the
    /// take's length, or recorded of the room while it records, or why it
    /// cannot record.
    fn render_title(&self, frame: &mut FrameBuffer) {
        let lit = TextStyle::lit(&FONT_5X8);
        text::draw(frame, "RECORDER", gfx::Point::new(TITLE_LEFT, 0), lit);
        let symbol = TITLE_LEFT + text_width("RECORDER") + SYMBOL_GAP;
        match self.transport {
            Transport::Recording => {
                gfx::fill_circle(frame, gfx::Point::new(symbol + 3, 3), 3, Ink::Lit);
            }
            Transport::Playing => {
                // Pointing right: columns narrowing to the tip.
                for column in 0..4 {
                    gfx::vline(frame, symbol + column, column, 7 - 2 * column, Ink::Lit);
                }
            }
            Transport::Stopped if !self.take.is_empty() => {
                gfx::fill_rect(frame, symbol, 1, 5, 5, Ink::Lit);
            }
            Transport::Stopped => {}
        }
        let mut right = TextBuf::<16>::new();
        match self.refusal {
            Some(Refusal::Busy) => {
                let _ = right.write_str("MEM BUSY");
            }
            Some(Refusal::NoMemory) => {
                let _ = right.write_str("NO MEMORY");
            }
            Some(Refusal::Full) if self.transport == Transport::Stopped => {
                let _ = right.write_str("FULL");
            }
            _ => {
                let (now, total) = match self.transport {
                    Transport::Recording => (self.take.frames, self.capacity),
                    _ => (self.position.frame(), self.take.frames),
                };
                write_tenths(&mut right, self.millis(now));
                let _ = right.write_str("/");
                write_tenths(&mut right, self.millis(total));
                let _ = right.write_str("S");
            }
        }
        text::draw(
            frame,
            right.as_str(),
            gfx::Point::new(VALUE_RIGHT, 0),
            lit.aligned(Alignment::Right),
        );
    }

    /// A page of settings under the title bar, the one picked highlighted.
    fn render_settings(&self, frame: &mut FrameBuffer) {
        let rows = i32::try_from(PAGE_ROWS).unwrap_or(2);
        scroll_bar(
            frame,
            0,
            ROW_HEIGHT,
            SCROLL_WIDTH,
            rows * ROW_HEIGHT,
            self.page(),
            PAGES,
        );
        let first = self.page() * PAGE_ROWS;
        let shown = &FIELDS[first..(first + PAGE_ROWS).min(FIELDS.len())];
        for (row, &setting) in (1..).zip(shown) {
            let top = row * ROW_HEIGHT;
            let picked = setting == self.selected();
            if picked {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
            }
            let style = if picked {
                TextStyle::dark(&FONT_5X8)
            } else {
                TextStyle::lit(&FONT_5X8)
            };
            text::draw(
                frame,
                setting.label(),
                gfx::Point::new(LIST_LEFT + 2, top),
                style.proportional(),
            );
            let active = setting.param().is_none_or(|index| self.param_active(index));
            let value = if active {
                self.value_text(setting)
            } else {
                let mut dashes = TextBuf::<16>::new();
                let _ = dashes.write_str("-");
                dashes
            };
            text::draw(
                frame,
                value.as_str(),
                gfx::Point::new(VALUE_RIGHT, top),
                style.aligned(Alignment::Right),
            );
        }
    }

    /// The range's start and end, in seconds, in place of the settings.
    fn render_range(&self, frame: &mut FrameBuffer) {
        let lit = TextStyle::lit(&FONT_5X8);
        for (row, (label, at)) in (1..).zip([("START", self.take.start), ("END", self.take.end)]) {
            let top = row * ROW_HEIGHT;
            text::draw(
                frame,
                label,
                gfx::Point::new(LIST_LEFT + 2, top),
                lit.proportional(),
            );
            let mut value = TextBuf::<16>::new();
            write_tenths(&mut value, self.millis(at));
            let _ = value.write_str("S");
            text::draw(
                frame,
                value.as_str(),
                gfx::Point::new(VALUE_RIGHT, top),
                lit.aligned(Alignment::Right),
            );
        }
    }

    /// The take's shape, a band per voice: each column from its least to
    /// its greatest level, dotted outside the range; the range's ends
    /// dotted down the bands, the playhead in inverse video.
    fn render_overview(&self, frame: &mut FrameBuffer, words: &[i16]) {
        let voices = self.take.voice_count().max(1);
        let height = HEIGHT_I32 - OVERVIEW_TOP;
        let band = height / i32::try_from(voices).unwrap_or(1);
        let scale = self.overview.scale;
        let recording = self.transport == Transport::Recording;
        let (first, last) = if recording || self.take.is_empty() {
            (0, COLUMNS - 1)
        } else {
            (
                column(self.take.start, scale),
                column(self.take.end.saturating_sub(1), scale),
            )
        };
        for voice in 0..voices {
            let top = OVERVIEW_TOP + i32::try_from(voice).unwrap_or(0) * band;
            let y = |level: i16| {
                let (low, high) = SPAN_MV;
                let level = MilliVolts::from(level).clamp(low, high);
                top + (band - 2) - (level - low) * (band - 2) / (high - low)
            };
            for x in 0..COLUMNS {
                let Some((low, high)) = overview(words, voice, x) else {
                    continue;
                };
                let column_x = i32::try_from(x).unwrap_or(0);
                let (from, to) = (y(high), y(low));
                if (first..=last).contains(&x) {
                    gfx::vline(frame, column_x, from, to - from + 1, Ink::Lit);
                } else if x % 2 == 0 {
                    gfx::dotted_vline(frame, column_x, from, to - from + 1, 2, Ink::Lit);
                }
            }
        }
        if self.take.is_empty() {
            return;
        }
        if !recording {
            for x in [first, last] {
                let x = i32::try_from(x).unwrap_or(0);
                gfx::dotted_vline(frame, x, OVERVIEW_TOP, height, 2, Ink::Lit);
            }
            let x = i32::try_from(column(self.position.frame(), scale)).unwrap_or(0);
            gfx::vline(frame, x, OVERVIEW_TOP, height, Ink::Invert);
        }
    }
}

/// `millis` as seconds with a tenth, rounded down: `12.3`.
fn write_tenths(out: &mut TextBuf<16>, millis: i32) {
    let tenths = millis / 100;
    let _ = write!(out, "{}.{}", tenths / 10, tenths % 10);
}

impl Default for RecorderApp {
    fn default() -> Self {
        Self::new()
    }
}

/// A port per voice, the first free jacks (journal/D-046).
const PORTS: [Port; MAX_VOICES] = [Port::cv("A"), Port::cv("B")];

/// `TR1` clocks, `TR2` records, `TR3` plays, `TR4` rewinds; `CV1` and
/// `CV2` are the voices.
const INPUTS: [InputPort; 6] = [
    InputPort::new("CLOCK", InputKind::Trigger, 0),
    InputPort::new("REC", InputKind::Trigger, 1),
    InputPort::new("PLAY", InputKind::Trigger, 2),
    InputPort::new("RESET", InputKind::Trigger, 3),
    InputPort::new("IN1", InputKind::Cv, 0),
    InputPort::new("IN2", InputKind::Cv, 1),
];

impl App for RecorderApp {
    fn start(&mut self, _: &Blank) {}

    fn id(&self) -> AppId {
        AppId::Recorder
    }

    /// Without the arena (the copy a freeze edits): the panel alone.
    fn update(&mut self, input: &InputSnapshot, _assigned: &mut AssignmentsMut<'_>) -> Params {
        RecorderApp::update(self, input, None).into()
    }

    fn uses_memory(&self) -> bool {
        true
    }

    fn update_with_memory(
        &mut self,
        input: &InputSnapshot,
        _assigned: &mut AssignmentsMut<'_>,
        memory: Memory<'_>,
    ) -> Params {
        RecorderApp::update(self, input, Some(memory)).into()
    }

    fn render(
        &self,
        frame: &mut FrameBuffer,
        _context: &TickContext,
        _assigned: &Assignments<'_>,
        _cache: &mut RenderCache,
    ) {
        RecorderApp::render(self, frame, None);
    }

    fn render_with_memory(
        &self,
        frame: &mut FrameBuffer,
        _context: &TickContext,
        _assigned: &Assignments<'_>,
        memory: Option<&[i16]>,
        _cache: &mut RenderCache,
    ) {
        RecorderApp::render(self, frame, memory);
    }

    fn output_ports(&self) -> &'static [Port] {
        &PORTS
    }

    fn input_ports(&self) -> &'static [InputPort] {
        &INPUTS
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }

    /// `RATIO` acts with `SPEED CLOCK` only, a voice's kind for the voices
    /// recorded only.
    fn param_active(&self, index: usize) -> bool {
        match Setting::ALL.get(index) {
            Some(Setting::Ratio) => self.settings.speed == 0,
            Some(Setting::Kind(voice)) => *voice < self.settings.voices,
            _ => true,
        }
    }

    fn get(&self, index: usize) -> Option<ParamValue> {
        let settings = &self.settings;
        let choice = |value: usize| Some(ParamValue::Choice(u8::try_from(value).unwrap_or(0)));
        match Setting::ALL.get(index)? {
            Setting::Mode => choice(usize::from(settings.append)),
            Setting::Voices => Some(ParamValue::Number(i32::from(settings.voices))),
            Setting::Rate => choice(settings.rate.index()),
            Setting::Speed => choice(usize::from(settings.speed)),
            Setting::Ratio => choice(usize::from(settings.ratio)),
            Setting::Sample => choice(usize::from(settings.sample_clock)),
            Setting::Loop => choice(usize::from(settings.once)),
            Setting::Kind(voice) => choice(usize::from(
                settings.kinds[usize::from(*voice)] == Kind::Gate,
            )),
            Setting::Transport => None,
        }
    }

    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        let value = spec.check(value)?;
        let settings = &mut self.settings;
        match (Setting::ALL[index], value) {
            (Setting::Mode, ParamValue::Choice(mode)) => settings.append = mode == 1,
            (Setting::Voices, ParamValue::Number(voices)) => {
                settings.voices = u8::try_from(voices).unwrap_or(1);
            }
            (Setting::Rate, ParamValue::Choice(rate)) => {
                settings.rate = Rate::from_index(usize::from(rate));
            }
            (Setting::Speed, ParamValue::Choice(speed)) => settings.speed = speed,
            (Setting::Ratio, ParamValue::Choice(ratio)) => settings.ratio = ratio,
            (Setting::Sample, ParamValue::Choice(sample)) => settings.sample_clock = sample == 1,
            (Setting::Loop, ParamValue::Choice(once)) => settings.once = once == 1,
            (Setting::Kind(voice), ParamValue::Choice(kind)) => {
                settings.kinds[usize::from(voice)] = if kind == 1 { Kind::Gate } else { Kind::Cv };
            }
            _ => {}
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, _assigned: &Assignments<'_>) -> Option<ParamValue> {
        let frames = match index {
            0 => self.take.frames,
            1 => self.position.frame(),
            _ => return None,
        };
        Some(ParamValue::Number(self.millis(frames)))
    }

    fn actions(&self) -> &'static [&'static str] {
        &ACTIONS
    }

    /// Asks for what `TRANSPORT` would do, on the next tick.
    fn act(&mut self, index: usize, _assigned: &Assignments<'_>) -> Result<(), Refused> {
        self.request = Some(match index {
            0 => Request::Record,
            1 => Request::Play,
            2 => Request::Stop,
            _ => return Err(Refused::NoSuch),
        });
        Ok(())
    }

    /// Keeps, after a freeze, the setting picked and the action picked;
    /// the recording is the live one's (journal/D-049).
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.pick = edited.pick;
        }
    }
}
