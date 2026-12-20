//! The `TONE` applet (journal/D-033): one test tone on the four outputs, a
//! different waveform on each, to hear the audio path and tune against.
//!
//! A carries a sine, B a triangle, C a sawtooth, D a square, all at the same
//! pitch. As in `RATCHET` and `SUPERSAW`, the left encoder picks a setting
//! and the right one changes it: `NOTE`, C1 to C8 (A4 = 440 Hz at start),
//! and `LEVEL`, the peak level, 0 to 3 V around 0 V (the outputs go down to
//! −3 V). The right encoder's click opens the setting's input submenu
//! (journal/D-036, [`Assign`]). Neither takes an input at start: an
//! unplugged input reads a few millivolts of noise on the module, and a test
//! tone must stay clean until one is chosen. The sawtooth and the square are
//! not band-limited and alias: that is expected of a test tone. How to use
//! it: `README.md` beside this file.

use crate::apps::fresh::{self, Blank, Unstarted};
use crate::render_cache::RenderCache;
use core::fmt::Write as _;

use crate::apps::common::level::{LEVEL_RATE, LEVEL_SPEC, MAX_LEVEL_MV, level_text};
use crate::apps::common::note::{
    self as note, NOTE_SPEC, NOTE_SWEEP, PitchColumns, REFERENCE_NOTE, draw_pitch, frequency,
    frequency_from, note_name, pitch_permille, write_pitch,
};
use crate::apps::param::{ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputSnapshot, Port, TickContext};
use crate::audio::MilliHertz;
use crate::audio::basic::{BasicParams, Channel, Tone};
use crate::audio::wave::{ONE, Waveform};
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{
    LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, draw_title, row_highlight, scroll_track,
};
use crate::gfx::{self, Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, AssignLine, Effect};
use crate::platform::{Button, CV_CHANNELS, MilliVolts};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// The peak level at start.
pub const DEFAULT_AMPLITUDE_MV: MilliVolts = 1_000;

/// The waveform of each output, A to D.
const WAVES: [Waveform; CV_CHANNELS] = Waveform::ALL;

/// Columns of the screen given to each output's waveform.
const WAVE_COLUMN: i32 = WIDTH_I32 / 4;

/// Top row of the waveform drawings.
const WAVE_TOP: i32 = 50;

/// Half the height of a waveform drawing.
const WAVE_HALF: i32 = 6;

/// Right edge of a setting's value, left of the input's name, as in
/// `SUPERSAW`; of the title's note too, over `NOTE`'s value.
const VALUE_RIGHT: i32 = 98;

/// The title's pitch: the note over `NOTE`'s value, the cents over the
/// inputs' column.
const PITCH: PitchColumns = PitchColumns {
    note_right: VALUE_RIGHT,
    cents_right: WIDTH_I32 - 2,
};

const _: () = assert!(PITCH.fit_after(note::text_end(TITLE_LEFT, AppId::Tone.name())));

/// Rows under the title the scroll bar's place spans, above the waveforms'
/// labels.
const SETTING_ROWS: i32 = 4;

/// What `TONE` is set by (journal/D-043), one per [`Setting`]: the note and
/// the peak level, in millivolts, read as volts.
pub const PARAM_SPECS: [ParamSpec; 2] = [NOTE_SPEC, LEVEL_SPEC];

/// What it plays once its inputs moved its settings: the frequency, in
/// millihertz, and the level.
pub const OBSERVABLES: [ParamSpec; 2] = [
    ParamSpec::number("FREQ", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("LEVEL NOW", (0, MAX_LEVEL_MV), 1, 3, Unit::Volts),
];

/// One setting of the applet, in the order of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The note, C1 to C8.
    Note,
    /// The peak level.
    Level,
}

impl Setting {
    /// Every setting, top to bottom; each keeps its input at its index.
    pub const ALL: [Self; 2] = [Self::Note, Self::Level];

    /// The label on screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Note => "NOTE",
            Self::Level => "LEVEL",
        }
    }

    /// The range of the signal that sweeps this setting over all its values
    /// when it follows its input (journal/D-036).
    #[must_use]
    pub const fn sweep(self) -> (MilliVolts, MilliVolts) {
        match self {
            Self::Note => NOTE_SWEEP,
            Self::Level => LEVEL_RATE.sweep(),
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// One test tone, four waveforms.
#[derive(Debug, Clone)]
pub struct ToneApp {
    selected: usize,
    note: u8,
    amplitude: MilliVolts,
    /// The submenu of a setting's input; the inputs themselves, by the
    /// setting's index in [`Setting::ALL`], are the host's (journal/D-056).
    assign_menu: AssignMenu,
}

impl ToneApp {
    /// A4 at 1 V peak, no input.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// What [`Self::new`] starts from, not yet started, so only to be
    /// started: only [`fresh`] holds the token it takes (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                selected: 0,
                note: REFERENCE_NOTE,
                amplitude: DEFAULT_AMPLITUDE_MV,
                assign_menu: AssignMenu::new(),
            },
            token,
        )
    }

    /// Consumes one snapshot and returns what the outputs carry, its
    /// inputs as `assigned` holds them.
    pub fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        self.follow_panel(input, assigned);
        self.assign_menu.read(input, &assigned.as_ref());
        self.params(&assigned.as_ref())
    }

    /// The submenu follows the panel while it is open; otherwise the left
    /// encoder picks a setting, the right one changes it, and its click
    /// opens the setting's submenu.
    fn follow_panel(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) {
        if self.assign_menu.follow(input, assigned) {
            return;
        }
        self.selected = Walk::round(Setting::ALL.len())
            .moved(self.selected, i32::from(input.controls.delta(0)));
        if input.buttons.tapped(Button::RightEncoder) {
            self.assign_menu.open(self.selected);
        }
        let turn = input.turn(1);
        match self.selected() {
            Setting::Note => {
                let note = NOTE_SPEC.turned(i32::from(self.note), turn);
                self.note = u8::try_from(note).unwrap_or(REFERENCE_NOTE);
            }
            Setting::Level => self.amplitude = LEVEL_SPEC.turned(self.amplitude, turn),
        }
    }

    /// What the outputs carry: the tone in each waveform.
    #[must_use]
    pub fn params(&self, assigned: &Assignments<'_>) -> Params {
        let (frequency, amplitude) = (self.frequency(assigned), self.played_amplitude(assigned));
        let mut sound = BasicParams::REST;
        for (channel, wave) in sound.channels.iter_mut().zip(WAVES) {
            *channel = Channel::Tone(Tone {
                wave,
                frequency,
                amplitude,
            });
        }
        Params::basic(sound)
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        Setting::ALL[self.selected]
    }

    /// The note set on the panel, as a MIDI number.
    #[must_use]
    pub const fn note(&self) -> u8 {
        self.note
    }

    /// The peak level set on the panel.
    #[must_use]
    pub const fn amplitude(&self) -> MilliVolts {
        self.amplitude
    }

    /// The input `setting` takes, of `assigned`.
    #[must_use]
    pub fn assign(setting: Setting, assigned: &Assignments<'_>) -> Assign {
        assigned.assign(setting.index())
    }

    /// The field picked in the selected setting's input submenu, `None`
    /// while it is closed.
    #[must_use]
    pub const fn assigning(&self) -> Option<AssignLine> {
        self.assign_menu.line()
    }

    /// The shaped signal of `setting`'s input and its effect, `None` without
    /// an input.
    fn reading(setting: Setting, assigned: &Assignments<'_>) -> Option<(MilliVolts, Effect)> {
        assigned.reading(setting.index())
    }

    /// The pitch played: the note and its input.
    #[must_use]
    pub fn frequency(&self, assigned: &Assignments<'_>) -> MilliHertz {
        Self::reading(Setting::Note, assigned)
            .map_or(frequency(self.note, 0), |(millivolts, effect)| {
                frequency_from(self.note, millivolts, effect)
            })
    }

    /// The peak level played: the panel's and its input.
    #[must_use]
    pub fn played_amplitude(&self, assigned: &Assignments<'_>) -> MilliVolts {
        Self::reading(Setting::Level, assigned).map_or(self.amplitude, |(millivolts, effect)| {
            LEVEL_RATE.apply(self.amplitude, millivolts, effect)
        })
    }

    /// Draws the pitch played in the title row, the settings and their
    /// inputs, the one being changed, and each output's waveform; the
    /// selected setting's input submenu over them while it is open.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        _context: &TickContext,
        assigned: &Assignments<'_>,
        cache: &mut RenderCache,
    ) {
        if self.assign_menu.is_open() {
            self.render_submenu(frame, assigned, cache);
            return;
        }
        frame.clear();
        let lit = TextStyle::lit(&FONT_5X8);
        let right = lit.aligned(Alignment::Right);
        let last = WIDTH_I32 - 1;
        draw_title(frame, AppId::Tone.name());
        draw_pitch(frame, self.frequency(assigned), PITCH);

        // One page: the scroll bar's place, empty, lines the settings up
        // with those of the applets that scroll.
        scroll_track(
            frame,
            0,
            ROW_HEIGHT,
            SCROLL_WIDTH,
            SETTING_ROWS * ROW_HEIGHT,
        );
        for (row, setting) in (1..).zip(Setting::ALL) {
            let top = row * ROW_HEIGHT;
            text::draw(
                frame,
                setting.label(),
                Point::new(LIST_LEFT + 1, top),
                lit.proportional(),
            );
            let slot = setting.index();
            // A setting that follows its input has no use for the panel's
            // value: its input stands in its place.
            if !Self::assign(setting, assigned).sets() {
                let value = self.value_text(setting);
                text::draw(frame, value.as_str(), Point::new(VALUE_RIGHT, top), right);
            }
            assigned.draw_input(frame, slot, last - 1, top, lit);
            if setting == self.selected() {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
            }
        }

        for (column, (output, wave)) in (0..).zip(["A", "B", "C", "D"].into_iter().zip(WAVES)) {
            let left = column * WAVE_COLUMN;
            let mut label = TextBuf::<8>::new();
            let _ = write!(label, "{output} {}", wave.name());
            text::draw(
                frame,
                label.as_str(),
                Point::new(left + 1, 5 * ROW_HEIGHT),
                lit,
            );
            draw_wave(frame, wave, left + 2, WAVE_COLUMN - 5);
        }
    }

    /// The selected setting's input submenu, the whole screen its own: the
    /// setting, the value played now and where both sit in its course
    /// (journal/D-036).
    fn render_submenu(
        &self,
        frame: &mut FrameBuffer,
        assigned: &Assignments<'_>,
        cache: &mut RenderCache,
    ) {
        let setting = self.selected();
        let (now, panel, played) = match setting {
            Setting::Note => (
                write_pitch(self.frequency(assigned)),
                pitch_permille(frequency(self.note, 0)),
                pitch_permille(self.frequency(assigned)),
            ),
            Setting::Level => {
                let played = self.played_amplitude(assigned);
                (
                    level_text(played),
                    LEVEL_RATE.permille(self.amplitude),
                    LEVEL_RATE.permille(played),
                )
            }
        };
        let param = Param {
            name: setting.label(),
            now: now.as_str(),
            zero_permille: 0,
            panel_permille: panel,
            now_permille: played,
        };
        self.assign_menu.render(frame, &param, assigned, cache);
    }

    /// The value of `setting` on screen, as the panel sets it: what its input
    /// makes of it shows in the title row and the submenu, as in `SUPERSAW`.
    fn value_text(&self, setting: Setting) -> TextBuf<16> {
        match setting {
            Setting::Note => {
                let mut line = TextBuf::<16>::new();
                let _ = write!(line, "{}", note_name(self.note).as_str());
                line
            }
            Setting::Level => level_text(self.amplitude),
        }
    }
}

/// One port per waveform, on A to D by default, named as the screen names
/// them (journal/D-046): what each carries, not the jack; a sound, which no
/// other instance can read (journal/D-048).
const PORTS: [Port; CV_CHANNELS] = [
    Port::audio(WAVES[0].name()),
    Port::audio(WAVES[1].name()),
    Port::audio(WAVES[2].name()),
    Port::audio(WAVES[3].name()),
];

impl App for ToneApp {
    /// Nothing computed at start: the constant is the applet.
    fn start(&mut self, _: &Blank) {}

    /// Keeps the setting the panel picked during a freeze and the input
    /// submenu as it was left (journal/D-049); the values came through the
    /// parameter model.
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Tone
    }

    fn output_ports(&self) -> &'static [Port] {
        &PORTS
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }

    fn get(&self, index: usize) -> Option<ParamValue> {
        match Setting::ALL.get(index)? {
            Setting::Note => Some(ParamValue::Number(i32::from(self.note))),
            Setting::Level => Some(ParamValue::Number(self.amplitude)),
        }
    }

    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        match (Setting::ALL[index], spec.check(value)?) {
            (Setting::Note, ParamValue::Number(note)) => {
                self.note = u8::try_from(note).unwrap_or(REFERENCE_NOTE);
            }
            (Setting::Level, ParamValue::Number(level)) => self.amplitude = level,
            _ => {}
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, assigned: &Assignments<'_>) -> Option<ParamValue> {
        let number = match index {
            0 => i32::try_from(self.frequency(assigned)).unwrap_or(i32::MAX),
            1 => self.played_amplitude(assigned),
            _ => return None,
        };
        Some(ParamValue::Number(number))
    }

    fn assign_sweep(&self, index: usize) -> Option<(MilliVolts, MilliVolts)> {
        Setting::ALL.get(index).map(|setting| setting.sweep())
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        ToneApp::update(self, input, assigned)
    }

    fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        cache: &mut RenderCache,
    ) {
        ToneApp::render(self, frame, context, assigned, cache);
    }
}

impl Default for ToneApp {
    fn default() -> Self {
        Self::new()
    }
}

/// One period of `wave` across `width` columns from `left`.
fn draw_wave(frame: &mut FrameBuffer, wave: Waveform, left: i32, width: i32) {
    let middle = WAVE_TOP + WAVE_HALF;
    let point = |x: i32| {
        // `x` spans the period: the phase is `x / width` of a turn.
        let phase = (u64::from(x.unsigned_abs()) << 32) / u64::from(width.unsigned_abs().max(1));
        let phase = u32::try_from(phase).unwrap_or(u32::MAX);
        let y = middle - wave.at(phase) * WAVE_HALF / ONE;
        Point::new(left + x, y)
    };
    gfx::polyline(frame, (0..width).map(point), Ink::Lit);
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_AMPLITUDE_MV, LIST_LEFT, Setting, ToneApp};
    use crate::apps::common::level::{LEVEL_STEP_MV, MAX_LEVEL_MV};
    use crate::apps::common::note::{HIGHEST_NOTE, LOWEST_NOTE};
    use crate::apps::{InputSnapshot, TickContext};
    use crate::audio::basic::{Channel, Tone};
    use crate::audio::wave::Waveform;
    use crate::framebuffer::{FrameBuffer, ROW_HEIGHT};
    use crate::testing::Standalone;

    fn turn(left: i8, right: i8) -> InputSnapshot {
        let mut input = InputSnapshot::default();
        input.controls.encoder_delta = [left, right];
        input
    }

    #[test]
    fn each_output_carries_its_waveform_at_the_same_pitch() {
        let mut tone = Standalone::new(ToneApp::new());
        let params = tone.update(&InputSnapshot::default());
        let channels = params.as_basic().unwrap().channels;
        for (channel, wave) in channels.into_iter().zip(Waveform::ALL) {
            assert_eq!(
                channel,
                Channel::Tone(Tone {
                    wave,
                    frequency: 440_000,
                    amplitude: DEFAULT_AMPLITUDE_MV,
                })
            );
        }
    }

    #[test]
    fn the_left_encoder_picks_and_the_right_one_changes_within_bounds() {
        let mut tone = Standalone::new(ToneApp::new());
        tone.update(&turn(0, 3));
        assert_eq!((tone.selected(), tone.note()), (Setting::Note, 72));
        tone.update(&turn(1, 2));
        assert_eq!(tone.selected(), Setting::Level);
        assert_eq!(tone.note(), 72, "the note stays once LEVEL is picked");
        assert_eq!(tone.amplitude(), DEFAULT_AMPLITUDE_MV + 2 * LEVEL_STEP_MV);
        tone.update(&turn(2, 100));
        assert_eq!(tone.selected(), Setting::Level, "round the page, twice");
        assert_eq!(tone.amplitude(), MAX_LEVEL_MV);
        tone.update(&turn(0, -100));
        assert_eq!(tone.amplitude(), 0);
        tone.update(&turn(-5, -100));
        assert_eq!(tone.note(), LOWEST_NOTE);
        tone.update(&turn(0, 100));
        assert_eq!(tone.note(), HIGHEST_NOTE);
    }

    #[test]
    fn no_input_moves_the_tone_at_start() {
        // An unplugged input reads a few millivolts of noise on the module:
        // a test tone must not wobble with it.
        let mut tone = Standalone::new(ToneApp::new());
        let input = InputSnapshot {
            cv: [7, -12, 500, 2_000],
            ..InputSnapshot::default()
        };
        tone.update(&input);
        assert_eq!(tone.frequency(&tone.assigned()), 440_000);
        assert_eq!(
            tone.played_amplitude(&tone.assigned()),
            DEFAULT_AMPLITUDE_MV
        );
        for setting in Setting::ALL {
            assert_eq!(tone.assign(setting as usize).unwrap().input, None);
        }
    }

    #[test]
    fn the_selected_row_is_highlighted() {
        let lit_in_row = |tone: &Standalone<ToneApp>, row: i32| {
            let mut frame = FrameBuffer::new();
            tone.render(&mut frame, &TickContext::default());
            (LIST_LEFT..LIST_LEFT + 4)
                .filter(|&x| frame.pixel(x, row * ROW_HEIGHT))
                .count()
        };
        let mut tone = Standalone::new(ToneApp::new());
        assert_eq!(lit_in_row(&tone, 1), 4, "NOTE in inverse video");
        assert_eq!(lit_in_row(&tone, 2), 0);
        tone.update(&turn(1, 0));
        assert_eq!(lit_in_row(&tone, 1), 0);
        assert_eq!(lit_in_row(&tone, 2), 4, "LEVEL in inverse video");
    }
}
