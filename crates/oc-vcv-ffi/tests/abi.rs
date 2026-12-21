//! Robustness tests for the C ABI.
//!
//! These exercise exactly the inputs a C++ plugin could plausibly send by
//! mistake — null pointers, out-of-range indices, a tick before any input is
//! configured — and assert the crate's own promise: none of it panics, and
//! every getter falls back to a harmless, documented default.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::sync::atomic::{AtomicBool, Ordering};

use oc_core::framebuffer::LEN as FRAMEBUFFER_LEN;
use oc_core::platform::{BUTTONS, CV_CHANNELS, ENCODERS, TRIGGER_CHANNELS};
use oc_core::settings::{self, Settings};
use oc_core::splash::DURATION_MICROS;
use oc_core::testing::adc_reading;
use oc_vcv_ffi::{
    OcEngine, oc_engine_audio, oc_engine_button, oc_engine_buttons, oc_engine_cv_channels,
    oc_engine_cv_out, oc_engine_encoder, oc_engine_encoders, oc_engine_framebuffer_copy,
    oc_engine_framebuffer_len, oc_engine_free, oc_engine_new, oc_engine_patches_image,
    oc_engine_patches_image_len, oc_engine_patches_image_load, oc_engine_patches_load,
    oc_engine_patches_max_len, oc_engine_patches_save, oc_engine_set_cv_in, oc_engine_set_trigger,
    oc_engine_settings_load, oc_engine_settings_max_len, oc_engine_settings_save, oc_engine_tick,
    oc_engine_trigger_channels,
};

/// Ticks `engine` comfortably past the end of the boot splash screen, so a
/// test can exercise steady-state applet behaviour on the very next tick
/// instead of waiting out the real animation.
fn skip_boot(engine: *mut OcEngine) {
    let ticks = DURATION_MICROS / 1_000 + 2;
    for step in 0..u64::from(ticks) {
        // SAFETY: `engine` is live for the duration of the calling test.
        unsafe { oc_engine_tick(engine, (step + 1) * 1_000) };
    }
}

/// The frame `engine` shows, copied out.
fn frame_of(engine: *mut OcEngine) -> Vec<u8> {
    let mut frame = vec![0; oc_engine_framebuffer_len()];
    // SAFETY: `engine` is live for the duration of the calling test; `frame`
    // is a whole vector.
    let len = unsafe { oc_engine_framebuffer_copy(engine, frame.as_mut_ptr(), frame.len()) };
    assert_eq!(len, FRAMEBUFFER_LEN);
    frame
}

/// Every function that takes an `engine` pointer must survive a null one.
///
/// A C++ plugin that fails to check `oc_engine_new`'s return value (which the
/// ABI documents as possible, however unlikely) must not crash the host on
/// its very next call.
#[test]
fn null_engine_pointers_are_safe_everywhere() {
    let null_mut = std::ptr::null_mut();
    let null_const = std::ptr::null();

    // SAFETY: every function's contract explicitly allows a null pointer.
    unsafe {
        oc_engine_set_cv_in(null_mut, 0, 2_500);
        oc_engine_set_trigger(null_mut, 0, true);
        oc_engine_encoder(null_mut, 0, 1, true);
        oc_engine_button(null_mut, 0, true);
        oc_engine_tick(null_mut, 1_000);
        oc_engine_audio(null_mut, 48_000);
        oc_engine_free(null_mut);

        assert_eq!(oc_engine_cv_out(null_const, 0), 0);
        let mut frame = vec![0xAA; oc_engine_framebuffer_len()];
        assert_eq!(
            oc_engine_framebuffer_copy(null_const, frame.as_mut_ptr(), frame.len()),
            0
        );
        assert!(frame.iter().all(|&byte| byte == 0xAA), "nothing written");
        let mut image = vec![0xAA; oc_engine_patches_image_len()];
        assert_eq!(
            oc_engine_patches_image(null_mut, image.as_mut_ptr(), image.len()),
            0
        );
        assert!(image.iter().all(|&byte| byte == 0xAA), "nothing written");
        assert_eq!(
            oc_engine_patches_image_load(null_mut, image.as_ptr(), image.len()),
            -2
        );
    }
}

/// Out-of-range channel and index arguments are ignored rather than
/// clamped, wrapped, or panicking, on every setter that takes one.
#[test]
fn out_of_range_indices_are_ignored_not_clamped() {
    let engine = oc_engine_new();
    assert!(!engine.is_null());

    // SAFETY: `engine` is live for the duration of this test and never
    // shared across threads.
    unsafe {
        oc_engine_set_cv_in(engine, u8::MAX, 2_500);
        oc_engine_set_trigger(engine, u8::MAX, true);
        oc_engine_encoder(engine, u8::MAX, 1, true);
        oc_engine_button(engine, u8::MAX, true);
        oc_engine_tick(engine, 1_000);

        // None of the out-of-range writes above should have landed anywhere
        // a valid index could read back.
        for channel in 0..u8::try_from(CV_CHANNELS).expect("CV_CHANNELS fits a u8") {
            assert_eq!(oc_engine_cv_out(engine, channel), 0);
        }
        assert_eq!(oc_engine_cv_out(engine, u8::MAX), 0);

        oc_engine_free(engine);
    }
}

/// A tick against a never-configured engine must produce a defined, inert
/// result rather than reading uninitialised state or panicking.
#[test]
fn ticking_a_freshly_created_engine_is_harmless() {
    let engine = oc_engine_new();
    assert!(!engine.is_null());

    // SAFETY: `engine` is live for the duration of this test.
    unsafe {
        oc_engine_tick(engine, 0);
        for channel in 0..u8::try_from(CV_CHANNELS).expect("CV_CHANNELS fits a u8") {
            assert_eq!(oc_engine_cv_out(engine, channel), 0);
        }

        // Copying every advertised byte must work, even though nothing was
        // configured before the tick above; a buffer too short gets none.
        let mut frame = vec![0; oc_engine_framebuffer_len()];
        let len = oc_engine_framebuffer_copy(engine, frame.as_mut_ptr(), frame.len());
        assert_eq!(len, FRAMEBUFFER_LEN);
        assert_eq!(
            oc_engine_framebuffer_copy(engine, frame.as_mut_ptr(), FRAMEBUFFER_LEN - 1),
            0
        );
        assert_eq!(
            oc_engine_framebuffer_copy(engine, std::ptr::null_mut(), FRAMEBUFFER_LEN),
            0
        );

        oc_engine_free(engine);
    }
}

/// Two engines created back to back must not share state: an ABI bug that
/// aliased a global instead of allocating per-call would only show up with
/// more than one live engine.
#[test]
fn two_engines_are_independent() {
    let first = oc_engine_new();
    let second = oc_engine_new();
    assert!(!first.is_null());
    assert!(!second.is_null());
    assert_ne!(first, second, "two allocations must not coincide");

    skip_boot(first);
    skip_boot(second);

    // SAFETY: both pointers are live for the duration of this test.
    unsafe {
        let same = |first, second| frame_of(first) == frame_of(second);
        assert!(same(first, second), "two fresh engines show the same");

        // The first alone opens its app menu (`up` + `down` held); the
        // module starts with every slot empty, so the screen is what tells.
        let mut now = u64::from(DURATION_MICROS) * 2;
        oc_engine_button(first, 2, true);
        oc_engine_button(first, 3, true);
        for _ in 0..1_200 {
            now += 1_000;
            oc_engine_tick(first, now);
            oc_engine_tick(second, now);
        }
        assert!(!same(first, second), "the second did not follow the first");

        oc_engine_free(first);
        oc_engine_free(second);
    }
}

/// The channel-count getters exist so a plugin never hard-codes the panel
/// layout; they must agree with `oc-core`'s own constants.
#[test]
fn channel_count_getters_match_oc_core() {
    assert_eq!(usize::from(oc_engine_cv_channels()), CV_CHANNELS);
    assert_eq!(usize::from(oc_engine_trigger_channels()), TRIGGER_CHANNELS);
    assert_eq!(usize::from(oc_engine_encoders()), ENCODERS);
    assert_eq!(usize::from(oc_engine_buttons()), BUTTONS);
    assert_eq!(oc_engine_framebuffer_len(), FRAMEBUFFER_LEN);
}

/// What a patch saves, a fresh instance must read back; and a damaged patch
/// must be refused rather than half-applied.
#[test]
fn settings_round_trip_through_the_patch_bytes() {
    let source = oc_engine_new();
    let target = oc_engine_new();
    let mut buffer = vec![0u8; oc_engine_settings_max_len()];

    // SAFETY: both engines are live and `buffer` is as long as stated.
    unsafe {
        let len = oc_engine_settings_save(source, buffer.as_mut_ptr(), buffer.len());
        assert!(len > 1, "the defaults still encode to something");
        assert!(oc_engine_settings_load(target, buffer.as_ptr(), len));

        assert_eq!(
            oc_engine_settings_save(source, buffer.as_mut_ptr(), 1),
            0,
            "a buffer that is too short is refused"
        );
        assert!(!oc_engine_settings_load(target, buffer.as_ptr(), 1));
        assert!(!oc_engine_settings_load(target, std::ptr::null(), 8));
        assert!(!oc_engine_settings_load(
            std::ptr::null_mut(),
            buffer.as_ptr(),
            len
        ));
        assert_eq!(
            oc_engine_settings_save(std::ptr::null(), buffer.as_mut_ptr(), buffer.len()),
            0
        );

        oc_engine_free(source);
        oc_engine_free(target);
    }
}

/// A held level reads back from the audio call as the tick set it, at any
/// rate, a zero one included.
#[test]
fn the_audio_call_keeps_held_levels() {
    let engine = oc_engine_new();
    skip_boot(engine);
    // SAFETY: `engine` is live until freed below.
    unsafe {
        oc_engine_set_cv_in(engine, 0, 2_000);
        oc_engine_tick(engine, 1_000_000);
        oc_engine_audio(engine, 48_000);
        let ticked: Vec<i32> = (0..4)
            .map(|channel| oc_engine_cv_out(engine, channel))
            .collect();
        assert_eq!(ticked[1], adc_reading(0), "the tick's levels are played");
        for rate in [44_100, 96_000, 0] {
            oc_engine_audio(engine, rate);
            let sampled: Vec<i32> = (0..4)
                .map(|channel| oc_engine_cv_out(engine, channel))
                .collect();
            assert_eq!(sampled, ticked, "at {rate} Hz");
        }
        oc_engine_free(engine);
    }
}

/// `TONE` plays at the rate the audio call gives, between two ticks.
#[test]
fn the_audio_call_plays_a_tone_between_ticks() {
    let bank = bank_of(oc_core::apps::AppId::Tone);

    let engine = oc_engine_new();
    // SAFETY: `engine` is live until freed below; `bank` is a whole vector.
    unsafe {
        assert!(oc_engine_patches_load(engine, bank.as_ptr(), bank.len()));
        skip_boot(engine);
        // A 440 Hz sine at 48 kHz: the first samples rise from zero.
        let samples: Vec<i32> = (0..4)
            .map(|_| {
                oc_engine_audio(engine, 48_000);
                oc_engine_cv_out(engine, 0)
            })
            .collect();
        assert!(
            samples.windows(2).all(|pair| pair[0] < pair[1]),
            "{samples:?}"
        );
        oc_engine_free(engine);
    }
}

/// A store of patches whose last, in slot 3, runs `app` alone, in a flash
/// held in memory as the simulators keep theirs.
fn store_of(app: oc_core::apps::AppId) -> Store {
    use oc_core::patch::{PatchName, PatchRequest, PatchSlot, serve};
    use oc_core::testing::{PatchMemoryFlash, mock_engine};

    let mut engine = mock_engine(0);
    engine.select_app(app);
    let mut store = Store::new(PatchMemoryFlash::erased(), Box::default());
    let slot = PatchSlot::ALL[2];
    engine.request_patch(PatchRequest::Save(slot, PatchName::default_for(slot)));
    serve(&mut engine, Some(&mut store));
    store
}

/// The patch store the tests build, as `oc-sim` keeps one.
type Store = oc_core::patch::PatchStore<
    oc_core::testing::PatchMemoryFlash,
    Box<oc_core::patch::PatchBuffers>,
>;

/// The bytes Rack's document keeps of `store`'s patches.
fn bank_from(store: &mut Store) -> Vec<u8> {
    let mut bank = vec![0; oc_engine_patches_max_len()];
    let len = store.export(&mut bank).unwrap();
    bank.truncate(len);
    bank
}

/// The bytes of a bank of patches whose last, in slot 3, runs `app` alone.
fn bank_of(app: oc_core::apps::AppId) -> Vec<u8> {
    bank_from(&mut store_of(app))
}

/// The bytes Rack's document keeps of `engine`'s patches.
///
/// # Safety
///
/// `engine` must be live.
unsafe fn saved_bank(engine: *mut OcEngine) -> Vec<u8> {
    let mut saved = vec![0; oc_engine_patches_max_len()];
    // SAFETY: `engine` is live, per the contract; `saved` is a whole vector.
    let len = unsafe { oc_engine_patches_save(engine, saved.as_mut_ptr(), saved.len()) };
    saved.truncate(len);
    saved
}

/// Rack calls `dataToJson` and the screen's `draw` on its UI thread while
/// `process()` ticks the same engine on the audio thread: Rack's
/// `Engine::toJson` and `Engine::stepBlock` both only share-lock, so they run
/// at once (journal/D-015, R4). The engine must be shareable between
/// threads, which the compiler checks; and while one thread ticks and
/// switches the settings back and forth, what the other reads must be one
/// of the two settings whole, never a mix, with no deadlock or panic.
#[test]
fn the_ui_thread_reads_whole_exports_while_the_audio_thread_ticks() {
    fn shareable<T: Send + Sync>() {}
    shareable::<OcEngine>();

    // Two settings that differ in every field but the screen's.
    let encoded = |settings: &Settings| {
        let mut bytes = vec![0; oc_engine_settings_max_len()];
        let len = settings::encode(settings, &mut bytes).unwrap();
        bytes.truncate(len);
        bytes
    };
    let mut other = Settings::DEFAULT;
    other.calibration.inputs[0].zero_code += 7;
    other.encoder_reversed = [true; ENCODERS];
    other.trigger_delay_micros = 1_000;
    other.encoder_acceleration = 0;
    let both = [encoded(&Settings::DEFAULT), encoded(&other)];
    assert_ne!(both[0], both[1]);

    let bank = bank_of(oc_core::apps::AppId::Tone);
    let engine = oc_engine_new();
    // SAFETY: `engine` is live until freed below; `bank` is a whole vector.
    unsafe { assert!(oc_engine_patches_load(engine, bank.as_ptr(), bank.len())) };
    skip_boot(engine);

    // SAFETY: `engine` is live until freed below, after both threads joined.
    let shared: &OcEngine = unsafe { &*engine };
    let ticking = AtomicBool::new(true);
    let mut rounds = 0_u32;
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let engine = std::ptr::from_ref(shared).cast_mut();
            let start = u64::from(DURATION_MICROS) * 2;
            for tick in 0..2_000 {
                // SAFETY: `engine` is live for the whole scope.
                unsafe {
                    let settings = &both[usize::try_from(tick % 2).unwrap()];
                    assert!(oc_engine_settings_load(
                        engine,
                        settings.as_ptr(),
                        settings.len()
                    ));
                    oc_engine_set_cv_in(engine, 0, i32::try_from(tick % 5_000).unwrap());
                    oc_engine_tick(engine, start + tick * 1_000);
                    for _ in 0..48 {
                        oc_engine_audio(engine, 48_000);
                    }
                }
            }
            ticking.store(false, Ordering::Release);
        });
        scope.spawn(|| {
            let engine = std::ptr::from_ref(shared).cast_mut();
            let mut patches = vec![0; oc_engine_patches_max_len()];
            let mut again = vec![0; oc_engine_settings_max_len()];
            let mut frame = vec![0; oc_engine_framebuffer_len()];
            // Reads for as long as the audio thread ticks, so the two overlap.
            while ticking.load(Ordering::Acquire) || rounds < 200 {
                rounds += 1;
                // SAFETY: `engine` is live for the whole scope; the buffers
                // are whole vectors.
                unsafe {
                    let len = oc_engine_patches_save(engine, patches.as_mut_ptr(), patches.len());
                    assert_eq!(&patches[..len], bank.as_slice(), "the patches, whole");
                    let len = oc_engine_settings_save(engine, again.as_mut_ptr(), again.len());
                    assert!(both.contains(&again[..len].to_vec()), "one settings, whole");
                    let len = oc_engine_framebuffer_copy(engine, frame.as_mut_ptr(), frame.len());
                    assert_eq!(len, FRAMEBUFFER_LEN, "a whole frame");
                }
            }
        });
    });
    assert!(rounds >= 200);

    // SAFETY: `engine` was returned by `oc_engine_new`, both threads are
    // done with it, and it is freed exactly once, here.
    unsafe { oc_engine_free(engine) };
}

/// The patches go out with Rack's patch and come back, the last one loaded.
#[test]
fn the_patches_round_trip_through_the_document() {
    let bank = bank_of(oc_core::apps::AppId::Scope);
    let engine = oc_engine_new();
    let again = oc_engine_new();
    // SAFETY: both engines are live until freed below; the buffers are
    // whole vectors.
    unsafe {
        assert!(oc_engine_patches_load(engine, bank.as_ptr(), bank.len()));
        let mut saved = vec![0; oc_engine_patches_max_len()];
        let len = oc_engine_patches_save(engine, saved.as_mut_ptr(), saved.len());
        assert_eq!(&saved[..len], bank.as_slice());
        assert_eq!(
            oc_engine_patches_save(engine, saved.as_mut_ptr(), 3),
            0,
            "too short"
        );
        assert!(!oc_engine_patches_load(
            again,
            bank.as_ptr(),
            bank.len() - 1
        ));
        assert!(!oc_engine_patches_load(
            std::ptr::null_mut(),
            bank.as_ptr(),
            bank.len()
        ));
        assert!(!oc_engine_patches_load(again, std::ptr::null(), 0));
        oc_engine_free(engine);
        oc_engine_free(again);
    }
}

/// The patches go to a file and come back as the browser's simulator and
/// `oc-sim`'s `--patches` keep them: a flash image of the patch store, the
/// last one loaded on the way in, as at power-up (journal/D-015,
/// R-new-patch-files).
#[test]
fn the_patches_go_to_a_file_as_the_simulators_flash_image() {
    let mut store = store_of(oc_core::apps::AppId::Scope);
    let image = store.flash().as_bytes().to_vec();
    let bank = bank_from(&mut store);
    let engine = oc_engine_new();
    let again = oc_engine_new();
    // SAFETY: both engines are live until freed below; the buffers are
    // whole vectors.
    unsafe {
        assert_eq!(
            oc_engine_patches_image_len(),
            oc_core::testing::PATCH_MEMORY_FLASH_BYTES
        );
        assert_eq!(
            oc_engine_patches_image_load(engine, image.as_ptr(), image.len()),
            1,
            "the last patch, loaded"
        );
        assert_eq!(saved_bank(engine), bank, "Rack's document keeps them");

        let mut file = vec![0; oc_engine_patches_image_len()];
        assert_eq!(
            oc_engine_patches_image(engine, file.as_mut_ptr(), file.len()),
            file.len()
        );
        assert_eq!(
            oc_engine_patches_image_load(again, file.as_ptr(), file.len()),
            1
        );
        assert_eq!(
            saved_bank(again),
            bank,
            "the same patches in another module"
        );
        oc_engine_free(engine);
        oc_engine_free(again);
    }
}

/// A file that is not a patches image changes nothing and says so; an
/// erased one is a module without patches.
#[test]
fn a_file_of_another_size_leaves_the_patches_as_they_were() {
    let bank = bank_of(oc_core::apps::AppId::Scope);
    let engine = oc_engine_new();
    // SAFETY: `engine` is live until freed below; the buffers are whole
    // vectors.
    unsafe {
        assert!(oc_engine_patches_load(engine, bank.as_ptr(), bank.len()));
        let short = vec![0xFF; oc_engine_patches_image_len() - 1];
        assert_eq!(
            oc_engine_patches_image_load(engine, short.as_ptr(), short.len()),
            -1
        );
        assert_eq!(
            oc_engine_patches_image_load(engine, std::ptr::null(), 0),
            -2
        );
        assert_eq!(saved_bank(engine), bank, "nothing changed");

        let mut file = vec![0; 3];
        assert_eq!(
            oc_engine_patches_image(engine, file.as_mut_ptr(), file.len()),
            0,
            "too short"
        );

        let erased = vec![0xFF; oc_engine_patches_image_len()];
        assert_eq!(
            oc_engine_patches_image_load(engine, erased.as_ptr(), erased.len()),
            0,
            "no patch"
        );
        assert_ne!(saved_bank(engine), bank, "the patches gone");
        oc_engine_free(engine);
    }
}

/// Rack's undo after a load puts back a document whose bank has no patch to
/// load: the module then plays nothing, as one without patches starts,
/// rather than the applets of the file just undone (journal/D-015,
/// R-new-patch-files).
#[test]
fn patches_with_none_to_load_empty_the_slots() {
    let mut store = store_of(oc_core::apps::AppId::Scope);
    let image = store.flash().as_bytes().to_vec();
    let empty = bank_from(&mut Store::new(
        oc_core::testing::PatchMemoryFlash::erased(),
        Box::default(),
    ));
    let engine = oc_engine_new();
    let fresh = oc_engine_new();
    // SAFETY: both engines are live until freed below; the buffers are
    // whole vectors.
    unsafe {
        assert_eq!(
            oc_engine_patches_image_load(engine, image.as_ptr(), image.len()),
            1
        );
        skip_boot(engine);
        skip_boot(fresh);
        assert_ne!(frame_of(engine), frame_of(fresh), "SCOPE plays");

        assert!(oc_engine_patches_load(engine, empty.as_ptr(), empty.len()));
        let ticks = u64::from(DURATION_MICROS / 1_000 + 2);
        for step in ticks..ticks + 10 {
            oc_engine_tick(engine, (step + 1) * 1_000);
            oc_engine_tick(fresh, (step + 1) * 1_000);
        }
        assert_eq!(frame_of(engine), frame_of(fresh), "every slot empty");
        oc_engine_free(engine);
        oc_engine_free(fresh);
    }
}

/// An image of the right size that does not read leaves the patches as
/// they were, and says so.
#[test]
fn an_unreadable_image_leaves_the_patches_as_they_were() {
    let bank = bank_of(oc_core::apps::AppId::Scope);
    let engine = oc_engine_new();
    // SAFETY: `engine` is live until freed below; the buffers are whole
    // vectors.
    unsafe {
        assert!(oc_engine_patches_load(engine, bank.as_ptr(), bank.len()));
        let garbage = vec![0; oc_engine_patches_image_len()];
        assert_eq!(
            oc_engine_patches_image_load(engine, garbage.as_ptr(), garbage.len()),
            2
        );
        assert_eq!(saved_bank(engine), bank, "nothing changed");
        oc_engine_free(engine);
    }
}
