//! The Ratchet applet on the mock engine (journal/D-032): what reaches the
//! outputs, tick by tick, for the edges `TR1` receives.

use oc_core::apps::AppId;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::ratchet::burst::{Count, Model};
use oc_core::apps::ratchet::{Setting, TRIGGER_MV, sweep};
use oc_core::modulation::ops::{Op, OpKind, Ops};
use oc_core::modulation::{Assign, AssignLine, Effect, Source};
use oc_core::platform::{Button, CvChannel, TriggerChannel};
use oc_core::testing::{MockEngine, mock_engine_at_boot};

/// An engine running Ratchet, past the splash.
fn ratchet() -> MockEngine {
    let mut engine = mock_engine_at_boot(0);
    engine.select_app(AppId::Ratchet);
    engine.skip_splash();
    engine
}

/// Runs `ticks` one-millisecond ticks, `TR1` set by `gate(tick)`; returns the
/// ticks at which A and B rose.
fn run(engine: &mut MockEngine, ticks: u32, gate: impl Fn(u32) -> bool) -> (Vec<u32>, Vec<u32>) {
    let (mut a_edges, mut b_edges) = (Vec::new(), Vec::new());
    let (mut a_was, mut b_was) = (false, false);
    for tick in 0..ticks {
        engine.parts_mut().2.set(TriggerChannel::One, gate(tick));
        engine.clock().advance(1_000);
        engine.tick();
        let outputs = engine.outputs();
        let (a, b) = (outputs[0] == TRIGGER_MV, outputs[1] == TRIGGER_MV);
        if a && !a_was {
            a_edges.push(tick);
        }
        if b && !b_was {
            b_edges.push(tick);
        }
        (a_was, b_was) = (a, b);
    }
    (a_edges, b_edges)
}

/// Turns the panel to `setting` and turns it by `turns` detents.
fn set(engine: &mut MockEngine, setting: Setting, turns: i8) {
    // Back to the first setting, where the paged list stops, then on.
    engine.parts_mut().3.turn(0, -64);
    engine.clock().advance(1_000);
    engine.tick();
    while engine.app::<RatchetApp>().selected() != setting {
        engine.parts_mut().3.turn(0, 1);
        engine.clock().advance(1_000);
        engine.tick();
    }
    engine.parts_mut().3.turn(1, turns);
    engine.clock().advance(1_000);
    engine.tick();
}

/// Presses and releases `button`.
fn press(engine: &mut MockEngine, button: Button) {
    for down in [true, true, true, true, false, false, false, false] {
        engine.parts_mut().3.hold(button, down);
        engine.clock().advance(1_000);
        engine.tick();
    }
}

/// Clicks the right encoder: its switch opens the input submenu.
fn click(engine: &mut MockEngine) {
    press(engine, Button::RightEncoder);
}

/// Clicks the left encoder, whose switch closes the input submenu.
fn close(engine: &mut MockEngine) {
    press(engine, Button::LeftEncoder);
}

/// Turns encoder `index` by `detents`, one tick.
fn turn(engine: &mut MockEngine, index: usize, detents: i8) {
    engine.parts_mut().3.turn(index, detents);
    engine.clock().advance(1_000);
    engine.tick();
}

/// In the open submenu, picks `line` and turns it by `detents`.
fn turn_line(engine: &mut MockEngine, line: AssignLine, detents: i8) {
    while engine.app::<RatchetApp>().assigning() != Some(line) {
        turn(engine, 0, 1);
    }
    turn(engine, 1, detents);
}

/// Assigns input `cv` (1 to 4) to `setting` with `effect`, the signal
/// otherwise as it comes, through the submenu.
fn assign(engine: &mut MockEngine, setting: Setting, cv: i8, effect: Effect) {
    set(engine, setting, 0);
    click(engine);
    assert_eq!(
        engine.app::<RatchetApp>().assigning(),
        Some(AssignLine::Input)
    );
    turn_line(engine, AssignLine::Input, cv);
    // From the first, whatever it was before: SET, ADD, MULT.
    let picked = match effect {
        Effect::Set => 0,
        Effect::Add => 1,
        Effect::Mul => 2,
    };
    turn_line(engine, AssignLine::Mode, -2);
    turn_line(engine, AssignLine::Mode, picked);
    close(engine);
    assert_eq!(engine.app::<RatchetApp>().assigning(), None);
}

/// Makes the intervals constant: a curve of 0, the default.
fn constant(engine: &mut MockEngine) {
    assert_eq!(engine.app::<RatchetApp>().settings().curve_tenths, 0);
}

/// A short trigger at `at`.
fn pulse(at: u32) -> impl Fn(u32) -> bool {
    move |tick| tick == at
}

#[test]
fn a_trigger_is_copied_to_a_and_bursts_on_b() {
    let mut engine = ratchet();
    // Defaults: mode FIRST, 4 repeats, 100 ms, shape 0 (even).
    let (a, b) = run(&mut engine, 1_000, pulse(10));
    assert_eq!(a, [10]);
    assert_eq!(b, [10, 110, 210, 310, 410], "the trigger and four repeats");
    // Shape -1.0, accelerating: from 100 ms down to 50 ms, geometrically.
    set(&mut engine, Setting::Shape, -10);
    assert_eq!(engine.app::<RatchetApp>().settings().curve_tenths, -10);
    let (_, b) = run(&mut engine, 1_000, pulse(10));
    let gaps: Vec<u32> = b.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(gaps, [100, 80, 63, 50]);
    // Shape +1.0, slowing down: from 100 ms up to 200 ms.
    set(&mut engine, Setting::Shape, 20);
    let (_, b) = run(&mut engine, 1_000, pulse(10));
    let gaps: Vec<u32> = b.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(gaps, [100, 126, 159, 200]);
}

#[test]
fn a_trigger_lasts_five_milliseconds() {
    let mut engine = ratchet();
    let mut high = 0;
    engine.parts_mut().2.set(TriggerChannel::One, true);
    for _ in 0..20 {
        engine.clock().advance(1_000);
        engine.tick();
        if engine.outputs()[0] == TRIGGER_MV {
            high += 1;
        }
    }
    assert_eq!(high, 5);
}

#[test]
fn b_can_leave_out_the_incoming_trigger() {
    let mut engine = ratchet();
    set(&mut engine, Setting::Passthru, 1);
    assert!(!engine.app::<RatchetApp>().passthru());
    let (_, b) = run(&mut engine, 1_000, pulse(10));
    assert_eq!(b.first(), Some(&110));
    assert_eq!(b.len(), 4);
}

#[test]
fn a_gate_burst_runs_while_the_gate_is_up() {
    let mut engine = ratchet();
    set(&mut engine, Setting::Count, 40);
    assert_eq!(engine.app::<RatchetApp>().settings().count, Count::Gate);
    constant(&mut engine);
    let (_, b) = run(&mut engine, 1_000, |tick| (10..460).contains(&tick));
    assert_eq!(b, [10, 110, 210, 310, 410], "nothing after the gate falls");
}

#[test]
fn a_new_edge_restarts_the_burst() {
    let mut engine = ratchet();
    constant(&mut engine);
    let (a, b) = run(&mut engine, 1_000, |tick| tick == 10 || tick == 160);
    assert_eq!(a, [10, 160]);
    assert_eq!(b, [10, 110, 160, 260, 360, 460, 560]);
}

#[test]
fn an_input_adds_to_a_setting_or_sets_it() {
    let mut engine = ratchet();
    constant(&mut engine);
    // COUNT takes CV1 added, FIRST follows CV2.
    assign(&mut engine, Setting::Count, 1, Effect::Add);
    assign(&mut engine, Setting::Time, 2, Effect::Set);
    let count = RatchetApp::assign(Setting::Count, &engine.assigned::<RatchetApp>()).unwrap();
    assert_eq!(
        (count.input, count.effect),
        (Some(Source::Jack(CvChannel::One)), Effect::Add)
    );
    let time = RatchetApp::assign(Setting::Time, &engine.assigned::<RatchetApp>()).unwrap();
    assert_eq!(
        (time.input, time.effect),
        (Some(Source::Jack(CvChannel::Two)), Effect::Set)
    );
    {
        let (analog_in, ..) = engine.parts_mut();
        analog_in.patch(CvChannel::One, 1_000);
        analog_in.patch(CvChannel::Two, 1_000);
    }
    let (_, b) = run(&mut engine, 2_000, pulse(10));
    assert_eq!(
        b.len(),
        1 + 8,
        "a volt on CV1 adds four repeats to four: {b:?}"
    );
    assert_eq!(
        b[1] - b[0],
        50,
        "followed, a volt on CV2 sets 100 ms halved"
    );
}

#[test]
fn an_input_only_counts_once_chosen_and_b_init_takes_none() {
    let mut engine = ratchet();
    engine.parts_mut().0.patch(CvChannel::One, 5_000);
    let (_, b) = run(&mut engine, 1_000, pulse(10));
    assert_eq!(b.len(), 5, "no input chosen: the panel's count");
    set(&mut engine, Setting::Passthru, 0);
    click(&mut engine);
    assert_eq!(engine.app::<RatchetApp>().assigning(), None);
    assert_eq!(
        RatchetApp::assign(Setting::Passthru, &engine.assigned::<RatchetApp>()),
        None
    );
}

#[test]
fn an_input_can_multiply_a_setting() {
    let mut engine = ratchet();
    constant(&mut engine);
    assign(&mut engine, Setting::Count, 1, Effect::Mul);
    // 2.5 V halves the four repeats.
    engine.parts_mut().0.patch(CvChannel::One, 2_500);
    let (_, b) = run(&mut engine, 1_000, pulse(10));
    assert_eq!(b.len(), 1 + 2, "{b:?}");
}

/// In the open submenu, gives line `at` of the operations `kind`, its rank
/// in the list (1 for `ADD`), and turns its value by `detents`.
fn operation(engine: &mut MockEngine, at: u8, kind: i8, detents: i8) {
    turn_line(engine, AssignLine::Op(at), -4);
    turn_line(engine, AssignLine::Op(at), kind);
    click(engine);
    assert_eq!(
        engine.app::<RatchetApp>().assigning(),
        Some(AssignLine::Value(at))
    );
    // Slowly after the kind: a fast turn goes further a detent.
    run(engine, 500, |_| false);
    turn(engine, 1, detents);
    close(engine);
    assert_eq!(
        engine.app::<RatchetApp>().assigning(),
        Some(AssignLine::Op(at)),
        "back to the operation"
    );
}

#[test]
fn the_signal_goes_through_its_operations_before_its_effect() {
    let mut engine = ratchet();
    constant(&mut engine);
    set(&mut engine, Setting::Count, 0);
    click(&mut engine);
    turn_line(&mut engine, AssignLine::Input, 1);
    turn_line(&mut engine, AssignLine::Mode, 1);
    // Halved, then 0.50 V up: 1 V reads 1.0 V, four repeats added.
    operation(&mut engine, 0, 2, -10);
    operation(&mut engine, 1, 1, 10);
    let shaped = |engine: &MockEngine| {
        RatchetApp::assign(Setting::Count, &engine.assigned::<RatchetApp>()).unwrap()
    };
    let (half, up) = (Op::new(OpKind::Mult, 50), Op::new(OpKind::Add, 50));
    assert_eq!(shaped(&engine).ops, Ops::of(&[half, up]));
    assert_eq!(shaped(&engine).shape(1_000), 1_000);
    assert_eq!(shaped(&engine).shape(-1_000), 0, "the gain inverts nothing");
    // At most 0.5 V: four repeats plus two.
    operation(&mut engine, 2, 4, -95);
    let most = Op::new(OpKind::Max, 50);
    assert_eq!(shaped(&engine).ops, Ops::of(&[half, up, most]));
    close(&mut engine);
    assert_eq!(
        engine.app::<RatchetApp>().assigning(),
        None,
        "the left click closes it"
    );
    engine.parts_mut().0.patch(CvChannel::One, 4_000);
    let (_, b) = run(&mut engine, 1_000, pulse(10));
    assert_eq!(b.len(), 1 + 4 + 2, "{b:?}");
}

#[test]
fn the_submenu_reads_its_input_and_the_range_seen() {
    let mut engine = ratchet();
    set(&mut engine, Setting::Shape, 0);
    click(&mut engine);
    assert_eq!(engine.app::<RatchetApp>().observed(), None, "no input yet");
    turn_line(&mut engine, AssignLine::Input, 3);
    for millivolts in [1_000, -2_000, 3_000, 500] {
        engine.parts_mut().0.patch(CvChannel::Three, millivolts);
        engine.clock().advance(1_000);
        engine.tick();
    }
    let (low, high) = engine.app::<RatchetApp>().observed().unwrap();
    assert!((-2_010..=-1_990).contains(&low) && (2_990..=3_010).contains(&high));
    // A new input starts the range again.
    turn_line(&mut engine, AssignLine::Input, 1);
    let (low, high) = engine.app::<RatchetApp>().observed().unwrap();
    assert!(low > -100 && high < 100, "{low} {high}");
}

#[test]
fn the_left_switch_starts_a_burst_by_hand() {
    let mut engine = ratchet();
    // The switch acts on press, unlike `up`, which waited for its release:
    // held through the run, it fires once, within it.
    engine.parts_mut().3.hold(Button::LeftEncoder, true);
    let (a, b) = run(&mut engine, 1_000, |_| false);
    assert_eq!(a.len(), 1);
    assert_eq!(b.len(), 5);
}

#[test]
fn the_panel_walks_and_bounds_the_settings() {
    let mut engine = ratchet();
    set(&mut engine, Setting::Time, -100);
    assert_eq!(engine.app::<RatchetApp>().settings().time_micros, 2_000);
    // The shape, -3.0 to +3.0 in tenths.
    set(&mut engine, Setting::Shape, -100);
    assert_eq!(engine.app::<RatchetApp>().settings().curve_tenths, -30);
    set(&mut engine, Setting::Shape, 100);
    assert_eq!(engine.app::<RatchetApp>().settings().curve_tenths, 30);
    // The chance, 1 to 100 %.
    set(&mut engine, Setting::Chance, -120);
    assert_eq!(engine.app::<RatchetApp>().settings().chance_percent, 1);
    set(&mut engine, Setting::Chance, 120);
    assert_eq!(engine.app::<RatchetApp>().settings().chance_percent, 100);
    set(&mut engine, Setting::Count, -10);
    assert_eq!(
        engine.app::<RatchetApp>().settings().count,
        Count::Repeats(1)
    );
}

#[test]
fn the_rate_of_tr1_is_measured() {
    let mut engine = ratchet();
    assert_eq!(engine.app::<RatchetApp>().bpm(), None);
    // A trigger every 500 ms: 120 BPM.
    run(&mut engine, 2_600, |tick| tick % 500 == 10);
    assert_eq!(engine.app::<RatchetApp>().bpm(), Some(120));
    // Silent for more than two seconds: unknown again.
    run(&mut engine, 2_100, |_| false);
    assert_eq!(engine.app::<RatchetApp>().bpm(), None);
}

#[test]
fn with_sync_on_first_is_a_fraction_of_the_period() {
    let mut engine = ratchet();
    constant(&mut engine);
    set(&mut engine, Setting::Sync, 1);
    assert_eq!(engine.app::<RatchetApp>().sync(), Some((1, 4)));
    // Triggers 800 ms apart: from the second one on, a quarter is 200 ms.
    let (_, b) = run(&mut engine, 1_700, |tick| tick == 10 || tick == 810);
    let second: Vec<u32> = b.iter().copied().filter(|&tick| tick >= 810).collect();
    assert_eq!(second, [810, 1_010, 1_210, 1_410, 1_610]);
    // The first burst, with no rate yet, used FIRST's milliseconds.
    assert_eq!(b[1] - b[0], 100);
    set(&mut engine, Setting::Time, -1);
    assert_eq!(engine.app::<RatchetApp>().sync(), Some((1, 3)));
    // The fractions above a third, longest first: x2, x1.5, x4/3, x1,
    // x3/4, x2/3, then /2 and shorter.
    set(&mut engine, Setting::Time, -2);
    assert_eq!(engine.app::<RatchetApp>().sync(), Some((2, 3)));
    set(&mut engine, Setting::Time, -1);
    assert_eq!(engine.app::<RatchetApp>().sync(), Some((3, 4)));
    set(&mut engine, Setting::Time, -2);
    assert_eq!(engine.app::<RatchetApp>().sync(), Some((4, 3)));
    set(&mut engine, Setting::Time, -1);
    assert_eq!(engine.app::<RatchetApp>().sync(), Some((3, 2)));
}

#[test]
fn the_burst_settings_are_on_page_one_and_the_options_on_page_two() {
    let mut engine = ratchet();
    for (setting, page) in [
        (Setting::Count, 0),
        (Setting::Shape, 0),
        (Setting::Chance, 0),
        (Setting::Passthru, 1),
        (Setting::Sync, 1),
        (Setting::Mode, 1),
    ] {
        set(&mut engine, setting, 0);
        assert_eq!(engine.app::<RatchetApp>().page(), page, "{setting:?}");
    }
}

#[test]
fn mode_span_spreads_the_repeats_over_the_step() {
    let mut engine = ratchet();
    set(&mut engine, Setting::Mode, 1);
    assert_eq!(engine.app::<RatchetApp>().settings().model, Model::Span);
    assert_eq!(engine.app::<RatchetApp>().page(), 1, "MODE is on page 2");
    set(&mut engine, Setting::Sync, 1);
    // SPAN x1 of an 800 ms period: four even repeats at fifths of it.
    set(&mut engine, Setting::Time, -5);
    assert_eq!(engine.app::<RatchetApp>().sync(), Some((1, 1)));
    let (_, b) = run(&mut engine, 1_700, |tick| tick == 10 || tick == 810);
    let second: Vec<u32> = b.iter().copied().filter(|&tick| tick >= 810).collect();
    assert_eq!(second, [810, 970, 1_130, 1_290, 1_450]);
    // Accelerating: the repeats crowd towards the next step, within it.
    set(&mut engine, Setting::Shape, -20);
    let (_, b) = run(&mut engine, 1_700, |tick| tick == 10 || tick == 810);
    let second: Vec<u32> = b.iter().copied().filter(|&tick| tick >= 810).collect();
    let gaps: Vec<u32> = second.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert!(gaps.windows(2).all(|pair| pair[1] < pair[0]), "{gaps:?}");
    assert!(
        *second.last().unwrap() < 1_610,
        "within the step: {second:?}"
    );
}

#[test]
fn each_repeat_fires_with_its_chance() {
    let mut engine = ratchet();
    // 100 %: every repeat, every time.
    let (_, b) = run(&mut engine, 5_000, |tick| tick % 500 == 10);
    assert_eq!(b.len(), 10 * 5);
    // 50 %: about half the repeats over many bursts, the incoming trigger
    // always passed through; the same each run, the rolls being seeded.
    set(&mut engine, Setting::Chance, -50);
    assert_eq!(engine.app::<RatchetApp>().settings().chance_percent, 50);
    let (a, b) = run(&mut engine, 20_000, |tick| tick % 500 == 10);
    assert_eq!(a.len(), 40);
    let repeats = b.len() - 40;
    assert!(
        (60..=100).contains(&repeats),
        "{repeats} of 160 repeats fired"
    );
}

#[test]
fn a_repeat_that_does_not_fire_keeps_the_others_in_place() {
    let mut engine = ratchet();
    set(&mut engine, Setting::Chance, -70);
    let (_, b) = run(&mut engine, 30_000, |tick| tick % 1_000 == 10);
    // Every edge on B is a whole number of 100 ms after its burst's start.
    for tick in b {
        assert_eq!((tick % 1_000 - 10) % 100, 0, "{tick} is off the grid");
    }
}

#[test]
fn a_scroll_bar_left_of_the_settings_shows_the_page() {
    use oc_core::platform::Display as _;
    let mut engine = ratchet();
    engine.tick();
    // Page 1 of 2: the thumb over the top half of the rows (8..40).
    let frame = engine.parts_mut().4.frame_mut().clone();
    assert!(frame.pixel(0, 8) && frame.pixel(2, 23) && !frame.pixel(0, 24) && !frame.pixel(2, 39));
    set(&mut engine, Setting::Mode, 0);
    let frame = engine.parts_mut().4.frame_mut().clone();
    assert!(!frame.pixel(0, 8) && !frame.pixel(2, 23) && frame.pixel(0, 24) && frame.pixel(2, 39));
    // Nothing in the title bar right of the clock's mark (80 to 84, past the
    // tempo), where an old cursor once sat.
    assert!((86..oc_core::framebuffer::WIDTH_I32).all(|x| (0..8).all(|y| !frame.pixel(x, y))));
}

#[test]
fn the_timeline_follows_the_burst_under_way() {
    use oc_core::platform::Display as _;
    let mut engine = ratchet();
    // One trigger, then 240 ms of the default burst (4 x 100 ms, scaled to
    // 400 ms over 127 columns): two repeats sent, the playhead at x 76.
    run(&mut engine, 250, |tick| tick == 10);
    let frame = engine.parts_mut().4.frame_mut().clone();
    // The incoming trigger and the repeats sent are bold, the others thin.
    for x in [0, 1, 30, 31, 32, 62, 63, 64] {
        assert!(frame.pixel(x, 55), "bold at {x}");
    }
    assert!(frame.pixel(95, 55) && !frame.pixel(94, 55) && !frame.pixel(96, 55));
    // The playhead's tip, alone on its row.
    let tips: Vec<i32> = (0..128).filter(|&x| frame.pixel(x, 46)).collect();
    assert_eq!(tips, [75]);
    // Once the burst is over, the timeline shows the next one, all thin.
    run(&mut engine, 300, |_| false);
    let frame = engine.parts_mut().4.frame_mut().clone();
    assert!(frame.pixel(31, 55) && !frame.pixel(30, 55) && !frame.pixel(32, 55));
    assert!((0..128).all(|x| !frame.pixel(x, 46)));
}

#[test]
fn the_submenu_takes_the_whole_screen_in_a_frame() {
    use oc_core::platform::Display as _;
    let mut engine = ratchet();
    set(&mut engine, Setting::Count, 0);
    click(&mut engine);
    engine.parts_mut().2.set(TriggerChannel::One, true);
    engine.clock().advance(1_000);
    engine.tick();
    let frame = engine.parts_mut().4.frame_mut().clone();
    // No activity on top: the title bar's lights are covered; left of
    // them, the engine's marks of the slots (journal/D-046).
    assert!((oc_core::gfx::controls::TITLE_LEFT..128).all(|x| !frame.pixel(x, 0)));
    // The frame's sides down to the last row, and the edge broken by the
    // title.
    assert!(frame.pixel(0, 30) && frame.pixel(127, 30));
    assert!((0..128).all(|x| frame.pixel(x, 63)));
    assert!(frame.pixel(64, 3) && !frame.pixel(5, 3));
    // Nothing of the applet's screen under the last line.
    assert!((1..127).all(|x| (36..63).all(|y| !frame.pixel(x, y))));
}

#[test]
fn the_gauge_shows_the_signal_above_and_the_setting_under() {
    use oc_core::platform::Display as _;
    let mut engine = ratchet();
    assign(&mut engine, Setting::Count, 1, Effect::Add);
    set(&mut engine, Setting::Count, 0);
    click(&mut engine);
    let frame_at = |engine: &mut MockEngine, millivolts| {
        engine.parts_mut().0.patch(CvChannel::One, millivolts);
        engine.clock().advance(1_000);
        engine.tick();
        engine.parts_mut().4.frame_mut().clone()
    };
    let lit = |frame: &oc_core::framebuffer::FrameBuffer, y| {
        (44..126)
            .filter(|&x| frame.pixel(x, y))
            .collect::<Vec<i32>>()
    };
    frame_at(&mut engine, 1_000);
    let frame = frame_at(&mut engine, 5_000);
    // Above the axis (row 12), x 46 to 122 for -10 V to +10 V: 5 V near
    // x 103, a cursor of three pixels taller than the ends.
    let above = lit(&frame, 8);
    assert!(
        above.len() == 3 && (102..=103).contains(&above[1]),
        "{above:?}"
    );
    // On it, nothing but the ends and the swing seen, 0 V to 5 V.
    let axis = lit(&frame, 12);
    assert_eq!((axis[0], axis[axis.len() - 1]), (46, 122), "{axis:?}");
    let swing = &axis[1..axis.len() - 1];
    assert!((83..=88).contains(&swing[0]), "{axis:?}");
    assert!((102..=103).contains(&swing[swing.len() - 1]), "{axis:?}");
    assert_eq!(
        usize::try_from(swing[swing.len() - 1] - swing[0]).unwrap() + 1,
        swing.len(),
        "one stretch"
    );
    // Under it, for 1 to 33 (GATE) repeats: the panel's 4 a stroke at x 53,
    // 4 + 4 x 5 V (23 or 24 as the converter reads) a cursor near x 99.
    let under = lit(&frame, 16);
    assert_eq!(under.len(), 1 + 3, "{under:?}");
    assert_eq!(under[0], 53);
    assert!((97..=101).contains(&under[2]), "{under:?}");
    // Halved, the signal and its swing show what the setting receives.
    operation(&mut engine, 0, 2, -10);
    let frame = frame_at(&mut engine, 5_000);
    let halved = lit(&frame, 8);
    assert!((93..=94).contains(&halved[1]), "{halved:?}");
    let axis = lit(&frame, 12);
    assert!((93..=94).contains(&axis[axis.len() - 2]), "{axis:?}");
    assert!(lit(&frame, 16)[2] < 80);
    // Turned over, it goes the other way from 0 V, its swing too.
    let specs = engine.apps().focused().param_specs();
    let count = specs.iter().position(|spec| spec.name == "COUNT").unwrap();
    let turned = Assign {
        ops: Ops::of(&[Op::new(OpKind::Mult, -100)]),
        ..engine.apps().assign(0, count).unwrap()
    };
    engine.apps_mut().set_assign(0, count, turned).unwrap();
    let frame = frame_at(&mut engine, 5_000);
    assert!((64..=66).contains(&lit(&frame, 8)[1]));
    let axis = lit(&frame, 12);
    assert!((64..=66).contains(&axis[1]), "{axis:?}");
    assert!((83..=88).contains(&axis[axis.len() - 2]), "{axis:?}");
}

#[test]
fn an_input_that_sets_a_setting_stands_in_for_its_value() {
    use oc_core::platform::Display as _;
    let mut engine = ratchet();
    let value_area = |frame: &oc_core::framebuffer::FrameBuffer| {
        (60..98).any(|x| (17..23).any(|y| frame.pixel(x, y)))
    };
    // COUNT's row on the main screen, highlighted: its value shows dark on
    // the lit row, so look at the next row, FIRST.
    set(&mut engine, Setting::Count, 0);
    let frame = engine.parts_mut().4.frame_mut().clone();
    assert!(value_area(&frame), "100 MS");
    assign(&mut engine, Setting::Time, 2, Effect::Set);
    set(&mut engine, Setting::Count, 0);
    let frame = engine.parts_mut().4.frame_mut().clone();
    assert!(!value_area(&frame), "no panel value beside =CV2");
    // Its input in its place.
    assert!((101..125).any(|x| (17..23).any(|y| frame.pixel(x, y))));
}

#[test]
fn a_count_takes_any_signal() {
    use oc_core::apps::ratchet::burst::{MAX_REPEATS, count_from};
    for effect in [Effect::Set, Effect::Add, Effect::Mul] {
        let from = |millivolts| count_from(Count::Repeats(4), millivolts, effect);
        assert_eq!(from(i32::MAX), Count::Repeats(MAX_REPEATS), "{effect:?}");
        assert_eq!(from(i32::MIN), Count::Repeats(1), "{effect:?}");
    }
}

#[test]
fn each_setting_is_swept_end_to_end_by_its_own_range() {
    // Followed: COUNT 4 per volt over 1 to 32, SHAPE a volt per 1.0, PROB
    // 20 % per volt.
    assert_eq!(sweep(Setting::Count, Model::First), Some((0, 7_750)));
    assert_eq!(sweep(Setting::Shape, Model::First), Some((-3_000, 3_000)));
    assert_eq!(sweep(Setting::Chance, Model::First), Some((0, 5_000)));
    // The time is 100 ms at 0 V and halves per volt: about 4.3 V of
    // halvings to 2 s, 5.6 V to 2 ms; SPAN from 400 ms, up to 8 s.
    let (slow, fast) = sweep(Setting::Time, Model::First).unwrap();
    assert!((-4_330..=-4_310).contains(&slow) && (5_630..=5_650).contains(&fast));
    let (slow, fast) = sweep(Setting::Time, Model::Span).unwrap();
    assert!((-4_330..=-4_310).contains(&slow) && (7_630..=7_650).contains(&fast));
    // The options take no input.
    assert_eq!(sweep(Setting::Mode, Model::First), None);
}
