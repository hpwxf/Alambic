//! The tick loop shared by every backend.
//!
//! [`Engine::tick`] is the single function the firmware, the simulator and the
//! VCV Rack module call. Everything that happens inside it — acquisition,
//! state update, output, rendering — is identical in the three environments,
//! which is what makes a test written against the simulator meaningful for the
//! hardware.
//!
//! A tick runs the signal path every time and does at most one thing for the
//! screen: nothing, draw a frame, or send one page of the frame already drawn
//! ([`Display::page_count`]). Drawing and a whole frame together outlast a
//! 1 kHz period on the module, so a paged display gets its frame over the
//! ticks after the drawing, and the next frame waits for the last page
//! (journal/D-023, option C+; `docs/agents/firmware.md`, "The screen").

use crate::acceleration::{Gain, Pace};
use crate::apps::sound::{Params, Sound};
use crate::apps::{App, AppHost, AppId, MAX_INSTANCES};
use crate::apps::{InputSnapshot, TickContext};
use crate::audio::{Route, Routed};
use crate::buttons::{ButtonEvents, ButtonReader};
use crate::calibration::Calibration;
use crate::framebuffer::FrameBuffer;
use crate::gfx::controls::instance_marks;
use crate::global::{GlobalOutcome, GlobalPage};
use crate::menu::{Menu, MenuEntry, MenuOutcome};
use serde::{Deserialize, Serialize};

use crate::patch::{Malformed, PatchDirectory, PatchOutcome, PatchRequest, Restored};
use crate::patches::{PatchPage, PatchPageOutcome};
use crate::platform::{
    AnalogIn, AnalogOut, Button, CV_CHANNELS, Clock, ControlEvents, Controls, CvChannel, DigitalIn,
    Display, ENCODERS, MilliVolts, TRIGGER_CHANNELS, TriggerChannel,
};
use crate::playback::Patch;
use crate::profile::{Profile, Stage};
use crate::render_cache::RenderCache;
use crate::replace::{Choice, ReplacePage};
use crate::routing::{RoutingOutcome, RoutingPage};
use crate::screensaver::Screensaver;
use crate::settings::{ChordPage, ScreensaverDelay, Settings};
use crate::shared::SharedId;
use crate::shared::page::{ClockCellsPage, Origin};
use crate::splash::SplashScreen;
use crate::system::{Line, SystemOutcome, SystemScreen};
use crate::toast::{Notice, SaveOutcome, Toast};
use crate::version::{self, About, NoticeOutcome, StoredFormats, VersionOutcome};
use crate::wizard::{CalibrationWizard, WizardOutcome};

/// Upper bound reported for a tick duration, in microseconds.
///
/// A clock that jumps backwards, or one whose 64-bit microsecond counter
/// wraps, must not turn into an absurd duration on screen.
const MAX_REPORTED_DURATION_MICROS: u32 = 1_000_000;

/// Default number of ticks between two screen redraws.
///
/// One means "redraw on every tick", which is what tests and the simulator
/// want. Benchmarks show that drawing the screen costs roughly a thousand
/// times more than updating the applet state, while an OLED panel cannot show
/// more than about sixty frames per second, so the firmware raises this to
/// spend its 1 kHz budget on the signal path instead.
pub const DEFAULT_RENDER_INTERVAL: u32 = 1;

/// The most ticks a frame of the applet in front waits for it to prepare
/// ([`crate::apps::App::prepare`]), a step a tick, before it is drawn
/// whatever: a bound on how late it may come when what it is prepared from
/// keeps changing (journal/D-071).
pub const MAX_PREPARE_TICKS: u32 = 8;

/// How long the encoders must stay still after a turn stopped the
/// screensaver before they reach the applet again: a hand turns a few
/// detents over tens of milliseconds, and the rest of the turn that woke
/// the screen is not the applet's either (journal/D-070).
pub const WAKE_QUIET_MICROS: u32 = 150_000;

#[cfg(test)]
mod delay_tests {
    use super::delay_ticks;

    #[test]
    fn a_delay_in_time_is_rounded_up_to_whole_ticks() {
        assert_eq!(delay_ticks(0, 1_000), 0);
        assert_eq!(delay_ticks(1_000, 1_000), 1);
        assert_eq!(delay_ticks(1_500, 1_000), 2, "never shorter than asked");
        assert_eq!(delay_ticks(1_000, 500), 2, "twice as many at 2 kHz");
        assert_eq!(delay_ticks(31_000, 500), 62);
        assert_eq!(delay_ticks(u16::MAX, 1), crate::apps::MAX_TRIGGER_DELAY);
    }
}

/// Ticks a second on every backend; the rate of a voice played once a tick,
/// as the simulator's is.
pub const TICK_RATE_HZ: u32 = 1_000;

/// How a write the host asked for went (journal/D-028, D-060): what the
/// probe answers once the backend has served it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stored {
    /// A request of the patch slots.
    Patch(PatchOutcome),
    /// A save of the settings.
    Settings(SaveOutcome),
}

/// A request of the host refused while the panel holds what it would
/// write: a request of the patch page waiting, or settings still drafted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy;

/// Outcome of one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickReport {
    /// Clock reading taken at the start of the tick.
    pub timestamp_micros: u64,
    /// Microseconds elapsed since the previous tick, zero on the first one.
    pub elapsed_micros: u32,
    /// Time spent inside this tick, in microseconds.
    pub duration_micros: u32,
    /// Number of ticks executed since the engine was created.
    pub tick_count: u64,
    /// Levels the CV outputs carried when this tick started, as the backend
    /// played them ([`Engine::write_outputs`], [`Engine::set_played`]): one
    /// tick behind [`Engine::params`] (journal/D-040).
    pub cv_out: [MilliVolts; CV_CHANNELS],
    /// Whether the screen was redrawn during this tick. A one-page display
    /// was also sent the frame; a paged one gets it over the next ticks.
    pub rendered: bool,
}

/// Which screen currently owns the display.
///
/// The boot animation and the app menu both take the panel away from the
/// running applet, but for different reasons and at different costs: the splash
/// screen also holds the outputs at rest, while the menu lets the applet keep
/// running underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// The boot animation, before any applet runs.
    Splash,
    /// The running applet.
    App,
    /// The app picker.
    Menu,
    /// The links of the slot whose applet the menu would replace, before
    /// it does (journal/D-048, revision R5).
    Replace,
    /// The routing page of the applet with the focus (journal/D-046).
    Routing,
    /// The global settings page (journal/D-054).
    Global,
    /// The shared sources, from the global page or from an input that reads
    /// one (journal/D-074).
    ClockCells,
    /// The module's patches, from the global page (journal/D-060).
    Patches,
    /// The system settings; the applets play on behind it (journal/D-026,
    /// revision of 2026-12-04).
    System,
    /// The calibration wizard; the applet is paused and the wizard drives
    /// the outputs.
    Calibration,
    /// What runs and what is stored, from the global page or the notice
    /// (journal/D-076).
    Version,
    /// After the splash, what is stored in an older format than this
    /// firmware's, until a click (journal/D-076).
    Notice,
    /// The screensaver, from the global page, or by itself over the
    /// applet's screen once the panel has gone untouched for `SETUP`'s
    /// delay, until a button is pressed or an encoder turned; the applets
    /// play on behind it. Its state lives
    /// here, so that nothing of it is kept while it is off (journal/D-070).
    Screensaver(Screensaver),
}

/// Drives the applets against a platform.
#[derive(Debug)]
pub struct Engine<A, O, D, C, K, S> {
    analog_in: A,
    analog_out: O,
    digital_in: D,
    controls: C,
    clock: K,
    display: S,
    settings: Settings,
    apps: AppHost,
    splash: SplashScreen,
    /// Short commit hash, `-dirty` if the tree differed, empty until a
    /// backend sets it: drawn by the splash and the settings screens.
    build_id: &'static str,
    /// The probe's protocol, set by a backend that speaks it: drawn by the
    /// page `VERSION`.
    protocol: Option<u16>,
    /// The format of the settings the backend found in its store, `None`
    /// for none; this firmware's once saved (journal/D-076).
    stored_settings: Option<u8>,
    menu: Menu,
    replace: ReplacePage,
    routing: RoutingPage,
    global: GlobalPage,
    clock_cells: ClockCellsPage,
    patches: PatchPage,
    system: SystemScreen,
    wizard: CalibrationWizard,
    /// What the settings screen, the wizard and the patch page are left for,
    /// nothing kept: the global page they were opened from, its line still
    /// picked, or the applet, after a power-up gesture or the encoders' chord.
    opened_from: Screen,
    /// Raw ADC code of each input on the last tick, for the wizard.
    raw_codes: [u16; CV_CHANNELS],
    buttons: ButtonReader,
    /// How fast each encoder turns, for its acceleration (journal/D-059).
    paces: [Pace; ENCODERS],
    /// Microseconds the encoders are still swallowed for, after a turn
    /// stopped the screensaver: [`WAKE_QUIET_MICROS`] again at each detent.
    waking: u32,
    /// Microseconds of the ticks' time since the panel was last touched,
    /// held at the most a `u32` counts, which outlasts the longest
    /// [`ScreensaverDelay`]: what starts the screensaver by itself
    /// (journal/D-070).
    idle_micros: u32,
    /// The buttons as last seen during the splash screen: what is still held
    /// when it ends picks the boot gesture.
    boot_buttons: ButtonEvents,
    /// Contrast last sent to the display, so it is only sent on change.
    applied_contrast: Option<u8>,
    /// Set when the settings screen saved; taken by the backend.
    save_requested: bool,
    /// What the patch page asked for; taken by the backend
    /// ([`crate::patch::serve`]).
    patch_request: Option<PatchRequest>,
    /// Whether the patch request waiting is the host's, whose outcome it
    /// waits for (journal/D-060).
    host_patch: bool,
    /// Whether a settings save waiting was asked by the host, which waits
    /// for its outcome (journal/D-028).
    host_save: bool,
    /// How the host's last write went, until its probe session takes it.
    host_outcome: Option<Stored>,
    /// The message drawn over the screen, such as a save's outcome.
    toast: Option<Toast>,
    /// What the drawing of the screen in front hands on from one tick to
    /// the next within a frame (journal/D-071).
    render_cache: RenderCache,
    /// Where the time of the ticks went (journal/D-029).
    profile: Profile,
    /// Fine counter at the start of the previous tick, for the period.
    previous_fine: Option<u32>,
    /// Levels a host probe holds on the outputs (journal/D-029).
    forced_outputs: [Option<MilliVolts>; CV_CHANNELS],
    /// What the outputs carry since the last tick (journal/D-033, D-046).
    patch: Patch,
    /// Moves on whenever [`Self::patch`] changes.
    /// What the outputs last played, as the backend reported it.
    played: [MilliVolts; CV_CHANNELS],
    screen: Screen,
    tick_count: u64,
    previous_micros: Option<u64>,
    last_duration_micros: u32,
    render_interval: u32,
    ticks_since_render: u32,
    /// The ticks the applet in front has prepared its next frame on, the
    /// frame due and not drawn yet.
    preparing: u32,
    /// The page of the last drawn frame still to send, on a paged display.
    next_page: Option<usize>,
    /// How long a tick of the backend lasts, in microseconds.
    tick_period_micros: u32,
}

/// How long a tick lasts unless the backend says otherwise: the simulator
/// and Rack run at 1 kHz, as the firmware does today.
pub const DEFAULT_TICK_PERIOD_MICROS: u32 = 1_000;

/// `micros` of trigger delay in ticks of `period` microseconds, rounded up
/// so that the delay is never shorter than asked, and at most
/// [`crate::apps::MAX_TRIGGER_DELAY`] (journal/D-055).
#[must_use]
pub fn delay_ticks(micros: u16, period: u32) -> u8 {
    let ticks = u32::from(micros).div_ceil(period.max(1));
    u8::try_from(ticks)
        .unwrap_or(u8::MAX)
        .min(crate::apps::MAX_TRIGGER_DELAY)
}

impl<A, O, D, C, K, S> Engine<A, O, D, C, K, S>
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
{
    /// Builds an engine over the given platform implementations, with the
    /// default settings and every slot empty, as the module starts without
    /// a patch (journal/D-060, revision of 2026-12-06): [`Self::without_apps`]
    /// then [`Self::apply_settings`].
    pub fn new(
        analog_in: A,
        analog_out: O,
        digital_in: D,
        controls: C,
        clock: K,
        display: S,
    ) -> Self {
        let mut engine =
            Self::without_apps(analog_in, analog_out, digital_in, controls, clock, display);
        engine.apply_settings(Settings::DEFAULT);
        engine
    }

    /// Builds an engine whose slots are all empty, for a backend that moves
    /// it into its place before applying its settings
    /// ([`Self::apply_settings`]) and loading its last patch
    /// ([`crate::patch::start`]). Choosing an applet builds it on the
    /// stack, under every frame still on it: under the engine's own
    /// temporary value (≈ 4.4 KiB on the firmware), that was the deepest
    /// path of the firmware's stack (journal/D-038, revision of
    /// 2026-11-27).
    pub fn without_apps(
        analog_in: A,
        analog_out: O,
        digital_in: D,
        controls: C,
        clock: K,
        display: S,
    ) -> Self {
        let profile = Profile::new(clock.fine_per_micro());
        Self {
            analog_in,
            analog_out,
            digital_in,
            controls,
            clock,
            display,
            settings: Settings::DEFAULT,
            apps: AppHost::EMPTY,
            splash: SplashScreen::new(),
            build_id: "",
            protocol: None,
            stored_settings: None,
            menu: Menu::new(),
            replace: ReplacePage::new(),
            routing: RoutingPage::new(),
            global: GlobalPage::new(),
            clock_cells: ClockCellsPage::new(),
            patches: PatchPage::new(),
            system: SystemScreen::new(),
            wizard: CalibrationWizard::new(),
            opened_from: Screen::App,
            raw_codes: [0; CV_CHANNELS],
            buttons: ButtonReader::new(),
            boot_buttons: ButtonEvents::default(),
            applied_contrast: None,
            save_requested: false,
            patch_request: None,
            host_patch: false,
            host_save: false,
            host_outcome: None,
            toast: None,
            render_cache: RenderCache::Empty,
            profile,
            previous_fine: None,
            forced_outputs: [None; CV_CHANNELS],
            patch: Patch::single(Params::REST, Route::IDENTITY),
            played: [0; CV_CHANNELS],
            screen: Screen::Splash,
            tick_count: 0,
            previous_micros: None,
            paces: [Pace::new(); ENCODERS],
            waking: 0,
            idle_micros: 0,
            last_duration_micros: 0,
            render_interval: DEFAULT_RENDER_INTERVAL,
            ticks_since_render: 0,
            preparing: 0,
            next_page: None,
            tick_period_micros: DEFAULT_TICK_PERIOD_MICROS,
        }
    }

    /// Tells the engine how long its backend's tick lasts, so that what is
    /// set as a time (the trigger delay, journal/D-055) is counted in ticks
    /// of that length: one millisecond unless told otherwise, as the
    /// simulator and Rack run. Values below one are treated as one.
    pub const fn set_tick_period_micros(&mut self, micros: u32) {
        self.tick_period_micros = if micros == 0 { 1 } else { micros };
        self.system.set_delay_step_micros(self.tick_period_micros);
    }

    /// The period of a tick the engine counts on, in microseconds.
    #[must_use]
    pub const fn tick_period_micros(&self) -> u32 {
        self.tick_period_micros
    }

    /// Redraws the screen once every `ticks` ticks.
    ///
    /// Values below one are treated as one. Changing this affects only when the
    /// screen is refreshed; the signal path runs on every tick regardless.
    pub const fn set_render_interval(&mut self, ticks: u32) {
        self.render_interval = if ticks == 0 { 1 } else { ticks };
        self.ticks_since_render = 0;
    }

    /// Current number of ticks between two redraws.
    #[must_use]
    pub const fn render_interval(&self) -> u32 {
        self.render_interval
    }

    /// Runs one complete cycle: acquire, update, output, render.
    ///
    /// While the boot splash screen has not yet finished tracing its border
    /// around the screen, this instead runs `tick_splash`: no applet sees
    /// any input and the outputs stay at rest, so nothing downstream can react to a signal before the module
    /// has visibly finished starting up.
    pub fn tick(&mut self) -> TickReport {
        self.tick_with(&mut [])
    }

    /// [`Self::tick`] with the arena `memory` lent for this tick: to the
    /// applet that holds its lease, to record into and to draw from
    /// (journal/D-062). The backend owns it, beside the engine, and lends
    /// the same one on every tick: [`crate::arena::ARENA_WORDS`] words.
    pub fn tick_with(&mut self, memory: &mut [i16]) -> TickReport {
        let tick_mark = self.clock.fine_count();
        if let Some(previous) = self.previous_fine {
            self.profile.record_period(tick_mark.wrapping_sub(previous));
        }
        self.previous_fine = Some(tick_mark);
        let started = self.clock.now_micros();
        let elapsed = self.elapsed_since_previous(started);
        if let Some(toast) = &mut self.toast
            && !toast.advance(elapsed)
        {
            self.toast = None;
        }
        self.previous_micros = Some(started);
        self.tick_count = self.tick_count.wrapping_add(1);

        if self.screen == Screen::Splash {
            let report = self.tick_splash(started, elapsed);
            self.record_since(Stage::Tick, tick_mark);
            if self.splash.is_done() {
                self.screen = self.after_boot();
                // A button still held was pressed over the splash: its
                // release is not the next screen's (journal/D-021).
                self.buttons.swallow();
                // The splash redraws on every tick; the profile describes
                // the module running, from here on. The period too: the
                // next one must not span this long splash tick.
                self.profile.clear();
                self.previous_fine = None;
            }
            return report;
        }

        let mark = self.clock.fine_count();
        let mut snapshot = self.acquire(elapsed);
        self.record_since(Stage::Acquire, mark);
        // Read as the backend gave them, before any page or the screensaver
        // takes them (journal/D-070).
        let touched = panel_touched(snapshot.controls);
        // The settings screen and the wizard read the encoders as wired (see
        // `crate::system`); everything else follows the reversal setting.
        let wired = snapshot.controls.encoder_delta;
        if !self.reads_wired_encoders() {
            self.reverse_encoders(&mut snapshot);
        }
        self.measure_pace(&mut snapshot);
        let panel_was_taken = self.panel_taken();
        self.route_panel(&snapshot, wired);
        // The click that closed the menu launched the applet, the click on
        // the settings' `SAVE` or the wizard's last step was theirs, and the
        // press that closed the routing page was its: it is not also the
        // applet's, nor is its release a tap (journal/D-021).
        if panel_was_taken && !self.panel_taken() {
            snapshot.silence_controls();
            self.buttons.swallow();
        }
        self.swallow_waking_turn(&mut snapshot);
        self.start_screensaver_when_idle(touched, elapsed);

        // The applet keeps running while the menu is up: time advances, the
        // inputs still reach it and its outputs stay live. Only the panel
        // changes hands, so picking an app cannot also move the applet's own
        // selection behind the menu; the same behind the routing page, the
        // global page and the settings screen. Only the calibration wizard
        // pauses it, for it drives the outputs itself.
        if self.panel_taken() {
            snapshot.silence_controls();
        }
        self.apps.set_trigger_delay(delay_ticks(
            self.settings.trigger_delay_micros,
            self.tick_period_micros,
        ));
        let mark = self.clock.fine_count();
        self.update_params(&snapshot, memory);
        self.record_since(Stage::Update, mark);
        // The submenu of an assignment belongs to the applet, the page of the
        // cell it reads to the engine: asked for during the update, it opens
        // now (journal/D-074).
        if let Some(cell) = self.apps.take_cell_asked()
            && matches!(self.screen, Screen::App)
        {
            self.clock_cells
                .open_on(SharedId::Cell(cell), Origin::Submenu);
            self.screen = Screen::ClockCells;
        }
        let outputs = self.played;

        // A tick either draws the screen or sends one page of it, never both:
        // drawing and a whole frame together outlast a period (journal/D-023,
        // option C+). The next frame waits for the last page.
        self.ticks_since_render = self.ticks_since_render.saturating_add(1);
        let sending = self.next_page.is_some();
        // The screensaver draws at its own pace, whatever the render
        // interval, a step a tick, and only on a tick that has used less
        // than half its period: a step is split to take less than the other
        // half, and a heavy applet's tick puts it off to the next
        // (journal/D-070).
        let due = if let Screen::Screensaver(saver) = &mut self.screen {
            saver.advance(elapsed);
            let used = self.clock.now_micros().wrapping_sub(started);
            saver.busy() && used < u64::from(self.tick_period_micros / 2)
        } else {
            self.ticks_since_render >= self.render_interval
        };
        if let Some(page) = self.next_page {
            let mark = self.clock.fine_count();
            self.display.present_page(page);
            self.record_since(Stage::Page, mark);
            self.next_page = Some(page + 1).filter(|&next| next < self.display.page_count());
        }
        let rendered = !sending && self.draw_when_due(due, &outputs, memory);
        if rendered {
            self.prepare_frame();
            if self.display.page_count() > 1 {
                self.next_page = Some(0);
            } else {
                self.send_frame();
            }
        }

        let duration = clamp_duration(self.clock.now_micros().wrapping_sub(started));
        self.last_duration_micros = duration;
        self.record_since(Stage::Tick, tick_mark);

        TickReport {
            timestamp_micros: started,
            elapsed_micros: elapsed,
            duration_micros: duration,
            tick_count: self.tick_count,
            cv_out: outputs,
            rendered,
        }
    }

    /// What the outputs carry from this tick on, from the screen in charge,
    /// then the levels a probe holds: written into the engine's patch,
    /// which counts what changed (journal/D-040).
    fn update_params(&mut self, snapshot: &InputSnapshot, memory: &mut [i16]) {
        // The applets play on behind every page but the wizard, the settings
        // screen included: none of its lines touches the outputs
        // (journal/D-026, revision of 2026-12-04).
        let parts = if self.screen == Screen::Calibration {
            alone(Params::levels([self.wizard.output_level(); CV_CHANNELS]))
        } else {
            self.apps.update_with_memory(snapshot, memory)
        };
        self.patch.set_parts(&parts);
        // The wizard measures the outputs it drives: a forced level would
        // calibrate against the wrong voltage.
        let calibrating = self.screen == Screen::Calibration;
        for (index, forced) in self.forced_outputs.into_iter().enumerate() {
            self.patch.hold(index, forced.filter(|_| !calibrating));
        }
    }

    /// Runs one tick of the boot animation.
    ///
    /// Control input is drained so it is not replayed in one lump once the
    /// applets take over, but otherwise ignored; the outputs stay
    /// at rest and the animation is rendered on every tick, regardless of
    /// [`Self::render_interval`], so the border traces smoothly.
    fn tick_splash(&mut self, started: u64, elapsed: u32) -> TickReport {
        let controls = self.controls.poll();
        self.boot_buttons = self.buttons.update(&controls);
        self.splash.advance(elapsed);

        let outputs = self.played;
        self.rest_patch();

        let mark = self.clock.fine_count();
        self.splash.render(self.display.frame_mut(), self.build_id);
        self.record_since(Stage::Render, mark);
        // Whole, on every tick: the splash keeps the outputs at rest, so its
        // long ticks hold nothing back.
        self.prepare_frame();
        self.send_frame();

        let duration = clamp_duration(self.clock.now_micros().wrapping_sub(started));
        self.last_duration_micros = duration;

        TickReport {
            timestamp_micros: started,
            elapsed_micros: elapsed,
            duration_micros: duration,
            tick_count: self.tick_count,
            cv_out: outputs,
            rendered: true,
        }
    }

    /// Puts the module back as it starts without a patch, as `PATCH RESET`
    /// does but without its notice: for a host that replaces the stored
    /// patches by some with none to load, VCV Rack's undo of a load among
    /// them (journal/D-015, R5). The stored patches are not
    /// touched.
    pub fn reset_patch(&mut self) {
        self.apps.reset_patch();
    }

    /// Restarts the engine as if freshly powered on: every slot emptied
    /// (journal/D-060, revision of 2026-12-06) and the boot splash screen
    /// played again before normal execution resumes.
    ///
    /// This is what a host should call for its own "Initialize" action (VCV
    /// Rack's `Module::onReset`, for instance), so the module confirms its
    /// identity on screen the same way after a manual reset as after a power
    /// cycle.
    pub fn reset(&mut self) {
        self.apps = AppHost::EMPTY;
        self.splash.reset();
        self.menu.reset();
        self.system = SystemScreen::new();
        self.wizard = CalibrationWizard::new();
        self.buttons = ButtonReader::new();
        self.boot_buttons = ButtonEvents::default();
        self.screen = Screen::Splash;
        self.render_cache = RenderCache::Empty;
        self.idle_micros = 0;
        self.tick_count = 0;
        self.previous_micros = None;
        self.previous_fine = None;
        self.forced_outputs = [None; CV_CHANNELS];
        self.rest_patch();
        // The backend's voice restarts at rest too (`testing::MockEngine`).
        self.played = [0; CV_CHANNELS];
        self.last_duration_micros = 0;
        self.ticks_since_render = 0;
        self.preparing = 0;
        self.next_page = None;
    }

    /// Where the time of the ticks went since the boot splash ended or the
    /// last [`Profile::clear`] (journal/D-029).
    #[must_use]
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    /// The profile, for a backend to add its own stages
    /// ([`Stage::Sample`], [`Stage::Usb`]), set the
    /// expected period or clear it.
    pub const fn profile_mut(&mut self) -> &mut Profile {
        &mut self.profile
    }

    /// Holds `channel` at `level` from the next tick, whatever drives it, or
    /// releases it (`None`); for a host probe testing the outputs
    /// (journal/D-029). Ignored by the boot splash, which keeps the outputs
    /// at rest, and by the calibration wizard, which must measure the levels
    /// it sets itself. [`Self::reset`] releases every output.
    pub const fn force_output(&mut self, channel: CvChannel, level: Option<MilliVolts>) {
        self.forced_outputs[channel.index()] = level;
    }

    /// What the audio side plays of the applet with the focus since the last
    /// tick (journal/D-033, D-046): what it published, a level no jack gets
    /// at 0 V; with more ports than lanes, the levels of those routed, each
    /// on the lane of its jack's rank. What the outputs carry is
    /// [`Self::patch`].
    #[must_use]
    pub const fn params(&self) -> &Params {
        &self.patch.parts()[self.apps.focused_slot()].params
    }

    /// What the outputs carry since the last tick: each slot's parameters
    /// and route, levels held by the probe included; what a backend's
    /// voices render at their own rate ([`crate::audio::Player`],
    /// journal/D-040, D-046). The engine renders none.
    #[must_use]
    pub const fn patch(&self) -> &Patch {
        &self.patch
    }

    /// The levels the outputs carry, as a backend that plays them itself
    /// played them, for the next tick to report: Rack, or the module's audio
    /// interrupt, which write no output of the engine (journal/D-040).
    pub const fn set_played(&mut self, levels: [MilliVolts; CV_CHANNELS]) {
        self.played = levels;
    }

    /// Every output at rest: the first slot at rest along the identity,
    /// the others empty, nothing held.
    fn rest_patch(&mut self) {
        self.patch.set_parts(&alone(Params::REST));
        for index in 0..CV_CHANNELS {
            self.patch.hold(index, None);
        }
    }

    /// The levels held by [`Self::force_output`].
    #[must_use]
    pub const fn forced_outputs(&self) -> &[Option<MilliVolts>; CV_CHANNELS] {
        &self.forced_outputs
    }

    /// The raw ADC code of each input on the last tick.
    #[must_use]
    pub const fn raw_codes(&self) -> &[u16; CV_CHANNELS] {
        &self.raw_codes
    }

    /// Records the time since `mark`, a fine count read earlier, as one
    /// duration of `stage`.
    fn record_since(&mut self, stage: Stage, mark: u32) {
        let fine = self.clock.fine_count().wrapping_sub(mark);
        self.profile.record(stage, fine);
    }

    /// Sets the build identifier drawn under the version on the splash screen,
    /// and after it in the title of the settings screen (short commit hash,
    /// `-dirty` if the tree differed). Each backend passes the `OC_BUILD_ID`
    /// its build script computed (journal/D-025); it survives
    /// [`Self::reset`].
    pub const fn set_build_id(&mut self, build_id: &'static str) {
        self.build_id = build_id;
    }

    /// The build identifier set by the backend, empty if none.
    #[must_use]
    pub const fn build_id(&self) -> &'static str {
        self.build_id
    }

    /// Sets the probe's protocol version, for the page `VERSION`: only the
    /// module speaks it (journal/D-076). It survives
    /// [`Self::reset`].
    pub const fn set_protocol_version(&mut self, version: u16) {
        self.protocol = Some(version);
    }

    /// Sets the format of the settings the backend found in its store,
    /// `None` for none: older than [`crate::settings::FORMAT`], the notice
    /// shows after the splash. It survives [`Self::reset`].
    pub const fn set_stored_settings_format(&mut self, format: Option<u8>) {
        self.stored_settings = format;
    }

    /// The formats of what the store holds: the settings', as the backend
    /// last told, and the oldest of the patches'.
    #[must_use]
    pub fn stored_formats(&self) -> StoredFormats {
        StoredFormats {
            settings: self.stored_settings,
            patches: self.patches.directory().oldest_format(),
        }
    }

    /// What the page `VERSION` shows.
    #[must_use]
    pub fn about(&self) -> About {
        About {
            build_id: self.build_id,
            protocol: self.protocol,
            stored: self.stored_formats(),
        }
    }

    /// Skips straight past the boot splash screen, as if it had already run
    /// its course.
    ///
    /// Meant for hosts and tests that have no use for the boot animation;
    /// production backends should let it play out instead.
    pub const fn skip_splash(&mut self) {
        self.splash.finish();
        self.screen = Screen::App;
    }

    /// Opens, closes and drives the app menu from this tick's panel input.
    ///
    /// The chord opens the menu from the applet's screen, and is handled
    /// before navigation: the tick that opens the menu must not also move its
    /// highlight. On a page it does nothing: the left switch alone leaves a
    /// page (journal/D-075).
    fn route_panel(&mut self, snapshot: &InputSnapshot, wired: [i8; 2]) {
        if snapshot.buttons.menu_chord() && matches!(self.screen, Screen::App | Screen::Splash) {
            self.menu.open(self.apps.current());
            self.screen = Screen::Menu;
            return;
        }

        match self.screen {
            Screen::Menu => {
                match self
                    .menu
                    .update(&snapshot.buttons, snapshot.controls.encoder_delta)
                {
                    // Another applet for a slot with links asks first
                    // (journal/D-048, revision R5).
                    Some(MenuOutcome::Launch(chosen))
                        if chosen != self.apps.current()
                            && self.apps.wires(self.apps.focus()).next().is_some() =>
                    {
                        self.replace.open(chosen);
                        self.screen = Screen::Replace;
                    }
                    Some(MenuOutcome::Launch(chosen)) => {
                        self.apps.select(chosen);
                        self.screen = Screen::App;
                    }
                    Some(MenuOutcome::Close) => self.screen = Screen::App,
                    None => {}
                }
            }
            Screen::Replace => self.route_replace(snapshot),
            Screen::System => self.route_system(&snapshot.buttons, wired),
            Screen::Calibration => self.route_wizard(&snapshot.buttons, wired),
            // A short `up` or `down` moves the focus to the applet left or
            // right, from the last round to the first and back, on the
            // applet's screen as on its routing page; a long `up` opens that
            // page (journal/D-046), a long `down` the global settings page
            // (journal/D-054), the encoders' chord the page `SETUP` names;
            // the left switch alone closes each (journal/D-075).
            Screen::App => {
                self.move_focus(&snapshot.buttons);
                if snapshot.buttons.long_pressed(Button::Up) {
                    self.open_page(ChordPage::Routing, Screen::App);
                } else if snapshot.buttons.long_pressed(Button::Down) {
                    self.open_global();
                } else if snapshot.buttons.encoder_chord() {
                    self.open_by_chord();
                }
            }
            Screen::Global => self.route_global(snapshot),
            Screen::Version => self.route_version(snapshot),
            Screen::Notice => self.route_notice(snapshot),
            Screen::ClockCells => self.route_clock_cells(snapshot),
            Screen::Patches => self.route_patches(snapshot),
            // Any button or a turn of either encoder wakes the screen, and
            // does nothing else: the applet gets the panel back once that
            // button is released, or once the encoders have been still a
            // moment (journal/D-070).
            Screen::Screensaver(_) => {
                let turned = snapshot
                    .controls
                    .encoder_delta
                    .iter()
                    .any(|&detents| detents != 0);
                if turned {
                    self.waking = WAKE_QUIET_MICROS;
                }
                if turned || snapshot.buttons.touched() {
                    self.screen = Screen::App;
                }
            }
            Screen::Routing => {
                if self.move_focus(&snapshot.buttons) {
                    self.routing.open();
                } else {
                    self.route_routing(snapshot);
                }
            }
            Screen::Splash => {}
        }
    }

    /// Draws the screen when a frame is `due` or the applet in front is
    /// preparing one, a step of its preparation first if it has one:
    /// whether a frame was drawn.
    fn draw_when_due(
        &mut self,
        due: bool,
        outputs: &[MilliVolts; CV_CHANNELS],
        memory: &[i16],
    ) -> bool {
        // A preparation belongs to the applet's screen: left behind when
        // another screen comes, so that it never draws that screen out of
        // its own pace (the screensaver's on a loaded tick).
        if !matches!(self.screen, Screen::App) {
            self.preparing = 0;
        }
        if !due && self.preparing == 0 {
            return false;
        }
        let mark = self.clock.fine_count();
        // The applet in front prepares its frame a step a tick first, so
        // that no tick does the whole of it (journal/D-071); its steps are
        // timed as drawing.
        let ready = !matches!(self.screen, Screen::App)
            || self.preparing >= MAX_PREPARE_TICKS
            || self.apps.prepare(&mut self.render_cache);
        let rendered = if ready {
            self.preparing = 0;
            self.ticks_since_render = 0;
            self.render_screen(outputs, memory)
        } else {
            self.preparing += 1;
            false
        };
        self.record_since(Stage::Render, mark);
        rendered
    }

    /// Draws the screen on show into the frame: the applet with the focus,
    /// or a page of the engine, with the instances' marks over the applet's
    /// screen, its routing page and the app menu. `false` while the frame
    /// is not whole yet: the screensaver draws one step a tick, and the
    /// frame is sent only once its last band is drawn
    /// (journal/D-070).
    fn render_screen(&mut self, outputs: &[MilliVolts; CV_CHANNELS], memory: &[i16]) -> bool {
        // The applet sees its own lanes: what reached the jack each
        // goes to, nothing for one that goes nowhere (journal/D-046).
        let route = self.apps.route();
        let cv_out = core::array::from_fn(|lane| {
            route
                .output(lane)
                .map_or(0, |output| outputs[output.index()])
        });
        let context = TickContext {
            tick_count: self.tick_count,
            duration_micros: self.last_duration_micros,
            cv_out,
            outputs_forced: self.screen != Screen::Calibration
                && self.forced_outputs.iter().any(Option::is_some),
        };
        match self.screen {
            // The marks stay over the menu, so that it shows which slot
            // the app picked will take (journal/D-021, revision of
            // 2026-11-26).
            Screen::Menu => {
                let frame = self.display.frame_mut();
                self.menu.render(frame);
                instance_marks(frame, self.apps.occupied(), self.apps.focus());
            }
            Screen::Replace => {
                let frame = self.display.frame_mut();
                self.replace.render(frame, &self.apps);
                instance_marks(frame, self.apps.occupied(), self.apps.focus());
            }
            Screen::Routing => {
                let frame = self.display.frame_mut();
                self.routing.render(frame, &self.apps);
                instance_marks(frame, self.apps.occupied(), self.apps.focus());
            }
            Screen::Global => self.global.render(self.display.frame_mut()),
            Screen::Version => {
                let about = self.about();
                version::render_page(self.display.frame_mut(), &about);
            }
            Screen::Notice => {
                let stored = self.stored_formats();
                version::render_notice(self.display.frame_mut(), stored);
            }
            Screen::ClockCells => self
                .clock_cells
                .render(self.display.frame_mut(), &self.apps),
            Screen::Patches => self.patches.render(self.display.frame_mut()),
            Screen::System => self.system.render(self.display.frame_mut()),
            Screen::Calibration => self.wizard.render(self.display.frame_mut()),
            Screen::Screensaver(ref mut saver) => {
                return saver.render(self.display.frame_mut(), self.render_cache.screensaver());
            }
            Screen::App | Screen::Splash => {
                let frame = self.display.frame_mut();
                self.apps
                    .render(frame, &context, memory, &mut self.render_cache);
                instance_marks(frame, self.apps.occupied(), self.apps.focus());
            }
        }
        true
    }

    /// Whether a page of the engine has the panel: any screen but the
    /// applet's and the splash, a page added later included, the applets
    /// playing on behind it but for the calibration wizard. Leaving one for
    /// the applet swallows the click that left.
    const fn panel_taken(&self) -> bool {
        !matches!(self.screen, Screen::App | Screen::Splash)
    }

    /// Drives the page `REPLACE`: its choice confirmed, the applet the menu
    /// picked replaces the one with the focus, the others' links to it
    /// unplugged first for `UNPLUG`; `CANCEL` leaves it (journal/D-048,
    /// revision R5).
    fn route_replace(&mut self, snapshot: &InputSnapshot) {
        let choice = self.replace.update(
            &snapshot.buttons,
            snapshot.controls.encoder_delta,
            &self.apps,
        );
        match choice {
            Some(Choice::Unplug) => {
                self.apps.unplug(self.apps.focus());
                self.apps.select(self.replace.target());
            }
            Some(Choice::Keep) => self.apps.select(self.replace.target()),
            Some(Choice::Cancel) | None => {}
        }
        if choice.is_some() {
            self.screen = Screen::App;
        }
    }

    /// Drives the routing page: the left switch closes it, the right one
    /// opens the shared source its row reads (journal/D-075).
    fn route_routing(&mut self, snapshot: &InputSnapshot) {
        match self.routing.press(&snapshot.buttons, &self.apps) {
            Some(RoutingOutcome::Open(source)) => {
                self.clock_cells.open_on(source, Origin::Routing);
                self.screen = Screen::ClockCells;
            }
            Some(RoutingOutcome::Close) => self.screen = Screen::App,
            None => self
                .routing
                .update(snapshot.controls.encoder_delta, &mut self.apps),
        }
    }

    /// Drives the global settings page: the left switch closes it, the right
    /// one opens the page of its line (journal/D-054).
    fn route_global(&mut self, snapshot: &InputSnapshot) {
        match self
            .global
            .update(&snapshot.buttons, snapshot.controls.encoder_delta)
        {
            Some(GlobalOutcome::OpenSetup) => {
                self.system.open(self.settings, Line::Contrast);
                self.opened_from = Screen::Global;
                self.screen = Screen::System;
            }
            // From the settings in force; discarding goes back to them
            // (journal/D-054, revision of 2026-12-05).
            Some(GlobalOutcome::OpenCalibration) => {
                self.wizard.open(self.settings, self.settings);
                self.opened_from = Screen::Global;
                self.screen = Screen::Calibration;
            }
            Some(GlobalOutcome::ResetPatch) => {
                self.apps.reset_patch();
                self.toast = Some(Toast::new(Notice::Patch(PatchOutcome::Reset)));
                self.screen = Screen::App;
            }
            Some(GlobalOutcome::OpenClockCells) => {
                self.open_page(ChordPage::ClockCells, Screen::Global);
            }
            Some(GlobalOutcome::OpenPatches) => self.open_page(ChordPage::Patches, Screen::Global),
            Some(GlobalOutcome::StartScreensaver) => {
                self.open_page(ChordPage::Screensaver, Screen::Global);
            }
            Some(GlobalOutcome::OpenVersion) => {
                self.opened_from = Screen::Global;
                self.screen = Screen::Version;
            }
            Some(GlobalOutcome::Close) => self.screen = Screen::App,
            None => {}
        }
    }

    /// Drives the notice of older formats: its right click opens the page
    /// `VERSION`, whose left click then goes on to the applet; its left one
    /// goes to the applet (journal/D-076).
    fn route_notice(&mut self, snapshot: &InputSnapshot) {
        match version::update_notice(&snapshot.buttons) {
            Some(NoticeOutcome::OpenVersion) => {
                self.opened_from = Screen::App;
                self.screen = Screen::Version;
            }
            Some(NoticeOutcome::Close) => self.screen = Screen::App,
            None => {}
        }
    }

    /// Drives the page `VERSION`: the left switch goes back to where it was
    /// opened from,
    /// the right one saves settings stored in an older format
    /// (journal/D-076).
    fn route_version(&mut self, snapshot: &InputSnapshot) {
        match version::update_page(&snapshot.buttons, self.stored_formats()) {
            Some(VersionOutcome::MigrateSettings) => self.save_requested = true,
            Some(VersionOutcome::Close) => self.screen = self.opened_from,
            None => {}
        }
    }

    /// Drives the shared sources' page: the left switch goes back to where
    /// it was opened from (journal/D-074).
    fn route_clock_cells(&mut self, snapshot: &InputSnapshot) {
        match self.clock_cells.update(snapshot, &mut self.apps) {
            Some(Origin::Global) => self.screen = Screen::Global,
            // Not opened again: the row picked is the one it was left on.
            Some(Origin::Routing) => self.screen = Screen::Routing,
            // The applet, by the encoders' chord, or its submenu, which
            // stayed open behind the page.
            Some(Origin::App | Origin::Submenu) => self.screen = Screen::App,
            None => {}
        }
    }

    /// Drives the patch page: the left switch goes back to where it was
    /// opened from, the global page or the applet's screen, by the encoders'
    /// chord (journal/D-060, D-075).
    fn route_patches(&mut self, snapshot: &InputSnapshot) {
        match self
            .patches
            .update(&snapshot.buttons, snapshot.controls.encoder_delta)
        {
            Some(PatchPageOutcome::Request(request)) => self.request_patch(request),
            Some(PatchPageOutcome::Close) => self.screen = self.opened_from,
            None => {}
        }
    }

    /// Opens the page the encoders' chord is set to, from the applet's
    /// screen, which its left switch goes back to (journal/D-075).
    fn open_by_chord(&mut self) {
        self.open_page(self.settings.encoder_chord, Screen::App);
    }

    /// Opens `page` from `from`, the applet's screen or the global page, which
    /// its left switch goes back to: the one way to open each page, by the
    /// encoders' chord as from its line (journal/D-054, D-075).
    fn open_page(&mut self, page: ChordPage, from: Screen) {
        match page {
            ChordPage::Routing => {
                self.routing.open();
                self.screen = Screen::Routing;
            }
            ChordPage::Global => self.open_global(),
            ChordPage::ClockCells => {
                let origin = if from == Screen::Global {
                    Origin::Global
                } else {
                    Origin::App
                };
                self.clock_cells.open_from(origin);
                self.screen = Screen::ClockCells;
            }
            ChordPage::Screensaver => self.screen = Screen::Screensaver(Screensaver::new()),
            ChordPage::Patches => {
                self.patches.open();
                self.opened_from = from;
                self.screen = Screen::Patches;
                // The patch page acts on the right switch's tap: the release
                // of the click that opened it is not one.
                self.buttons.swallow();
            }
        }
    }

    /// Opens the global settings page on its first line.
    fn open_global(&mut self) {
        self.global.open();
        self.screen = Screen::Global;
    }

    /// Moves the focus one applet left on a short `up`, one right on a short
    /// `down`, wrapping at both ends; whether it moved.
    fn move_focus(&mut self, buttons: &ButtonEvents) -> bool {
        let before = self.apps.focus();
        if buttons.pressed(Button::Up) {
            self.apps.step_focus(false);
        }
        if buttons.pressed(Button::Down) {
            self.apps.step_focus(true);
        }
        self.apps.focus() != before
    }

    /// Drives the settings screen; the engine runs with its draft while open.
    fn route_system(&mut self, buttons: &ButtonEvents, wired: [i8; 2]) {
        match self.system.update(buttons, wired) {
            Some(SystemOutcome::Save(settings)) => {
                self.settings = settings;
                self.save_requested = true;
                self.screen = Screen::App;
            }
            Some(SystemOutcome::Close(settings)) => {
                self.settings = settings;
                self.screen = self.opened_from;
            }
            None => self.settings = *self.system.draft(),
        }
    }

    /// Drives the calibration wizard; the engine runs with its draft, so a
    /// DAC code reaches the jack on the same tick.
    fn route_wizard(&mut self, buttons: &ButtonEvents, wired: [i8; 2]) {
        match self.wizard.update(buttons, wired, self.raw_codes) {
            Some(WizardOutcome::Save(settings)) => {
                self.settings = settings;
                self.save_requested = true;
                self.screen = Screen::App;
            }
            Some(WizardOutcome::Discard(settings)) => {
                self.settings = settings;
                self.screen = self.opened_from;
            }
            None => self.settings = *self.wizard.draft(),
        }
    }

    /// Whether the screen in charge reads the encoders as wired, whatever
    /// their reversal setting: the settings screen and the wizard, which a
    /// wrong setting must never make unusable (journal/D-026).
    const fn reads_wired_encoders(&self) -> bool {
        matches!(self.screen, Screen::System | Screen::Calibration)
    }

    /// Where the module goes once the splash screen has played: the settings
    /// screen if a boot gesture is still held (journal/D-026), the startup
    /// applet otherwise.
    ///
    /// * `up` + `down`: safe mode, the screen and encoder preferences at their
    ///   defaults until saved;
    /// * the left encoder switch: the calibration wizard.
    fn after_boot(&mut self) -> Screen {
        // A host may have reset the engine after a page opened from another.
        self.opened_from = Screen::App;
        let held = self.boot_buttons;
        if held.held(Button::Up) && held.held(Button::Down) {
            self.system.open_safe(self.settings);
            self.settings = *self.system.draft();
            Screen::System
        } else if held.held(Button::LeftEncoder) {
            self.wizard.open(self.settings, self.settings);
            Screen::Calibration
        } else if self.stored_formats().any_older() {
            Screen::Notice
        } else {
            Screen::App
        }
    }

    /// Negates the detents of each encoder set to reversed.
    fn reverse_encoders(&self, snapshot: &mut InputSnapshot) {
        for (delta, &reversed) in snapshot
            .controls
            .encoder_delta
            .iter_mut()
            .zip(&self.settings.encoder_reversed)
        {
            if reversed {
                *delta = delta.saturating_neg();
            }
        }
    }

    /// Counts the time since the panel was last `touched`, and starts the
    /// screensaver once it reaches `SETUP`'s delay, over the applet's own
    /// screen or the boot's notice only: a page of the engine waits until
    /// it is left, by a click that is a touch, and waking comes back to the
    /// applet as after a start by hand, with nothing else to remember. The
    /// notice opens with no hand near the panel and holds nothing; waking
    /// dismisses it as `LATER` does (journal/D-070).
    fn start_screensaver_when_idle(&mut self, touched: bool, elapsed: u32) {
        self.idle_micros = if touched {
            0
        } else {
            self.idle_micros.saturating_add(elapsed)
        };
        let due = self
            .settings
            .screensaver_delay
            .micros()
            .is_some_and(|delay| self.idle_micros >= delay);
        if due && matches!(self.screen, Screen::App | Screen::Notice) {
            self.screen = Screen::Screensaver(Screensaver::new());
        }
    }

    /// Swallows the rest of a turn that stopped the screensaver: the
    /// encoders reach no one until they have been still for
    /// [`WAKE_QUIET_MICROS`], and their pace starts afresh, so that the
    /// first detent after is not taken as part of a fast turn
    /// (journal/D-070).
    fn swallow_waking_turn(&mut self, snapshot: &mut InputSnapshot) {
        if self.waking == 0 {
            return;
        }
        let turned = snapshot
            .controls
            .encoder_delta
            .iter()
            .any(|&detents| detents != 0);
        self.waking = if turned {
            WAKE_QUIET_MICROS
        } else {
            self.waking.saturating_sub(snapshot.elapsed_micros)
        };
        snapshot.controls.encoder_delta = [0; ENCODERS];
        snapshot.gains = [Gain::ONE; ENCODERS];
        self.paces = [Pace::new(); ENCODERS];
    }

    /// The gain each encoder turns at, from its pace and the acceleration
    /// set (journal/D-059). The settings screen and the wizard read the
    /// detents as wired and without it.
    fn measure_pace(&mut self, snapshot: &mut InputSnapshot) {
        let strength = self.settings.acceleration();
        let elapsed = snapshot.elapsed_micros;
        for ((gain, pace), &detents) in snapshot
            .gains
            .iter_mut()
            .zip(&mut self.paces)
            .zip(&snapshot.controls.encoder_delta)
        {
            *gain = pace.update(detents, elapsed, strength);
        }
    }

    /// Readies the drawn frame for sending, after the screen preferences: the
    /// contrast when it changed, then the shift and the half turn, applied to
    /// the pixels in the core so every backend and controller shows the same
    /// picture.
    fn prepare_frame(&mut self) {
        let display = self.settings.display;
        if self.applied_contrast != Some(display.contrast) {
            self.display.set_contrast(display.contrast);
            self.applied_contrast = Some(display.contrast);
        }
        let frame = self.display.frame_mut();
        if let Some(toast) = &self.toast {
            toast.draw(frame);
        }
        if display.rotated {
            frame.rotate_half_turn();
        }
        frame.shift_columns(i32::from(display.column_shift));
    }

    /// Sends the whole frame at once.
    fn send_frame(&mut self) {
        let mark = self.clock.fine_count();
        self.display.present();
        self.record_since(Stage::Present, mark);
    }

    /// Samples every input.
    fn acquire(&mut self, elapsed_micros: u32) -> InputSnapshot {
        let mut snapshot = InputSnapshot {
            elapsed_micros,
            controls: self.controls.poll(),
            ..InputSnapshot::default()
        };
        snapshot.buttons = self.buttons.update(&snapshot.controls);

        for channel in crate::platform::CvChannel::ALL {
            let index = channel.index();
            let code = self.analog_in.read_code(channel);
            self.raw_codes[index] = code;
            snapshot.cv[index] = self.settings.calibration.inputs[index].to_millivolts(code);
        }

        for channel in TriggerChannel::ALL {
            snapshot.triggers[channel.index()] = self.digital_in.trigger_state(channel);
        }

        debug_assert_eq!(snapshot.cv.len(), CV_CHANNELS);
        debug_assert_eq!(snapshot.triggers.len(), TRIGGER_CHANNELS);
        snapshot
    }

    /// Writes `levels` on the outputs the engine was given, converted by its
    /// calibration and moved together, and keeps them for the next tick to
    /// report ([`Self::set_played`]): for a backend that plays its voice
    /// into the engine's outputs, the simulator once a tick (journal/D-040).
    pub fn write_outputs(&mut self, levels: &[MilliVolts; CV_CHANNELS]) {
        let mark = self.clock.fine_count();
        for channel in crate::platform::CvChannel::ALL {
            let index = channel.index();
            let code = self.settings.calibration.outputs[index].to_code(levels[index]);
            self.analog_out.write_code(channel, code);
        }
        self.analog_out.flush();
        self.played = *levels;
        self.record_since(Stage::Outputs, mark);
    }

    /// The calibration currently converting every input and output.
    #[must_use]
    pub const fn calibration(&self) -> &Calibration {
        &self.settings.calibration
    }

    /// Replaces the calibration, effective from the next tick. It survives
    /// [`Self::reset`]: it belongs to the module, not to a run.
    pub const fn set_calibration(&mut self, calibration: Calibration) {
        self.settings.calibration = calibration;
    }

    /// The settings in force, as a backend would save them
    /// ([`crate::settings::SettingsStore::save`]).
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Installs settings loaded at power-up: the calibration takes effect on
    /// the next tick. Like the calibration, they survive [`Self::reset`].
    /// The applets are left as they are: empty slots for an engine just
    /// built, which the last patch may then fill ([`crate::patch::start`],
    /// journal/D-060, revision of 2026-12-06).
    pub const fn apply_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// Time since the previous tick, clamped and wrap-safe.
    fn elapsed_since_previous(&self, now: u64) -> u32 {
        let Some(previous) = self.previous_micros else {
            return 0;
        };
        clamp_duration(now.wrapping_sub(previous))
    }

    /// Every applet, for inspection by tests and by the host UIs.
    #[must_use]
    pub const fn apps(&self) -> &AppHost {
        &self.apps
    }

    /// The first running applet of type `T`, left to right: its own state,
    /// for tests and the host UIs (journal/D-043, D-046). The engine itself
    /// only ever runs an applet through [`App`].
    ///
    /// # Panics
    ///
    /// If no applet of type `T` runs, which is a mistake in the caller, not
    /// a state the module can reach by itself.
    #[must_use]
    pub fn app<T: App>(&self) -> &T {
        self.apps.find::<T>().expect("an applet of that type runs")
    }

    /// The CV assignments of the first running applet of type `T`, for its
    /// helpers that read its inputs (journal/D-056).
    ///
    /// # Panics
    ///
    /// When no applet of that type runs: a test that asks for one expects it.
    #[must_use]
    pub fn assigned<T: App>(&self) -> crate::modulation::pool::Assignments<'_> {
        let position = (0..crate::apps::MAX_INSTANCES)
            .find(|&position| {
                self.apps
                    .at(position)
                    .is_some_and(|app| (app as &dyn core::any::Any).is::<T>())
            })
            .expect("an applet of that type runs");
        self.apps.assignments(position).expect("a slot of the host")
    }

    /// The kind of applet with the focus.
    #[must_use]
    pub fn current_app(&self) -> AppId {
        self.apps.current()
    }

    /// The first running applet of kind `id`, to set its parameters or ask
    /// it for an action as the panel would (journal/D-043): the host
    /// probe's way in; `None` while none runs.
    pub fn app_mut(&mut self, id: AppId) -> Option<&mut dyn App> {
        self.apps.get_mut(id)
    }

    /// Every running applet, to add, remove, focus and route them as the
    /// panel would (journal/D-046).
    pub const fn apps_mut(&mut self) -> &mut AppHost {
        &mut self.apps
    }

    /// Puts `id` in the place of the applet with the focus, as launching it
    /// from the app menu does: an open menu closes on it, and so does an open
    /// page `REPLACE`, whose choice would undo the host's. The system screen,
    /// the calibration wizard and the boot splash stay up, and leave to it.
    ///
    /// A host calls it between two ticks, as [`Self::report_patch`] is
    /// called: a button held on the menu then is swallowed here, or its
    /// release would reach the applet (journal/D-021).
    pub fn select_app(&mut self, id: AppId) {
        self.apps.select(id);
        if matches!(self.screen, Screen::Menu | Screen::Replace) {
            self.screen = Screen::App;
            self.buttons.swallow();
        }
    }

    /// Puts a fresh applet of kind `id` in the slot at `position`, as the
    /// menu does on the one with the focus ([`AppHost::select_at`]);
    /// `false` for no such slot. On the slot with the focus, an open page
    /// `REPLACE` closes, as for [`Self::select_app`].
    pub fn select_app_at(&mut self, position: usize, id: AppId) -> bool {
        let selected = self.apps.select_at(position, id);
        if selected && position == self.apps.focus() && self.screen == Screen::Replace {
            self.screen = Screen::App;
            self.buttons.swallow();
        }
        selected
    }

    /// Whether the routing page currently owns the screen.
    #[must_use]
    pub const fn routing_is_open(&self) -> bool {
        matches!(self.screen, Screen::Routing)
    }

    /// The routing page, for inspection by tests and host UIs.
    #[must_use]
    pub const fn routing_page(&self) -> &RoutingPage {
        &self.routing
    }

    /// The global settings page, for inspection by tests and host UIs.
    #[must_use]
    pub const fn global_page(&self) -> &GlobalPage {
        &self.global
    }

    /// Whether the page `VERSION` owns the screen
    /// (journal/D-076).
    #[must_use]
    pub const fn version_is_open(&self) -> bool {
        matches!(self.screen, Screen::Version)
    }

    /// Whether the notice of an older format is shown, after the splash.
    #[must_use]
    pub const fn notice_is_open(&self) -> bool {
        matches!(self.screen, Screen::Notice)
    }

    /// Whether the global settings page owns the screen (journal/D-054).
    #[must_use]
    pub const fn global_is_open(&self) -> bool {
        matches!(self.screen, Screen::Global)
    }

    /// The shared sources' page, for inspection by tests and host UIs.
    #[must_use]
    pub const fn clock_cells_page(&self) -> &ClockCellsPage {
        &self.clock_cells
    }

    /// Whether the shared sources' page owns the screen
    /// (journal/D-074).
    #[must_use]
    pub const fn clock_cells_is_open(&self) -> bool {
        matches!(self.screen, Screen::ClockCells)
    }

    /// Whether the screensaver has the screen (journal/D-070).
    #[must_use]
    pub const fn screensaver_is_on(&self) -> bool {
        matches!(self.screen, Screen::Screensaver(_))
    }

    /// Whether the page `REPLACE` owns the screen (journal/D-048, revision
    /// R5).
    #[must_use]
    pub const fn replace_is_open(&self) -> bool {
        matches!(self.screen, Screen::Replace)
    }

    /// The page `REPLACE`, for inspection by tests and host UIs.
    #[must_use]
    pub const fn replace_page(&self) -> &ReplacePage {
        &self.replace
    }

    /// Whether the app menu currently owns the screen.
    #[must_use]
    pub const fn menu_is_open(&self) -> bool {
        matches!(self.screen, Screen::Menu)
    }

    /// The entry the menu is highlighting, meaningful only while it is open.
    #[must_use]
    pub const fn menu_selection(&self) -> MenuEntry {
        self.menu.selected()
    }

    /// Whether the system settings screen currently owns the panel.
    #[must_use]
    pub const fn system_is_open(&self) -> bool {
        matches!(self.screen, Screen::System)
    }

    /// Whether the calibration wizard currently owns the panel.
    #[must_use]
    pub const fn calibration_is_open(&self) -> bool {
        matches!(self.screen, Screen::Calibration)
    }

    /// The calibration wizard, for inspection by tests and host UIs.
    #[must_use]
    pub const fn wizard(&self) -> &CalibrationWizard {
        &self.wizard
    }

    /// The system settings screen, for inspection by tests and host UIs.
    #[must_use]
    pub const fn system(&self) -> &SystemScreen {
        &self.system
    }

    /// Shows how the save asked by [`Self::take_save_request`] went, over
    /// whatever is on screen, for [`crate::toast::DURATION_MICROS`]: the
    /// backend saved, so only it can tell.
    pub const fn report_save(&mut self, outcome: SaveOutcome) {
        if matches!(outcome, SaveOutcome::Stored | SaveOutcome::WithDocument) {
            self.stored_settings = Some(crate::settings::FORMAT);
        }
        self.toast = Some(Toast::new(Notice::Settings(outcome)));
        if core::mem::replace(&mut self.host_save, false) {
            self.host_outcome = Some(Stored::Settings(outcome));
        }
    }

    /// Asks the backend to store the settings, as `SAVE` on the settings
    /// screen does, for the host: [`Self::take_host_outcome`] then says how
    /// it went (journal/D-028).
    ///
    /// # Errors
    ///
    /// [`Busy`] while the settings screen or the calibration wizard is
    /// open: the engine runs with their draft, which a save would store
    /// though the panel may still discard it.
    pub const fn request_save_from_host(&mut self) -> Result<(), Busy> {
        if self.reads_wired_encoders() {
            return Err(Busy);
        }
        self.save_requested = true;
        self.host_save = true;
        Ok(())
    }

    /// Starts the screensaver for the host, as its line of the global page
    /// does, over whatever screen is up (journal/D-070).
    ///
    /// # Errors
    ///
    /// [`Busy`] while the settings screen or the calibration wizard is
    /// open: their draft would be left in force, the panel unable to keep
    /// or discard it before a button stops the screensaver. [`Busy`] too
    /// over the boot's splash: the gesture held through it is read when it
    /// ends, which the screensaver would skip.
    pub fn start_screensaver_from_host(&mut self) -> Result<(), Busy> {
        if self.screen == Screen::Splash || self.reads_wired_encoders() {
            return Err(Busy);
        }
        if !self.screensaver_is_on() {
            self.screen = Screen::Screensaver(Screensaver::new());
        }
        Ok(())
    }

    /// Asks the backend for `request`, as the patch page does, for the
    /// host: [`Self::take_host_outcome`] then says how it went
    /// (journal/D-060).
    ///
    /// # Errors
    ///
    /// [`Busy`] while a request of the panel waits: its outcome would be
    /// taken for the host's.
    pub const fn request_patch_from_host(&mut self, request: PatchRequest) -> Result<(), Busy> {
        if self.patch_request.is_some() {
            return Err(Busy);
        }
        self.patch_request = Some(request);
        self.host_patch = true;
        Ok(())
    }

    /// How the host's last request of [`Self::request_patch_from_host`] or
    /// [`Self::request_save_from_host`] went, once the backend has served
    /// it; taken once.
    pub const fn take_host_outcome(&mut self) -> Option<Stored> {
        self.host_outcome.take()
    }

    /// Forgets that the host waits: its session ended. A request already
    /// asked is still served, as one of the panel's.
    pub const fn forget_host_requests(&mut self) {
        self.host_patch = false;
        self.host_save = false;
        self.host_outcome = None;
    }

    /// The message currently drawn over the screen, if any.
    #[must_use]
    pub const fn toast(&self) -> Option<Notice> {
        match &self.toast {
            Some(toast) => Some(toast.notice()),
            None => None,
        }
    }

    /// What the patch page asked for since the last call; the request is
    /// consumed. The backend owns the store and does it, through
    /// [`crate::patch::serve`], which reports how it went
    /// ([`Self::report_patch`]).
    pub const fn take_patch_request(&mut self) -> Option<PatchRequest> {
        self.patch_request.take()
    }

    /// Whether the patch page asked for something not yet taken: a backend
    /// that must prepare for the flash (rest its outputs) checks first.
    #[must_use]
    pub const fn patch_requested(&self) -> bool {
        self.patch_request.is_some()
    }

    /// Asks for `request` as the patch page would: for a host's own UI and
    /// for tests. One waiting already, the host's in particular, keeps its
    /// place and this one is dropped: the backend serves a request in the
    /// loop's next pass, so only a click within that millisecond is lost,
    /// and the host never hears the outcome of a request not its own.
    pub const fn request_patch(&mut self, request: PatchRequest) {
        if self.patch_request.is_none() {
            self.patch_request = Some(request);
        }
    }

    /// Shows how a request of the patch page went; a patch loaded from the
    /// page takes the screen back to the applet with the focus.
    ///
    /// The backend reports between two ticks, so the next one sees the
    /// applet's screen already and would not know the page closed: the
    /// click that loaded is swallowed here, or its release would reach the
    /// applet as a tap (journal/D-021).
    pub fn report_patch(&mut self, outcome: PatchOutcome) {
        self.toast = Some(Toast::new(Notice::Patch(outcome)));
        if core::mem::replace(&mut self.host_patch, false) {
            self.host_outcome = Some(Stored::Patch(outcome));
        }
        if outcome.loaded() && self.screen == Screen::Patches {
            self.screen = Screen::App;
            self.buttons.swallow();
        }
    }

    /// Each slot's patch name, as the patch page lists them.
    #[must_use]
    pub const fn patch_directory(&self) -> PatchDirectory {
        self.patches.directory()
    }

    /// Tells the patch page what the store holds: read when the module
    /// starts, then after each request.
    pub fn set_patch_directory(&mut self, directory: PatchDirectory) {
        self.patches.set_directory(directory);
    }

    /// Puts the patch in `bytes` in the place of the one playing
    /// ([`AppHost::restore`]); the screen stays as it is.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for bytes that are not a patch this firmware reads;
    /// nothing has changed then.
    pub fn restore_patch(&mut self, bytes: &[u8]) -> Result<Restored, Malformed> {
        self.apps.restore(bytes)
    }

    /// Whether the patch page owns the screen (journal/D-060).
    #[must_use]
    pub const fn patches_is_open(&self) -> bool {
        matches!(self.screen, Screen::Patches)
    }

    /// The patch page, for inspection by tests and host UIs.
    #[must_use]
    pub const fn patch_page(&self) -> &PatchPage {
        &self.patches
    }

    /// Whether the settings screen asked for the settings to be stored since
    /// the last call; the request is consumed.
    ///
    /// The backend owns the store ([`crate::settings::SettingsStore`]): on
    /// `true` it saves [`Self::settings`]. The save blocks; it only ever
    /// follows an explicit `SAVE`.
    pub const fn take_save_request(&mut self) -> bool {
        let requested = self.save_requested;
        self.save_requested = false;
        requested
    }

    /// The framebuffer as last rendered. While the screensaver shows, it
    /// may hold a frame partly drawn, a step a tick: the display shows the
    /// last one presented whole (journal/D-070).
    pub fn frame(&mut self) -> &FrameBuffer {
        self.display.frame_mut()
    }

    /// Number of ticks executed so far.
    #[must_use]
    pub const fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// The clock, so a host can advance a virtual one between ticks.
    #[must_use]
    pub const fn clock(&self) -> &K {
        &self.clock
    }

    /// Borrows the platform pieces, so a host can drive its own inputs between
    /// ticks.
    pub const fn parts_mut(&mut self) -> (&mut A, &mut O, &mut D, &mut C, &mut S) {
        (
            &mut self.analog_in,
            &mut self.analog_out,
            &mut self.digital_in,
            &mut self.controls,
            &mut self.display,
        )
    }
}

/// Whether a hand is on the panel this tick: any button down, held or
/// going down, so that a switch held as a gate keeps the screensaver off,
/// or a detent of either encoder (journal/D-070). The inputs and the probe
/// are not the panel.
fn panel_touched(controls: ControlEvents) -> bool {
    controls.button_down.iter().any(|&down| down)
        || controls.encoder_delta.iter().any(|&detents| detents != 0)
}

/// Every delay computed when the core is built: one longer than a `u32` of
/// microseconds counts, which the engine's count without a touch could
/// never reach, stops the build (journal/D-070).
const _: () = {
    let mut index = 0;
    while index < ScreensaverDelay::ALL.len() {
        if let Some(micros) = ScreensaverDelay::ALL[index].micros() {
            assert!(
                micros < u32::MAX,
                "a delay the engine's count never reaches"
            );
        }
        index += 1;
    }
};

/// Converts a raw microsecond difference into a plausible duration.
fn clamp_duration(raw: u64) -> u32 {
    u32::try_from(raw).map_or(MAX_REPORTED_DURATION_MICROS, |value| {
        value.min(MAX_REPORTED_DURATION_MICROS)
    })
}

/// `params` in the first slot along the identity, the others empty: what
/// an engine screen plays.
fn alone(params: Params) -> [Routed<Sound>; MAX_INSTANCES] {
    let mut parts = [Routed::OFF; MAX_INSTANCES];
    parts[0] = Routed {
        params,
        route: Route::IDENTITY,
    };
    parts
}

#[cfg(test)]
mod tests {
    use super::{MAX_REPORTED_DURATION_MICROS, TICK_RATE_HZ, clamp_duration};
    use crate::apps::diagnostic::{DiagnosticApp, OutputMode};
    use crate::platform::{CV_CHANNELS, CvChannel};
    use crate::playback::Player;
    use crate::splash;
    use crate::testing::{adc_reading, bare_mock_engine_at_boot, mock_engine_at_boot};

    #[test]
    fn durations_are_clamped_to_something_believable() {
        assert_eq!(clamp_duration(0), 0);
        assert_eq!(clamp_duration(1_000), 1_000);
        assert_eq!(
            clamp_duration(u64::MAX),
            MAX_REPORTED_DURATION_MICROS,
            "a backwards clock must not report a nonsense duration"
        );
        assert_eq!(
            clamp_duration(5_000_000),
            MAX_REPORTED_DURATION_MICROS,
            "a stalled tick is reported as the ceiling, not as-is"
        );
    }

    #[test]
    fn a_freshly_built_engine_boots_into_the_splash_screen() {
        let mut engine = mock_engine_at_boot(0);
        {
            let (analog_in, ..) = engine.parts_mut();
            analog_in.patch(CvChannel::Two, 4_000);
        }

        let report = engine.tick();
        assert_eq!(
            engine.outputs(),
            [0; CV_CHANNELS],
            "outputs stay at rest during the boot animation"
        );
        assert!(report.rendered);
        assert!(
            engine.frame().lit_pixels() > 0,
            "the banner must be visible on the very first frame"
        );
    }

    #[test]
    fn normal_execution_starts_once_the_splash_screen_is_done() {
        let mut engine = mock_engine_at_boot(0);
        {
            let (analog_in, ..) = engine.parts_mut();
            analog_in.patch(CvChannel::Two, 4_000);
        }

        // Run comfortably past the end of the boot animation.
        let ticks = splash::DURATION_MICROS / 1_000 + 2;
        for _ in 0..ticks {
            engine.clock().advance(1_000);
            engine.tick();
        }

        engine.clock().advance(1_000);
        engine.tick();

        assert_eq!(
            engine.outputs()[1],
            adc_reading(4_000),
            "once booted, inputs must reach the matching output again"
        );
        assert_eq!(engine.app::<DiagnosticApp>().mode(), OutputMode::Offset);
    }

    #[test]
    fn resetting_the_engine_replays_the_splash_screen() {
        let mut engine = mock_engine_at_boot(0);
        let ticks = splash::DURATION_MICROS / 1_000 + 2;
        for _ in 0..ticks {
            engine.clock().advance(1_000);
            engine.tick();
        }
        assert_eq!(engine.tick_count(), u64::from(ticks));

        engine.reset();
        assert_eq!(engine.tick_count(), 0);

        engine.tick();
        assert_eq!(
            engine.outputs(),
            [0; CV_CHANNELS],
            "a reset engine boots again before resuming normal execution"
        );
    }

    #[test]
    fn the_build_id_survives_a_reset() {
        let mut engine = mock_engine_at_boot(0);
        assert_eq!(engine.build_id(), "");
        engine.set_build_id("a1b2c3d-dirty");
        engine.reset();
        assert_eq!(engine.build_id(), "a1b2c3d-dirty");
    }

    #[test]
    fn applied_settings_drive_the_conversion_and_keep_the_applets() {
        use crate::apps::AppId;
        use crate::calibration::CvOutputCalibration;
        use crate::settings::Settings;

        let mut engine = mock_engine_at_boot(0);
        engine.select_app(AppId::Scope);
        let mut settings = Settings::DEFAULT;
        // Every output 1000 codes below the factory table (the top point is
        // already 0).
        let mut shifted = CvOutputCalibration::FACTORY;
        for code in &mut shifted.codes {
            *code = code.saturating_sub(1_000);
        }
        settings.calibration.outputs = [shifted; CV_CHANNELS];
        engine.apply_settings(settings);
        engine.skip_splash();
        assert_eq!(engine.current_app(), AppId::Scope);

        engine.tick();
        let (_, analog_out, ..) = engine.parts_mut();
        assert_eq!(analog_out.codes, [shifted.to_code(0); CV_CHANNELS]);

        // A reset is a restart of the same module: same settings, every
        // slot empty as a module with no patch starts.
        engine.reset();
        assert_eq!(engine.current_app(), AppId::Nothing);
        assert_eq!(engine.settings(), &settings);
    }

    /// A booted engine whose display sends its frame in `pages` parts.
    fn paged_engine(pages: usize, render_interval: u32) -> crate::testing::MockEngine {
        let mut engine = mock_engine_at_boot(0);
        engine.parts_mut().4.pages = pages;
        engine.skip_splash();
        engine.set_render_interval(render_interval);
        engine
    }

    #[test]
    fn a_paged_display_gets_one_page_per_tick_after_the_drawing() {
        let mut engine = paged_engine(8, 20);
        let rendered: [bool; 40] = core::array::from_fn(|_| engine.tick().rendered);
        // Drawn on the 20th tick and every 20 after; the pages follow it.
        let mut drawn = (0..40).filter(|&tick| rendered[tick]);
        assert_eq!(
            (drawn.next(), drawn.next(), drawn.next()),
            (Some(19), Some(39), None)
        );
        let display = &engine.parts_mut().4;
        assert_eq!(
            display.pages_sent(),
            [0, 1, 2, 3, 4, 5, 6, 7].map(Some),
            "eight pages, in order, one per tick"
        );
        assert_eq!(display.presents, 0, "never the whole frame at once");
    }

    #[test]
    fn no_frame_is_drawn_while_the_last_one_is_being_sent() {
        // Asked to redraw on every tick, a paged display still needs eight
        // ticks per frame: drawing over half-sent pixels would tear it.
        let mut engine = paged_engine(4, 1);
        let rendered: [bool; 10] = core::array::from_fn(|_| engine.tick().rendered);
        assert_eq!(
            rendered,
            [
                true, false, false, false, false, true, false, false, false, false
            ]
        );
        assert_eq!(
            engine.parts_mut().4.pages_sent(),
            [0, 1, 2, 3, 0, 1, 2, 3].map(Some)
        );
    }

    #[test]
    fn a_one_page_display_is_sent_the_frame_it_was_drawn() {
        let mut engine = paged_engine(1, 3);
        let rendered: [bool; 6] = core::array::from_fn(|_| engine.tick().rendered);
        assert_eq!(rendered, [false, false, true, false, false, true]);
        let display = &engine.parts_mut().4;
        assert_eq!(display.presents, 2);
        assert_eq!(display.pages_sent(), &[] as &[Option<usize>]);
    }

    #[test]
    fn the_splash_sends_whole_frames_even_to_a_paged_display() {
        let mut engine = mock_engine_at_boot(0);
        engine.parts_mut().4.pages = 8;
        engine.tick();
        engine.tick();
        let display = &engine.parts_mut().4;
        assert_eq!(display.presents, 2);
        assert_eq!(display.pages_sent(), &[] as &[Option<usize>]);
    }

    #[test]
    fn skip_splash_bypasses_the_boot_animation() {
        let mut engine = mock_engine_at_boot(0);
        engine.skip_splash();
        {
            let (analog_in, ..) = engine.parts_mut();
            analog_in.patch(CvChannel::Two, 1_500);
        }

        engine.tick();
        assert_eq!(engine.outputs()[1], adc_reading(1_500));
    }

    #[test]
    fn the_patch_revision_moves_only_when_the_params_change() {
        let mut engine = mock_engine_at_boot(0);
        engine.skip_splash();
        engine.parts_mut().0.patch(CvChannel::Two, 1_500);
        engine.tick();
        let first = engine.patch().revision();
        engine.tick();
        assert_eq!(engine.patch().revision(), first, "same input, same params");

        engine.parts_mut().0.patch(CvChannel::Two, -800);
        engine.tick();
        assert_ne!(
            engine.patch().revision(),
            first,
            "a new level is new params"
        );
    }

    #[test]
    fn the_engine_reports_what_the_outputs_played() {
        let mut engine = bare_mock_engine_at_boot(0);
        engine.skip_splash();
        engine.select_app(crate::apps::AppId::Diagnostic);
        engine.parts_mut().0.patch(CvChannel::Two, 1_500);
        assert_eq!(engine.tick().cv_out, [0; CV_CHANNELS], "nothing played yet");
        assert_eq!(engine.parts_mut().1.flushes, 0, "the tick writes no output");

        let mut player = Player::new(TICK_RATE_HZ);
        let levels = player.play(engine.patch());
        assert_eq!(levels[1], adc_reading(1_500), "one sample of the params");
        engine.write_outputs(&levels);
        assert_eq!(engine.parts_mut().1.level(CvChannel::Two), levels[1]);
        assert_eq!(engine.tick().cv_out, levels, "reported on the next tick");

        engine.set_played([1, 2, 3, 4]);
        assert_eq!(engine.tick().cv_out, [1, 2, 3, 4], "or what a backend gave");
    }
}
