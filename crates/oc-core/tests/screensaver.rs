//! The screensaver (journal/D-070): started from the global
//! page, stopped by any button or a turn of an encoder, the applets playing
//! on behind it, and an OLED that no pixel of it wears.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::AppId;
use oc_core::apps::diagnostic::DiagnosticApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::engine::Busy;
use oc_core::framebuffer::{FrameBuffer, HEIGHT, WIDTH};
use oc_core::global::GlobalLine;
use oc_core::platform::{Button, CvChannel};
use oc_core::screensaver::{self, FRAME_MICROS, FRAMES, Screensaver};
use oc_core::testing::{MockEngine, mock_engine, mock_engine_at_boot};

/// Ticks a switch stays down, and then up: past the debounce, short of a
/// long press.
const CLICK_TICKS: usize = 5;

/// Ticks between two frames of the screensaver, at a tick a millisecond.
const FRAME_TICKS: usize = (FRAME_MICROS / 1_000) as usize;

/// An engine running `id` in the slot with the focus.
fn running(id: AppId) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(id);
    run_ticks(&mut engine, 1);
    engine
}

/// Runs `count` ticks of a millisecond.
fn run_ticks(engine: &mut MockEngine, count: usize) {
    for _ in 0..count {
        engine.clock().advance(1_000);
        engine.tick();
    }
}

/// Holds `button` for `ticks` ticks, then releases it for as many.
fn press_for(engine: &mut MockEngine, button: Button, ticks: usize) {
    for down in [true, false] {
        engine.parts_mut().3.hold(button, down);
        run_ticks(engine, ticks);
    }
}

/// Starts the screensaver from the global page, as a player does: a long
/// `down`, the left encoder to `SCREENSAVER`, a click.
fn start(engine: &mut MockEngine) {
    press_for(
        engine,
        Button::Down,
        usize::try_from(LONG_PRESS_TICKS).unwrap() + 1,
    );
    assert!(engine.global_is_open());
    while engine.global_page().line() != GlobalLine::Screensaver {
        engine.parts_mut().3.turn(0, 1);
        run_ticks(engine, 1);
    }
    press_for(engine, Button::RightEncoder, CLICK_TICKS);
    assert!(engine.screensaver_is_on(), "the click starts it");
}

/// Frame `rank` of the loop, as the screensaver draws it.
fn frame(rank: u32) -> FrameBuffer {
    let mut frame = FrameBuffer::new();
    screensaver::draw(rank, &mut frame);
    frame
}

/// What the panel shows: the frame last presented whole.
fn shown(engine: &mut MockEngine) -> FrameBuffer {
    engine.parts_mut().4.shown().clone()
}

/// Ticks until the panel shows another frame, at most `limit`; how many.
fn ticks_to_next_frame(engine: &mut MockEngine, limit: usize) -> usize {
    let before = shown(engine);
    let mut ticks = 0;
    while shown(engine) == before && ticks < limit {
        run_ticks(engine, 1);
        ticks += 1;
    }
    ticks
}

#[test]
fn the_global_page_starts_it_and_it_takes_the_screen() {
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    // The first frame takes a tick a step, from the click.
    ticks_to_next_frame(&mut engine, usize::from(screensaver::STEPS));
    let first = shown(&mut engine);
    let rank = (0..8).find(|&rank| frame(rank) == first);
    assert!(rank.is_some(), "the screen shows the screensaver");
    let mut rank = rank.unwrap();
    // Every 50 ms the next frame of the loop, and nothing in between.
    ticks_to_next_frame(&mut engine, FRAME_TICKS);
    for _ in 0..4 {
        rank += 1;
        assert_eq!(shown(&mut engine), frame(rank), "frame {rank}");
        assert_eq!(
            ticks_to_next_frame(&mut engine, 2 * FRAME_TICKS),
            FRAME_TICKS
        );
    }
}

#[test]
fn the_host_waits_for_the_boot_to_end() {
    // Over the splash, the boot's gesture is still to be read when it ends.
    let mut engine = mock_engine_at_boot(0);
    assert_eq!(engine.start_screensaver_from_host(), Err(Busy));
    assert!(!engine.screensaver_is_on());
}

#[test]
fn stopped_mid_frame_it_starts_again_from_the_first_frame() {
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    // Into the second frame, a band's fire half stamped in the cache.
    run_ticks(&mut engine, FRAME_TICKS + 20);
    press_for(&mut engine, Button::Up, CLICK_TICKS);
    assert!(!engine.screensaver_is_on());
    assert_eq!(engine.start_screensaver_from_host(), Ok(()));
    let mut ticks = 0;
    while shown(&mut engine) != frame(0) && ticks <= usize::from(screensaver::STEPS) {
        run_ticks(&mut engine, 1);
        ticks += 1;
    }
    assert_eq!(
        shown(&mut engine),
        frame(0),
        "the loop's first frame, whole"
    );
}

#[test]
fn the_host_starts_it_unless_the_settings_are_open() {
    let mut engine = running(AppId::Diagnostic);
    assert_eq!(engine.start_screensaver_from_host(), Ok(()));
    assert!(engine.screensaver_is_on());
    ticks_to_next_frame(&mut engine, usize::from(screensaver::STEPS));
    let first = shown(&mut engine);
    assert!(
        (0..8).any(|rank| frame(rank) == first),
        "the screen shows the screensaver"
    );
    // Asked again, it goes on where it stands.
    assert_eq!(engine.start_screensaver_from_host(), Ok(()));
    press_for(&mut engine, Button::Up, CLICK_TICKS);
    assert!(!engine.screensaver_is_on(), "a button stops it as ever");

    // The settings' draft would outlive a screen it hides.
    press_for(
        &mut engine,
        Button::Down,
        usize::try_from(LONG_PRESS_TICKS).unwrap() + 1,
    );
    for _ in 0..GlobalLine::ALL.len() {
        if engine.global_page().line() != GlobalLine::Setup {
            engine.parts_mut().3.turn(0, 1);
            run_ticks(&mut engine, 1);
        }
    }
    press_for(&mut engine, Button::RightEncoder, CLICK_TICKS);
    assert!(engine.system_is_open());
    assert_eq!(engine.start_screensaver_from_host(), Err(Busy));
    assert!(!engine.screensaver_is_on());
    assert!(engine.system_is_open());
}

#[test]
fn a_frame_s_bands_are_drawn_a_tick_each() {
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    ticks_to_next_frame(&mut engine, FRAME_TICKS);
    // The frame now shown was presented on the tick that drew its last
    // band. Of a frame's other steps, those that draw a band write into
    // the framebuffer alone; its preparation and the stamping of a band's
    // fire write nothing there.
    let bands = usize::from(screensaver::BANDS);
    let mut renders = 0;
    for _ in 0..FRAME_TICKS {
        engine.clock().advance(1_000);
        let before = engine.frame().clone();
        let presents = engine.parts_mut().4.presents;
        engine.tick();
        let drew = *engine.frame() != before;
        let presented = engine.parts_mut().4.presents != presents;
        renders += usize::from(drew);
        assert!(!presented || drew, "a frame presented is a frame drawn");
    }
    assert_eq!(renders, bands, "{bands} bands for a frame, a tick each");
}

#[test]
fn a_loaded_tick_puts_its_step_off() {
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    ticks_to_next_frame(&mut engine, FRAME_TICKS);
    // Every tick has used half its period by the time the screensaver's
    // step comes, the clock read once since the tick began: none is done,
    // the frame waits.
    engine.clock().set_read_cost(500);
    let held = shown(&mut engine);
    let framebuffer = engine.frame().clone();
    run_ticks(&mut engine, 3 * FRAME_TICKS);
    assert_eq!(
        shown(&mut engine),
        held,
        "no frame while every tick is loaded"
    );
    assert_eq!(*engine.frame(), framebuffer, "no band drawn either");
    // The load gone, the frame due is drawn, a step a tick.
    engine.clock().set_read_cost(0);
    let ticks = ticks_to_next_frame(&mut engine, 2 * FRAME_TICKS);
    assert_eq!(
        ticks,
        usize::from(screensaver::STEPS),
        "a frame from its first step"
    );
}

#[test]
fn a_tick_with_room_does_its_step() {
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    ticks_to_next_frame(&mut engine, FRAME_TICKS);
    // A tick that has used less than half its period does its step, by a
    // microsecond: the frames keep their pace. Each reading of the clock
    // moves its time on, so a frame may come a tick early, never late; a
    // reading more before the step would put it off, as it would on a
    // simulator that charges its reads.
    engine.clock().set_read_cost(499);
    for _ in 0..3 {
        let ticks = ticks_to_next_frame(&mut engine, 2 * FRAME_TICKS);
        assert!(ticks <= FRAME_TICKS, "{ticks} ticks for a frame");
    }
}

#[test]
fn any_button_stops_it_and_does_nothing_else() {
    for button in Button::ALL {
        let mut engine = running(AppId::Ratchet);
        let focus = engine.apps().focus();
        start(&mut engine);
        run_ticks(&mut engine, 3 * FRAME_TICKS);
        press_for(&mut engine, button, CLICK_TICKS);
        assert!(!engine.screensaver_is_on(), "{button:?} stops it");
        assert_eq!(engine.apps().focus(), focus, "{button:?} moved the focus");
        assert!(!engine.menu_is_open() && !engine.global_is_open());
        assert_eq!(
            engine.app::<RatchetApp>().assigning(),
            None,
            "{button:?} reached the applet"
        );
        let shown = shown(&mut engine);
        assert!(
            (0..FRAMES).all(|rank| frame(rank) != shown),
            "{button:?}: the applet's screen is back"
        );
    }
}

#[test]
fn a_turn_of_either_encoder_stops_it_and_does_nothing_else() {
    for (encoder, detents) in [(0, 1), (0, -1), (1, 1), (1, -1)] {
        let mut engine = running(AppId::Ratchet);
        let selected = engine.app::<RatchetApp>().selected();
        let settings = *engine.app::<RatchetApp>().settings();
        start(&mut engine);
        run_ticks(&mut engine, 3 * FRAME_TICKS);
        engine.parts_mut().3.turn(encoder, detents);
        run_ticks(&mut engine, 1);
        assert!(
            !engine.screensaver_is_on(),
            "encoder {encoder}, {detents}: stops it"
        );
        assert_eq!(
            engine.app::<RatchetApp>().selected(),
            selected,
            "encoder {encoder}, {detents}: the turn picked another setting"
        );
        assert_eq!(
            *engine.app::<RatchetApp>().settings(),
            settings,
            "encoder {encoder}, {detents}: the turn changed a setting"
        );
        run_ticks(&mut engine, FRAME_TICKS);
        let shown = shown(&mut engine);
        assert!(
            (0..FRAMES).all(|rank| frame(rank) != shown),
            "encoder {encoder}, {detents}: the applet's screen is back"
        );
        // The next turn, after a pause, is the applet's.
        run_ticks(&mut engine, 300);
        engine.parts_mut().3.turn(1, 1);
        run_ticks(&mut engine, 1);
        assert_ne!(
            (
                engine.app::<RatchetApp>().selected(),
                *engine.app::<RatchetApp>().settings()
            ),
            (selected, settings),
            "encoder {encoder}, {detents}: the turn after reaches the applet"
        );
    }
}

#[test]
fn a_turn_of_several_detents_that_stops_it_does_nothing_else() {
    // A hand turns a few detents over tens of milliseconds: the first
    // stops it, the rest of that turn is not the applet's either.
    for encoder in 0..2 {
        let mut engine = running(AppId::Ratchet);
        let selected = engine.app::<RatchetApp>().selected();
        let settings = *engine.app::<RatchetApp>().settings();
        start(&mut engine);
        for _ in 0..6 {
            engine.parts_mut().3.turn(encoder, 1);
            run_ticks(&mut engine, 10);
        }
        assert!(!engine.screensaver_is_on());
        assert_eq!(
            (
                engine.app::<RatchetApp>().selected(),
                *engine.app::<RatchetApp>().settings()
            ),
            (selected, settings),
            "encoder {encoder}: the rest of the turn reached the applet"
        );
        // Still for a moment, the encoders are the applet's again.
        run_ticks(&mut engine, 300);
        engine.parts_mut().3.turn(1, 1);
        run_ticks(&mut engine, 1);
        assert_ne!(
            (
                engine.app::<RatchetApp>().selected(),
                *engine.app::<RatchetApp>().settings()
            ),
            (selected, settings),
            "encoder {encoder}: a turn after a pause reaches the applet"
        );
    }
}

#[test]
fn a_long_press_that_stops_it_opens_nothing() {
    for button in Button::ALL {
        let mut engine = running(AppId::Diagnostic);
        let mode = engine.app::<DiagnosticApp>().mode();
        start(&mut engine);
        press_for(
            &mut engine,
            button,
            usize::try_from(LONG_PRESS_TICKS).unwrap() * 2,
        );
        assert!(!engine.screensaver_is_on());
        assert!(
            !engine.global_is_open() && !engine.routing_is_open(),
            "{button:?}: its long press opened a page"
        );
        assert!(
            engine.apps().frozen().is_none(),
            "{button:?}: froze the panel"
        );
        assert_eq!(engine.app::<DiagnosticApp>().mode(), mode);
    }
}

#[test]
fn the_chord_stops_it_too() {
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    for down in [true, false] {
        engine.parts_mut().3.hold(Button::Up, down);
        engine.parts_mut().3.hold(Button::Down, down);
        run_ticks(&mut engine, CLICK_TICKS);
    }
    assert!(!engine.screensaver_is_on());
    assert!(
        !engine.menu_is_open(),
        "the chord that stops it opens nothing"
    );
}

#[test]
fn a_chord_pressed_as_a_hand_does_opens_nothing_either() {
    // `up` first, `down` a few ticks later: `up` stops it, and with `down`
    // the two are held at once, which is not a chord, `up`'s press spent.
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    engine.parts_mut().3.hold(Button::Up, true);
    run_ticks(&mut engine, CLICK_TICKS);
    assert!(!engine.screensaver_is_on());
    engine.parts_mut().3.hold(Button::Down, true);
    run_ticks(&mut engine, CLICK_TICKS);
    assert!(!engine.menu_is_open());
    for button in [Button::Up, Button::Down] {
        engine.parts_mut().3.hold(button, false);
    }
    run_ticks(&mut engine, CLICK_TICKS);
    assert!(!engine.menu_is_open() && !engine.global_is_open());
    // Released, the chord is the chord again.
    for button in [Button::Up, Button::Down] {
        engine.parts_mut().3.hold(button, true);
    }
    run_ticks(&mut engine, CLICK_TICKS);
    assert!(engine.menu_is_open());
}

#[test]
fn turned_for_the_panel_it_shows_whole_frames() {
    let mut engine = running(AppId::Diagnostic);
    let mut settings = *engine.settings();
    settings.display.rotated = true;
    engine.apply_settings(settings);
    start(&mut engine);
    let turned = |rank| {
        let mut turned = frame(rank);
        turned.rotate_half_turn();
        turned
    };
    let mut ranks = Vec::new();
    for _ in 0..3 {
        ticks_to_next_frame(&mut engine, 200);
        let shown = shown(&mut engine);
        let rank = (0..20).find(|&rank| turned(rank) == shown);
        assert!(rank.is_some(), "a whole frame, turned");
        ranks.extend(rank);
    }
    assert!(
        ranks.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "{ranks:?}"
    );
}

#[test]
fn the_applets_play_on_behind_it() {
    let mut engine = running(AppId::Diagnostic);
    start(&mut engine);
    // `DIAGNOSTIC` sends each input but the first to its output, in its
    // first mode.
    let before = engine.outputs();
    engine.parts_mut().0.patch(CvChannel::Two, 2_000);
    run_ticks(&mut engine, 4);
    assert!(engine.screensaver_is_on());
    assert_ne!(engine.outputs(), before, "the outputs follow the inputs");
}

#[test]
fn it_keeps_nothing_but_where_it_stands() {
    // The frame's rank, its step and the time waited: what the steps hand
    // each other lies in the engine's render cache, rebuilt every frame.
    assert!(core::mem::size_of::<Screensaver>() <= 8);
}

/// Each pixel's share of the loop lit, and its longest run lit, in frames,
/// the loop going round.
fn wear() -> (Vec<u32>, Vec<u32>) {
    let pixels = WIDTH * HEIGHT;
    let lit: Vec<Vec<bool>> = (0..FRAMES)
        .map(|rank| {
            let frame = frame(rank);
            (0..pixels)
                .map(|index| {
                    let (x, y) = (index % WIDTH, index / WIDTH);
                    frame.pixel(i32::try_from(x).unwrap(), i32::try_from(y).unwrap())
                })
                .collect()
        })
        .collect();
    let mut on = vec![0; pixels];
    let mut longest = vec![0; pixels];
    let mut run = vec![0; pixels];
    // Twice round, so that a run across the loop's end counts whole.
    for frame in lit.iter().chain(lit.iter()) {
        for (index, &pixel) in frame.iter().enumerate() {
            run[index] = if pixel { run[index] + 1 } else { 0 };
            longest[index] = longest[index].max(run[index]);
        }
    }
    for frame in &lit {
        for (index, &pixel) in frame.iter().enumerate() {
            on[index] += u32::from(pixel);
        }
    }
    (on, longest)
}

#[test]
fn no_pixel_stays_lit() {
    let (on, longest) = wear();
    let always = on.iter().filter(|&&frames| frames == FRAMES).count();
    let busiest = on.iter().copied().max().unwrap();
    let longest = longest.iter().copied().max().unwrap();
    let pixels = f64::from(u32::try_from(on.len()).unwrap());
    let mean = f64::from(on.iter().sum::<u32>()) / f64::from(FRAMES) / pixels;
    let seconds = f64::from(longest) * f64::from(FRAME_MICROS) / 1e6;
    let report = format!(
        "always lit {always}, busiest {:.0} %, longest {seconds:.2} s, mean {:.0} %",
        f64::from(busiest) * 100.0 / f64::from(FRAMES),
        mean * 100.0
    );
    assert_eq!(always, 0, "{report}");
    assert!(busiest * 100 <= 80 * FRAMES, "{report}");
    assert!(longest * FRAME_MICROS <= 2_000_000, "{report}");
}

#[test]
fn the_loop_closes() {
    assert_eq!(
        frame(FRAMES),
        frame(0),
        "the frame after the last is the first"
    );
    assert_ne!(frame(1), frame(0));
}

/// The loop's pictures, pinned: a change to the scene, or to how its steps
/// hand each other their work, shows here before it shows on the panel.
/// After a change meant to alter the picture, set the new value.
#[test]
fn the_pictures_are_pinned() {
    // FNV-1a over every frame's bytes, in order.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for rank in 0..FRAMES {
        for byte in frame(rank).as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    assert_eq!(hash, 0xae7d_1512_0172_da3c, "the loop's pictures changed");
}
