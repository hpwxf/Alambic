//! The simulator as the browser runs it: ticked by the audio clock, its
//! outputs played at the audio rate (journal/D-064).
//!
//! [`WebSim`] wraps `oc-sim`'s [`Simulator`], so the presses, the chord, the
//! scenarios and the flash images behave as in the terminal. What it adds is
//! what a browser host needs: the outputs played by a [`Player`] at the
//! audio context's rate, the ticks interleaved with the samples, the input
//! generators, the monitor mix, and buttons held for as long as the hand
//! holds them.

use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::engine::TICK_RATE_HZ;
use oc_core::framebuffer::{HEIGHT, WIDTH};
use oc_core::platform::{
    BUTTONS, Button, CV_CHANNELS, CvChannel, MilliVolts, TRIGGER_CHANNELS, TriggerChannel,
};
use oc_core::playback::Player;
use oc_core::shared::cell::CellId;
use oc_core::shared::clock::Ratio;
use oc_sim::Simulator;
use oc_sim::scenario::{Event, Scenario};
use oc_sim::simulator::{PRESS_TICKS, SETTLE_TICKS, Unsaved};

use crate::inputs::{CvSource, Inputs, TriggerSource};
use crate::monitor::{Monitor, Route, SCOPE_COLUMNS, Scope};
use crate::signals::{BAR_PARTS, Reading, SIGNALS_LEN, Signals};

/// The most frames one [`WebSim::render`] call produces: far above an audio
/// worklet's block of 128.
pub const MAX_FRAMES: usize = 4_096;

/// The lowest rate the simulator accepts: below it a tick would fall
/// between two samples.
const MIN_RATE_HZ: u32 = 8_000;

/// The pixels of the screen, one byte each.
pub const PIXELS: usize = WIDTH * HEIGHT;

/// How long [`WebSim::long_press`] holds a button: past
/// [`LONG_PRESS_TICKS`] once the debounce has seen it.
pub const LONG_HOLD_TICKS: u32 = LONG_PRESS_TICKS + SETTLE_TICKS;

/// A button as the hand holds it: pressed and released as the page says,
/// but held at least [`Hold::at_least`] ticks, so that a click shorter than
/// the debounce still registers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Hold {
    /// Whether the simulator sees it down.
    down: bool,
    /// Ticks since it went down.
    ticks: u32,
    /// The fewest ticks it stays down: [`PRESS_TICKS`] for the hand's
    /// press, [`LONG_HOLD_TICKS`] for a long press.
    at_least: u32,
    /// The hand let go before [`Hold::at_least`]: release it once they pass.
    release_due: bool,
}

/// Beats in a bar of the rhythm grid: the patch says none, four is the
/// usual one, and `CLK/4` the bar the clock gives. The page draws as many.
pub const BEATS_A_BAR: u8 = 4;

/// Half a pulse of the clock at any ratio, as [`SharedClock::phase`] counts
/// it.
///
/// [`SharedClock::phase`]: oc_core::shared::clock::SharedClock::phase
const HALF_PULSE: u32 = 1 << 31;

/// The simulator in the browser.
#[derive(Debug)]
pub struct WebSim {
    sim: Simulator,
    /// Plays the outputs at [`Self::rate_hz`], prepared again only when they
    /// change (journal/D-040).
    player: Player,
    rate_hz: u32,
    /// Counts the ticks owed: [`TICK_RATE_HZ`] a sample, a tick each
    /// [`Self::rate_hz`], so that there are exactly 1 000 ticks a second at
    /// any rate, with no drift.
    owed: u32,
    holds: [Hold; BUTTONS],
    inputs: Inputs,
    /// The CV levels last applied, to apply only a change.
    cv_applied: [Option<MilliVolts>; CV_CHANNELS],
    /// The trigger levels a generator last applied.
    triggers_applied: [Option<bool>; TRIGGER_CHANNELS],
    played: [MilliVolts; CV_CHANNELS],
    monitor: Monitor,
    scope: Scope,
    /// The last rendered block, the two channels interleaved.
    samples: Vec<f32>,
    pixels: Box<[u8; PIXELS]>,
    scope_view: Box<[i16]>,
    /// What every source carried, for the live map.
    signals: Signals,
}

impl WebSim {
    /// A module freshly powered on, its outputs played at `rate_hz` (taken
    /// as at least 8 kHz), every input at rest.
    #[must_use]
    pub fn new(rate_hz: u32) -> Self {
        let rate_hz = rate_hz.max(MIN_RATE_HZ);
        Self {
            sim: Simulator::new(),
            player: Player::new(rate_hz),
            rate_hz,
            owed: 0,
            holds: [Hold::default(); BUTTONS],
            inputs: Inputs::new(),
            cv_applied: [None; CV_CHANNELS],
            triggers_applied: [None; TRIGGER_CHANNELS],
            played: [0; CV_CHANNELS],
            monitor: Monitor::new(rate_hz),
            scope: Scope::new(rate_hz),
            samples: Vec::with_capacity(2 * MAX_FRAMES),
            pixels: Box::new([0; PIXELS]),
            scope_view: vec![0; CV_CHANNELS * 2 * SCOPE_COLUMNS].into_boxed_slice(),
            signals: Signals::new(),
        }
    }

    /// The simulator, for what this wrapper does not forward.
    pub const fn simulator(&mut self) -> &mut Simulator {
        &mut self.sim
    }

    /// The audio rate the outputs are played at.
    #[must_use]
    pub const fn rate_hz(&self) -> u32 {
        self.rate_hz
    }

    /// Renders `frames` samples (at most [`MAX_FRAMES`]) of the two
    /// channels, interleaved, running the ticks that fall among them.
    pub fn render(&mut self, frames: usize) -> &[f32] {
        self.samples.clear();
        for _ in 0..frames.min(MAX_FRAMES) {
            self.owed += TICK_RATE_HZ;
            while self.owed >= self.rate_hz {
                self.owed -= self.rate_hz;
                self.tick();
            }
            self.played = self.player.play(self.sim.patch());
            self.scope.push(self.played);
            self.samples.extend(self.monitor.mix(self.played));
        }
        &self.samples
    }

    /// How many frames the last [`Self::render`] gave.
    #[must_use]
    pub const fn rendered(&self) -> usize {
        self.samples.len() / 2
    }

    /// One tick: the generators' levels applied, the engine run, the
    /// presses aged.
    fn tick(&mut self) {
        let (cv, triggers) = self.inputs.tick();
        for (channel, level) in cv.into_iter().enumerate() {
            if self.cv_applied[channel] != Some(level) {
                self.cv_applied[channel] = Some(level);
                self.sim.apply(Event::Cv {
                    channel,
                    millivolts: level,
                });
            }
        }
        for (channel, level) in triggers.into_iter().enumerate() {
            if let Some(high) = level
                && self.triggers_applied[channel] != Some(high)
            {
                self.sim.apply(Event::Trigger { channel, high });
            }
            self.triggers_applied[channel] = level;
        }
        self.sim.set_played(self.played);
        self.sim.advance();
        let reading = self.reading();
        self.signals.observe(&reading);
        for (index, hold) in self.holds.iter_mut().enumerate() {
            if !hold.down {
                continue;
            }
            hold.ticks = hold.ticks.saturating_add(1);
            if hold.release_due
                && hold.ticks >= hold.at_least
                && let Some(button) = Button::from_index(index)
            {
                *hold = Hold::default();
                self.sim.apply(Event::Button {
                    button,
                    down: false,
                });
            }
        }
    }

    /// Presses or releases button `index` (panel order: left encoder, right
    /// encoder, `up`, `down`); a release comes no sooner than
    /// [`PRESS_TICKS`] after its press. An index outside `0..4` is ignored.
    pub fn button(&mut self, index: usize, down: bool) {
        let Some(button) = Button::from_index(index) else {
            return;
        };
        let hold = &mut self.holds[index];
        if down {
            if !hold.down {
                *hold = Hold {
                    down: true,
                    at_least: PRESS_TICKS,
                    ..Hold::default()
                };
                self.sim.apply(Event::Button { button, down: true });
            }
            hold.release_due = false;
        } else if hold.down {
            if hold.ticks >= hold.at_least {
                *hold = Hold::default();
                self.sim.apply(Event::Button {
                    button,
                    down: false,
                });
            } else {
                hold.release_due = true;
            }
        }
    }

    /// Presses button `index` long enough for its long action, then
    /// releases it: [`LONG_HOLD_TICKS`] counted in ticks, so the length
    /// does not depend on the page's timers. A button already down is held
    /// that long from its press. An index outside `0..4` is ignored.
    pub fn long_press(&mut self, index: usize) {
        let Some(button) = Button::from_index(index) else {
            return;
        };
        let hold = &mut self.holds[index];
        if !hold.down {
            *hold = Hold {
                down: true,
                ..Hold::default()
            };
            self.sim.apply(Event::Button { button, down: true });
        }
        hold.at_least = LONG_HOLD_TICKS;
        hold.release_due = true;
    }

    /// Presses `up` and `down` together, briefly: the app menu's chord.
    pub fn chord(&mut self) {
        self.sim.chord();
    }

    /// Turns encoder `index` (0 left, 1 right) by `detents`, clockwise when
    /// positive.
    pub fn turn(&mut self, index: usize, detents: i32) {
        if index >= 2 {
            return;
        }
        let detents =
            i8::try_from(detents.clamp(i32::from(i8::MIN), i32::from(i8::MAX))).unwrap_or_default();
        self.sim.apply(Event::Encoder { index, detents });
    }

    /// Raises trigger `channel` briefly, as a pulse; ignored while a
    /// generator drives it.
    pub fn pulse(&mut self, channel: usize) {
        if let Some(trigger) = self.hand_trigger(channel) {
            self.sim.pulse(trigger);
        }
    }

    /// Holds trigger `channel` high or low, as a gate; ignored while a
    /// generator drives it.
    pub fn gate(&mut self, channel: usize, high: bool) {
        if self.hand_trigger(channel).is_some() {
            self.sim.apply(Event::Trigger { channel, high });
        }
    }

    /// The trigger the hand drives at `channel`, if any.
    fn hand_trigger(&self, channel: usize) -> Option<TriggerChannel> {
        (self.inputs.trigger_source(channel)? == TriggerSource::Hand)
            .then(|| TriggerChannel::from_index(channel))
            .flatten()
    }

    /// Sets what drives CV input `channel`, from the next tick.
    pub fn set_cv(&mut self, channel: usize, source: CvSource) {
        self.inputs.set_cv(channel, source);
    }

    /// Sets what drives trigger input `channel`, from the next tick. Back
    /// in the hand, the input falls low.
    pub fn set_trigger(&mut self, channel: usize, source: TriggerSource) {
        if channel >= TRIGGER_CHANNELS {
            return;
        }
        self.inputs.set_trigger(channel, source);
        if source == TriggerSource::Hand {
            self.sim.apply(Event::Trigger {
                channel,
                high: false,
            });
        }
    }

    /// Sends output `index` to `route`.
    pub fn set_route(&mut self, index: usize, route: Route) {
        self.monitor.set_route(index, route);
    }

    /// Sets the monitor's gain, 1 for full scale at 5 V.
    pub const fn set_gain(&mut self, gain: f32) {
        self.monitor.set_gain(gain);
    }

    /// Restarts the module as if freshly powered on; the inputs keep their
    /// sources, and every level is applied again.
    pub fn reset(&mut self) {
        self.sim.reset();
        self.player = Player::new(self.rate_hz);
        self.holds = [Hold::default(); BUTTONS];
        self.cv_applied = [None; CV_CHANNELS];
        self.triggers_applied = [None; TRIGGER_CHANNELS];
        self.played = [0; CV_CHANNELS];
    }

    /// The screen, a byte a pixel (1 lit, 0 dark), row by row.
    pub fn pixels(&mut self) -> &[u8; PIXELS] {
        let frame = self.sim.frame();
        for (y, row) in (0_i32..).zip(self.pixels.as_chunks_mut::<WIDTH>().0) {
            for (x, pixel) in (0_i32..).zip(row.iter_mut()) {
                *pixel = u8::from(frame.pixel(x, y));
            }
        }
        &self.pixels
    }

    /// The outputs' last samples, in millivolts.
    #[must_use]
    pub const fn played(&self) -> [MilliVolts; CV_CHANNELS] {
        self.played
    }

    /// What every source carries after the last tick.
    fn reading(&mut self) -> Reading {
        let triggers = self.triggers_in();
        let cvs = self.cv_in();
        let apps = self.sim.engine_mut().apps();
        let bus = apps.bus();
        let clock = apps.clock();
        let running = clock.is_running();
        Reading {
            lanes: core::array::from_fn(|slot| core::array::from_fn(|port| bus.level(slot, port))),
            cells: CellId::ALL.map(|cell| bus.cell(cell).level()),
            triggers,
            cvs,
            ratios: Ratio::ALL
                .map(|ratio| running && clock.phase(ratio).is_some_and(|phase| phase < HALF_PULSE)),
            reset: clock.reset_is_high(),
            bar: if running {
                Ratio::every(BEATS_A_BAR)
                    .and_then(|bar| clock.phase(bar))
                    .map(|phase| phase / (u32::MAX / BAR_PARTS + 1))
            } else {
                None
            },
        }
    }

    /// What every source carried, and how often each rose since the last
    /// call, laid out as [`crate::signals::SIGNALS_LEN`] says.
    pub fn signals(&mut self) -> [i32; SIGNALS_LEN] {
        self.signals.read()
    }

    /// The level each CV input reads.
    pub fn cv_in(&mut self) -> [MilliVolts; CV_CHANNELS] {
        CvChannel::ALL.map(|channel| self.sim.cv_in(channel))
    }

    /// The level each trigger input reads.
    pub fn triggers_in(&mut self) -> [bool; TRIGGER_CHANNELS] {
        TriggerChannel::ALL.map(|channel| self.sim.trigger_in(channel))
    }

    /// Whether each button is down, in panel order.
    pub fn buttons_held(&mut self) -> [bool; BUTTONS] {
        Button::ALL.map(|button| self.sim.button_held(button))
    }

    /// Ticks run since the start.
    #[must_use]
    pub const fn ticks(&self) -> u64 {
        self.sim.tick_count()
    }

    /// The outputs' scopes, each over its span: for each output,
    /// [`SCOPE_COLUMNS`] pairs of the lowest and the highest level, in the
    /// order they came, in millivolts.
    pub fn scope(&mut self) -> &[i16] {
        self.scope.snapshot(&mut self.scope_view);
        &self.scope_view
    }

    /// Shows the last `millis` milliseconds of output `index` in its scope
    /// (from 1 ms to [`crate::monitor::SCOPE_MAX_MILLIS`]).
    pub fn set_scope_span(&mut self, index: usize, millis: u32) {
        self.scope.set_span(index, millis);
    }

    /// The span output `index`'s scope shows, in milliseconds.
    #[must_use]
    pub fn scope_span(&self, index: usize) -> Option<u32> {
        self.scope.span(index)
    }

    /// Which flash images changed since the last call.
    pub const fn take_unsaved(&mut self) -> Unsaved {
        self.sim.take_unsaved()
    }

    /// Starts recording every input into a scenario.
    pub fn start_recording(&mut self) {
        self.sim.start_recording();
    }

    /// Stops recording; what was recorded, as the terminal simulator
    /// replays it (`cargo sim replay`).
    pub fn stop_recording(&mut self) -> Option<Scenario> {
        self.sim.stop_recording()
    }
}

#[cfg(test)]
mod tests {
    use oc_core::apps::AppId;
    use oc_core::buttons::LONG_PRESS_TICKS;
    use oc_core::platform::Button;
    use oc_sim::Simulator;
    use oc_sim::scenario::Event;
    use oc_sim::simulator::{PRESS_TICKS, SETTLE_TICKS};

    use super::{LONG_HOLD_TICKS, WebSim};
    use crate::inputs::{Clock, CvSource, Lfo, Shape, TriggerSource};
    use crate::monitor::Route;

    /// Renders `millis` milliseconds in blocks of 128, the worklet's.
    fn run(sim: &mut WebSim, millis: u32) -> Vec<f32> {
        let mut samples = Vec::new();
        let frames = usize::try_from(u64::from(sim.rate_hz()) * u64::from(millis) / 1_000).unwrap();
        let mut left = frames;
        while left > 0 {
            let block = left.min(128);
            samples.extend_from_slice(sim.render(block));
            left -= block;
        }
        samples
    }

    #[test]
    fn a_second_of_samples_is_a_thousand_ticks_at_any_rate() {
        for rate in [44_100, 48_000, 96_000, 22_050] {
            let mut sim = WebSim::new(rate);
            let samples = run(&mut sim, 1_000);
            assert_eq!(samples.len(), 2 * rate as usize);
            assert_eq!(sim.ticks(), 1_000, "at {rate} Hz");
            run(&mut sim, 2_000);
            assert_eq!(sim.ticks(), 3_000, "at {rate} Hz");
        }
    }

    /// The pitch of output `A` measured over a second, from its rising
    /// zero crossings.
    fn pitch_of_a(sim: &mut WebSim) -> f64 {
        let rate = f64::from(sim.rate_hz());
        let mut crossings = Vec::new();
        let mut before = 0;
        for index in 0..sim.rate_hz() {
            sim.render(1);
            let level = sim.played()[0];
            if before < 0 && level >= 0 {
                crossings.push(f64::from(index));
            }
            before = level;
        }
        let periods = f64::from(u32::try_from(crossings.len() - 1).unwrap());
        periods * rate / (crossings[crossings.len() - 1] - crossings[0])
    }

    #[test]
    fn tone_plays_its_pitch_at_the_audio_rate() {
        let mut sim = WebSim::new(48_000);
        sim.simulator().skip_splash();
        sim.simulator().select_app(AppId::Tone);
        run(&mut sim, 100);
        let pitch = pitch_of_a(&mut sim);
        // TONE's default note, A4.
        assert!((pitch - 440.0).abs() < 0.5, "{pitch} Hz");
    }

    #[test]
    fn the_sound_reaches_the_speakers() {
        let mut sim = WebSim::new(48_000);
        sim.simulator().skip_splash();
        sim.simulator().select_app(AppId::Tone);
        sim.set_route(0, Route::Both);
        let samples = run(&mut sim, 500);
        let peak = samples
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak > 0.1, "the tone must be heard: {peak}");
        assert!(samples.iter().all(|sample| sample.abs() <= 1.0));
    }

    #[test]
    fn a_click_shorter_than_the_debounce_still_presses() {
        let mut sim = WebSim::new(48_000);
        sim.simulator().skip_splash();
        sim.button(Button::Up.index(), true);
        sim.button(Button::Up.index(), false);
        run(&mut sim, 1);
        assert!(sim.simulator().button_held(Button::Up));
        run(&mut sim, PRESS_TICKS);
        assert!(!sim.simulator().button_held(Button::Up));
    }

    #[test]
    fn a_long_hold_lasts_as_long_as_the_hand() {
        let mut sim = WebSim::new(48_000);
        sim.simulator().skip_splash();
        sim.button(Button::Down.index(), true);
        run(&mut sim, 500);
        assert!(sim.simulator().button_held(Button::Down));
        sim.button(Button::Down.index(), false);
        assert!(!sim.simulator().button_held(Button::Down));
    }

    #[test]
    fn a_long_press_outlasts_the_long_press_threshold_then_lets_go() {
        let mut sim = WebSim::new(48_000);
        sim.simulator().skip_splash();
        sim.long_press(Button::Down.index());
        run(&mut sim, LONG_PRESS_TICKS + 1);
        assert!(sim.simulator().button_held(Button::Down));
        run(&mut sim, SETTLE_TICKS);
        assert!(!sim.simulator().button_held(Button::Down));
    }

    #[test]
    fn a_long_press_does_what_a_click_does_not() {
        let settled = |long: bool| {
            let mut sim = WebSim::new(48_000);
            sim.simulator().skip_splash();
            sim.simulator().select_app(AppId::Tone);
            run(&mut sim, 50);
            if long {
                sim.long_press(Button::Down.index());
            } else {
                sim.button(Button::Down.index(), true);
                sim.button(Button::Down.index(), false);
            }
            run(&mut sim, LONG_HOLD_TICKS + 100);
            sim.pixels().to_vec()
        };
        assert_ne!(settled(true), settled(false));
    }

    #[test]
    fn the_chord_opens_the_menu() {
        let mut sim = WebSim::new(48_000);
        sim.simulator().skip_splash();
        sim.chord();
        run(&mut sim, 50);
        assert!(sim.simulator().menu_is_open());
    }

    #[test]
    fn the_screen_matches_the_terminal_simulator() {
        let mut web = WebSim::new(44_100);
        let mut terminal = Simulator::new();
        for sim in [web.simulator(), &mut terminal] {
            sim.skip_splash();
            sim.apply(Event::Encoder {
                index: 1,
                detents: 3,
            });
        }
        run(&mut web, 200);
        terminal.step_many(web.ticks());
        assert_eq!(web.ticks(), 200);
        let pixels: Vec<u8> = web.pixels().to_vec();
        let frame = terminal.frame();
        for (y, row) in (0_i32..).zip(pixels.chunks(128)) {
            for (x, &pixel) in (0_i32..).zip(row) {
                assert_eq!(pixel == 1, frame.pixel(x, y), "pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn a_generator_drives_its_input_and_the_hand_takes_it_back() {
        let mut sim = WebSim::new(48_000);
        sim.set_cv(
            2,
            CvSource::Lfo(Lfo {
                shape: Shape::Square,
                millihertz: 2_000,
                amplitude: 1_000,
                offset: 1_000,
            }),
        );
        sim.set_trigger(
            0,
            TriggerSource::Clock(Clock {
                decibpm: 1_200,
                width_percent: 50,
            }),
        );
        run(&mut sim, 100);
        assert_eq!(sim.cv_in()[2], 2_000);
        assert!(sim.triggers_in()[0]);
        sim.pulse(0);
        sim.gate(0, false);
        assert!(
            sim.triggers_in()[0],
            "the hand cannot touch a clocked input"
        );
        run(&mut sim, 200);
        assert_eq!(sim.cv_in()[2], 0);
        assert!(!sim.triggers_in()[0]);

        sim.set_trigger(0, TriggerSource::Hand);
        sim.set_cv(2, CvSource::Hand(-700));
        run(&mut sim, 400);
        assert_eq!(sim.cv_in()[2], -700);
        assert!(
            !sim.triggers_in()[0],
            "a clock stopped leaves its input low"
        );
        sim.gate(0, true);
        assert!(sim.triggers_in()[0]);
    }

    /// Issue #84's session: CV2 at 2 V, a second run, a second recorded.
    /// The scenario, read back as the terminal reads the file, must replay
    /// to the outputs the page played, on a module holding the same applet
    /// (the applets chosen are not inputs, and stay out of a recording).
    #[test]
    fn a_recording_replays_what_was_heard() {
        use oc_sim::scenario::Scenario;

        let mut web = WebSim::new(48_000);
        let mut terminal = Simulator::new();
        for sim in [web.simulator(), &mut terminal] {
            sim.skip_splash();
            sim.select_app(AppId::Diagnostic);
        }
        web.set_cv(1, CvSource::Hand(2_000));
        run(&mut web, 1_000);
        web.start_recording();
        run(&mut web, 1_000);
        let text = web.stop_recording().unwrap().to_string();
        let scenario: Scenario = text.parse().unwrap();

        terminal.replay(&scenario);

        assert_eq!(terminal.tick_count(), web.ticks());
        assert_eq!(web.played()[1], 2_000, "the session heard CV2");
        assert_eq!(terminal.cv_out(), web.played(), "{text}");
    }

    #[test]
    fn a_reset_plays_the_splash_again_and_keeps_the_inputs() {
        let mut sim = WebSim::new(48_000);
        sim.set_cv(1, CvSource::Hand(1_500));
        run(&mut sim, 10);
        sim.reset();
        run(&mut sim, 10);
        assert_eq!(sim.cv_in()[1], 1_500);
        assert_eq!(sim.played(), [0; 4]);
    }

    #[test]
    fn images_kept_by_the_host_come_back_after_a_restart() {
        use oc_core::patch::store::Started;
        use oc_core::patch::{PatchName, PatchOutcome, PatchRequest, PatchSlot};
        use oc_core::settings::LoadOutcome;

        let mut first = WebSim::new(48_000);
        assert_eq!(
            first.simulator().keep_settings_image(None),
            Ok(LoadOutcome::Empty)
        );
        assert_eq!(
            first.simulator().keep_patches_image(None),
            Ok(Started::Fresh)
        );
        first.simulator().skip_splash();
        first.simulator().select_app(AppId::Scope);
        let slot = PatchSlot::ALL[2];
        first
            .simulator()
            .request_patch(PatchRequest::Save(slot, PatchName::default_for(slot)));
        run(&mut first, 10);
        let unsaved = first.take_unsaved();
        assert!(unsaved.patches && !unsaved.settings);
        assert!(!first.take_unsaved().patches, "read once");
        let image = first.simulator().patches_image().to_vec();

        let mut second = WebSim::new(48_000);
        assert_eq!(
            second.simulator().keep_patches_image(Some(&image)),
            Ok(Started::Loaded(slot, PatchOutcome::Loaded))
        );
        assert_eq!(second.simulator().current_app(), AppId::Scope);
        assert!(
            second
                .simulator()
                .keep_patches_image(Some(b"short"))
                .is_err()
        );
    }
}
