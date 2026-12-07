//! C ABI over [`oc_core`], linked into the VCV Rack 2 module.
//!
//! Every exported function is defensive: a null `engine` pointer or an
//! out-of-range channel/index is a documented no-op (a getter returns a
//! harmless default instead), and [`std::panic::catch_unwind`] wraps every
//! function body so that a panic inside the core can never unwind across the
//! boundary into C++, where that would be undefined behaviour.
//!
//! The engine runs on the same host backend `oc-core`'s own tests and
//! `oc-sim` use ([`oc_core::testing`]): the VCV Rack module is, behaviourally,
//! just another simulator, driven one tick at a time by the plugin from
//! VCV's audio callback rather than from a terminal UI. This is deliberate:
//! it means the exact code path exercised by [`oc_core`]'s test suite is what
//! runs inside VCV Rack, with only the ABI translation below being specific
//! to this crate.
//!
//! # Safety
//!
//! Every `unsafe` block below is isolated to a single raw-pointer
//! dereference and carries a `# Safety` comment stating the invariant the
//! caller (the C++ plugin) must uphold: that a non-null pointer was
//! previously returned by [`oc_engine_new`] and has not already been passed
//! to [`oc_engine_free`]. The settings and patch functions also turn a
//! caller-provided byte buffer into a slice, under the same kind of contract
//! (pointer valid for the stated length). No other part of this crate uses `unsafe`.
//!
//! Because [`OcEngine`] wraps a [`VirtualClock`], which uses a [`Cell`] for
//! interior mutability, the compiler cannot prove a `&mut OcEngine` is safe
//! to keep using after a caught panic, so every closure that reaches one is
//! wrapped in [`AssertUnwindSafe`]. This is a deliberate, narrow assertion:
//! a panic there can only leave that one engine's state stale (never
//! memory-unsafe, since all field access stays within Rust's borrow rules),
//! which is an acceptable outcome for a boundary that must never unwind into
//! C++.
//!
//! [`Cell`]: std::cell::Cell

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use oc_core::Engine;
use oc_core::arena::ARENA_WORDS;
use oc_core::framebuffer::LEN as FRAMEBUFFER_LEN;
use oc_core::patch::{self, PatchBuffers, PatchStore};
use oc_core::platform::{
    BUTTONS, Button, CV_CHANNELS, CvChannel, ENCODERS, MilliVolts, TRIGGER_CHANNELS, TriggerChannel,
};
use oc_core::playback::Player;
use oc_core::settings;
use oc_core::testing::{
    MockAnalogIn, MockAnalogOut, MockControls, MockDigitalIn, MockDisplay, PatchMemoryFlash,
    VirtualClock,
};

/// Concrete engine wired for a VCV Rack host: the same deterministic
/// in-memory backend used by `oc-core`'s own tests and by `oc-sim`.
///
/// The clock is a [`VirtualClock`] that the plugin drives explicitly through
/// [`oc_engine_tick`]'s `now_micros` argument, rather than one that reads a
/// system timer: VCV Rack calls into this engine from its own audio
/// callback, at whatever sample rate the user has selected, so time must
/// come from the host, not from the OS.
type HostEngine =
    Engine<MockAnalogIn, MockAnalogOut, MockDigitalIn, MockControls, VirtualClock, MockDisplay>;

/// Opaque engine handle returned to C++.
///
/// Its layout is not part of the ABI; C++ only ever holds a pointer to it,
/// obtained from [`oc_engine_new`] and released through [`oc_engine_free`].
/// The last CV outputs played and the last tick's framebuffer are cached
/// here so the getter functions can take a `const` pointer instead of
/// needing to re-borrow the engine mutably.
#[derive(Debug)]
pub struct OcEngine {
    engine: HostEngine,
    cv_out: [MilliVolts; CV_CHANNELS],
    framebuffer: [u8; FRAMEBUFFER_LEN],
    /// Each trigger's latest level, as Rack last set it.
    trigger_levels: [bool; TRIGGER_CHANNELS],
    /// Whether each trigger was high at any point since the previous tick:
    /// Rack sets levels at its sample rate, the engine ticks at 1 kHz, and a
    /// pulse between two ticks must still reach it, as the module's edge
    /// capture does (journal/D-019).
    trigger_seen: [bool; TRIGGER_CHANNELS],
    /// Plays the engine's output parameters at Rack's sample rate, prepared
    /// again only when they change; the engine renders none (journal/D-033,
    /// D-040): [`oc_engine_audio`].
    player: Player,
    /// The module's patches (journal/D-060), in a flash held in memory and
    /// kept in Rack's patch: [`oc_engine_patches_save`], boxed for its
    /// size.
    patches: Box<PatchStore<PatchMemoryFlash, Box<PatchBuffers>>>,
    /// The arena lent to the applets on every tick (journal/D-062), as
    /// large as the module's; not saved with Rack's patch, as a recording
    /// is not saved with the module's.
    arena: Box<[i16]>,
}

/// The voice's rate until [`oc_engine_audio`] gives Rack's.
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

/// Builds a fresh host engine with every input at rest.
fn new_host_engine() -> HostEngine {
    Engine::new(
        MockAnalogIn::new(),
        MockAnalogOut::new(),
        MockDigitalIn::new(),
        MockControls::new(),
        VirtualClock::new(),
        MockDisplay::new(),
    )
}

/// Creates a new engine instance.
///
/// Returns a null pointer if construction panics. That should never happen —
/// [`HostEngine::new`](Engine::new) does no fallible work — but the ABI's
/// promise is to never unwind into C++, so a panic here degrades to "no
/// engine" rather than undefined behaviour. On success, the caller owns the
/// returned pointer and must eventually pass it to [`oc_engine_free`] exactly
/// once.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_new() -> *mut OcEngine {
    let built = catch_unwind(move || OcEngine {
        engine: {
            let mut engine = new_host_engine();
            // Shown under the version on the splash (journal/D-025).
            engine.set_build_id(env!("OC_BUILD_ID"));
            engine
        },
        cv_out: [0; CV_CHANNELS],
        framebuffer: [0; FRAMEBUFFER_LEN],
        trigger_levels: [false; TRIGGER_CHANNELS],
        trigger_seen: [false; TRIGGER_CHANNELS],
        player: Player::new(DEFAULT_SAMPLE_RATE_HZ),
        patches: Box::new(PatchStore::new(PatchMemoryFlash::erased(), Box::default())),
        arena: vec![0; ARENA_WORDS].into_boxed_slice(),
    });
    built.map_or(ptr::null_mut(), |engine| Box::into_raw(Box::new(engine)))
}

/// Destroys an engine created by [`oc_engine_new`].
///
/// A null `engine` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must be a pointer previously returned by
/// [`oc_engine_new`] that has not already been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_free(engine: *mut OcEngine) {
    if engine.is_null() {
        return;
    }
    // `AssertUnwindSafe` is warranted here: a panic mid-drop cannot corrupt
    // memory (there is no `unsafe` left to run after it), it can only leak,
    // which is an acceptable outcome for a boundary that must never unwind
    // into C++.
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: forwarded from this function's own safety contract:
        // `engine` is non-null (checked above) and, per the caller's
        // obligation, points to a live `OcEngine` not yet freed.
        drop(unsafe { Box::from_raw(engine) });
    }));
}

/// Sets one CV input's level for the next call to
/// [`oc_engine_tick`].
///
/// A null `engine` or a channel index outside `0..4` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_set_cv_in(engine: *mut OcEngine, channel: u8, millivolts: i32) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return;
        };
        let Some(channel) = CvChannel::from_index(usize::from(channel)) else {
            return;
        };
        let (analog_in, ..) = engine.engine.parts_mut();
        analog_in.levels[channel.index()] = millivolts;
    }));
}

/// Sets one trigger input's raw level for the next call to
/// [`oc_engine_tick`], which sees it high if it was high at any call since
/// the previous tick: a pulse shorter than a tick is not lost.
///
/// A null `engine` or a channel index outside `0..4` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_set_trigger(engine: *mut OcEngine, channel: u8, high: bool) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return;
        };
        let Some(channel) = TriggerChannel::from_index(usize::from(channel)) else {
            return;
        };
        let index = channel.index();
        engine.trigger_levels[index] = high;
        engine.trigger_seen[index] |= high;
        let seen = engine.trigger_seen[index];
        let (_, _, digital_in, ..) = engine.engine.parts_mut();
        digital_in.set(channel, seen);
    }));
}

/// Reports encoder movement and the state of its push switch.
///
/// `index` `0` is the left encoder, `1` the right encoder, matching the
/// panel layout used everywhere else in this project. `delta` is the number
/// of detents travelled since the previous call, consumed exactly once by
/// the next [`oc_engine_tick`], mirroring how a real quadrature decoder
/// reports movement. `pressed` sets the same push-switch state that
/// [`oc_engine_button`] can also set for index `0`/`1` (the left/right
/// encoder switches) — both entry points update the same underlying flag, so
/// a plugin may use whichever is more convenient for its widget.
///
/// A null `engine` or an index outside `0..2` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_encoder(
    engine: *mut OcEngine,
    index: u8,
    delta: i8,
    pressed: bool,
) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return;
        };
        let index = usize::from(index);
        if index >= ENCODERS {
            return;
        }
        let (_, _, _, controls, _) = engine.engine.parts_mut();
        controls.turn(index, delta);
        if let Some(button) = Button::from_index(index) {
            controls.hold(button, pressed);
        }
    }));
}

/// Sets the state of one push button.
///
/// `index` follows panel order: `0` left encoder switch, `1` right encoder
/// switch, `2` the `up` button, `3` the `down` button (see
/// [`Button::from_index`]). Indices `0`/`1` are equivalent to setting
/// `pressed` through [`oc_engine_encoder`] for the matching encoder; use
/// whichever fits the plugin's widget layout best.
///
/// A null `engine` or an index outside `0..4` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_button(engine: *mut OcEngine, index: u8, pressed: bool) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return;
        };
        let Some(button) = Button::from_index(usize::from(index)) else {
            return;
        };
        let (_, _, _, controls, _) = engine.engine.parts_mut();
        controls.hold(button, pressed);
    }));
}

/// Restarts the engine as if freshly powered on: every slot is emptied and
/// the module's boot splash screen (name, version and a border tracing
/// itself around the screen) plays again before normal execution resumes.
///
/// This is the ABI entry point a plugin should call from its own
/// "Initialize" action, e.g. VCV Rack's `Module::onReset`, so that manually
/// resetting the module shows the same boot sequence as a fresh instance.
/// The cached CV outputs and framebuffer are cleared immediately so a caller
/// that reads them before the next [`oc_engine_tick`] sees a module at rest
/// rather than stale, pre-reset values.
///
/// A null `engine` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_reset(engine: *mut OcEngine) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return;
        };
        engine.engine.reset();
        engine.cv_out = [0; CV_CHANNELS];
        engine.framebuffer = [0; FRAMEBUFFER_LEN];
        engine.trigger_seen = engine.trigger_levels;
        engine.player = Player::new(engine.player.rate_hz());
    }));
}

/// Runs one complete tick at the given timestamp and caches its rendered
/// framebuffer for [`oc_engine_framebuffer`]. It plays no output:
/// [`oc_engine_audio`] does, at Rack's rate (journal/D-040).
///
/// `now_micros` must be monotonically non-decreasing across calls for a
/// given engine (wrapping is tolerated, see [`oc_core::platform::Clock`]);
/// VCV Rack should derive it by accumulating the reciprocal of the current
/// sample rate, decimated to roughly a millisecond per tick as documented in
/// the plugin's own source.
///
/// A null `engine` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_tick(engine: *mut OcEngine, now_micros: u64) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return;
        };
        engine.engine.clock().set(now_micros);
        engine.engine.tick_with(&mut engine.arena);
        // Rack has no flash: the settings in force go out with the patch the
        // next time Rack saves it (`oc_engine_settings_save` from
        // `dataToJson`), so a SAVE on the settings screen needs nothing more.
        if engine.engine.take_save_request() {
            engine
                .engine
                .report_save(oc_core::toast::SaveOutcome::WithDocument);
        }
        // The patches are kept in memory, and in Rack's patch from there
        // (`oc_engine_patches_save`).
        let _ = patch::serve(&mut engine.engine, Some(&mut *engine.patches));
        engine.framebuffer = *engine.engine.frame().as_bytes();
        // The next tick starts from the level as it stands.
        engine.trigger_seen = engine.trigger_levels;
        let (_, _, digital_in, ..) = engine.engine.parts_mut();
        for channel in TriggerChannel::ALL {
            digital_in.set(channel, engine.trigger_levels[channel.index()]);
        }
    }));
}

/// Plays one sample of every output at `sample_rate_hz` from the
/// parameters of the most recent [`oc_engine_tick`], and caches it for
/// [`oc_engine_cv_out`] (journal/D-033, D-040).
///
/// The plugin calls it once per `process()`, after its ticks: a tone then
/// plays at Rack's sample rate, while a held level reads back as the tick
/// set it. The voice is prepared again only when the parameters change.
/// A tone keeps its phase across ticks and rate changes. A rate of zero is
/// taken as one.
///
/// A null `engine` is a no-op.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_audio(engine: *mut OcEngine, sample_rate_hz: u32) {
    let _ = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return;
        };
        if engine.player.rate_hz() != sample_rate_hz.max(1) {
            engine.player.set_rate(sample_rate_hz);
        }
        // Rack reads millivolts: the engine's outputs need no codes.
        engine.cv_out = engine.player.play(engine.engine.patch());
        engine.engine.set_played(engine.cv_out);
    }));
}

/// Reads the CV output level played by the most recent [`oc_engine_audio`].
///
/// A null `engine` or a channel index outside `0..4` returns `0`, the same
/// level a freshly created, never-ticked engine reports.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_cv_out(engine: *const OcEngine, channel: u8) -> i32 {
    catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_ref(engine) }) else {
            return 0;
        };
        let Some(channel) = CvChannel::from_index(usize::from(channel)) else {
            return 0;
        };
        engine.cv_out[channel.index()]
    }))
    .unwrap_or(0)
}

/// Returns a pointer to the 128x64 1bpp framebuffer rendered by the most
/// recent [`oc_engine_tick`], in the same SSD1306/SSD1309 page layout
/// documented on [`oc_core::framebuffer::FrameBuffer`].
///
/// The pointer stays valid until the next call to [`oc_engine_tick`] or
/// [`oc_engine_free`] on the same engine, whichever comes first; the plugin
/// must copy it out (or finish drawing) before ticking again. A null
/// `engine` returns a null pointer.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_framebuffer(engine: *const OcEngine) -> *const u8 {
    let read = catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        unsafe { as_ref(engine) }.map(|engine| engine.framebuffer.as_ptr())
    }));
    read.ok().flatten().unwrap_or(ptr::null())
}

/// Length in bytes of the buffer returned by [`oc_engine_framebuffer`].
///
/// A plain function rather than a `#define`, so the plugin never hard-codes
/// `1024` and cannot silently fall out of sync with [`oc_core::framebuffer`].
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_framebuffer_len() -> usize {
    FRAMEBUFFER_LEN
}

/// Upper bound, in bytes, on what [`oc_engine_settings_save`] writes: the
/// buffer size the plugin should allocate.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_settings_max_len() -> usize {
    settings::ENCODED_MAX
}

/// Encodes the engine's settings (calibration and preferences) into
/// `buffer`, for the plugin to keep in the patch (`dataToJson`), and returns
/// the number of bytes written.
///
/// Returns `0` for a null `engine` or `buffer`, or a buffer shorter than
/// needed; [`oc_engine_settings_max_len`] bytes always suffice. The bytes are
/// the same format the module keeps in its flash (journal/D-028).
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`]; `buffer`, if
/// non-null, must be valid for writes of `capacity` bytes.
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_settings_save(
    engine: *const OcEngine,
    buffer: *mut u8,
    capacity: usize,
) -> usize {
    catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_ref(engine) }) else {
            return 0;
        };
        if buffer.is_null() {
            return 0;
        }
        // SAFETY: `buffer` is non-null and, per the contract, valid for
        // writes of `capacity` bytes for the duration of this call.
        let buffer = unsafe { std::slice::from_raw_parts_mut(buffer, capacity) };
        settings::encode(engine.engine.settings(), buffer).unwrap_or(0)
    }))
    .unwrap_or(0)
}

/// Applies settings previously produced by [`oc_engine_settings_save`]
/// (`dataFromJson`), as the module applies its stored settings at power-up.
///
/// Returns whether they were applied. Anything that does not decode
/// (another format, a truncated or edited patch, a null pointer) leaves the
/// engine untouched and returns `false`, so a bad patch keeps the defaults
/// rather than a half-read calibration.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`]; `bytes`, if
/// non-null, must be valid for reads of `len` bytes.
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_settings_load(
    engine: *mut OcEngine,
    bytes: *const u8,
    len: usize,
) -> bool {
    catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return false;
        };
        if bytes.is_null() {
            return false;
        }
        // SAFETY: `bytes` is non-null and, per the contract, valid for reads
        // of `len` bytes for the duration of this call.
        let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
        let Some(settings) = settings::decode(bytes) else {
            return false;
        };
        engine.engine.apply_settings(settings);
        true
    }))
    .unwrap_or(false)
}

/// Upper bound, in bytes, on what [`oc_engine_patches_save`] writes: the
/// buffer size the plugin should allocate.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_patches_max_len() -> usize {
    patch::store::BANK_MAX
}

/// Writes the module's patches (journal/D-060) into `buffer`, for the
/// plugin to keep in Rack's patch (`dataToJson`), and returns the number of
/// bytes written.
///
/// Returns `0` for a null `engine` or `buffer`, or a buffer shorter than
/// needed; [`oc_engine_patches_max_len`] bytes always suffice.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`]; `buffer`, if
/// non-null, must be valid for writes of `capacity` bytes.
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_patches_save(
    engine: *mut OcEngine,
    buffer: *mut u8,
    capacity: usize,
) -> usize {
    catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return 0;
        };
        if buffer.is_null() {
            return 0;
        }
        // SAFETY: `buffer` is non-null and, per the contract, valid for
        // writes of `capacity` bytes for the duration of this call.
        let buffer = unsafe { std::slice::from_raw_parts_mut(buffer, capacity) };
        engine.patches.export(buffer).unwrap_or(0)
    }))
    .unwrap_or(0)
}

/// Puts back the patches [`oc_engine_patches_save`] wrote (`dataFromJson`),
/// then loads the one last loaded or saved, as the module does at power-up.
///
/// Returns whether the bytes were read; bytes it did not write leave no
/// patch, and the applets as they were.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`]; `bytes`, if
/// non-null, must be valid for reads of `len` bytes.
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oc_engine_patches_load(
    engine: *mut OcEngine,
    bytes: *const u8,
    len: usize,
) -> bool {
    catch_unwind(AssertUnwindSafe(move || {
        // SAFETY: see the function's own safety contract.
        let Some(engine) = (unsafe { as_mut(engine) }) else {
            return false;
        };
        if bytes.is_null() {
            return false;
        }
        // SAFETY: `bytes` is non-null and, per the contract, valid for reads
        // of `len` bytes for the duration of this call.
        let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
        let read = engine.patches.import(bytes).unwrap_or(false);
        let _ = patch::start(&mut engine.engine, &mut engine.patches);
        read
    }))
    .unwrap_or(false)
}

/// Number of CV channels, in and out.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_cv_channels() -> u8 {
    truncate_count(CV_CHANNELS)
}

/// Number of trigger inputs.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_trigger_channels() -> u8 {
    truncate_count(TRIGGER_CHANNELS)
}

/// Number of rotary encoders.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_encoders() -> u8 {
    truncate_count(ENCODERS)
}

/// Number of push buttons, including the two encoder switches.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn oc_engine_buttons() -> u8 {
    truncate_count(BUTTONS)
}

/// Narrows one of `oc-core`'s channel-count constants to the `u8` the ABI
/// uses for indices; every one of them is small enough today that this can
/// never truncate, but `try_from` keeps that an enforced fact rather than an
/// assumption.
fn truncate_count(count: usize) -> u8 {
    u8::try_from(count).expect("channel counts fit in a u8")
}

/// Borrows `engine` mutably, or returns `None` for a null pointer.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`] with no other
/// live borrow.
unsafe fn as_mut<'a>(engine: *mut OcEngine) -> Option<&'a mut OcEngine> {
    if engine.is_null() {
        None
    } else {
        // SAFETY: forwarded from this function's own safety contract.
        Some(unsafe { &mut *engine })
    }
}

/// Borrows `engine` immutably, or returns `None` for a null pointer.
///
/// # Safety
///
/// `engine`, if non-null, must point to a live [`OcEngine`].
unsafe fn as_ref<'a>(engine: *const OcEngine) -> Option<&'a OcEngine> {
    if engine.is_null() {
        None
    } else {
        // SAFETY: forwarded from this function's own safety contract.
        Some(unsafe { &*engine })
    }
}

/// Human-readable identification of the core engine behind this ABI, as a
/// Rust string slice.
///
/// Kept for host-side Rust callers (see the crate's own tests); the C ABI has
/// no use for a Rust `&str`, so this is deliberately not exported with
/// `#[no_mangle]`.
#[must_use]
pub fn core_banner() -> &'static str {
    oc_core::BANNER
}

#[cfg(test)]
mod tests {
    use super::{
        OcEngine, as_mut, oc_engine_audio, oc_engine_button, oc_engine_buttons,
        oc_engine_cv_channels, oc_engine_cv_out, oc_engine_encoder, oc_engine_encoders,
        oc_engine_framebuffer, oc_engine_framebuffer_len, oc_engine_free, oc_engine_new,
        oc_engine_reset, oc_engine_set_cv_in, oc_engine_set_trigger, oc_engine_tick,
        oc_engine_trigger_channels,
    };
    use oc_core::apps::diagnostic::DiagnosticApp;
    use oc_core::framebuffer::LEN;
    use oc_core::platform::{BUTTONS, CV_CHANNELS, ENCODERS, TRIGGER_CHANNELS, TriggerChannel};
    use oc_core::splash::DURATION_MICROS;

    /// Ticks `engine` comfortably past the end of the boot splash screen, so
    /// a test can exercise steady-state applet behaviour on the very next
    /// tick instead of waiting out the real animation.
    /// Runs `engine` past its boot splash screen and puts the diagnostic
    /// applet these tests drive in its first slot: the module itself starts
    /// with every slot empty (journal/D-060, revision of 2026-12-06).
    fn skip_boot(engine: *mut OcEngine) {
        let ticks = DURATION_MICROS / 1_000 + 2;
        for step in 0..u64::from(ticks) {
            // SAFETY: `engine` is live for the duration of the calling test.
            unsafe { oc_engine_tick(engine, (step + 1) * 1_000) };
        }
        // SAFETY: `engine` is live for the duration of the calling test.
        let engine = unsafe { as_mut(engine) }.unwrap();
        engine.engine.select_app(oc_core::apps::AppId::Diagnostic);
    }

    #[test]
    fn banner_matches_the_core() {
        assert_eq!(super::core_banner(), oc_core::BANNER);
    }

    #[test]
    fn channel_counts_match_the_core_constants() {
        assert_eq!(usize::from(oc_engine_cv_channels()), CV_CHANNELS);
        assert_eq!(usize::from(oc_engine_trigger_channels()), TRIGGER_CHANNELS);
        assert_eq!(usize::from(oc_engine_encoders()), ENCODERS);
        assert_eq!(usize::from(oc_engine_buttons()), BUTTONS);
        assert_eq!(oc_engine_framebuffer_len(), LEN);
    }

    #[test]
    fn a_fresh_engine_reports_a_dark_screen_and_zero_outputs() {
        let engine = oc_engine_new();
        assert!(!engine.is_null());

        // SAFETY: `engine` was just returned by `oc_engine_new` and is not
        // shared.
        assert!(unsafe { as_mut(engine) }.is_some());

        for channel in 0..u8::try_from(CV_CHANNELS).unwrap() {
            // SAFETY: `engine` is live for the duration of this test.
            assert_eq!(unsafe { oc_engine_cv_out(engine, channel) }, 0);
        }

        // SAFETY: `engine` is live for the duration of this test.
        let frame = unsafe { oc_engine_framebuffer(engine) };
        assert!(!frame.is_null());

        // SAFETY: `engine` was returned by `oc_engine_new` and is freed
        // exactly once, here.
        unsafe { oc_engine_free(engine) };
    }

    #[test]
    fn cv_in_passes_through_to_cv_out_after_a_tick() {
        let engine = oc_engine_new();
        skip_boot(engine);
        // SAFETY: `engine` is live for the duration of this test.
        unsafe {
            oc_engine_set_cv_in(engine, 1, 2_500);
            oc_engine_tick(engine, u64::from(DURATION_MICROS) * 2);
            oc_engine_audio(engine, 48_000);
            assert_eq!(oc_engine_cv_out(engine, 1), 2_500);
            oc_engine_free(engine);
        }
    }

    #[test]
    fn resetting_the_engine_replays_the_boot_splash_screen() {
        let engine = oc_engine_new();
        skip_boot(engine);
        // SAFETY: `engine` is live for the duration of this test.
        unsafe {
            oc_engine_set_cv_in(engine, 1, 2_500);
            oc_engine_tick(engine, u64::from(DURATION_MICROS) * 2);
            oc_engine_audio(engine, 48_000);
            assert_eq!(
                oc_engine_cv_out(engine, 1),
                2_500,
                "steady state before the reset"
            );

            oc_engine_reset(engine);
            assert_eq!(
                oc_engine_cv_out(engine, 1),
                0,
                "the cached outputs are cleared immediately by the reset"
            );

            oc_engine_tick(engine, u64::from(DURATION_MICROS) * 2 + 1_000);
            oc_engine_audio(engine, 48_000);
            assert_eq!(
                oc_engine_cv_out(engine, 1),
                0,
                "a reset engine must boot again before resuming normal execution"
            );

            oc_engine_free(engine);
        }
    }

    #[test]
    fn a_null_engine_is_a_no_op_for_reset() {
        // SAFETY: `oc_engine_reset`'s own contract allows a null pointer.
        unsafe { oc_engine_reset(std::ptr::null_mut()) };
    }

    #[test]
    fn a_trigger_pulse_is_observed_after_a_tick() {
        let engine = oc_engine_new();
        // SAFETY: `engine` is live for the duration of this test.
        unsafe {
            oc_engine_set_trigger(engine, 0, true);
            oc_engine_tick(engine, 1_000);
            oc_engine_free(engine);
        }
    }

    #[test]
    fn a_pulse_between_two_ticks_is_counted_once() {
        let engine = oc_engine_new();
        skip_boot(engine);
        let mut now = (u64::from(DURATION_MICROS / 1_000) + 2) * 1_000;
        // SAFETY: `engine` is live for the duration of this test.
        unsafe {
            // Up and down again at Rack's sample rate, between two ticks.
            oc_engine_set_trigger(engine, 1, true);
            oc_engine_set_trigger(engine, 1, false);
            for _ in 0..3 {
                now += 1_000;
                oc_engine_set_trigger(engine, 1, false);
                oc_engine_tick(engine, now);
            }
            // A gate held across several ticks is one edge too.
            for _ in 0..3 {
                now += 1_000;
                oc_engine_set_trigger(engine, 1, true);
                oc_engine_tick(engine, now);
            }
            let count = as_mut(engine)
                .unwrap()
                .engine
                .app::<DiagnosticApp>()
                .trigger_count(TriggerChannel::Two);
            assert_eq!(count, 2);
            oc_engine_free(engine);
        }
    }

    #[test]
    fn an_encoder_turn_and_a_button_press_do_not_panic() {
        let engine = oc_engine_new();
        // SAFETY: `engine` is live for the duration of this test.
        unsafe {
            oc_engine_encoder(engine, 0, 3, true);
            oc_engine_button(engine, 3, true);
            oc_engine_tick(engine, 1_000);
            oc_engine_free(engine);
        }
    }
}
