//! The page of an input as it is drawn (journal/D-035): the source, the mode
//! and the list of modifiers at the left; at the right the signal before and
//! after them, over the last seconds, and the parameter it moves.
//!
//! Each test drives the engine as the backends do and reads the screen.

use std::cell::Cell;

use oc_core::apps::param::Kind;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::sound::Params;
use oc_core::apps::{App, AppHost, AppId, InputSnapshot, TickContext, fresh};
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::fmt::TextBuf;
use oc_core::framebuffer::FrameBuffer;
use oc_core::gfx::Point;
use oc_core::modulation::editor::Param;
use oc_core::modulation::ops::{Op, OpKind, Ops};
use oc_core::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use oc_core::modulation::{Assign, Effect, Source};
use oc_core::platform::{Button, CvChannel, Display as _, MilliVolts};
use oc_core::render_cache::RenderCache;
use oc_core::shared::cell::{CellId, CellKind, CellSettings};
use oc_core::testing::{MockEngine, Standalone, mock_engine};
use oc_core::text::fonts::{FONT_4X6, FONT_5X8, FONT_9X15};
use oc_core::text::{self, Alignment, ColumnFont, TextStyle};

mod common;

use common::show;

/// The columns of the right half, where the signal is drawn.
const PANEL: core::ops::RangeInclusive<i32> = 72..=123;

/// The rows of the signal as it comes, and once through the operations.
const BEFORE: core::ops::RangeInclusive<i32> = 16..=30;
const AFTER: core::ops::RangeInclusive<i32> = 40..=54;

/// How long the page goes back, in ticks of a millisecond.
const SPAN_TICKS: u32 = 4_000;

/// How long a level may still count for the scale, longer than it is drawn.
const SCALE_TICKS: u32 = 17_000;

/// The last column of every value, beside the signal.
const VALUES_END: i32 = 68;

/// The top of the lines of the list, three at a time.
const LIST: [i32; 3] = [35, 44, 53];

fn run(engine: &mut MockEngine, ticks: u32) {
    for _ in 0..ticks {
        engine.clock().advance(1_000);
        engine.tick();
    }
}

fn click(engine: &mut MockEngine, button: Button) {
    for down in [true, false] {
        engine.parts_mut().3.hold(button, down);
        run(engine, 5);
    }
}

fn turn(engine: &mut MockEngine, encoder: usize, detents: i8) {
    engine.parts_mut().3.turn(encoder, detents);
    run(engine, 1);
}

fn patch(engine: &mut MockEngine, channel: CvChannel, millivolts: i32) {
    engine.parts_mut().0.patch(channel, millivolts);
}

fn screen(engine: &mut MockEngine) -> FrameBuffer {
    engine.parts_mut().4.frame_mut().clone()
}

fn jack(channel: CvChannel, ops: &[Op]) -> Assign {
    Assign {
        ops: Ops::of(ops),
        ..Assign::starting(Some(Source::Jack(channel)))
    }
}

/// Gives `assign` to every setting of the instance in `slot` that takes an
/// input, as the probe would.
fn assign_all(engine: &mut MockEngine, slot: usize, assign: Assign) {
    for index in 0..engine.apps().at(slot).expect("a slot").param_specs().len() {
        let _ = engine.apps_mut().set_assign(slot, index, assign);
    }
}

/// `RATCHET`, the page of its first setting that takes an input open on it,
/// reading `assign`.
fn ratchet_page(assign: Assign) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Ratchet);
    assign_all(&mut engine, 0, assign);
    open_page(&mut engine);
    engine
}

/// Opens the page of the first setting of the `RATCHET` in front that has one.
fn open_page(engine: &mut MockEngine) {
    for _ in 0..engine.apps().focused().param_specs().len() {
        click(engine, Button::RightEncoder);
        if engine.app::<RatchetApp>().assigning().is_some() {
            return;
        }
        turn(engine, 0, 1);
    }
    panic!("no page opened");
}

/// Whether `frame` holds `words` written in `font` from `at`, their right
/// edge there when `right`, and nothing else in their box.
fn reads(
    frame: &FrameBuffer,
    words: &str,
    font: &'static ColumnFont,
    at: Point,
    right: bool,
) -> bool {
    let mut wanted = FrameBuffer::new();
    let lit = TextStyle::lit(font);
    let style = if right {
        lit.aligned(Alignment::Right)
    } else {
        lit
    };
    text::draw(&mut wanted, words, at, style);
    let width = font.width_of(words);
    let left = if right { at.x + 1 - width } else { at.x };
    let height = font.height();
    (left..left + width)
        .all(|x| (at.y..at.y + height).all(|y| frame.pixel(x, y) == wanted.pixel(x, y)))
}

/// Whether `frame` is the page of an input, by its one line the cursor never
/// takes.
fn is_page(frame: &FrameBuffer) -> bool {
    let words = "MODIFIERS:";
    reads(frame, words, &FONT_5X8, Point::new(4, 26), false)
}

/// What is lit of a line at the left of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Picked {
    Nothing,
    Line,
    Value,
}

/// Whether the line at `at` holds `name` then `value`, in inverse video where
/// it is `picked`, and nothing else but, with `arrow`, a mark before its value:
/// an arrow to it, or once on it one up and one down.
fn line_reads(
    frame: &FrameBuffer,
    at: Point,
    (name, value): (&str, &str),
    picked: Picked,
    arrow: bool,
) -> bool {
    let mut wanted = FrameBuffer::new();
    let lit = TextStyle::lit(&FONT_5X8);
    text::draw(&mut wanted, name, at, lit);
    let end = Point::new(VALUES_END, at.y);
    text::draw(&mut wanted, value, end, lit.aligned(Alignment::Right));
    let value_left = VALUES_END + 1 - FONT_5X8.width_of(value);
    let (from, to) = (at.x - 2, VALUES_END + 1);
    let inverse = match picked {
        Picked::Nothing => to + 1,
        Picked::Line => from,
        Picked::Value => value_left - 2,
    };
    (from..=to).all(|x| {
        (at.y..at.y + 8).all(|y| {
            let (along, across) = (x - (value_left - 6), (y - at.y - 3).abs());
            let in_mark = match picked {
                Picked::Value => across > 0 && along.abs() + across <= 3,
                _ => along >= 0 && along + across < 3,
            };
            let lit = wanted.pixel(x, y) || arrow && in_mark;
            frame.pixel(x, y) == (lit != (x >= inverse))
        })
    })
}

/// The lowest and highest levels written over a signal, at `top`.
fn ends(frame: &FrameBuffer, top: i32, low: &str, high: &str) -> bool {
    reads(frame, low, &FONT_4X6, Point::new(105, top), true)
        && reads(frame, high, &FONT_4X6, Point::new(124, top), true)
}

/// The rows lit in column `x` among `rows`.
fn lit(frame: &FrameBuffer, x: i32, rows: core::ops::RangeInclusive<i32>) -> Vec<i32> {
    rows.filter(|&y| frame.pixel(x, y)).collect()
}

/// The row `millivolts` is drawn at among `rows`, which span `scale`.
fn row_of(
    millivolts: i32,
    scale: &core::ops::RangeInclusive<i32>,
    rows: &core::ops::RangeInclusive<i32>,
) -> i32 {
    let span = scale.end() - scale.start();
    rows.end() - (14 * (millivolts - scale.start()) + span / 2) / span
}

/// `CV1` at the `tick`th of a ramp up and down between `low` and `high`,
/// `period` ticks long.
fn ramp_at(engine: &mut MockEngine, tick: u32, period: u32, (low, high): (i32, i32)) {
    let signed = |ticks: u32| i32::try_from(ticks).expect("a few thousands");
    let half = signed(period / 2);
    let up = half - (signed(tick % period) - half).abs();
    patch(engine, CvChannel::One, low + (high - low) * up / half);
    run(engine, 1);
}

/// `CV1` up and down between `low` and `high` in a second, until nothing of
/// before counts.
fn ramp(engine: &mut MockEngine, low: i32, high: i32) {
    for tick in 0..SCALE_TICKS + 500 {
        ramp_at(engine, tick, 1_000, (low, high));
    }
}

/// The highest and the lowest row lit among `rows`, over the whole width.
fn reach(frame: &FrameBuffer, rows: &core::ops::RangeInclusive<i32>) -> (i32, i32) {
    let lit = || PANEL.flat_map(|x| lit(frame, x, rows.clone()));
    let (top, bottom) = (lit().min(), lit().max());
    (top.expect("a signal"), bottom.expect("a signal"))
}

#[test]
fn the_page_names_its_source_its_mode_and_its_modifiers() {
    let mut engine = ratchet_page(jack(CvChannel::One, &[Op::new(OpKind::Mult, 50)]));
    turn(&mut engine, 0, 2);
    let frame = screen(&mut engine);
    let plain = |x, y, text| line_reads(&frame, Point::new(x, y), text, Picked::Nothing, false);
    assert!(plain(4, 8, ("SRC", "CV1")) && plain(4, 17, ("MODE", "SET")));
    assert!(plain(4, 26, ("MODIFIERS:", "")));
    // The first one picked, an arrow to its value; the free line after.
    let first = Point::new(9, LIST[0]);
    let text = ("MULT", "x0.50");
    assert!(line_reads(&frame, first, text, Picked::Line, true));
    assert!(plain(9, LIST[1], ("--", "")));
}

#[test]
fn the_cursor_is_the_whole_line_then_the_value_alone() {
    for (op, text) in [
        // The longest value the page gives to volts, then those it keeps from
        // a number: the mark stays clear of the name.
        (Op::new(OpKind::Add, -1_000), ("ADD", "-10.00V")),
        (Op::starting(OpKind::Min, true), ("MIN", "-9999V")),
        (Op::new(OpKind::Max, 15_000), ("MAX", "+150V")),
        (Op::new(OpKind::Min, -9_999), ("MIN", "-99.99V")),
    ] {
        let mut engine = ratchet_page(jack(CvChannel::One, &[op]));
        let lines = [
            (Point::new(4, 8), ("SRC", "CV1")),
            (Point::new(4, 17), ("MODE", "SET")),
            (Point::new(9, LIST[0]), text),
            (Point::new(9, LIST[1]), ("--", "")),
        ];
        let check = |engine: &mut MockEngine, at: usize, picked: Picked| {
            let frame = screen(engine);
            for (index, &(place, text)) in lines.iter().enumerate() {
                let picked = if index == at { picked } else { Picked::Nothing };
                let arrow = index == at && index == 2;
                let reads = line_reads(&frame, place, text, picked, arrow);
                assert!(reads, "{text:?} while line {at} is picked");
            }
        };
        for at in 0..lines.len() {
            check(&mut engine, at, Picked::Line);
            if at == 2 {
                click(&mut engine, Button::RightEncoder);
                check(&mut engine, at, Picked::Value);
                click(&mut engine, Button::LeftEncoder);
                check(&mut engine, at, Picked::Line);
            }
            turn(&mut engine, 0, 1);
        }
    }
}

#[test]
fn an_arrow_shows_where_the_right_click_goes_on() {
    let cell = |index: usize| Some(Source::Global(CellId::ALL[index]));
    let jack = Some(Source::Jack(CvChannel::One));
    let mult = [Op::new(OpKind::Mult, 50)];
    for (source, name, ops) in [
        (jack, "CV1", &mult[..]),
        (cell(0), "G1:LFO", &mult[..]),
        (cell(1), "G2:NUM", &mult[..]),
        (cell(2), "G3:NEW", &mult[..]),
        (Source::lane(0, 0), "1:THRU", &mult[..]),
        (jack, "CV1", &[]),
        (None, "--", &[]),
    ] {
        for at in 0..3_u8 {
            let mut engine = ratchet_page(Assign {
                ops: Ops::of(ops),
                ..Assign::starting(source)
            });
            for (id, kind) in CellId::ALL
                .into_iter()
                .zip([CellKind::Lfo, CellKind::Number])
            {
                let cell = CellSettings {
                    kind,
                    ..CellSettings::DEFAULT
                };
                engine.apps_mut().set_cell(id, cell).unwrap();
            }
            run(&mut engine, 20);
            turn(&mut engine, 0, i8::try_from(at).unwrap());
            let (place, text) = match at {
                0 => (Point::new(4, 8), ("SRC", name)),
                1 => (Point::new(4, 17), ("MODE", "SET")),
                _ if ops.is_empty() => (Point::new(9, LIST[0]), ("--", "")),
                _ => (Point::new(9, LIST[0]), ("MULT", "x0.50")),
            };
            let frame = screen(&mut engine);
            assert!(is_page(&frame), "the title of the list is never picked");
            let shows = |arrow| line_reads(&frame, place, text, Picked::Line, arrow);
            assert!(shows(true) != shows(false), "{text:?}");
            let before = engine.app::<RatchetApp>().assigning();
            click(&mut engine, Button::RightEncoder);
            let goes_on = engine.app::<RatchetApp>().assigning() != before
                || engine.shared_page().shown().is_some();
            assert_eq!(shows(true), goes_on, "{text:?}");
        }
    }
}

#[test]
fn the_modifiers_scroll_three_at_a_time_beside_their_bar() {
    let ops = [
        (Op::new(OpKind::Mult, 50), "MULT", "x0.50"),
        (Op::new(OpKind::Add, 100), "ADD", "+1.00V"),
        (Op::new(OpKind::Min, -200), "MIN", "-2.00V"),
        (Op::new(OpKind::Max, 250), "MAX", "+2.50V"),
    ];
    let mut engine = ratchet_page(jack(CvChannel::One, &ops.map(|(op, ..)| op)));
    // The three operations in sight are those from `first` on, the one the
    // cursor is on, if it is, lit as `picked` says.
    let check = |engine: &mut MockEngine, first: usize, on: Option<usize>, picked: Picked| {
        let frame = screen(engine);
        for (line, &(_, kind, value)) in ops[first..first + LIST.len()].iter().enumerate() {
            let is_on = on == Some(first + line);
            let picked = if is_on { picked } else { Picked::Nothing };
            let at = Point::new(9, LIST[line]);
            let reads = line_reads(&frame, at, (kind, value), picked, is_on);
            assert!(reads, "{kind} with the cursor on {on:?}");
        }
        frame
    };
    let thumb = |frame: &FrameBuffer| {
        (35..61)
            .filter(|&y| frame.pixel(3, y))
            .collect::<Vec<i32>>()
    };
    // From the source down to the third operation, the first three; on the
    // fourth, its line or its value, the last three.
    for on in [None, None, Some(0), Some(1), Some(2), Some(3)] {
        let first = usize::from(on == Some(3));
        let frame = check(&mut engine, first, on, Picked::Line);
        assert_eq!(thumb(&frame).contains(&35), first == 0, "{on:?}");
        assert_eq!(thumb(&frame).contains(&60), first == 1, "{on:?}");
        if on.is_some() {
            click(&mut engine, Button::RightEncoder);
            check(&mut engine, first, on, Picked::Value);
            click(&mut engine, Button::LeftEncoder);
            check(&mut engine, first, on, Picked::Line);
        }
        turn(&mut engine, 0, 1);
    }
    // A list that fits has its bar too, whole.
    let mut engine = ratchet_page(jack(CvChannel::One, &[]));
    assert_eq!(thumb(&screen(&mut engine)).len(), 26);
}

#[test]
fn the_page_traces_the_signal_before_and_after_its_operations() {
    let half_up_bounded = [
        Op::new(OpKind::Mult, 50),
        Op::new(OpKind::Add, 100),
        Op::new(OpKind::Max, 250),
    ];
    let mut engine = ratchet_page(jack(CvChannel::One, &half_up_bounded));
    ramp(&mut engine, -3_200, 4_800);
    let frame = screen(&mut engine);
    assert!(reads(&frame, "IN", &FONT_4X6, Point::new(72, 9), false));
    assert!(ends(&frame, 9, "-3.2", "+4.8"));
    assert!(reads(&frame, "OUT", &FONT_4X6, Point::new(72, 33), false));
    assert!(ends(&frame, 33, "-0.6", "+2.5"));
    let (before, after) = (-3_500..=5_000, -1_000..=2_500);
    for (rows, scale, low, high) in [
        (BEFORE, &before, -3_200, 4_800),
        (AFTER, &after, -600, 2_500),
    ] {
        let gaps = PANEL.filter(|&x| lit(&frame, x, rows.clone()).is_empty());
        assert_eq!(gaps.count(), 0);
        let (top, bottom) = reach(&frame, &rows);
        assert!((top - row_of(high, scale, &rows)).abs() <= 1, "{top}");
        assert!((bottom - row_of(low, scale, &rows)).abs() <= 1, "{bottom}");
    }
    // Cut flat: the top row lasts, where the ramp's only touches it.
    let at_top = |rows: core::ops::RangeInclusive<i32>, scale, level| {
        PANEL
            .filter(|&x| frame.pixel(x, row_of(level, scale, &rows)))
            .count()
    };
    assert!(at_top(AFTER, &after, 2_500) > 2 * at_top(BEFORE, &before, 4_800));
}

#[test]
fn a_pulse_shorter_than_a_frame_is_traced_then_forgotten() {
    let mut engine = ratchet_page(jack(CvChannel::One, &[]));
    run(&mut engine, 500);
    patch(&mut engine, CvChannel::One, 5_000);
    run(&mut engine, 2);
    patch(&mut engine, CvChannel::One, 0);
    run(&mut engine, 200);
    let pulse = |engine: &mut MockEngine| {
        let frame = screen(engine);
        PANEL
            .filter(|&x| lit(&frame, x, BEFORE).len() > 5)
            .collect::<Vec<i32>>()
    };
    let first = pulse(&mut engine);
    assert_eq!(first.len(), 1, "one column, from 0 V to 5 V");
    assert!(ends(&screen(&mut engine), 9, "+0.0", "+5.0"));
    run(&mut engine, SPAN_TICKS / 2);
    let later = pulse(&mut engine);
    assert!(later.len() == 1 && later[0] < first[0] - 20, "{later:?}");
    run(&mut engine, SPAN_TICKS / 2);
    assert_eq!(pulse(&mut engine), []);
    assert!(ends(&screen(&mut engine), 9, "+0.0", "+0.0"));
}

#[test]
fn a_source_just_picked_is_traced_alone() {
    let mut engine = ratchet_page(jack(CvChannel::One, &[]));
    patch(&mut engine, CvChannel::One, 3_000);
    patch(&mut engine, CvChannel::Two, 4_000);
    // Until the 0 V before is gone.
    run(&mut engine, SPAN_TICKS + 200);
    let levels = |engine: &mut MockEngine, level: &str| {
        let frame = screen(engine);
        ends(&frame, 9, level, level) && ends(&frame, 33, level, level)
    };
    assert!(levels(&mut engine, "+3.0"));
    // Turned on the page: neither the source before nor a 0 V it never gave.
    turn(&mut engine, 1, 1);
    run(&mut engine, 500);
    assert!(levels(&mut engine, "+4.0"));
    // Picked from afar, as the probe does, the page open.
    let first = jack(CvChannel::One, &[]);
    assign_all(&mut engine, 0, first);
    run(&mut engine, 500);
    assert!(levels(&mut engine, "+3.0"));
    // Taken away, then picked again: what it read before is gone.
    assign_all(&mut engine, 0, Assign::NONE);
    run(&mut engine, 20);
    patch(&mut engine, CvChannel::One, -2_000);
    assign_all(&mut engine, 0, first);
    run(&mut engine, 500);
    assert!(levels(&mut engine, "-2.0"));
}

#[test]
fn a_source_changed_behind_another_screen_is_traced_alone() {
    let mut engine = ratchet_page(jack(CvChannel::One, &[]));
    patch(&mut engine, CvChannel::One, 3_000);
    patch(&mut engine, CvChannel::Two, 4_000);
    run(&mut engine, 300);
    assert!(ends(&screen(&mut engine), 9, "+0.0", "+3.0"));
    // Long enough for the new readings to pass the columns drawn before.
    engine.apps_mut().select_at(1, AppId::Nothing);
    engine.apps_mut().set_focus(1);
    assign_all(&mut engine, 0, jack(CvChannel::Two, &[]));
    run(&mut engine, 1_500);
    engine.apps_mut().set_focus(0);
    run(&mut engine, 100);
    assert!(ends(&screen(&mut engine), 9, "+4.0", "+4.0"));
}

#[test]
fn a_step_is_joined_wherever_it_falls_in_a_column() {
    // A column lasts 77 ticks: one of these steps falls between two of them,
    // neither holding both levels.
    for offset in 0..77 {
        let mut engine = ratchet_page(jack(CvChannel::One, &[]));
        run(&mut engine, 200 + offset);
        patch(&mut engine, CvChannel::One, 5_000);
        run(&mut engine, 300);
        patch(&mut engine, CvChannel::One, 0);
        run(&mut engine, 200);
        let frame = screen(&mut engine);
        let joined = |x: &i32| (17..=22).all(|y| frame.pixel(*x, y));
        assert_eq!(PANEL.filter(joined).count(), 2, "{offset}: up, then down");
    }
}

#[test]
fn a_signal_fills_the_height_whatever_its_range() {
    // The whole range of the module's inputs first, twice as far up as down.
    for (low, high, scale, least) in [
        (-3_300, 6_600, -3_500..=7_000, 14),
        (0, 5_000, 0..=5_000, 15),
        (-400, 400, -500..=500, 12),
        (3_000, 4_000, 3_000..=4_000, 15),
        // Read a little past a step, at either end: still on it.
        (-30, 5_030, 0..=5_000, 15),
        (-545, 545, -500..=500, 15),
    ] {
        let within = |level: i32| level.clamp(*scale.start(), *scale.end());
        let mut engine = ratchet_page(jack(CvChannel::One, &[]));
        ramp(&mut engine, low, high);
        let frame = screen(&mut engine);
        for rows in [BEFORE, AFTER] {
            let (top, bottom) = reach(&frame, &rows);
            assert_eq!(top, row_of(within(high), &scale, &rows), "{low} to {high}");
            assert_eq!(
                bottom,
                row_of(within(low), &scale, &rows),
                "{low} to {high}"
            );
            assert!(bottom - top + 1 >= least, "{low} to {high}");
            for beside in [rows.start() - 1, rows.end() + 1] {
                let dark = PANEL.into_iter().all(|x| !frame.pixel(x, beside));
                assert!(dark, "{low} to {high}: row {beside}");
            }
            // 0 V is dotted where it falls.
            if scale.contains(&0) {
                let zero = row_of(0, &scale, &rows);
                assert!(PANEL.step_by(4).all(|x| frame.pixel(x, zero)));
            }
        }
    }
}

#[test]
fn each_signal_has_its_own_scale() {
    // Whatever an operation makes of the input, both fill their height: moved
    // far up, made smaller or larger, turned over. Each has the dots of its
    // own 0 V, or none.
    for (op, high, dots) in [
        (Op::new(OpKind::Add, 400), 1_000, None),
        (Op::new(OpKind::Mult, 20), 5_000, Some(54)),
        (Op::new(OpKind::Mult, 200), 5_000, Some(54)),
        (Op::new(OpKind::Mult, -50), 5_000, Some(40)),
    ] {
        let mut engine = ratchet_page(jack(CvChannel::One, &[op]));
        ramp(&mut engine, 0, high);
        let frame = screen(&mut engine);
        assert_eq!(reach(&frame, &BEFORE), (16, 30), "{op:?}");
        assert_eq!(reach(&frame, &AFTER), (40, 54), "{op:?}");
        let dotted = |rows: core::ops::RangeInclusive<i32>| {
            rows.into_iter()
                .find(|&y| PANEL.step_by(4).all(|x| frame.pixel(x, y)))
        };
        assert_eq!((dotted(BEFORE), dotted(AFTER)), (Some(30), dots), "{op:?}");
    }
}

#[test]
fn a_steady_level_is_a_still_line_in_the_middle() {
    for level in [0, 3_000, 5_000, -2_500] {
        let mut engine = ratchet_page(jack(CvChannel::One, &[]));
        patch(&mut engine, CvChannel::One, level);
        run(&mut engine, SCALE_TICKS);
        // What a converter adds to it moves nothing, and no dots show when 0 V
        // is out of sight.
        for tick in 0..1_000 {
            patch(&mut engine, CvChannel::One, level + [-20, 0, 20][tick % 3]);
            run(&mut engine, 1);
            let frame = screen(&mut engine);
            for x in PANEL {
                assert_eq!(lit(&frame, x, BEFORE), [23], "{level} mV, column {x}");
            }
        }
    }
}

#[test]
fn a_steady_level_between_two_steps_stays_off_the_edges() {
    for level in [200, 3_200, 3_300, 3_440, 3_700, -700] {
        let mut engine = ratchet_page(jack(CvChannel::One, &[]));
        patch(&mut engine, CvChannel::One, level);
        run(&mut engine, SCALE_TICKS);
        let row = lit(&screen(&mut engine), 123, BEFORE);
        assert!(row.len() == 1 && (19..=27).contains(&row[0]), "{level} mV");
    }
}

#[test]
fn a_signal_slower_than_the_page_does_not_shake_the_scale() {
    // Eight seconds up and down, twice what is drawn: the scale is that of
    // the whole ramp, 0 V at its foot, wherever the ramp is, with operations
    // or not. Its foot falls off the ends of what the trace keeps.
    let mut engine = ratchet_page(jack(CvChannel::One, &[Op::new(OpKind::Mult, 50)]));
    for tick in 0..40_000 {
        ramp_at(&mut engine, tick + 2_000, 8_000, (0, 5_000));
        if tick > 8_000 && tick % 20 == 0 {
            let frame = screen(&mut engine);
            for rows in [BEFORE, AFTER] {
                let foot = *rows.end();
                let dots = PANEL.step_by(4).all(|x| frame.pixel(x, foot));
                assert!(dots, "tick {tick}");
            }
        }
    }
}

#[test]
fn turning_an_operation_fits_the_scale_at_once() {
    // 0.3 to 1.3 V takes part of its scale, 0 to 1.5 V; moved onto the steps,
    // all of it, within a few frames.
    let mut engine = ratchet_page(jack(CvChannel::One, &[Op::new(OpKind::Add, 0)]));
    ramp(&mut engine, 300, 1_300);
    let after = |engine: &mut MockEngine| reach(&screen(engine), &AFTER);
    let (top, bottom) = after(&mut engine);
    assert!(
        top > 40 && bottom == 54,
        "{top}: the dots of 0 V at the foot"
    );
    let moved = jack(CvChannel::One, &[Op::new(OpKind::Add, 20)]);
    assign_all(&mut engine, 0, moved);
    run(&mut engine, 60);
    assert_eq!(after(&mut engine), (40, 54));
    let frame = screen(&mut engine);
    assert!(!PANEL.step_by(4).all(|x| frame.pixel(x, 54)), "0 V is gone");
}

#[test]
fn a_number_is_shown_before_and_after_its_operations() {
    let cell = CellId::ALL[0];
    let mut engine = ratchet_page(Assign {
        ops: Ops::of(&[Op::new(OpKind::Mult, 50), Op::new(OpKind::Add, 300)]),
        ..Assign::starting(Some(Source::Global(cell)))
    });
    let sixteen = CellSettings {
        kind: CellKind::Number,
        number: 16,
        ..CellSettings::DEFAULT
    };
    engine.apps_mut().set_cell(cell, sixteen).unwrap();
    run(&mut engine, 50);
    let frame = screen(&mut engine);
    let number = |words, top| reads(&frame, words, &FONT_9X15, Point::new(124, top), true);
    assert!(number("16", 15) && number("11", 39));
    // In whole units, where a level counts in volts.
    let added = Point::new(VALUES_END, LIST[1]);
    assert!(reads(&frame, "+3", &FONT_5X8, added, true));
}

#[test]
fn every_applet_traces_the_input_of_its_page() {
    let cell = CellId::ALL[0];
    let lfo = CellSettings {
        kind: CellKind::Lfo,
        ..CellSettings::DEFAULT
    };
    for id in AppId::ALL {
        let mut engine = mock_engine(0);
        engine.select_app(id);
        run(&mut engine, 1);
        engine.apps_mut().set_cell(cell, lfo).unwrap();
        let read = Assign::starting(Some(Source::Global(cell)));
        let count = engine.apps().focused().param_specs().len();
        let inputs = (0..count)
            .filter(|&index| engine.apps_mut().set_assign(0, index, read).is_ok())
            .count();
        let mut traced = 0;
        for _ in 0..count {
            click(&mut engine, Button::RightEncoder);
            run(&mut engine, 40);
            let opened = |engine: &mut MockEngine| is_page(&screen(engine));
            if opened(&mut engine) {
                run(&mut engine, SPAN_TICKS);
                let frame = screen(&mut engine);
                for rows in [BEFORE, AFTER] {
                    let gaps = PANEL
                        .filter(|&x| lit(&frame, x, rows.clone()).is_empty())
                        .count();
                    assert_eq!(gaps, 0, "{id:?}: drawn from one frame to the next");
                }
                traced += 1;
                click(&mut engine, Button::LeftEncoder);
            }
            if traced > 0 {
                break;
            }
            turn(&mut engine, 0, 1);
        }
        assert_eq!(traced > 0, inputs > 0, "{id:?}");
    }
}

#[test]
fn two_pages_open_at_once_keep_their_signals_apart() {
    // The same setting of two instances, reading the same jack: whose page it
    // is, alone, tells their traces apart.
    let mut engine = ratchet_page(jack(CvChannel::One, &[]));
    run(&mut engine, 2_000);
    assert!(ends(&screen(&mut engine), 9, "+0.0", "+0.0"));
    engine.apps_mut().select_at(1, AppId::Ratchet);
    assign_all(&mut engine, 1, jack(CvChannel::One, &[]));
    engine.apps_mut().set_focus(1);
    patch(&mut engine, CvChannel::One, 4_000);
    run(&mut engine, 100);
    open_page(&mut engine);
    run(&mut engine, 300);
    assert!(ends(&screen(&mut engine), 9, "+4.0", "+4.0"), "its own");
    patch(&mut engine, CvChannel::One, 0);
    run(&mut engine, 300);
    engine.apps_mut().set_focus(0);
    run(&mut engine, 100);
    // What the other drew meanwhile is not taken for its own.
    assert!(ends(&screen(&mut engine), 9, "+0.0", "+0.0"), "the first's");
}

/// `id` alone, the page of its parameter `index` open, reading a cell at
/// `level` millivolts with `effect`: found from the panel, line by line.
fn page_of(id: AppId, index: usize, level: MilliVolts, effect: Effect) -> MockEngine {
    let cell = CellId::ALL[0];
    // As far as a cell goes: `CONTOUR`'s times ask for more.
    let level = level.clamp(-10_000, 10_000);
    let volts = CellSettings {
        kind: CellKind::Volts,
        volts_mv: i16::try_from(level).expect("a cell's level"),
        ..CellSettings::DEFAULT
    };
    let read = Assign {
        effect,
        ..Assign::starting(Some(Source::Global(cell)))
    };
    for line in 0..24 {
        let mut engine = mock_engine(0);
        engine.select_app(id);
        show(engine.apps_mut(), index);
        let host = engine.apps_mut();
        host.set_cell(cell, volts).expect("a cell");
        host.set_assign(0, index, read).expect("an input");
        for _ in 0..line {
            turn(&mut engine, 0, 1);
        }
        click(&mut engine, Button::RightEncoder);
        run(&mut engine, 40);
        let app = engine.apps().focused();
        let open = app.assign_menu().is_some_and(AssignMenu::is_open);
        if open && shown(&engine).name == app.param_label(index) {
            return engine;
        }
    }
    panic!("no page for parameter {index} of {id:?}");
}

/// What the page open is given to show.
fn shown(engine: &MockEngine) -> Param {
    let assigned = engine.apps().assignments(0).expect("the first slot");
    let param = engine.apps().focused().input_param(&assigned);
    param.expect("a page for an open submenu")
}

#[test]
fn every_setting_has_a_page_that_follows_its_input() {
    let mut checked = 0;
    for id in AppId::ALL {
        let mut host = AppHost::new();
        host.select_at(0, id);
        let app = host.at(0).unwrap();
        for (index, spec) in app.param_specs().iter().enumerate() {
            let Some((low, high)) = app.assign_sweep(index) else {
                continue;
            };
            let label = format!("{id:?} {}", spec.name);
            let page = |level, effect| shown(&page_of(id, index, level, effect));
            let [first, last] = [low, high].map(|level| page(level, Effect::Set));
            let moved = (last.now_permille - first.now_permille).abs();
            assert!(moved > 700, "{label}: by {moved} thousandths");
            assert_ne!(first.now.as_str(), last.now.as_str(), "{label}");
            // The panel's value stays where it is, and the cursor is on it
            // when the input adds nothing.
            assert_eq!(first.panel_permille, last.panel_permille, "{label}");
            let still = page(0, Effect::Add);
            assert_eq!(still.now_permille, still.panel_permille, "{label}");
            assert_eq!(still.panel_permille, first.panel_permille, "{label}");
            let Kind::Number { min, .. } = spec.kind else {
                panic!("{label}: a number");
            };
            let zero = if min < 0 { 500 } else { 0 };
            assert_eq!(first.zero_permille, zero, "{label}: its zero");
            checked += 1;
        }
    }
    assert!(checked > 80, "{checked} settings");
}

#[test]
fn a_page_open_during_a_freeze_shows_what_is_edited() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Weave);
    run(&mut engine, 1);
    engine.parts_mut().3.hold(Button::RightEncoder, true);
    run(&mut engine, LONG_PRESS_TICKS + 10);
    engine.parts_mut().3.hold(Button::RightEncoder, false);
    run(&mut engine, 5);
    assert_eq!(engine.apps().frozen(), Some(0));
    click(&mut engine, Button::RightEncoder);
    turn(&mut engine, 1, 1);
    // Off the source, which then reads in plain letters.
    turn(&mut engine, 0, 1);
    let frame = screen(&mut engine);
    let at = Point::new(VALUES_END, 8);
    assert!(reads(&frame, "CV1", &FONT_5X8, at, true), "the copy's");
    let played = engine.apps().assign(0, 0).expect("LENGTH takes an input");
    assert!(played.input.is_none(), "the applet plays on as it was");
    // On to the first free cell: its page stays shut, and no arrow says
    // otherwise.
    turn(&mut engine, 0, -1);
    let reads = |engine: &mut MockEngine, arrow| {
        let (at, text) = (Point::new(4, 8), ("SRC", "G1:NEW"));
        line_reads(&screen(engine), at, text, Picked::Line, arrow)
    };
    let found = (0..30).find(|_| {
        turn(&mut engine, 1, 1);
        reads(&mut engine, true) || reads(&mut engine, false)
    });
    assert!(found.is_some(), "a free cell is offered");
    assert!(reads(&mut engine, false), "no arrow");
    click(&mut engine, Button::RightEncoder);
    assert!(!engine.shared_is_open());
}

/// An applet that counts what the host asks of it.
#[derive(Debug, Default)]
struct Counting {
    menu: AssignMenu,
    drawn: Cell<u32>,
    prepared: Cell<u32>,
}

impl App for Counting {
    fn id(&self) -> AppId {
        AppId::Nothing
    }

    fn start(&mut self, _: &fresh::Blank) {}

    fn update(&mut self, _: &InputSnapshot, _: &mut AssignmentsMut<'_>) -> Params {
        Params::REST
    }

    fn render(
        &self,
        _: &mut FrameBuffer,
        _: &TickContext,
        _: &Assignments<'_>,
        _: &mut RenderCache,
    ) {
        self.drawn.set(self.drawn.get() + 1);
    }

    fn prepare(&self, _: &Assignments<'_>, _: &mut RenderCache) -> bool {
        self.prepared.set(self.prepared.get() + 1);
        false
    }

    fn assign_menu(&self) -> Option<&AssignMenu> {
        Some(&self.menu)
    }

    fn input_param(&self, _: &Assignments<'_>) -> Option<Param> {
        Some(Param {
            name: "DEPTH",
            now: TextBuf::new(),
            zero_permille: 0,
            panel_permille: 0,
            now_permille: 0,
        })
    }
}

#[test]
fn the_host_draws_the_page_and_asks_nothing_of_the_applet_under_it() {
    let mut cache = RenderCache::Empty;
    let mut drawn = |menu| {
        let app = Standalone::new(Counting {
            menu,
            ..Counting::default()
        });
        let mut frame = FrameBuffer::new();
        let ready = app.prepare(&mut cache);
        app.render_with_cache(&mut frame, &TickContext::default(), &mut cache);
        (ready, is_page(&frame), app.prepared.get(), app.drawn.get())
    };
    assert_eq!(drawn(AssignMenu::new()), (false, false, 1, 1), "closed");
    let mut open = AssignMenu::new();
    open.open(0);
    assert_eq!(drawn(open), (true, true, 0, 0), "open");
}
