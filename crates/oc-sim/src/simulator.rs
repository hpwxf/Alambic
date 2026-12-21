//! The simulated module.
//!
//! [`Simulator`] owns an [`Engine`](oc_core::Engine) wired to the host backend
//! from [`oc_core::testing`]. That backend is deliberately *not* reimplemented
//! here: sharing it with the core's own tests guarantees that what the
//! simulator shows is exactly what the test suite asserts on.
//!
//! What this module adds on top is the parts a human or a scenario needs:
//! momentary presses that survive debouncing, a tick counter, and replay.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use oc_core::TickReport;
use oc_core::apps::{App, AppId};
use oc_core::arena::ARENA_WORDS;
use oc_core::debounce::DEFAULT_STABLE_SAMPLES;
use oc_core::engine::TICK_RATE_HZ;
use oc_core::framebuffer::FrameBuffer;
use oc_core::patch::store::Started;
use oc_core::patch::{self, PatchBuffers, PatchStore};
use oc_core::platform::{
    BUTTONS, Button, CV_CHANNELS, CvChannel, MilliVolts, TRIGGER_CHANNELS, TriggerChannel,
};
use oc_core::playback::{Patch, Player};
use oc_core::settings::{LoadOutcome, SettingsStore};
use oc_core::testing::{
    BareMockEngine, MEMORY_FLASH_BYTES, MemoryFlash, PATCH_MEMORY_FLASH_BYTES, PatchMemoryFlash,
    bare_mock_engine_at_boot,
};
use oc_core::toast::SaveOutcome;

use crate::clock::TICK_MICROS;
use crate::scenario::{Event, Scenario};

/// How long a momentary press is held, in ticks.
///
/// It must exceed the core's debounce depth, otherwise a keystroke would be
/// filtered out as contact bounce.
pub const PRESS_TICKS: u32 = 6;

/// Ticks to run after a momentary press before its action has certainly fired.
///
/// `up` and `down` act on release (see [`oc_core::buttons`]), so a press is only
/// resolved once the hold has expired *and* the release has debounced. Tests
/// should step this many ticks rather than guess.
pub const SETTLE_TICKS: u32 = PRESS_TICKS + (DEFAULT_STABLE_SAMPLES as u32) + 1;

/// Microseconds of virtual time each reading of the clock costs, so the
/// tick the engine measures has a duration.
///
/// The host runs orders of magnitude faster than a Cortex-M7, so charging a
/// fixed, plausible cost keeps the on-screen cycle time meaningful instead of
/// showing the host's numbers. It is spent inside a tick only: each tick
/// starts a virtual millisecond after the previous one (`run_tick`).
const TICK_COST_MICROS: u64 = 120;

/// A module running entirely in memory.
#[derive(Debug)]
pub struct Simulator {
    engine: BareMockEngine,
    /// Plays the engine's outputs once a tick: the simulator makes no sound,
    /// so the levels it shows need no more (journal/D-040).
    player: Player,
    tick: u64,
    button_hold: [u32; BUTTONS],
    trigger_hold: [u32; TRIGGER_CHANNELS],
    recording: Option<Scenario>,
    last_report: Option<TickReport>,
    settings: Option<KeptSettings>,
    settings_note: Option<String>,
    /// The module's patches (journal/D-060): in memory, so that the patch
    /// page works in every session and scenario, and mirrored to a file
    /// once one is attached ([`Self::attach_patches`]) or kept by the host
    /// ([`Self::keep_patches_image`]).
    patches: Box<PatchStore<PatchMemoryFlash, Box<PatchBuffers>>>,
    /// Where the patches are mirrored, if anywhere.
    patches_keeper: Option<Keeper>,
    /// The images changed since the host last asked ([`Self::take_unsaved`]).
    unsaved: Unsaved,
    /// The arena lent to the applets on every tick (journal/D-062), as
    /// large as the module's.
    arena: Box<[i16]>,
}

/// The settings flash of a simulated module, and where it is mirrored.
///
/// The mirror is a raw image of the flash the settings store manages, so the
/// simulator exercises the same store, format and wear levelling as the
/// module (journal/D-028).
#[derive(Debug)]
struct KeptSettings {
    keeper: Keeper,
    store: SettingsStore<MemoryFlash>,
}

/// Where a flash image goes when it changes.
#[derive(Debug)]
enum Keeper {
    /// A file the simulator writes itself: the terminal's `--settings` and
    /// `--patches`.
    File(PathBuf),
    /// The host wrapping the simulator, which reads the image back once
    /// [`Simulator::take_unsaved`] says it changed: the browser's storage
    /// (journal/D-064).
    Host,
}

impl Keeper {
    /// Where the image went, for a note.
    fn place(&self) -> String {
        match self {
            Self::File(path) => path.display().to_string(),
            Self::Host => "the host's storage".to_owned(),
        }
    }
}

/// Which flash images changed since the host last read them, for a host
/// that keeps them itself ([`Simulator::keep_settings_image`],
/// [`Simulator::keep_patches_image`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Unsaved {
    /// The settings were saved: [`Simulator::settings_image`] changed.
    pub settings: bool,
    /// A patch was saved, renamed or deleted: [`Simulator::patches_image`]
    /// changed.
    pub patches: bool,
}

/// A flash image refused for its size: a file of something else, or of
/// another version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongSize {
    /// The size of the flash the image must fill, in bytes.
    pub expected: usize,
    /// The size of the image offered.
    pub actual: usize,
}

impl fmt::Display for WrongSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} bytes, not {}", self.actual, self.expected)
    }
}

impl std::error::Error for WrongSize {}

/// The flash an image fills, erased when there is none.
fn flash_of<const BYTES: usize>(
    image: Option<&[u8]>,
) -> Result<oc_core::testing::MemoryFlashOf<BYTES>, WrongSize> {
    let Some(bytes) = image else {
        return Ok(oc_core::testing::MemoryFlashOf::erased());
    };
    let image = <[u8; BYTES]>::try_from(bytes).map_err(|_| WrongSize {
        expected: BYTES,
        actual: bytes.len(),
    })?;
    Ok(oc_core::testing::MemoryFlashOf::from_image(image))
}

/// The bytes of a file, `None` when there is no such file yet.
fn read_image(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

impl Simulator {
    /// A module with every input at rest, freshly powered on: it boots into
    /// the same splash screen (name, version and a border tracing itself
    /// around the screen) as the firmware and the VCV Rack module, before
    /// [`Self::step`] reaches the first slot, empty until an applet is
    /// picked ([`Self::select_app`]).
    #[must_use]
    pub fn new() -> Self {
        Self {
            engine: bare_mock_engine_at_boot(TICK_COST_MICROS),
            player: Player::new(TICK_RATE_HZ),
            tick: 0,
            button_hold: [0; BUTTONS],
            trigger_hold: [0; TRIGGER_CHANNELS],
            recording: None,
            last_report: None,
            settings: None,
            settings_note: None,
            patches: Box::new(PatchStore::new(PatchMemoryFlash::erased(), Box::default())),
            patches_keeper: None,
            unsaved: Unsaved::default(),
            arena: vec![0; ARENA_WORDS].into_boxed_slice(),
        }
    }

    /// Keeps the module's patches in `path`, a flash image, lists them on
    /// the patch page and loads the one last loaded or saved, as the module
    /// does at power-up (journal/D-060).
    ///
    /// A missing file is a module with no patch yet; it is created on the
    /// first change.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but cannot be read, or is not a flash image
    /// of the expected size.
    pub fn attach_patches(&mut self, path: &Path) -> io::Result<Started> {
        let image = read_image(path)?;
        self.keep_patches(image.as_deref(), Keeper::File(path.to_path_buf()))
            .map_err(|size| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{} is {} bytes, not a {}-byte patch image",
                        path.display(),
                        size.actual,
                        size.expected
                    ),
                )
            })
    }

    /// Keeps the module's patches in a flash image the host stores, as
    /// [`Self::attach_patches`] keeps them in a file: `None` is a module
    /// with no patch yet. The host reads the image back
    /// ([`Self::patches_image`]) once [`Self::take_unsaved`] says it
    /// changed (journal/D-064).
    ///
    /// # Errors
    ///
    /// Refuses an image of the wrong size, leaving the patches as they were.
    pub fn keep_patches_image(&mut self, image: Option<&[u8]>) -> Result<Started, WrongSize> {
        self.keep_patches(image, Keeper::Host)
    }

    fn keep_patches(&mut self, image: Option<&[u8]>, keeper: Keeper) -> Result<Started, WrongSize> {
        let flash: PatchMemoryFlash = flash_of(image)?;
        *self.patches = PatchStore::new(flash, Box::default());
        self.patches_keeper = Some(keeper);
        Ok(patch::start(&mut self.engine, &mut self.patches))
    }

    /// Keeps the module's settings in `path`, a flash image, and applies the
    /// ones it holds, as the module does at power-up.
    ///
    /// A missing file is a module that was never set up: its flash is blank
    /// and the defaults apply; the file is created on the first save.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but cannot be read, or is not a flash image
    /// of the expected size.
    pub fn attach_settings(&mut self, path: &Path) -> io::Result<LoadOutcome> {
        let image = read_image(path)?;
        self.keep_settings(image.as_deref(), Keeper::File(path.to_path_buf()))
            .map_err(|size| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{} is {} bytes, not a {}-byte settings image",
                        path.display(),
                        size.actual,
                        size.expected
                    ),
                )
            })
    }

    /// Keeps the module's settings in a flash image the host stores, as
    /// [`Self::attach_settings`] keeps them in a file, and applies the ones
    /// it holds: `None` is a module never set up. The host reads the image
    /// back ([`Self::settings_image`]) once [`Self::take_unsaved`] says it
    /// changed (journal/D-064).
    ///
    /// # Errors
    ///
    /// Refuses an image of the wrong size, leaving the settings as they were.
    pub fn keep_settings_image(&mut self, image: Option<&[u8]>) -> Result<LoadOutcome, WrongSize> {
        self.keep_settings(image, Keeper::Host)
    }

    fn keep_settings(
        &mut self,
        image: Option<&[u8]>,
        keeper: Keeper,
    ) -> Result<LoadOutcome, WrongSize> {
        let flash: MemoryFlash = flash_of(image)?;
        let mut store = SettingsStore::new(flash);
        let (settings, outcome) = store.load_or_default();
        self.engine.apply_settings(settings);
        self.engine
            .set_stored_settings_format(store.stored_format());
        self.settings = Some(KeptSettings { keeper, store });
        Ok(outcome)
    }

    /// The settings flash, as the host keeps it; `None` until
    /// [`Self::keep_settings_image`] or [`Self::attach_settings`].
    pub fn settings_image(&mut self) -> Option<&[u8; MEMORY_FLASH_BYTES]> {
        self.settings
            .as_mut()
            .map(|kept| kept.store.flash().as_bytes())
    }

    /// The patch flash, as the host keeps it.
    pub fn patches_image(&mut self) -> &[u8; PATCH_MEMORY_FLASH_BYTES] {
        self.patches.flash().as_bytes()
    }

    /// Which images changed since the last call, for a host that keeps them
    /// itself.
    pub const fn take_unsaved(&mut self) -> Unsaved {
        core::mem::replace(
            &mut self.unsaved,
            Unsaved {
                settings: false,
                patches: false,
            },
        )
    }

    /// Whether the calibration wizard currently owns the panel.
    #[must_use]
    pub const fn calibration_is_open(&self) -> bool {
        self.engine.calibration_is_open()
    }

    /// Whether the system settings screen currently owns the panel.
    #[must_use]
    pub const fn system_is_open(&self) -> bool {
        self.engine.system_is_open()
    }

    /// The settings in force (the draft while the settings screen is open).
    #[must_use]
    pub const fn settings(&self) -> &oc_core::settings::Settings {
        self.engine.settings()
    }

    /// What became of the last save the settings screen asked for, once:
    /// for the interface to show.
    pub fn take_settings_note(&mut self) -> Option<String> {
        self.settings_note.take()
    }

    /// Saves the settings in force to the attached file, as the module saves
    /// them to its flash. Without [`Self::attach_settings`] there is nowhere
    /// to save, which is not an error: the settings simply do not persist.
    ///
    /// # Errors
    ///
    /// Fails if the store rejects the save or the file cannot be written.
    pub fn save_settings(&mut self) -> io::Result<()> {
        let Some(kept) = &mut self.settings else {
            return Ok(());
        };
        kept.store
            .save(self.engine.settings())
            .map_err(|error| io::Error::other(format!("settings store: {error:?}")))?;
        match &kept.keeper {
            Keeper::File(path) => std::fs::write(path, kept.store.flash().as_bytes()),
            Keeper::Host => {
                self.unsaved.settings = true;
                Ok(())
            }
        }
    }

    /// Shows the build identifier under the version on the splash screen.
    ///
    /// The interactive session sets it from `OC_BUILD_ID` (journal/D-025);
    /// [`Self::new`] does not, so golden scenarios never depend on the commit.
    pub const fn set_build_id(&mut self, build_id: &'static str) {
        self.engine.set_build_id(build_id);
    }

    /// Puts a fresh applet of kind `id` in the slot with the focus, as the
    /// app menu does: what a test or a scenario starts from, the module
    /// itself starting with every slot empty (journal/D-060, revision of
    /// 2026-12-06).
    pub fn select_app(&mut self, id: oc_core::apps::AppId) {
        self.engine.select_app(id);
    }

    /// Skips straight past the boot splash screen, as if it had already run
    /// its course.
    ///
    /// Meant for tests that exercise the applet's steady-state behaviour
    /// directly, without waiting out the animation the way a real module or
    /// an interactive session would; production code should let it play.
    pub fn skip_splash(&mut self) {
        self.engine.skip_splash();
    }

    /// Restarts the module as if freshly powered on: every slot emptied and
    /// the boot splash screen played again before normal execution
    /// resumes.
    ///
    /// This is the simulator's equivalent of a host's "Initialize" action
    /// (VCV Rack's `Module::onReset`, wired to `oc_engine_reset`), so it
    /// exercises exactly the same [`Engine::reset`](oc_core::Engine::reset)
    /// path.
    pub fn reset(&mut self) {
        self.apply(Event::Reset);
    }

    /// Starts recording every applied event into a fresh scenario, which
    /// opens on the inputs in force: each CV level, trigger and button not
    /// at rest is stated at the first tick.
    ///
    /// A scenario replays from a module freshly powered on (`cargo sim
    /// replay`), every input at rest; without these events, a level set
    /// before the recording would be heard in the session and not in the
    /// replay (issue #84). What is not an input stays out: the applets
    /// chosen, the settings changed and the flash images loaded before the
    /// recording.
    pub fn start_recording(&mut self) {
        let mut scenario = Scenario::new(self.tick);
        for channel in CvChannel::ALL {
            let millivolts = self.cv_in(channel);
            if millivolts != 0 {
                scenario.push(
                    self.tick,
                    Event::Cv {
                        channel: channel.index(),
                        millivolts,
                    },
                );
            }
        }
        for channel in TriggerChannel::ALL {
            if self.trigger_in(channel) {
                scenario.push(
                    self.tick,
                    Event::Trigger {
                        channel: channel.index(),
                        high: true,
                    },
                );
            }
        }
        for button in Button::ALL {
            if self.button_held(button) {
                scenario.push(self.tick, Event::Button { button, down: true });
            }
        }
        self.recording = Some(scenario);
    }

    /// Stops recording and returns what was captured.
    pub fn stop_recording(&mut self) -> Option<Scenario> {
        let mut scenario = self.recording.take()?;
        scenario.ticks = scenario.ticks.max(self.tick);
        Some(scenario)
    }

    /// Whether events are currently being recorded.
    #[must_use]
    pub const fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Applies one input change, recording it if recording is on.
    pub fn apply(&mut self, event: Event) {
        if let Some(scenario) = &mut self.recording {
            scenario.push(self.tick, event);
        }

        if matches!(event, Event::Reset) {
            self.engine.reset();
            self.player = Player::new(TICK_RATE_HZ);
            // A power cycle leaves no momentary press half-completed.
            self.button_hold = [0; BUTTONS];
            self.trigger_hold = [0; TRIGGER_CHANNELS];
            return;
        }

        let (analog_in, _, digital_in, controls, _) = self.engine.parts_mut();
        match event {
            Event::Cv {
                channel,
                millivolts,
            } => {
                if let Some(channel) = CvChannel::from_index(channel) {
                    analog_in.levels[channel.index()] = millivolts;
                }
            }
            Event::Trigger { channel, high } => {
                if let Some(channel) = TriggerChannel::from_index(channel) {
                    digital_in.set(channel, high);
                }
            }
            Event::Encoder { index, detents } => controls.turn(index, detents),
            Event::Button { button, down } => controls.hold(button, down),
            Event::Reset => unreachable!("handled above, before borrowing the engine's parts"),
        }
    }

    /// Presses a button for [`PRESS_TICKS`] ticks, then releases it.
    pub fn press(&mut self, button: Button) {
        self.apply(Event::Button { button, down: true });
        self.button_hold[button.index()] = PRESS_TICKS;
    }

    /// Presses `up` and `down` in the same tick: the app-menu chord.
    ///
    /// Two separate momentary presses never overlap, so this is the only way to
    /// form the chord from a single keystroke.
    pub fn chord(&mut self) {
        self.press(Button::Up);
        self.press(Button::Down);
    }

    /// Presses both encoder switches in the same tick: their chord, which
    /// opens the page `SETUP` names on an applet's screen (journal/D-075).
    pub fn encoder_chord(&mut self) {
        self.press(Button::LeftEncoder);
        self.press(Button::RightEncoder);
    }

    /// Raises a trigger for [`PRESS_TICKS`] ticks, then lowers it.
    pub fn pulse(&mut self, channel: TriggerChannel) {
        self.apply(Event::Trigger {
            channel: channel.index(),
            high: true,
        });
        self.trigger_hold[channel.index()] = PRESS_TICKS;
    }

    /// Runs one tick, then plays one sample of the outputs it published.
    pub fn step(&mut self) -> TickReport {
        self.run_tick(true)
    }

    /// Runs one tick and plays nothing: for a host that plays the outputs
    /// at its own rate, from [`Self::patch`], and reports them through
    /// [`Self::set_played`] (journal/D-040, D-064).
    pub fn advance(&mut self) -> TickReport {
        self.run_tick(false)
    }

    /// What the outputs carry since the last tick, for a host playing them
    /// itself ([`Self::advance`]).
    #[must_use]
    pub const fn patch(&self) -> &Patch {
        self.engine.patch()
    }

    /// The levels a host playing the outputs itself played, for the next
    /// tick to report.
    pub const fn set_played(&mut self, levels: [MilliVolts; CV_CHANNELS]) {
        self.engine.set_played(levels);
    }

    /// One tick, the outputs played once if `play` (the terminal), then the
    /// patch and settings requests served and the momentary presses aged.
    fn run_tick(&mut self, play: bool) -> TickReport {
        // Set, not advanced: the clock's read cost (`TICK_COST_MICROS`)
        // lands inside the tick, as its duration, and never pushes the next
        // tick later; a tick is exactly a virtual millisecond (journal/D-013),
        // the same time the inputs and the presses are counted in.
        let start = self.tick.wrapping_add(1).wrapping_mul(TICK_MICROS);
        self.engine.clock().set(start);
        let report = self.engine.tick_with(&mut self.arena);
        if play {
            let levels = self.player.play(self.engine.patch());
            self.engine.write_outputs(&levels);
        }
        if let Some(outcome) = patch::serve(&mut self.engine, Some(&mut *self.patches)) {
            let note = match &self.patches_keeper {
                None => format!("patch: {outcome:?}, kept for this session (no --patches file)"),
                Some(Keeper::File(path)) => {
                    match std::fs::write(path, self.patches.flash().as_bytes()) {
                        Ok(()) => format!("patch: {outcome:?}, {} written", path.display()),
                        Err(error) => format!(
                            "patch: {outcome:?}, {} NOT written: {error}",
                            path.display()
                        ),
                    }
                }
                Some(Keeper::Host) => {
                    self.unsaved.patches = true;
                    format!("patch: {outcome:?}, kept by the host")
                }
            };
            self.settings_note = Some(note);
        }
        if self.engine.take_save_request() {
            let place = self.settings.as_ref().map(|kept| kept.keeper.place());
            let (outcome, note) = match place {
                None => (
                    SaveOutcome::SessionOnly,
                    "settings kept for this session (no --settings file)".to_owned(),
                ),
                Some(place) => match self.save_settings() {
                    Ok(()) => (SaveOutcome::Stored, format!("settings saved to {place}")),
                    Err(error) => (SaveOutcome::Failed, format!("settings NOT saved: {error}")),
                },
            };
            self.engine.report_save(outcome);
            self.settings_note = Some(note);
        }
        self.tick = self.tick.wrapping_add(1);
        self.last_report = Some(report);
        self.expire_holds();
        report
    }

    /// Runs `count` ticks.
    pub fn step_many(&mut self, count: u64) {
        for _ in 0..count {
            self.step();
        }
    }

    /// Releases momentary presses whose hold has run out.
    fn expire_holds(&mut self) {
        for index in 0..BUTTONS {
            if self.button_hold[index] == 0 {
                continue;
            }
            self.button_hold[index] -= 1;
            if self.button_hold[index] == 0
                && let Some(button) = Button::from_index(index)
            {
                self.apply(Event::Button {
                    button,
                    down: false,
                });
            }
        }

        for index in 0..TRIGGER_CHANNELS {
            if self.trigger_hold[index] == 0 {
                continue;
            }
            self.trigger_hold[index] -= 1;
            if self.trigger_hold[index] == 0 {
                self.apply(Event::Trigger {
                    channel: index,
                    high: false,
                });
            }
        }
    }

    /// Replays a scenario from the current state and returns the last report.
    ///
    /// Momentary holds are not used here: a scenario states every level change
    /// explicitly, which is what makes a replay reproducible.
    pub fn replay(&mut self, scenario: &Scenario) -> Option<TickReport> {
        let start = self.tick;
        for offset in 0..scenario.ticks {
            for event in scenario.events_at(offset).collect::<Vec<_>>() {
                self.apply(event);
            }
            self.step();
        }
        debug_assert_eq!(self.tick, start + scenario.ticks);
        self.last_report
    }

    /// Number of ticks run so far.
    #[must_use]
    pub const fn tick_count(&self) -> u64 {
        self.tick
    }

    /// Report of the most recent tick, if any.
    #[must_use]
    pub const fn last_report(&self) -> Option<&TickReport> {
        self.last_report.as_ref()
    }

    /// The applet of type `T`, running or not: its own state, for the TUI
    /// and the tests (journal/D-043).
    ///
    /// # Panics
    ///
    /// If no applet of type `T` runs.
    #[must_use]
    pub fn app<T: App>(&self) -> &T {
        self.engine.app::<T>()
    }

    /// The CV assignments of the first running applet of type `T`
    /// (journal/D-056).
    ///
    /// # Panics
    ///
    /// When none runs.
    #[must_use]
    pub fn assigned<T: App>(&self) -> oc_core::modulation::pool::Assignments<'_> {
        self.engine.assigned::<T>()
    }

    /// The first running applet of type `T`, `None` when none runs: what
    /// the TUI shows of an applet the panel may have replaced
    /// (journal/D-046).
    #[must_use]
    pub fn find_app<T: App>(&self) -> Option<&T> {
        self.engine.apps().find::<T>()
    }

    /// Asks the patch store for `request`, as the patch page would; served
    /// at the next tick.
    pub const fn request_patch(&mut self, request: oc_core::patch::PatchRequest) {
        self.engine.request_patch(request);
    }

    /// The engine itself, for a host tool that drives it as a backend
    /// does: the probe's server over this simulator, which turns a patch
    /// file into the browser page's demos (`cargo xtask web`,
    /// journal/D-064) and a patches image into patch files (`cargo xtask
    /// patches export`).
    pub const fn engine_mut(&mut self) -> &mut BareMockEngine {
        &mut self.engine
    }

    /// The kind of applet with the focus: the screen and the panel.
    #[must_use]
    pub fn current_app(&self) -> AppId {
        self.engine.current_app()
    }

    /// The applets running and where their ports go, for a test that looks
    /// at a slot's routing (journal/D-046, D-048).
    #[must_use]
    pub fn apps(&self) -> &oc_core::apps::AppHost {
        self.engine.apps()
    }

    /// The applet with the focus, through its trait: what the TUI's status
    /// line reads (journal/D-043).
    #[must_use]
    pub fn current(&self) -> &dyn App {
        self.engine.apps().focused()
    }

    /// The CV assignments of the applet with the focus (journal/D-056).
    #[must_use]
    pub fn current_assigned(&self) -> oc_core::modulation::pool::Assignments<'_> {
        let apps = self.engine.apps();
        apps.assignments(apps.focus())
            .unwrap_or(oc_core::modulation::pool::Assignments::none())
    }

    /// Whether the app menu currently owns the screen.
    #[must_use]
    pub const fn menu_is_open(&self) -> bool {
        self.engine.menu_is_open()
    }

    /// Whether the global settings page currently owns the screen
    /// (journal/D-054).
    #[must_use]
    pub const fn global_is_open(&self) -> bool {
        self.engine.global_is_open()
    }

    /// Whether the page `VERSION` currently owns the screen
    /// (journal/D-new-version-page).
    #[must_use]
    pub const fn version_is_open(&self) -> bool {
        self.engine.version_is_open()
    }

    /// Whether the shared sources' page currently owns the screen
    /// (journal/D-074).
    #[must_use]
    pub const fn shared_is_open(&self) -> bool {
        self.engine.shared_is_open()
    }

    /// Whether the patch page currently owns the screen (journal/D-060).
    #[must_use]
    pub const fn patches_is_open(&self) -> bool {
        self.engine.patches_is_open()
    }

    /// The patch page's name editor, while a `RENAME` is under way.
    #[must_use]
    pub const fn patch_editor(&self) -> Option<&oc_core::patches::NameEditor> {
        self.engine.patch_page().editor()
    }

    /// Each slot's patch name, as the patch page lists them.
    #[must_use]
    pub const fn patch_directory(&self) -> oc_core::patch::PatchDirectory {
        self.engine.patch_directory()
    }

    /// Whether the routing page currently owns the screen (journal/D-046).
    #[must_use]
    pub const fn routing_is_open(&self) -> bool {
        self.engine.routing_is_open()
    }

    /// The module's screen: the frame last presented whole, as the panel
    /// shows it (journal/D-070).
    pub fn frame(&mut self) -> &FrameBuffer {
        self.engine.parts_mut().4.shown()
    }

    /// Level currently applied to a CV input.
    #[must_use]
    pub fn cv_in(&mut self, channel: CvChannel) -> MilliVolts {
        let (analog_in, ..) = self.engine.parts_mut();
        analog_in.levels[channel.index()]
    }

    /// Raw level currently applied to a trigger input.
    #[must_use]
    pub fn trigger_in(&mut self, channel: TriggerChannel) -> bool {
        let (_, _, digital_in, ..) = self.engine.parts_mut();
        digital_in.triggers[channel.index()]
    }

    /// Whether a button is currently held down.
    #[must_use]
    pub fn button_held(&mut self, button: Button) -> bool {
        let (_, _, _, controls, _) = self.engine.parts_mut();
        controls.pending.button_down[button.index()]
    }

    /// Levels currently driven on the CV outputs.
    #[must_use]
    pub fn cv_out(&mut self) -> [MilliVolts; CV_CHANNELS] {
        let (_, analog_out, ..) = self.engine.parts_mut();
        analog_out.committed
    }
}

impl Default for Simulator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use oc_core::apps::diagnostic::DiagnosticApp;
    use oc_core::platform::{Button, CvChannel, TriggerChannel};
    use oc_core::testing::adc_reading;

    use super::{PRESS_TICKS, SETTLE_TICKS, Simulator};
    use crate::scenario::{Event, Scenario};

    /// A simulator past its splash screen, running the diagnostic applet
    /// these tests drive.
    fn diagnostic() -> Simulator {
        let mut simulator = Simulator::new();
        simulator.skip_splash();
        simulator.select_app(oc_core::apps::AppId::Diagnostic);
        simulator
    }

    /// The clock's read cost lies inside each tick: an applet counts a
    /// virtual millisecond a tick, the time the inputs come in, so a clock
    /// every 500 ticks reads as 120 BPM, not 97.
    #[test]
    fn a_tick_is_exactly_a_virtual_millisecond() {
        let mut simulator = diagnostic();
        simulator.step_many(10);
        let report = *simulator.last_report().expect("ten ticks ran");
        assert_eq!(report.elapsed_micros, 1_000);
        assert!(report.duration_micros > 0, "the cycle time is still shown");
        simulator.reset();
        simulator.skip_splash();
        simulator.step_many(3);
        assert_eq!(
            simulator.last_report().map(|report| report.elapsed_micros),
            Some(1_000)
        );
    }

    #[test]
    fn a_pulse_is_counted_as_one_trigger_event() {
        let mut simulator = diagnostic();
        simulator.pulse(TriggerChannel::One);
        simulator.step_many(u64::from(PRESS_TICKS) + 4);

        assert_eq!(
            simulator
                .app::<DiagnosticApp>()
                .trigger_count(TriggerChannel::One),
            1
        );
        assert!(
            !simulator.trigger_in(TriggerChannel::One),
            "the pulse must be released again"
        );
    }

    #[test]
    fn two_pulses_are_counted_separately() {
        let mut simulator = diagnostic();
        for _ in 0..2 {
            simulator.pulse(TriggerChannel::Three);
            simulator.step_many(u64::from(PRESS_TICKS) + 4);
        }
        assert_eq!(
            simulator
                .app::<DiagnosticApp>()
                .trigger_count(TriggerChannel::Three),
            2
        );
    }

    #[test]
    fn a_press_survives_debouncing_and_is_released() {
        let mut simulator = diagnostic();
        simulator.apply(Event::Encoder {
            index: 1,
            detents: 5,
        });
        simulator.step();
        assert_ne!(simulator.app::<DiagnosticApp>().offset(), 0);

        simulator.press(Button::RightEncoder);
        simulator.step_many(u64::from(SETTLE_TICKS));
        assert_eq!(
            simulator.app::<DiagnosticApp>().offset(),
            0,
            "the press must have registered, at its release"
        );
    }

    #[test]
    fn a_patch_saved_to_a_file_comes_back_after_a_restart() {
        use oc_core::apps::AppId;
        use oc_core::patch::store::Started;
        use oc_core::patch::{PatchName, PatchOutcome, PatchRequest, PatchSlot};

        let path = std::env::temp_dir().join(format!(
            "oc-sim-patches-{}-{:?}.bin",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);

        let mut first = Simulator::new();
        assert_eq!(first.attach_patches(&path).unwrap(), Started::Fresh);
        first.skip_splash();
        first.engine.select_app(AppId::Scope);
        let slot = PatchSlot::ALL[4];
        first
            .engine
            .request_patch(PatchRequest::Save(slot, PatchName::default_for(slot)));
        first.step();
        assert!(first.take_settings_note().unwrap().contains("written"));

        let mut second = Simulator::new();
        assert_eq!(
            second.attach_patches(&path).unwrap(),
            Started::Loaded(slot, PatchOutcome::Loaded)
        );
        assert_eq!(second.current_app(), AppId::Scope);

        std::fs::write(&path, b"short").unwrap();
        assert!(Simulator::new().attach_patches(&path).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn settings_saved_to_a_file_come_back_after_a_restart() {
        use oc_core::settings::{LoadOutcome, Settings};

        let path = std::env::temp_dir().join(format!(
            "oc-sim-settings-{}-{:?}.bin",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);

        let mut first = Simulator::new();
        assert_eq!(first.attach_settings(&path).unwrap(), LoadOutcome::Empty);
        let mut settings = Settings::DEFAULT;
        settings.display.rotated = true;
        first.engine.apply_settings(settings);
        first.save_settings().unwrap();

        let mut second = Simulator::new();
        assert_eq!(second.attach_settings(&path).unwrap(), LoadOutcome::Loaded);
        assert!(second.settings().display.rotated);

        std::fs::write(&path, b"short").unwrap();
        assert!(Simulator::new().attach_settings(&path).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_cv_level_reaches_the_matching_output() {
        let mut simulator = diagnostic();
        simulator.apply(Event::Cv {
            channel: 1,
            millivolts: -1_500,
        });
        simulator.step();

        assert_eq!(simulator.cv_in(CvChannel::Two), -1_500);
        // The level crosses the module's 12-bit ADC on the way.
        assert_eq!(simulator.cv_out()[1], adc_reading(-1_500));
    }

    #[test]
    fn out_of_range_indices_are_ignored() {
        let mut simulator = diagnostic();
        simulator.apply(Event::Cv {
            channel: 99,
            millivolts: 1_000,
        });
        simulator.apply(Event::Trigger {
            channel: 99,
            high: true,
        });
        simulator.apply(Event::Encoder {
            index: 99,
            detents: 5,
        });
        simulator.step();

        assert_eq!(simulator.cv_out(), [0; 4]);
        assert_eq!(simulator.app::<DiagnosticApp>().offset(), 0);
    }

    #[test]
    fn replaying_the_same_scenario_twice_gives_the_same_screen() {
        let text = "\
ticks 40
0 cv 1 2500
5 trigger 2 high
9 trigger 2 low
12 encoder 2 +4
20 button up down
26 button up up
";
        let scenario: Scenario = text.parse().unwrap();

        let run = || {
            let mut simulator = diagnostic();
            simulator.replay(&scenario);
            (simulator.frame().clone(), simulator.cv_out())
        };

        assert_eq!(run(), run());
    }

    #[test]
    fn recording_captures_what_was_applied() {
        let mut simulator = diagnostic();
        simulator.start_recording();
        assert!(simulator.is_recording());

        simulator.apply(Event::Cv {
            channel: 0,
            millivolts: 1_000,
        });
        simulator.step_many(3);
        simulator.pulse(TriggerChannel::One);
        simulator.step_many(u64::from(PRESS_TICKS) + 1);

        let recorded = simulator.stop_recording().expect("recording was started");
        assert!(!simulator.is_recording());
        assert!(recorded.ticks >= simulator.tick_count());
        assert!(
            recorded.events.iter().any(|&(_, event)| matches!(
                event,
                Event::Trigger {
                    channel: 0,
                    high: true
                }
            )),
            "the pulse must appear in the recording: {recorded}"
        );
        assert!(
            recorded.events.iter().any(|&(_, event)| matches!(
                event,
                Event::Trigger {
                    channel: 0,
                    high: false
                }
            )),
            "and so must its release: {recorded}"
        );
    }

    /// A scenario replays from a module freshly powered on: the levels set
    /// before the recording started must be in it, or the replay hears
    /// nothing where the session heard them (issue #84).
    #[test]
    fn a_recording_starts_from_the_inputs_in_force() {
        let mut original = diagnostic();
        original.apply(Event::Cv {
            channel: 1,
            millivolts: 2_000,
        });
        original.apply(Event::Trigger {
            channel: 2,
            high: true,
        });
        original.apply(Event::Button {
            button: Button::LeftEncoder,
            down: true,
        });
        original.step_many(1_000);
        original.start_recording();
        original.step_many(1_000);
        let scenario = original.stop_recording().unwrap();

        let mut replayed = diagnostic();
        replayed.replay(&scenario);

        assert_eq!(replayed.tick_count(), original.tick_count());
        let cv2 = CvChannel::from_index(1).unwrap();
        assert_eq!(replayed.cv_in(cv2), 2_000, "{scenario}");
        assert!(replayed.trigger_in(TriggerChannel::from_index(2).unwrap()));
        assert!(replayed.button_held(Button::LeftEncoder));
        assert_eq!(original.cv_out()[1], 2_000, "CV2 reaches B");
        assert_eq!(replayed.cv_out(), original.cv_out(), "{scenario}");
    }

    /// A module at rest has nothing to state: a recording made from the
    /// start, as `run --record` makes it, holds only what was done.
    #[test]
    fn a_recording_from_rest_states_no_level() {
        let mut simulator = Simulator::new();
        simulator.start_recording();
        simulator.step_many(10);
        let scenario = simulator.stop_recording().unwrap();
        assert!(scenario.events.is_empty(), "{scenario}");
    }

    #[test]
    fn a_recording_replays_to_the_same_state() {
        let mut original = diagnostic();
        original.start_recording();
        original.apply(Event::Cv {
            channel: 2,
            millivolts: -800,
        });
        original.step_many(5);
        original.press(Button::Up);
        original.step_many(20);
        let scenario = original.stop_recording().unwrap();

        let mut replayed = diagnostic();
        replayed.replay(&scenario);

        assert_eq!(replayed.cv_out(), original.cv_out());
        assert_eq!(
            replayed.app::<DiagnosticApp>().mode(),
            original.app::<DiagnosticApp>().mode()
        );
    }

    #[test]
    fn the_reported_cycle_time_is_plausible() {
        let mut simulator = diagnostic();
        let report = simulator.step();
        assert!(
            report.duration_micros > 0 && report.duration_micros < 1_000,
            "a simulated tick must fit in the 1 kHz budget, got {}",
            report.duration_micros
        );
    }

    #[test]
    fn a_fresh_simulator_boots_into_the_splash_screen() {
        let mut simulator = Simulator::new();
        simulator.apply(Event::Cv {
            channel: 1,
            millivolts: 4_000,
        });
        simulator.step();

        assert_eq!(
            simulator.cv_out(),
            [0; 4],
            "outputs stay at rest during the boot animation"
        );
        assert!(
            simulator.frame().lit_pixels() > 0,
            "the banner must be visible on the very first frame"
        );
    }

    #[test]
    fn resetting_replays_the_splash_screen_and_clears_the_applet() {
        let mut simulator = diagnostic();
        simulator.apply(Event::Encoder {
            index: 1,
            detents: 5,
        });
        simulator.step();
        assert_ne!(simulator.app::<DiagnosticApp>().offset(), 0);

        simulator.reset();
        assert_eq!(
            simulator.apps().occupied(),
            [false; 4],
            "reset empties every slot, as the module starts"
        );

        let report = simulator.step();
        assert_eq!(
            report.cv_out, [0; 4],
            "a reset module boots again before resuming normal execution"
        );
    }
}
