//! In-memory platform implementations for tests, benchmarks and host tools.
//!
//! These are deliberately part of the public API rather than hidden behind
//! `#[cfg(test)]`: the simulator, the benchmarks and the integration tests all
//! need the same fixtures, and a backend author needs a reference
//! implementation of the platform traits to compare against.
//!
//! Everything here is deterministic. Given the same sequence of inputs, the
//! resulting CV outputs and framebuffer are bit-for-bit identical.

use core::cell::Cell;
use core::ops::{Deref, DerefMut};

use embedded_storage_async::nor_flash::{
    ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash,
};

use crate::apps::param::{ParamValue, Refused};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputSnapshot, TickContext};
use crate::arena::Memory;
use crate::buttons::{ButtonEvents, ButtonReader};
use crate::calibration::{CvInputCalibration, CvOutputCalibration};
use crate::engine::{Engine, TICK_RATE_HZ, TickReport};
use crate::framebuffer::FrameBuffer;
use crate::modulation::pool::{AssignPool, Assignments, AssignmentsMut, Owner};
use crate::modulation::slots::slot_of;
use crate::modulation::{Assign, Source};
use crate::platform::{
    AnalogIn, AnalogOut, BUTTONS, Button, CV_CHANNELS, Clock, ControlEvents, Controls, CvChannel,
    DigitalIn, Display, ENCODERS, MilliVolts, TRIGGER_CHANNELS, TriggerChannel,
};
use crate::playback::Player;
use crate::render_cache::RenderCache;

/// Button events with `button` firing on this tick, as a page's tests feed
/// them: pressed and released through a reader, so that a button whose
/// action fires on release (`up`, `down`) fires too.
///
/// # Panics
///
/// If the button never fires, which would be a bug in the reader.
#[must_use]
pub fn press(button: Button) -> ButtonEvents {
    let mut reader = ButtonReader::new();
    let mut controls = ControlEvents {
        encoder_delta: [0; ENCODERS],
        button_down: [false; BUTTONS],
    };
    for down in [true, false] {
        controls.button_down[button.index()] = down;
        for _ in 0..8 {
            let events = reader.update(&controls);
            if events.pressed(button) {
                return events;
            }
        }
    }
    panic!("{button:?} never fired");
}

/// Button events with `button`'s tap on this tick: pressed and released
/// through a reader, as a page whose switch acts on its release reads it.
///
/// # Panics
///
/// If the button never taps, which would be a bug in the reader.
#[must_use]
pub fn tap(button: Button) -> ButtonEvents {
    let mut reader = ButtonReader::new();
    let mut controls = ControlEvents {
        encoder_delta: [0; ENCODERS],
        button_down: [false; BUTTONS],
    };
    for down in [true, false] {
        controls.button_down[button.index()] = down;
        for _ in 0..8 {
            let events = reader.update(&controls);
            if events.tapped(button) {
                return events;
            }
        }
    }
    panic!("{button:?} never tapped");
}
use crate::settings::{FLASH_BYTES, SECTOR_BYTES};

/// CV inputs backed by a plain array of levels.
///
/// The levels are what the jacks see; [`AnalogIn::read_code`] turns them into
/// the codes the module's ADC would return with the factory calibration, so
/// the engine's conversion runs exactly as on the hardware, quantisation
/// included.
#[derive(Debug, Clone, Copy, Default)]
pub struct MockAnalogIn {
    /// Level at each input jack.
    pub levels: [MilliVolts; CV_CHANNELS],
}

impl MockAnalogIn {
    /// All channels at 0 V, as unpatched jacks read.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            levels: [0; CV_CHANNELS],
        }
    }

    /// Drives one channel to a level, as a patched cable would.
    pub const fn patch(&mut self, channel: CvChannel, millivolts: MilliVolts) {
        self.levels[channel.index()] = millivolts;
    }
}

/// The level the engine reads for `millivolts` at an input jack: the factory
/// ADC quantises it to one of its 4096 codes (about 2.44 mV apart).
///
/// Tests that patch an input and check where the level ends up compare
/// against this rather than against the exact value they patched.
#[must_use]
pub const fn adc_reading(millivolts: MilliVolts) -> MilliVolts {
    let factory = CvInputCalibration::FACTORY;
    factory.to_millivolts(factory.to_code(millivolts))
}

impl AnalogIn for MockAnalogIn {
    fn read_code(&mut self, channel: CvChannel) -> u16 {
        CvInputCalibration::FACTORY.to_code(self.levels[channel.index()])
    }
}

/// CV outputs that record what was written to them.
///
/// The engine writes DAC codes; the mock reads them back through the factory
/// calibration, as the module's output stage would turn them into volts.
#[derive(Debug, Clone, Copy)]
pub struct MockAnalogOut {
    staged: [u16; CV_CHANNELS],
    /// DAC codes as of the last flush.
    pub codes: [u16; CV_CHANNELS],
    /// Levels as of the last flush; this is what the jacks would show.
    pub committed: [MilliVolts; CV_CHANNELS],
    /// Number of flushes performed.
    pub flushes: u32,
}

impl MockAnalogOut {
    /// All channels at 0 V, never flushed.
    #[must_use]
    pub const fn new() -> Self {
        let rest = CvOutputCalibration::FACTORY.to_code(0);
        Self {
            staged: [rest; CV_CHANNELS],
            codes: [rest; CV_CHANNELS],
            committed: [0; CV_CHANNELS],
            flushes: 0,
        }
    }

    /// Committed level of one channel.
    #[must_use]
    pub const fn level(&self, channel: CvChannel) -> MilliVolts {
        self.committed[channel.index()]
    }
}

impl Default for MockAnalogOut {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalogOut for MockAnalogOut {
    fn write_code(&mut self, channel: CvChannel, code: u16) {
        self.staged[channel.index()] = code;
    }

    fn flush(&mut self) {
        self.codes = self.staged;
        for (level, &code) in self.committed.iter_mut().zip(&self.codes) {
            *level = CvOutputCalibration::FACTORY.to_millivolts(code);
        }
        self.flushes = self.flushes.saturating_add(1);
    }
}

/// Trigger inputs backed by a plain array.
#[derive(Debug, Clone, Copy, Default)]
pub struct MockDigitalIn {
    /// Raw level of each trigger input.
    pub triggers: [bool; TRIGGER_CHANNELS],
}

impl MockDigitalIn {
    /// All triggers low.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            triggers: [false; TRIGGER_CHANNELS],
        }
    }

    /// Sets one trigger's level.
    pub const fn set(&mut self, channel: TriggerChannel, high: bool) {
        self.triggers[channel.index()] = high;
    }
}

impl DigitalIn for MockDigitalIn {
    fn trigger_state(&self, channel: TriggerChannel) -> bool {
        self.triggers[channel.index()]
    }
}

/// Controls whose pending events are set by the test.
///
/// Encoder deltas are consumed by [`Controls::poll`], mirroring real hardware
/// where movement is reported once; button levels persist until changed.
#[derive(Debug, Clone, Copy, Default)]
pub struct MockControls {
    /// Events returned by the next poll.
    pub pending: ControlEvents,
}

impl MockControls {
    /// No movement, no button held.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending: ControlEvents {
                encoder_delta: [0; crate::platform::ENCODERS],
                button_down: [false; crate::platform::BUTTONS],
            },
        }
    }

    /// Queues encoder movement, accumulating with anything not yet polled.
    pub const fn turn(&mut self, encoder: usize, detents: i8) {
        if encoder < self.pending.encoder_delta.len() {
            self.pending.encoder_delta[encoder] =
                self.pending.encoder_delta[encoder].saturating_add(detents);
        }
    }

    /// Holds or releases a button.
    pub const fn hold(&mut self, button: crate::platform::Button, down: bool) {
        self.pending.button_down[button.index()] = down;
    }
}

impl Controls for MockControls {
    fn poll(&mut self) -> ControlEvents {
        let events = self.pending;
        self.pending.encoder_delta = [0; crate::platform::ENCODERS];
        events
    }
}

/// A deterministic microsecond clock.
///
/// `read_cost_micros` models the time the module itself takes: every reading
/// advances the clock by that much, so a tick that reads the clock twice
/// reports a non-zero duration without any real time passing.
#[derive(Debug, Clone, Default)]
pub struct VirtualClock {
    now: Cell<u64>,
    read_cost_micros: Cell<u64>,
}

impl VirtualClock {
    /// A clock starting at zero that does not advance on its own.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            now: Cell::new(0),
            read_cost_micros: Cell::new(0),
        }
    }

    /// A clock that advances by `micros` on every reading.
    #[must_use]
    pub const fn with_read_cost(micros: u64) -> Self {
        Self {
            now: Cell::new(0),
            read_cost_micros: Cell::new(micros),
        }
    }

    /// Makes every reading from now on advance the clock by `micros`: a
    /// tick that reads it twice then seems to take that long, as a tick
    /// loaded by a heavy applet does.
    pub fn set_read_cost(&self, micros: u64) {
        self.read_cost_micros.set(micros);
    }

    /// Moves the clock forward.
    pub fn advance(&self, micros: u64) {
        self.now.set(self.now.get().wrapping_add(micros));
    }

    /// Forces the clock to an absolute value, to exercise wrap-around.
    pub fn set(&self, micros: u64) {
        self.now.set(micros);
    }
}

impl Clock for VirtualClock {
    fn now_micros(&self) -> u64 {
        let now = self.now.get();
        self.now.set(now.wrapping_add(self.read_cost_micros.get()));
        now
    }

    /// The virtual time itself, read without advancing it, so profiling a
    /// tick sees the read costs of [`Self::now_micros`] and changes nothing.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a wrapping counter, by contract"
    )]
    fn fine_count(&self) -> u32 {
        self.now.get() as u32
    }

    fn fine_per_micro(&self) -> u32 {
        1
    }
}

/// A screen that keeps the framebuffer and counts presentations.
#[derive(Debug, Clone, Default)]
pub struct MockDisplay {
    frame: FrameBuffer,
    /// The frame as last presented: what the panel shows.
    shown: FrameBuffer,
    /// Number of times the frame was presented.
    pub presents: u32,
    /// Last contrast the engine set, `None` before the first.
    pub contrast: Option<u8>,
    /// Parts the frame is sent in; one unless a test sets it, like the
    /// module's eight pages.
    pub pages: usize,
    /// Pages sent one at a time, in order, oldest first, up to the capacity.
    pub pages_sent: [Option<usize>; 32],
    /// Entries used in [`Self::pages_sent`].
    pub pages_sent_len: usize,
}

impl MockDisplay {
    /// A dark screen, never presented.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            frame: FrameBuffer::new(),
            shown: FrameBuffer::new(),
            presents: 0,
            contrast: None,
            pages: 1,
            pages_sent: [None; 32],
            pages_sent_len: 0,
        }
    }

    /// The pages sent one at a time so far, in order.
    #[must_use]
    pub fn pages_sent(&self) -> &[Option<usize>] {
        &self.pages_sent[..self.pages_sent_len]
    }

    /// The framebuffer as last drawn.
    #[must_use]
    pub const fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    /// The frame as last presented whole: what the module's panel shows,
    /// and what a host shows. The framebuffer may hold a frame still being
    /// drawn, as the screensaver's, a step a tick (journal/D-070).
    #[must_use]
    pub const fn shown(&self) -> &FrameBuffer {
        &self.shown
    }
}

impl Display for MockDisplay {
    fn frame_mut(&mut self) -> &mut FrameBuffer {
        &mut self.frame
    }

    fn present(&mut self) {
        self.presents = self.presents.saturating_add(1);
        self.shown = self.frame.clone();
    }

    fn page_count(&self) -> usize {
        self.pages
    }

    fn present_page(&mut self, page: usize) {
        if self.pages == 1 {
            self.present();
            return;
        }
        if let Some(slot) = self.pages_sent.get_mut(self.pages_sent_len) {
            *slot = Some(page);
            self.pages_sent_len += 1;
        }
        if page + 1 == self.pages {
            self.shown = self.frame.clone();
        }
    }

    fn copy_shown(&mut self, into: &mut FrameBuffer) {
        into.clone_from(&self.shown);
    }

    fn set_contrast(&mut self, contrast: u8) {
        self.contrast = Some(contrast);
    }
}

/// An [`Engine`] wired to the mock platform, with no voice: what a backend
/// that plays the outputs itself wraps, as the simulator does.
pub type BareMockEngine =
    Engine<MockAnalogIn, MockAnalogOut, MockDigitalIn, MockControls, VirtualClock, MockDisplay>;

/// An [`Engine`] wired to the mock platform whose outputs play once a tick,
/// as the simulator plays them: the engine renders no voice (journal/D-040).
///
/// It is the engine for every other purpose: it dereferences to it. Its own
/// [`Self::tick`] and [`Self::reset`] stand in front of the engine's, and
/// what the jacks carry reads from [`Self::outputs`]: a test that reached
/// the engine's own tick would see outputs that never move.
#[derive(Debug)]
pub struct MockEngine {
    engine: BareMockEngine,
    player: Player,
    outputs: [MilliVolts; CV_CHANNELS],
}

impl MockEngine {
    /// Wraps `engine`, its outputs at rest until the first tick plays them.
    #[must_use]
    pub fn new(engine: BareMockEngine) -> Self {
        Self {
            engine,
            player: Player::new(TICK_RATE_HZ),
            outputs: [0; CV_CHANNELS],
        }
    }

    /// Runs one tick, then plays one sample of the outputs and writes it
    /// ([`Engine::write_outputs`]), as the simulator does; the engine's
    /// report, whose [`TickReport::cv_out`] is what played before the tick.
    pub fn tick(&mut self) -> TickReport {
        self.tick_with(&mut [])
    }

    /// [`Self::tick`] with the arena `memory` lent (journal/D-062).
    pub fn tick_with(&mut self, memory: &mut [i16]) -> TickReport {
        let report = self.engine.tick_with(memory);
        self.outputs = self.player.play(self.engine.patch());
        self.engine.write_outputs(&self.outputs);
        report
    }

    /// What the outputs played after the last [`Self::tick`], in
    /// millivolts, before the calibration turns them into codes.
    #[must_use]
    pub const fn outputs(&self) -> [MilliVolts; CV_CHANNELS] {
        self.outputs
    }

    /// Restarts the engine ([`Engine::reset`]) and its voice, as Rack does
    /// on its own reset.
    pub fn reset(&mut self) {
        self.engine.reset();
        self.player = Player::new(TICK_RATE_HZ);
        self.outputs = [0; CV_CHANNELS];
    }
}

impl Deref for MockEngine {
    type Target = BareMockEngine;

    fn deref(&self) -> &Self::Target {
        &self.engine
    }
}

impl DerefMut for MockEngine {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.engine
    }
}

/// Builds an engine over the mock platform, past its boot splash screen,
/// with a clock that charges `cost` microseconds per reading, the
/// diagnostic applet in its first slot.
///
/// A real [`Engine::new`] always starts with the boot animation, which is
/// what [`mock_engine_at_boot`] gives a test that actually wants to exercise
/// it. Every other test in this workspace is about the diagnostic applet's
/// steady-state behaviour, not about the few seconds of start-up before it,
/// so this convenience calls [`Engine::skip_splash`] before handing the
/// engine back.
#[must_use]
pub fn mock_engine(clock_read_cost_micros: u64) -> MockEngine {
    let mut engine = mock_engine_at_boot(clock_read_cost_micros);
    engine.skip_splash();
    engine
}

/// Builds a fresh engine over the mock platform, boot splash screen
/// included, with a clock that charges `cost` microseconds per reading.
///
/// The module starts with every slot empty (journal/D-060, revision of
/// 2026-12-06); the tests' engine puts the diagnostic applet in the first,
/// the applet most of them drive. A test of the start state itself builds
/// its engine with [`bare_mock_engine_at_boot`].
#[must_use]
pub fn mock_engine_at_boot(clock_read_cost_micros: u64) -> MockEngine {
    let mut engine = MockEngine::new(bare_mock_engine_at_boot(clock_read_cost_micros));
    engine.select_app(AppId::Diagnostic);
    engine
}

/// [`mock_engine_at_boot`] without its voice, for a backend that plays the
/// outputs itself ([`Engine::write_outputs`]).
#[must_use]
pub fn bare_mock_engine_at_boot(clock_read_cost_micros: u64) -> BareMockEngine {
    Engine::new(
        MockAnalogIn::new(),
        MockAnalogOut::new(),
        MockDigitalIn::new(),
        MockControls::new(),
        VirtualClock::with_read_cost(clock_read_cost_micros),
        MockDisplay::new(),
    )
}

/// Size of a [`MemoryFlash`], in bytes: exactly what the settings store uses.
pub const MEMORY_FLASH_BYTES: usize = FLASH_BYTES as usize;

/// Size of a [`PatchMemoryFlash`], in bytes: exactly what the patch store
/// uses (journal/D-060).
pub const PATCH_MEMORY_FLASH_BYTES: usize = crate::patch::store::FLASH_BYTES as usize;

/// A NOR flash held in memory for the settings store.
pub type MemoryFlash = MemoryFlashOf<MEMORY_FLASH_BYTES>;

/// A NOR flash held in memory for the patch store.
pub type PatchMemoryFlash = MemoryFlashOf<PATCH_MEMORY_FLASH_BYTES>;

/// A NOR flash of `BYTES` bytes held in memory.
///
/// It behaves like the real part where it matters: erasing sets whole
/// sectors to `0xFF`, and a write can only clear bits, never set them, so a
/// store that forgot to erase fails here as it would on the module. The
/// simulator mirrors its bytes to a file, and the tests restart a store over
/// the same bytes to model a power cycle.
#[derive(Clone)]
pub struct MemoryFlashOf<const BYTES: usize> {
    bytes: [u8; BYTES],
    erases: u32,
}

impl<const BYTES: usize> core::fmt::Debug for MemoryFlashOf<BYTES> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MemoryFlash")
            .field("erases", &self.erases)
            .finish_non_exhaustive()
    }
}

/// What a [`MemoryFlash`] refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryFlashError {
    /// The access falls outside the flash.
    OutOfBounds,
    /// The access is not aligned to the operation's granularity.
    NotAligned,
    /// The write would need to set a bit that is not erased.
    NotErased,
}

impl NorFlashError for MemoryFlashError {
    fn kind(&self) -> NorFlashErrorKind {
        match self {
            Self::OutOfBounds => NorFlashErrorKind::OutOfBounds,
            Self::NotAligned => NorFlashErrorKind::NotAligned,
            Self::NotErased => NorFlashErrorKind::Other,
        }
    }
}

impl<const BYTES: usize> MemoryFlashOf<BYTES> {
    /// A blank flash: every byte erased.
    #[must_use]
    pub const fn erased() -> Self {
        Self {
            bytes: [0xFF; BYTES],
            erases: 0,
        }
    }

    /// A flash holding a previously captured image.
    #[must_use]
    pub const fn from_image(bytes: [u8; BYTES]) -> Self {
        Self { bytes, erases: 0 }
    }

    /// The flash contents, to save or to restart a store over.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; BYTES] {
        &self.bytes
    }

    /// Number of sector erases performed, a measure of wear.
    #[must_use]
    pub const fn erase_count(&self) -> u32 {
        self.erases
    }

    /// The byte range of an access, if it lies inside the flash.
    fn span(offset: u32, length: usize) -> Result<core::ops::Range<usize>, MemoryFlashError> {
        let start = usize::try_from(offset).map_err(|_| MemoryFlashError::OutOfBounds)?;
        let end = start
            .checked_add(length)
            .filter(|&end| end <= BYTES)
            .ok_or(MemoryFlashError::OutOfBounds)?;
        Ok(start..end)
    }
}

impl<const BYTES: usize> Default for MemoryFlashOf<BYTES> {
    fn default() -> Self {
        Self::erased()
    }
}

impl<const BYTES: usize> ErrorType for MemoryFlashOf<BYTES> {
    type Error = MemoryFlashError;
}

/// The flash operations themselves, synchronous: a [`MemoryFlash`] never has
/// to wait, so its trait methods return futures that are already complete.
impl<const BYTES: usize> MemoryFlashOf<BYTES> {
    fn read_now(&self, offset: u32, bytes: &mut [u8]) -> Result<(), MemoryFlashError> {
        let span = Self::span(offset, bytes.len())?;
        bytes.copy_from_slice(&self.bytes[span]);
        Ok(())
    }

    fn erase_now(&mut self, from: u32, to: u32) -> Result<(), MemoryFlashError> {
        if !from.is_multiple_of(SECTOR_BYTES) || !to.is_multiple_of(SECTOR_BYTES) || from > to {
            return Err(MemoryFlashError::NotAligned);
        }
        let length = usize::try_from(to - from).map_err(|_| MemoryFlashError::OutOfBounds)?;
        let span = Self::span(from, length)?;
        self.bytes[span].fill(0xFF);
        self.erases = self.erases.saturating_add((to - from) / SECTOR_BYTES);
        Ok(())
    }

    fn write_now(&mut self, offset: u32, bytes: &[u8]) -> Result<(), MemoryFlashError> {
        let aligned = usize::try_from(offset).is_ok_and(|offset| {
            offset.is_multiple_of(<Self as NorFlash>::WRITE_SIZE)
                && bytes.len().is_multiple_of(<Self as NorFlash>::WRITE_SIZE)
        });
        if !aligned {
            return Err(MemoryFlashError::NotAligned);
        }
        let span = Self::span(offset, bytes.len())?;
        let target = &mut self.bytes[span];
        if target.iter().zip(bytes).any(|(&old, &new)| new & !old != 0) {
            return Err(MemoryFlashError::NotErased);
        }
        for (old, &new) in target.iter_mut().zip(bytes) {
            *old &= new;
        }
        Ok(())
    }
}

impl<const BYTES: usize> ReadNorFlash for MemoryFlashOf<BYTES> {
    const READ_SIZE: usize = 1;

    fn read(
        &mut self,
        offset: u32,
        bytes: &mut [u8],
    ) -> impl Future<Output = Result<(), Self::Error>> {
        core::future::ready(self.read_now(offset, bytes))
    }

    fn capacity(&self) -> usize {
        BYTES
    }
}

impl<const BYTES: usize> NorFlash for MemoryFlashOf<BYTES> {
    const WRITE_SIZE: usize = 4;
    const ERASE_SIZE: usize = SECTOR_BYTES as usize;

    fn erase(&mut self, from: u32, to: u32) -> impl Future<Output = Result<(), Self::Error>> {
        core::future::ready(self.erase_now(from, to))
    }

    fn write(
        &mut self,
        offset: u32,
        bytes: &[u8],
    ) -> impl Future<Output = Result<(), Self::Error>> {
        core::future::ready(self.write_now(offset, bytes))
    }
}

/// An applet alone, with the part of a pool of CV assignments the host
/// would give it as its first instance (journal/D-056): what an applet's own
/// tests drive it through, as the host would, without an engine. It derefs
/// to the applet, so that its own methods stay at hand.
#[derive(Debug, Clone)]
pub struct Standalone<A> {
    app: A,
    pool: AssignPool,
}

impl<A: App> Standalone<A> {
    /// `app`, without any assignment.
    pub fn new(app: A) -> Self {
        let mut pool = AssignPool::new();
        pool.start(STANDALONE, &app);
        Self { app, pool }
    }

    /// Runs one tick, its inputs read off `input` first, as the host does.
    pub fn update(&mut self, input: &InputSnapshot) -> Params {
        self.app.update(
            input,
            &mut self.pool.read_view(STANDALONE, input, &self.app),
        )
    }

    /// Draws its screen.
    pub fn render(&self, frame: &mut FrameBuffer, context: &TickContext) {
        self.render_with_cache(frame, context, &mut RenderCache::Empty);
    }

    /// Runs one tick with the arena lent or refused, as the host does for
    /// an applet that [uses it](App::uses_memory) (journal/D-062).
    pub fn update_with_memory(&mut self, input: &InputSnapshot, memory: Memory<'_>) -> Params {
        self.app.update_with_memory(
            input,
            &mut self.pool.read_view(STANDALONE, input, &self.app),
            memory,
        )
    }

    /// Works toward its next frame in `cache`, as the host does before
    /// drawing it: whether it is ready.
    pub fn prepare(&self, cache: &mut RenderCache) -> bool {
        self.shown().make_ready(&self.assigned(), cache)
    }

    /// Draws its screen with the render cache `cache`, as the host draws
    /// the instance in front from one frame to the next (journal/D-071).
    pub fn render_with_cache(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        cache: &mut RenderCache,
    ) {
        let assigned = self.assigned();
        self.shown().draw(frame, context, &assigned, None, cache);
    }

    /// Draws its screen, the arena to read.
    pub fn render_with_memory(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        memory: Option<&[i16]>,
    ) {
        self.shown().draw(
            frame,
            context,
            &self.assigned(),
            memory,
            &mut RenderCache::Empty,
        );
    }

    /// The applet as the host sees it.
    fn shown(&self) -> &dyn App {
        &self.app
    }

    /// Observable `index` now.
    #[must_use]
    pub fn observe(&self, index: usize) -> Option<ParamValue> {
        self.app.observe(index, &self.assigned())
    }

    /// Does action `index`.
    ///
    /// # Errors
    ///
    /// As [`App::act`].
    pub fn act(&mut self, index: usize) -> Result<(), Refused> {
        self.app.act(index, &self.pool.view(STANDALONE))
    }

    /// Its assignments.
    #[must_use]
    pub fn assigned(&self) -> Assignments<'_> {
        self.pool.view(STANDALONE)
    }

    /// The input parameter `index` takes, `None` for one that takes none.
    #[must_use]
    pub fn assign(&self, index: usize) -> Option<Assign> {
        slot_of(self.app.param_specs(), index).map(|slot| self.assigned().assign(slot))
    }

    /// Gives parameter `index` the input `assign`, as
    /// [`AppHost::set_assign`](crate::apps::AppHost::set_assign) would,
    /// but for the instance's own slot, which an applet outside a host has
    /// not: a port in any slot is taken.
    ///
    /// # Errors
    ///
    /// As [`AppHost::set_assign`](crate::apps::AppHost::set_assign).
    pub fn set_assign(&mut self, index: usize, assign: Assign) -> Result<Assign, Refused> {
        let slot = slot_of(self.app.param_specs(), index).ok_or(Refused::NoSuch)?;
        let assign = assign.check()?;
        if !assign.input.is_none_or(Source::is_known) {
            return Err(Refused::NoSuch);
        }
        self.pool
            .set(STANDALONE, slot, assign)
            .map_err(|_| Refused::Full)?;
        Ok(assign)
    }

    /// The applet and its assignments, apart, for a helper that takes both.
    pub fn parts_mut(&mut self) -> (&mut A, AssignmentsMut<'_>) {
        (&mut self.app, self.pool.view_mut(STANDALONE))
    }
}

impl<A> Deref for Standalone<A> {
    type Target = A;

    fn deref(&self) -> &A {
        &self.app
    }
}

impl<A> DerefMut for Standalone<A> {
    fn deref_mut(&mut self) -> &mut A {
        &mut self.app
    }
}

/// The owner a [`Standalone`] applet's assignments have: the first slot.
const STANDALONE: Owner = Owner::FIRST;
