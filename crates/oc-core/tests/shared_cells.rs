//! The module's cells as the applets and the panel meet them
//! (journal/D-074): a number set in one place for several
//! settings, an envelope and an LFO read by an input or an assignment, the
//! page that sets a cell and how it is reached from where the cell is read.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::param::{Kind, ParamValue, Refused, Unit};
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::supersaw::SupersawApp;
use oc_core::apps::{AppHost, AppId, InputSource};
use oc_core::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use oc_core::gfx::Point;
use oc_core::modulation::ops::{MAX_OPS, Op, OpKind, Ops};
use oc_core::modulation::{Assign, AssignLine, Effect, Source};
use oc_core::platform::{Button, CvChannel, MilliVolts, TriggerChannel};
use oc_core::routing::RouteRow;
use oc_core::settings::Settings;
use oc_core::shared::SharedId;
use oc_core::shared::cell::{CellId, CellKind, CellLine, CellSettings, LfoShape, Taking};
use oc_core::shared::clock::{ClockSettings, Ratio};
use oc_core::testing::{MockEngine, adc_reading, mock_engine};
use oc_core::text::fonts::FONT_5X8;
use oc_core::text::{self, TextStyle};

mod common;

use common::show;

/// `CLOCK`, the input port of `RATCHET` whose level its port `THRU` copies
/// on the same tick, and that port.
const CLOCK: usize = 0;
const THRU: usize = 0;

fn cell(index: usize) -> CellId {
    CellId::new(index).unwrap()
}

/// The source an input port reads cell `index` by.
fn reads(index: usize) -> InputSource {
    InputSource::Cell(cell(index))
}

fn times(pulses: u8) -> InputSource {
    InputSource::Clock(Ratio::times(pulses).unwrap())
}

fn number(value: i16) -> CellSettings {
    CellSettings {
        kind: CellKind::Number,
        number: value,
        ..CellSettings::DEFAULT
    }
}

/// An envelope of no length but its `HOLD`, from `input`.
fn gate(input: InputSource, hold_ms: u16) -> CellSettings {
    CellSettings {
        kind: CellKind::Env,
        input,
        attack_ms: 0,
        hold_ms,
        decay_ms: 0,
        ..CellSettings::DEFAULT
    }
}

fn lfo(shape: LfoShape) -> CellSettings {
    CellSettings {
        kind: CellKind::Lfo,
        shape,
        ..CellSettings::DEFAULT
    }
}

/// What CV input `CV1` is, read by a cell.
const CV1: InputSource = InputSource::Jack(0);

/// `signal` held, taken on each edge of `input`.
fn sample(signal: InputSource, input: InputSource) -> CellSettings {
    CellSettings {
        kind: CellKind::Sample,
        signal,
        input,
        ..CellSettings::DEFAULT
    }
}

/// `signal` times `input`.
fn vca(signal: InputSource, input: InputSource) -> CellSettings {
    CellSettings {
        kind: CellKind::Vca,
        ..sample(signal, input)
    }
}

/// Puts `level` on `CV1`, and gives what its converter reads of it.
fn patch(engine: &mut MockEngine, level: MilliVolts) -> MilliVolts {
    engine.parts_mut().0.patch(CvChannel::One, level);
    adc_reading(level)
}

fn set_cell(engine: &mut MockEngine, index: usize, settings: CellSettings) {
    engine
        .apps_mut()
        .set_cell(cell(index), settings)
        .unwrap_or_else(|refused| panic!("{settings:?}: {refused:?}"));
}

fn level(engine: &MockEngine, index: usize) -> MilliVolts {
    engine.apps().cells().reading(cell(index)).level()
}

fn tick(engine: &mut MockEngine) {
    engine.clock().advance(1_000);
    engine.tick();
}

fn run(engine: &mut MockEngine, ticks: u32) {
    for _ in 0..ticks {
        tick(engine);
    }
}

fn set(engine: &mut MockEngine, trigger: TriggerChannel, high: bool) {
    engine.parts_mut().2.set(trigger, high);
}

/// Presses `button` for a few ticks and releases it.
fn click(engine: &mut MockEngine, button: Button) {
    for down in [true, true, true, true, false, false, false, false] {
        engine.parts_mut().3.hold(button, down);
        tick(engine);
    }
}

fn hold(engine: &mut MockEngine, button: Button) {
    engine.parts_mut().3.hold(button, true);
    run(engine, 1_000);
    engine.parts_mut().3.hold(button, false);
    run(engine, 10);
}

fn turn(engine: &mut MockEngine, encoder: usize, detents: i8) {
    engine.parts_mut().3.turn(encoder, detents);
    tick(engine);
}

/// The parameter of the instance in slot `slot` named `name`.
fn param(host: &AppHost, slot: usize, name: &str) -> usize {
    let specs = host.at(slot).unwrap().param_specs();
    specs.iter().position(|spec| spec.name == name).unwrap()
}

/// Gives parameter `name` of slot `slot` cell `index`, under `effect`.
fn assign(engine: &mut MockEngine, slot: usize, name: &str, index: usize, effect: Effect) {
    let host = engine.apps_mut();
    let at = param(host, slot, name);
    let assign = Assign {
        effect,
        ..Assign::starting(Some(Source::Cell(cell(index))))
    };
    host.set_assign(slot, at, assign).unwrap();
}

/// Whether the `RATCHET` in slot `slot` sees its clock high, as `THRU`
/// tells.
fn is_high(engine: &MockEngine, slot: usize) -> bool {
    engine.apps().bus().level(slot, THRU) > 1_000
}

/// `RATCHET` in the first slot, its `CLOCK` reading `input`.
fn ratchet_on(input: InputSource) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Ratchet);
    engine.apps_mut().set_input(0, CLOCK, input).unwrap();
    engine
}

/// `CONTOUR` in the first slot, its `GATE` reading `input`: an envelope up for
/// as long as its gate is, for all its other times are the shortest.
fn contour_on(input: InputSource) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Contour);
    let host = engine.apps_mut();
    host.set_input(0, 0, input).unwrap();
    for (name, value) in [
        ("ATTACK", 0),
        ("DECAY", 0),
        ("SUSTAIN", 1_000),
        ("RELEASE", 0),
    ] {
        let at = param(host, 0, name);
        let value = ParamValue::Number(value);
        host.at_mut(0).unwrap().set(at, value).unwrap();
    }
    run(&mut engine, 20);
    engine
}

/// How many ticks of `ticks` the envelope of [`contour_on`] is up, `TR1` high
/// for the first `trigger`.
fn gate_heard(engine: &mut MockEngine, trigger: u32, ticks: u32) -> u32 {
    let mut high = 0;
    for ms in 0..ticks {
        set(engine, TriggerChannel::One, ms < trigger);
        tick(engine);
        high += u32::from(engine.apps().bus().level(0, 0) > 1_000);
    }
    high
}

// --- A number -----------------------------------------------------------

/// The row of the submenu's frame that names its setting and says what it is
/// worth now, if the submenu open is `label`'s.
fn submenu_row(engine: &mut MockEngine, label: &str) -> Option<String> {
    run(engine, 40);
    let frame = engine.frame();
    let mut expected = FrameBuffer::new();
    text::draw(
        &mut expected,
        label,
        Point::new(6, 0),
        TextStyle::lit(&FONT_5X8),
    );
    let right = 6 + FONT_5X8.width_of(label);
    let pixels =
        |from: i32, to: i32| (0..ROW_HEIGHT - 1).flat_map(move |y| (from..to).map(move |x| (x, y)));
    // The frame's sides, under the slot marks: no applet's own.
    let framed = (8..20).all(|y| frame.pixel(0, y) && frame.pixel(WIDTH_I32 - 1, y));
    let named = pixels(4, right).all(|(x, y)| frame.pixel(x, y) == expected.pixel(x, y));
    let drawn = |y| (right..WIDTH_I32).map(move |x| if frame.pixel(x, y) { '#' } else { '.' });
    (framed && named).then(|| {
        (0..ROW_HEIGHT - 1)
            .flat_map(|y| ['\n'].into_iter().chain(drawn(y)))
            .collect()
    })
}

/// The submenu of parameter `index` of a lone `id` that `prepare` sets up,
/// found from the panel: its first row.
fn submenu_of(id: AppId, index: usize, prepare: &dyn Fn(&mut AppHost)) -> String {
    for line in 0..24 {
        let mut engine = mock_engine(0);
        engine.select_app(id);
        show(engine.apps_mut(), index);
        prepare(engine.apps_mut());
        let label = engine.apps().focused().param_label(index);
        for _ in 0..line {
            turn(&mut engine, 0, 1);
        }
        click(&mut engine, Button::RightEncoder);
        if let Some(row) = submenu_row(&mut engine, label) {
            return row;
        }
    }
    panic!("no submenu for parameter {index} of {id:?}");
}

/// Four operations can take a number far past every setting: it stops where a
/// cell's own does, and no applet's arithmetic on it overflows.
#[test]
fn no_number_is_too_large_for_a_setting() {
    let (twice, turned) = (Op::new(OpKind::Mult, 200), Op::new(OpKind::Mult, -200));
    let far = |units: i32| Op::new(OpKind::Add, units * 100);
    let chains = [
        [twice; MAX_OPS],
        [far(9_999), twice, twice, twice],
        [far(-9_999), twice, twice, twice],
        [turned, twice, far(-9_999), twice],
    ];
    for id in AppId::ALL {
        let mut host = AppHost::new();
        host.select_at(0, id);
        let app = host.at(0).unwrap();
        let count = app.param_specs().len();
        for index in (0..count).filter(|&index| app.number_bounds(index).is_some()) {
            for ops in &chains {
                for effect in [Effect::Set, Effect::Add, Effect::Mul] {
                    for value in [-9_999, 9_999] {
                        let mut engine = mock_engine(0);
                        engine.select_app(id);
                        show(engine.apps_mut(), index);
                        set_cell(&mut engine, 0, number(value));
                        let assign = Assign {
                            effect,
                            ops: Ops::of(ops),
                            ..Assign::starting(Some(Source::Cell(cell(0))))
                        };
                        engine.apps_mut().set_assign(0, index, assign).unwrap();
                        run(&mut engine, 5);
                        let given = assign.number(&engine.apps().bus()).unwrap();
                        assert!(given.abs() <= 9_999, "{given}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_number_sets_every_integer_setting_exactly() {
    let mut checked = 0;
    for id in AppId::ALL {
        let mut host = AppHost::new();
        host.select_at(0, id);
        let app = host.at(0).unwrap();
        for (index, spec) in app.param_specs().iter().enumerate() {
            let Some((least, most)) = app.number_bounds(index) else {
                continue;
            };
            // What the panel can set of them.
            let takes = |value: i32| spec.check(ParamValue::Number(value)).is_ok();
            let set = |value: i32| {
                move |host: &mut AppHost| {
                    host.at_mut(0)
                        .unwrap()
                        .set(index, ParamValue::Number(value))
                        .unwrap();
                }
            };
            let Some(ParamValue::Number(base)) = app.get(index) else {
                panic!("{}: a number", spec.name);
            };
            let given = |value: i32, effect: Effect, scale: i32| {
                move |host: &mut AppHost| {
                    let value = i16::try_from(value).unwrap();
                    host.set_cell(cell(0), number(value)).unwrap();
                    let assign = Assign {
                        effect,
                        ops: Ops::of(&[Op::new(OpKind::Mult, scale)]),
                        ..Assign::starting(Some(Source::Cell(cell(0))))
                    };
                    host.set_assign(0, index, assign).unwrap();
                }
            };
            let middle = i32::midpoint(least, most);
            for value in [least, least + 1, middle, middle + 1, most - 1, most] {
                if !takes(value) {
                    continue;
                }
                let label = format!("{} {} at {value}", id.name(), spec.name);
                let expected = submenu_of(id, index, &set(value));
                assert_eq!(
                    submenu_of(id, index, &given(value, Effect::Set, 100)),
                    expected,
                    "{label}, set"
                );
                if value % 2 == 0 {
                    let half = given(value / 2, Effect::Set, 200);
                    assert_eq!(submenu_of(id, index, &half), expected, "{label}, half x2");
                }
                assert_eq!(
                    submenu_of(id, index, &given(value - base, Effect::Add, 100)),
                    expected,
                    "{label}, added to {base}"
                );
                checked += 1;
            }
            // `MULT` on a note multiplies its frequency, as from a jack.
            let twice = if matches!(
                spec.kind,
                Kind::Number {
                    unit: Unit::Note,
                    ..
                }
            ) {
                base + 12
            } else {
                2 * base
            };
            if takes(twice) {
                assert_eq!(
                    submenu_of(id, index, &given(2, Effect::Mul, 100)),
                    submenu_of(id, index, &set(twice)),
                    "{} {} twice {base}",
                    id.name(),
                    spec.name
                );
            }
        }
    }
    assert!(checked > 100, "{checked} values, every applet's");
}

#[test]
fn a_number_sets_a_pattern_of_every_bank() {
    // Each of CATALYST's banks has its own count of patterns, which an input
    // sweeps end to end.
    let id = AppId::Catalyst;
    let in_bank = |bank: u8| {
        let mut host = AppHost::new();
        host.select_at(0, id);
        let at = param(&host, 0, "BANK");
        let choice = ParamValue::Choice(bank);
        host.at_mut(0).unwrap().set(at, choice).unwrap();
        host
    };
    let prime = param(&in_bank(0), 0, "PRIME");
    for bank in 0..3 {
        let host = in_bank(bank);
        let (least, most) = host.at(0).unwrap().number_bounds(prime).unwrap();
        for value in [least, least + 1, i32::midpoint(least, most), most] {
            let prepared = |number: Option<i16>| {
                move |host: &mut AppHost| {
                    let at = param(host, 0, "BANK");
                    let app = host.at_mut(0).unwrap();
                    app.set(at, ParamValue::Choice(bank)).unwrap();
                    let Some(number) = number else {
                        app.set(prime, ParamValue::Number(value)).unwrap();
                        return;
                    };
                    host.set_cell(cell(0), self::number(number)).unwrap();
                    let assign = Assign {
                        effect: Effect::Set,
                        ..Assign::starting(Some(Source::Cell(cell(0))))
                    };
                    host.set_assign(0, prime, assign).unwrap();
                }
            };
            let number = i16::try_from(value).unwrap();
            assert_eq!(
                submenu_of(id, prime, &prepared(Some(number))),
                submenu_of(id, prime, &prepared(None)),
                "pattern {value} of bank {bank}"
            );
        }
    }
}

#[test]
fn the_effect_stays_whatever_the_cell_read_becomes() {
    let mut engine = mock_engine(0);
    for (slot, id) in [AppId::Melody, AppId::Weave].into_iter().enumerate() {
        assert!(engine.select_app_at(slot, id));
        engine.apps_mut().set_input(slot, 0, times(4)).unwrap();
    }
    assign(&mut engine, 0, "LENGTH", 2, Effect::Set);
    assign(&mut engine, 1, "LENGTH", 2, Effect::Add);
    let effects = |engine: &MockEngine| {
        let host = engine.apps();
        [0, 1].map(|slot| {
            let length = param(host, slot, "LENGTH");
            host.assign(slot, length).unwrap().effect
        })
    };
    set_cell(&mut engine, 2, number(-4));
    run(&mut engine, 5);
    set_cell(&mut engine, 2, number(12));
    assert_eq!(
        lengths(&mut engine),
        [12, 20],
        "set, and added to WEAVE's 8"
    );
    for settings in [lfo(LfoShape::Sine), number(3)] {
        set_cell(&mut engine, 2, settings);
        assert_eq!(effects(&engine), [Effect::Set, Effect::Add]);
    }
}

#[test]
fn a_setting_with_decimals_is_left_as_it_was_by_a_number() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    let detune = param(engine.apps(), 0, "DETUNE");
    assign(&mut engine, 0, "DETUNE", 0, Effect::Add);
    turn(&mut engine, 0, 1);
    click(&mut engine, Button::RightEncoder);
    run(&mut engine, 5);
    let held = engine.apps().assign(0, detune).unwrap();
    set_cell(&mut engine, 0, number(5));
    run(&mut engine, 5);
    assert_eq!(engine.apps().assign(0, detune).unwrap(), held, "0 V added");
    // Its submenu is a level's: an operation counts in volts.
    turn(&mut engine, 0, 2);
    turn(&mut engine, 1, 3);
    let least = engine.apps().assign(0, detune).unwrap().ops.get(0);
    assert_eq!(least, Some(Op::new(OpKind::Min, -1_000)), "-10 V");
    turn(&mut engine, 1, -3);
    turn(&mut engine, 0, 1);
    assert_eq!(line(&engine), Some(AssignLine::Input), "round");
    // What was added stays so from a port picked next.
    engine.select_app_at(1, AppId::Melody);
    turn(&mut engine, 1, 5);
    let picked = engine.apps().assign(0, detune).unwrap();
    assert!(matches!(picked.input, Some(Source::Lane { .. })));
    assert_eq!(picked.effect, Effect::Add);
}

#[test]
fn only_whole_settings_are_offered_a_number() {
    let offered = |name: &str| {
        let mut host = AppHost::new();
        host.select_at(0, AppId::Ratchet);
        let app = host.at(0).unwrap();
        app.number_bounds(param(&host, 0, name)).is_some()
    };
    assert!(offered("COUNT") && offered("PROB"));
    assert!(!offered("SHAPE"), "tenths");
    assert!(!offered("FIRST"), "halved by each volt");
    assert!(!offered("GATE"), "takes no input");
}

/// The highest step of the loops that the instances in slots 0 and 1 reach
/// over 64 pulses of the clock.
fn lengths(engine: &mut MockEngine) -> [i32; 2] {
    let mut most = [0; 2];
    for _ in 0..64 * 125 {
        tick(engine);
        for (slot, most) in most.iter_mut().enumerate() {
            if let Some(ParamValue::Number(step)) = engine.apps().observe(slot, 0) {
                *most = step.max(*most);
            }
        }
    }
    most
}

#[test]
fn one_number_sets_two_sequencers() {
    let mut engine = mock_engine(0);
    for (slot, id) in [AppId::Melody, AppId::Weave].into_iter().enumerate() {
        assert!(engine.select_app_at(slot, id));
        engine.apps_mut().set_input(slot, 0, times(4)).unwrap();
        assign(&mut engine, slot, "LENGTH", 2, Effect::Set);
    }
    for value in [12, 5] {
        set_cell(&mut engine, 2, number(value));
        assert_eq!(lengths(&mut engine), [i32::from(value); 2]);
    }
    // Half of it for the second.
    set_cell(&mut engine, 2, number(12));
    let host = engine.apps_mut();
    let length = param(host, 1, "LENGTH");
    let half = Assign {
        ops: Ops::of(&[Op::new(OpKind::Mult, 50)]),
        ..host.assign(1, length).unwrap()
    };
    host.set_assign(1, length, half).unwrap();
    assert_eq!(lengths(&mut engine), [12, 6]);
}

// --- An envelope --------------------------------------------------------

#[test]
fn an_envelope_holds_a_gate_for_its_hold() {
    for hold_ms in [1, 7, 50, 300] {
        // An input hears what it would of a gate that long on its jack.
        let mut jack = contour_on(InputSource::Jack(0));
        let expected = gate_heard(&mut jack, u32::from(hold_ms), 800);
        assert!(expected.abs_diff(u32::from(hold_ms)) <= 1, "{expected}");

        let mut engine = contour_on(reads(0));
        set_cell(&mut engine, 0, gate(InputSource::Jack(0), hold_ms));
        assert_eq!(gate_heard(&mut engine, 0, 20), 0);
        // However long the trigger is.
        for trigger in [2, 500] {
            assert_eq!(
                gate_heard(&mut engine, trigger, 800),
                expected,
                "{hold_ms} ms from {trigger} ms"
            );
        }
    }
}

#[test]
fn an_envelope_gives_every_pulse_of_the_clock_its_gate() {
    // Four a beat, at 120 BPM: 16 gates in two seconds.
    let mut engine = contour_on(reads(0));
    set_cell(&mut engine, 0, gate(times(4), 30));
    let one = gate_heard(&mut contour_on(InputSource::Jack(0)), 30, 100);
    assert_eq!(gate_heard(&mut engine, 0, 2_100), 16 * one);
}

#[test]
fn an_envelope_started_again_is_heard_again() {
    // Four a beat, at 120 BPM: 16 pulses in two seconds, each starting the
    // envelope before it has fallen.
    let edges = |engine: &mut MockEngine| {
        let mut before = is_high(engine, 0);
        let mut edges = 0;
        for _ in 0..2_000 {
            tick(engine);
            let high = is_high(engine, 0);
            edges += u32::from(high && !before);
            before = high;
        }
        edges
    };
    let long = CellSettings {
        decay_ms: 200,
        ..gate(times(4), 50)
    };
    for settings in [gate(times(4), 125), gate(times(4), 900), long] {
        let mut engine = ratchet_on(reads(0));
        set_cell(&mut engine, 0, settings);
        run(&mut engine, 100);
        assert_eq!(edges(&mut engine), 16, "{settings:?}");
    }
    // What a setting reads of it does not dip.
    let mut engine = ratchet_on(reads(0));
    set_cell(&mut engine, 0, gate(times(4), 900));
    run(&mut engine, 200);
    for _ in 0..1_000 {
        tick(&mut engine);
        assert_eq!(level(&engine, 0), 5_000);
    }
    // Under a gate too: one that comes back before the release is over.
    let mut engine = ratchet_on(reads(0));
    let held = CellSettings {
        gated: true,
        attack_ms: 0,
        release_ms: 2_000,
        ..gate(InputSource::Jack(0), 0)
    };
    set_cell(&mut engine, 0, held);
    run(&mut engine, 10);
    for _ in 0..3 {
        set(&mut engine, TriggerChannel::One, true);
        run(&mut engine, 100);
        set(&mut engine, TriggerChannel::One, false);
        run(&mut engine, 99);
        assert!(level(&engine, 0) > 4_000, "still falling");
        assert!(!is_high(&engine, 0), "the trigger before is over");
        set(&mut engine, TriggerChannel::One, true);
        run(&mut engine, 2);
        assert!(is_high(&engine, 0), "heard a tick after it started again");
    }
}

#[test]
fn a_gated_envelope_sustains_until_the_gate_falls() {
    let mut engine = mock_engine(0);
    set_cell(
        &mut engine,
        0,
        CellSettings {
            kind: CellKind::Env,
            gated: true,
            attack_ms: 100,
            decay_ms: 100,
            sustain: 40,
            release_ms: 200,
            ..CellSettings::DEFAULT
        },
    );
    run(&mut engine, 10);
    assert_eq!(level(&engine, 0), 0);
    set(&mut engine, TriggerChannel::One, true);
    run(&mut engine, 51);
    assert!((2_450..=2_550).contains(&level(&engine, 0)), "half way up");
    run(&mut engine, 50);
    assert_eq!(level(&engine, 0), 5_000, "the top");
    let mut before = level(&engine, 0);
    for _ in 0..100 {
        tick(&mut engine);
        assert!(level(&engine, 0) <= before, "down to the sustain");
        before = level(&engine, 0);
    }
    for _ in 0..3_000 {
        tick(&mut engine);
        assert_eq!(level(&engine, 0), 2_000);
    }
    set(&mut engine, TriggerChannel::One, false);
    for ms in 0..200 {
        before = level(&engine, 0);
        tick(&mut engine);
        assert!(level(&engine, 0) <= before, "falling");
        // Its last millivolts go a little before its end.
        assert!(before > 0 || ms > 190, "{ms} ms");
    }
    run(&mut engine, 2);
    assert_eq!(level(&engine, 0), 0);
    // A gate shorter than the attack falls from where it got to.
    set(&mut engine, TriggerChannel::One, true);
    run(&mut engine, 31);
    let reached = level(&engine, 0);
    assert!((1_400..=1_600).contains(&reached), "{reached}");
    set(&mut engine, TriggerChannel::One, false);
    tick(&mut engine);
    assert!((1..=reached).contains(&level(&engine, 0)));
}

#[test]
fn an_envelope_started_again_rises_from_where_it_is() {
    let mut engine = mock_engine(0);
    set_cell(
        &mut engine,
        0,
        CellSettings {
            attack_ms: 100,
            decay_ms: 1_000,
            ..gate(InputSource::Jack(0), 0)
        },
    );
    run(&mut engine, 10);
    set(&mut engine, TriggerChannel::One, true);
    run(&mut engine, 400);
    set(&mut engine, TriggerChannel::One, false);
    tick(&mut engine);
    let before = level(&engine, 0);
    assert!((1_000..4_000).contains(&before), "{before}");
    set(&mut engine, TriggerChannel::One, true);
    let mut last = before;
    for _ in 0..100 {
        tick(&mut engine);
        assert!(level(&engine, 0) >= last, "no drop to 0 V");
        last = level(&engine, 0);
    }
    assert!(last > 4_900);
}

// --- An LFO -------------------------------------------------------------

#[test]
fn an_lfo_synced_to_the_clock_keeps_its_phase() {
    let mut engine = ratchet_on(InputSource::Clock(Ratio::every(4).unwrap()));
    for (index, ratio) in [Ratio::every(4), Ratio::ONE.into(), Ratio::times(3)]
        .into_iter()
        .enumerate()
    {
        let settings = CellSettings {
            synced: true,
            ratio: ratio.unwrap(),
            ..lfo(LfoShape::Saw)
        };
        set_cell(&mut engine, index, settings);
    }
    let mut bars = 0;
    for ms in 0..60_000_u32 {
        // A tempo that moves, and one that jumps.
        if ms % 997 == 0 {
            let bpm = 60 + u16::try_from(ms / 997 * 37 % 200).unwrap();
            let clock = ClockSettings {
                bpm,
                ..ClockSettings::DEFAULT
            };
            engine.apps_mut().set_clock(clock).unwrap();
        }
        let before = is_high(&engine, 0);
        tick(&mut engine);
        if is_high(&engine, 0) && !before {
            bars += 1;
            for index in 0..3 {
                let level = level(&engine, index);
                assert!(level < 80, "cell {index} at {level} mV on bar {bars}");
            }
        }
    }
    assert!(bars > 20, "{bars}");
    // Stopped with the clock, where it is.
    let stopped = ClockSettings {
        run: false,
        ..*engine.apps().clock().settings()
    };
    engine.apps_mut().set_clock(stopped).unwrap();
    tick(&mut engine);
    let held = level(&engine, 0);
    run(&mut engine, 1_000);
    assert_eq!(level(&engine, 0), held);
}

#[test]
fn a_free_lfo_goes_at_its_rate_and_starts_again_on_its_reset() {
    for shape in LfoShape::ALL {
        for bipolar in [false, true] {
            let mut engine = mock_engine(0);
            let settings = CellSettings {
                rate_mhz: 4_000,
                reset: InputSource::Jack(1),
                bipolar,
                ..lfo(shape)
            };
            tick(&mut engine);
            set_cell(&mut engine, 0, settings);
            let mut levels = Vec::new();
            for _ in 0..8_000 {
                tick(&mut engine);
                levels.push(level(&engine, 0));
            }
            let (low, high) = if bipolar { (-5_000, 5_000) } else { (0, 5_000) };
            let least = *levels.iter().min().unwrap();
            let most = *levels.iter().max().unwrap();
            let near = (high - low) / 10;
            assert!((low..low + near).contains(&least), "{shape:?}: {least}");
            assert!((high - near..=high).contains(&most), "{shape:?}: {most}");
            // Four cycles a second, to the tick.
            let cycle: Vec<_> = levels[..250].to_vec();
            let again: Vec<_> = levels[7_750..].to_vec();
            if shape == LfoShape::Random {
                assert!(
                    levels
                        .chunks(250)
                        .filter(|held| held[0] != held[248])
                        .count()
                        <= 1
                );
                let mut drawn: Vec<_> = levels.chunks(250).map(|held| held[100]).collect();
                drawn.dedup();
                assert!(drawn.len() > 28, "a new one each cycle: {}", drawn.len());
            } else {
                let apart = cycle
                    .iter()
                    .zip(&again)
                    .filter(|(a, b)| (*a - *b).abs() > 100);
                assert!(apart.count() <= 2, "{shape:?} repeats, but at its steps");
                run(&mut engine, 100);
                set(&mut engine, TriggerChannel::Two, true);
                tick(&mut engine);
                let start = level(&engine, 0);
                let first = levels[0];
                assert!((start - first).abs() < 200, "{shape:?}: {start}, {first}");
            }
        }
    }
}

// --- A level held, or let through ----------------------------------------

#[test]
fn a_trigger_freezes_the_source_until_the_next() {
    let mut engine = mock_engine(0);
    set_cell(&mut engine, 0, sample(CV1, InputSource::Jack(0)));
    patch(&mut engine, 1_000);
    run(&mut engine, 10);
    assert_eq!(level(&engine, 0), 0, "nothing taken yet");
    for taken in [1_000, -3_000, 4_000] {
        let expected = patch(&mut engine, taken);
        set(&mut engine, TriggerChannel::One, true);
        tick(&mut engine);
        assert_eq!(level(&engine, 0), expected, "on the edge");
        // Neither the rest of the trigger nor its end takes another.
        for (high, moved) in [(true, 2_000), (false, -1_000)] {
            patch(&mut engine, moved);
            set(&mut engine, TriggerChannel::One, high);
            for _ in 0..300 {
                tick(&mut engine);
                assert_eq!(level(&engine, 0), expected);
            }
        }
    }
    // Read elsewhere, it keeps what it holds until the next.
    let held = level(&engine, 0);
    let other = sample(InputSource::Jack(1), InputSource::Jack(0));
    set_cell(&mut engine, 0, other);
    tick(&mut engine);
    assert_eq!(level(&engine, 0), held);
    set(&mut engine, TriggerChannel::One, true);
    tick(&mut engine);
    assert_eq!(level(&engine, 0), adc_reading(0));
    // The clock takes one as well, twice a second at 120 BPM.
    set_cell(&mut engine, 0, sample(CV1, times(1)));
    let mut taken = Vec::new();
    for ms in 0..4_000 {
        patch(&mut engine, ms);
        tick(&mut engine);
        taken.push(level(&engine, 0));
    }
    taken.dedup();
    assert!((8..=9).contains(&taken.len()), "{taken:?}");
}

#[test]
fn a_gate_tracks_then_holds() {
    for delay in [0, 1, 5, 31] {
        let mut engine = mock_engine(0);
        engine.apply_settings(Settings {
            trigger_delay_micros: delay * 1_000,
            ..Settings::DEFAULT
        });
        let track = CellSettings {
            taking: Taking::Track,
            ..sample(CV1, InputSource::Jack(0))
        };
        set_cell(&mut engine, 0, track);
        patch(&mut engine, 1_000);
        run(&mut engine, 10);
        assert_eq!(level(&engine, 0), 0, "shut since the cell was set");
        let mut last = 0;
        for _ in 0..3 {
            set(&mut engine, TriggerChannel::One, true);
            for ms in 0..200 {
                last = patch(&mut engine, ms * 20);
                tick(&mut engine);
                assert_eq!(level(&engine, 0), last, "followed, {ms} ms");
            }
            // The level that falls with the gate is not the one held, however
            // late the applets hear their triggers.
            set(&mut engine, TriggerChannel::One, false);
            for ms in 0..200 {
                patch(&mut engine, ms * -20);
                tick(&mut engine);
                assert_eq!(level(&engine, 0), last, "held, {ms} ms");
            }
        }
        assert!(last > 3_900);
    }
}

#[test]
fn a_sample_takes_the_cv_converted_after_its_edge() {
    for delay in [0, 1, 3, 20] {
        let mut engine = ratchet_on(InputSource::Jack(0));
        engine.apply_settings(Settings {
            trigger_delay_micros: delay * 1_000,
            ..Settings::DEFAULT
        });
        set_cell(&mut engine, 0, sample(CV1, InputSource::Jack(0)));
        set_cell(&mut engine, 1, gate(InputSource::Jack(0), 500));
        set_cell(&mut engine, 2, vca(CV1, InputSource::Jack(0)));
        let before = patch(&mut engine, 1_000);
        // A trigger up already is no edge, however late it is heard.
        set(&mut engine, TriggerChannel::One, true);
        run(&mut engine, 100);
        assert_eq!(level(&engine, 0), 0);
        set(&mut engine, TriggerChannel::One, false);
        run(&mut engine, 100);

        set(&mut engine, TriggerChannel::One, true);
        for tick_after in 0..delay {
            tick(&mut engine);
            assert_eq!(level(&engine, 0), 0, "{tick_after} of {delay}");
            assert_eq!(level(&engine, 1), 5_000, "an envelope does not wait");
            assert_eq!(level(&engine, 2), before, "nor does a VCA");
            assert!(!is_high(&engine, 0));
        }
        let after = patch(&mut engine, 3_000);
        assert_ne!(after, before);
        tick(&mut engine);
        assert_eq!(level(&engine, 0), after, "{delay}");
        // On the tick an applet hears the same edge.
        assert!(is_high(&engine, 0), "{delay}");
    }
}

/// `RATCHET` in slots 1 and 2, the second reading the `THRU` of the first,
/// which copies `TR1`, or `heard` for another source, with `delay` ticks of
/// `TRIG DELAY`.
fn ratchet_after(heard: Option<InputSource>, delay: u16) -> MockEngine {
    let mut engine = ratchet_on(InputSource::Jack(0));
    engine.apply_settings(Settings {
        trigger_delay_micros: delay * 1_000,
        ..Settings::DEFAULT
    });
    assert!(engine.select_app_at(1, AppId::Ratchet));
    let thru = InputSource::lane(0, THRU).unwrap();
    let host = engine.apps_mut();
    host.set_input(1, CLOCK, heard.unwrap_or(thru)).unwrap();
    engine
}

#[test]
fn a_sample_is_taken_as_the_applets_hear_a_port_or_a_cell() {
    let thru = InputSource::lane(0, THRU).unwrap();
    // The cell's trigger: a port, a cell after it, one before it.
    for (heard, by) in [(thru, None), (reads(3), Some(3)), (reads(0), Some(0))] {
        for delay in [0, 1, 3, 31] {
            let mut engine = ratchet_after(Some(heard), delay);
            if let Some(index) = by {
                set_cell(&mut engine, index, gate(InputSource::Jack(0), 20));
            }
            set_cell(&mut engine, 2, sample(CV1, heard));
            run(&mut engine, 100);
            set(&mut engine, TriggerChannel::One, true);
            let mut heard_at = None;
            let mut taken_at = None;
            for ms in 0..100_u32 {
                let now = patch(&mut engine, 1_000 + 10 * i32::try_from(ms).unwrap());
                let held = level(&engine, 2);
                tick(&mut engine);
                if is_high(&engine, 1) {
                    heard_at.get_or_insert(ms);
                }
                if level(&engine, 2) != held {
                    assert_eq!(level(&engine, 2), now, "the level of that tick");
                    assert_eq!(taken_at.replace(ms), None, "taken once");
                }
            }
            let (heard_at, taken_at) = (heard_at.unwrap(), taken_at.unwrap());
            // A port and a later cell reach it a tick late, which the delay
            // makes up for; without one it stays.
            let late = u32::from(delay == 0 && by != Some(0));
            assert_eq!(taken_at, heard_at + late, "{heard:?}, {delay} ms");
        }
    }
}

#[test]
fn a_ports_level_is_taken_on_its_own_gate() {
    // MELODY's note as of the step it has just reached, where the trigger that
    // steps it would give the note before.
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Melody);
    let names: Vec<_> = engine
        .apps()
        .at(0)
        .unwrap()
        .output_ports()
        .iter()
        .map(oc_core::apps::Port::name)
        .collect();
    let at = |name| {
        let port = names.iter().position(|port| *port == name).unwrap();
        InputSource::lane(0, port).unwrap()
    };
    let (note, gate) = (at("NOTE"), at("GATE"));
    set_cell(&mut engine, 0, sample(note, gate));
    set_cell(&mut engine, 1, sample(note, InputSource::Jack(0)));
    run(&mut engine, 50);
    let played = |engine: &MockEngine| engine.apps().bus().level(0, 0);
    let mut before = played(&engine);
    let mut steps = 0;
    for _ in 0..12 {
        set(&mut engine, TriggerChannel::One, true);
        run(&mut engine, 50);
        let now = played(&engine);
        assert_eq!(level(&engine, 1), before, "taken on TR1");
        if now != before {
            assert_eq!(level(&engine, 0), now, "taken on 1:GATE");
            steps += 1;
        }
        before = now;
        set(&mut engine, TriggerChannel::One, false);
        run(&mut engine, 50);
    }
    assert!(steps > 5, "{steps}");
}

#[test]
fn a_held_level_outlasts_what_takes_it() {
    let mut engine = mock_engine(0);
    let held = sample(CV1, times(1));
    set_cell(&mut engine, 0, held);
    let given = patch(&mut engine, 3_000);
    run(&mut engine, 1_100);
    assert_eq!(level(&engine, 0), given);
    patch(&mut engine, -2_000);
    // Turned to a ratio that gives its next pulse in half a minute, to a jack
    // that is low, unplugged, from one mode to the other: it keeps it.
    let slow = InputSource::Clock(Ratio::every(64).unwrap());
    for settings in [
        sample(CV1, slow),
        sample(CV1, InputSource::Jack(0)),
        sample(CV1, InputSource::Off),
        CellSettings {
            taking: Taking::Track,
            ..sample(CV1, InputSource::Off)
        },
        CellSettings {
            gated: true,
            reset: InputSource::Jack(1),
            ..held
        },
    ] {
        set_cell(&mut engine, 0, settings);
        run(&mut engine, 5);
        assert_eq!(level(&engine, 0), given, "{settings:?}");
    }
    // A trigger up already when it is turned to is no edge, then or later.
    set(&mut engine, TriggerChannel::Two, true);
    run(&mut engine, 5);
    set_cell(&mut engine, 0, sample(CV1, InputSource::Jack(1)));
    run(&mut engine, 100);
    assert_eq!(level(&engine, 0), given);
    // Another kind starts with nothing of it, nor does it take what another
    // gave.
    set_cell(&mut engine, 0, gate(InputSource::Jack(0), 1_000));
    tick(&mut engine);
    assert_eq!(level(&engine, 0), 0);
    set(&mut engine, TriggerChannel::One, true);
    run(&mut engine, 5);
    assert_eq!(level(&engine, 0), 5_000);
    set_cell(&mut engine, 0, held);
    assert_eq!(level(&engine, 0), 0);
}

#[test]
fn a_closed_gate_gives_zero_volts() {
    let mut engine = mock_engine(0);
    set_cell(&mut engine, 0, vca(CV1, InputSource::Jack(0)));
    for passed in [3_000, -4_000] {
        let open = patch(&mut engine, passed);
        for (high, expected) in [(false, 0), (true, open), (false, 0)] {
            set(&mut engine, TriggerChannel::One, high);
            tick(&mut engine);
            assert_eq!(level(&engine, 0), expected);
            run(&mut engine, 100);
            assert_eq!(level(&engine, 0), expected, "as long as it lasts");
        }
    }
    set_cell(&mut engine, 0, vca(CV1, InputSource::Off));
    run(&mut engine, 10);
    assert_eq!(level(&engine, 0), 0, "nothing opens it");
    // The clock opens it for half of each of its periods, 250 ms of 500.
    set_cell(&mut engine, 0, vca(CV1, times(1)));
    let open = patch(&mut engine, 2_000);
    run(&mut engine, 1_000);
    let mut opened = 0;
    for _ in 0..5_000 {
        tick(&mut engine);
        assert!([0, open].contains(&level(&engine, 0)));
        opened += u32::from(level(&engine, 0) == open);
    }
    assert!((2_490..=2_510).contains(&opened), "{opened}");
}

#[test]
fn an_envelope_scales_a_cv_through_a_cell() {
    let mut engine = mock_engine(0);
    let envelope = CellSettings {
        attack_ms: 100,
        decay_ms: 200,
        ..gate(InputSource::Jack(1), 20)
    };
    set_cell(&mut engine, 0, envelope);
    set_cell(&mut engine, 1, vca(CV1, reads(0)));
    let cv = patch(&mut engine, 4_000);
    run(&mut engine, 10);
    set(&mut engine, TriggerChannel::Two, true);
    let mut most = 0;
    for _ in 0..400 {
        tick(&mut engine);
        let scaled = level(&engine, 1);
        assert!((scaled - cv * level(&engine, 0) / 5_000).abs() <= 1);
        most = scaled.max(most);
    }
    assert_eq!(most, cv, "5 V being one");
    assert_eq!(level(&engine, 1), 0, "shut once it is over");

    // A level by another: twice at 10 V, shut under 0 V, never past 10 V.
    for (signal, by, expected) in [
        (2_000, 2_500, 1_000),
        (2_000, 10_000, 4_000),
        (-3_000, 5_000, -3_000),
        (3_000, -5_000, 0),
        (8_000, 10_000, 10_000),
        (-8_000, 10_000, -10_000),
    ] {
        let volts = |volts_mv| CellSettings {
            kind: CellKind::Volts,
            volts_mv,
            ..CellSettings::DEFAULT
        };
        set_cell(&mut engine, 2, volts(signal));
        set_cell(&mut engine, 3, volts(by));
        set_cell(&mut engine, 4, vca(reads(2), reads(3)));
        tick(&mut engine);
        assert_eq!(level(&engine, 4), expected, "{signal} by {by}");
    }
}

// --- The order of a tick ------------------------------------------------

#[test]
fn a_cell_reads_itself_a_tick_late() {
    // A wave that starts itself again once past 1 V: its level then is of the
    // tick before.
    let mut engine = mock_engine(0);
    let saw = CellSettings {
        reset: reads(0),
        ..lfo(LfoShape::Saw)
    };
    set_cell(&mut engine, 0, saw);
    let mut levels = Vec::new();
    for _ in 0..2_000 {
        tick(&mut engine);
        levels.push(level(&engine, 0));
    }
    let most = *levels.iter().max().unwrap();
    assert!((1_000..1_010).contains(&most), "{most}");
    for pair in levels.windows(2) {
        assert_eq!(pair[0] >= 1_000, pair[1] < pair[0], "{pair:?}");
    }

    // On one trigger, a cell takes what the next held before it, and what the
    // one before has just taken.
    let mut engine = mock_engine(0);
    let trigger = InputSource::Jack(0);
    set_cell(&mut engine, 0, sample(reads(1), trigger));
    set_cell(&mut engine, 1, sample(CV1, trigger));
    set_cell(&mut engine, 2, sample(reads(1), trigger));
    run(&mut engine, 10);
    let mut held = 0;
    for given in [1_000, 2_000, 3_000] {
        let now = patch(&mut engine, given);
        set(&mut engine, TriggerChannel::One, true);
        run(&mut engine, 10);
        let levels = [0, 1, 2].map(|index| level(&engine, index));
        assert_eq!(levels, [held, now, now]);
        held = now;
        set(&mut engine, TriggerChannel::One, false);
        run(&mut engine, 10);
    }
}

#[test]
fn cells_are_read_on_the_same_tick() {
    let mut engine = ratchet_on(reads(1));
    // TR1 starts G1, G1 starts G2, G2 is RATCHET's clock: all on one tick.
    set_cell(&mut engine, 0, gate(InputSource::Jack(0), 20));
    set_cell(&mut engine, 1, gate(reads(0), 20));
    // G3 reads G4, after it: a tick late.
    set_cell(&mut engine, 2, gate(reads(3), 20));
    set_cell(&mut engine, 3, gate(InputSource::Jack(0), 20));
    run(&mut engine, 50);
    assert!(!is_high(&engine, 0));
    set(&mut engine, TriggerChannel::One, true);
    tick(&mut engine);
    assert!(is_high(&engine, 0), "through two cells, on the tick of TR1");
    assert_eq!((level(&engine, 2), level(&engine, 3)), (0, 5_000));
    tick(&mut engine);
    assert_eq!(level(&engine, 2), 5_000);
}

#[test]
fn a_cell_started_by_a_port_hears_it_a_tick_late() {
    let mut engine = ratchet_on(InputSource::Jack(0));
    let thru = InputSource::Lane { slot: 0, port: 0 };
    set_cell(&mut engine, 0, gate(thru, 20));
    run(&mut engine, 50);
    set(&mut engine, TriggerChannel::One, true);
    tick(&mut engine);
    assert!(is_high(&engine, 0));
    assert_eq!(level(&engine, 0), 0);
    tick(&mut engine);
    assert_eq!(level(&engine, 0), 5_000);
}

#[test]
fn a_cell_moves_a_setting_as_a_jack_does() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    let volts = CellSettings {
        kind: CellKind::Volts,
        volts_mv: 1_000,
        ..CellSettings::DEFAULT
    };
    set_cell(&mut engine, 4, volts);
    let frequency = |engine: &mut MockEngine| {
        run(engine, 2);
        let app = engine.app::<SupersawApp>();
        i64::from(app.frequency(&engine.assigned::<SupersawApp>()))
    };
    let before = frequency(&mut engine);
    assign(&mut engine, 0, "NOTE", 4, Effect::Add);
    let after = frequency(&mut engine);
    assert!((after - 2 * before).abs() < before / 100, "an octave up");
    // Freed, it reads 0 V.
    set_cell(&mut engine, 4, CellSettings::DEFAULT);
    assert_eq!(frequency(&mut engine), before);
}

// --- What a cell refuses, and what becomes of it ------------------------

#[test]
fn a_cell_refuses_what_it_cannot_read_or_hold() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    let mut given = |change: fn(&mut CellSettings)| {
        let mut settings = CellSettings::DEFAULT;
        change(&mut settings);
        engine.apps_mut().set_cell(cell(0), settings)
    };
    let sound = InputSource::Lane { slot: 0, port: 0 };
    for (change, why) in [
        (
            (|s| s.input = InputSource::Jack(4)) as fn(&mut CellSettings),
            "a jack past the last",
        ),
        (
            |s| s.reset = InputSource::Lane { slot: 0, port: 0 },
            "a port that carries sound",
        ),
        (|s| s.signal = InputSource::Jack(4), "a CV past the last"),
        (
            |s| s.signal = InputSource::Lane { slot: 0, port: 0 },
            "a sound as a level",
        ),
        (|s| s.signal = times(1), "a level of the clock"),
        (
            |s| s.signal = InputSource::ClockReset,
            "a level of its reset",
        ),
    ] {
        assert_eq!(given(change), Err(Refused::NoSuch), "{why}");
    }
    for (change, why) in [
        ((|s| s.number = 10_000) as fn(&mut CellSettings), "NUM"),
        (|s| s.volts_mv = 10_001, "VOLT"),
        (|s| s.rate_mhz = 0, "RATE"),
        (|s| s.hold_ms = 10_001, "HOLD"),
        (|s| s.sustain = 101, "SUSTAIN"),
    ] {
        assert_eq!(given(change), Err(Refused::OutOfRange), "{why}");
    }
    let host = engine.apps();
    assert_eq!(*host.cells().settings(cell(0)), CellSettings::DEFAULT);
    assert!(!host.bus().offers(0, 0), "{sound:?}");
}

#[test]
fn a_cell_that_reads_a_slot_is_listed_and_unplugged_with_it() {
    use oc_core::apps::{End, Other, Wire};
    let mut engine = mock_engine(0);
    assert!(engine.select_app_at(1, AppId::Ratchet));
    let burst = InputSource::Lane { slot: 1, port: 1 };
    let free = CellSettings {
        reset: burst,
        ..lfo(LfoShape::Sine)
    };
    set_cell(&mut engine, 3, gate(burst, 10));
    set_cell(&mut engine, 5, free);
    // Synced, the reset it keeps is not read.
    let synced = CellSettings {
        synced: true,
        ..free
    };
    set_cell(&mut engine, 6, synced);
    set_cell(&mut engine, 7, vca(burst, CV1));
    let wires: Vec<_> = engine.apps().wires(1).collect();
    let wire = |index, theirs| Wire {
        other: Other::Shared(SharedId::Cell(cell(index))),
        own: End::Port(1),
        theirs: End::Setting(theirs),
    };
    assert_eq!(wires, [wire(3, "IN"), wire(5, "RESET"), wire(7, "SOURCE")]);
    assert_eq!(engine.apps().wires(0).count(), 0);

    // `KEEP`: the cell can still be set. `UNPLUG`: it lets go.
    let host = engine.apps_mut();
    assert!(host.select_at(1, AppId::Supersaw));
    host.set_cell(cell(3), gate(burst, 20)).unwrap();
    host.set_cell(cell(7), vca(burst, InputSource::Jack(1)))
        .unwrap();
    assert_eq!(
        host.set_cell(cell(4), gate(burst, 20)),
        Err(Refused::NoSuch)
    );
    host.unplug(1);
    assert_eq!(host.cells().settings(cell(3)).input, InputSource::Off);
    assert_eq!(host.cells().settings(cell(5)).reset, InputSource::Off);
    assert_eq!(host.cells().settings(cell(7)).signal, InputSource::Off);
}

#[test]
fn a_patch_reset_frees_every_cell() {
    let mut engine = mock_engine(0);
    for index in 0..CellId::ALL.len() {
        set_cell(&mut engine, index, number(7));
    }
    engine.apps_mut().reset_patch();
    for id in CellId::ALL {
        let settings = *engine.apps().cells().settings(id);
        assert_eq!(settings, CellSettings::DEFAULT);
    }
}

// --- From the panel -----------------------------------------------------

/// `SUPERSAW` with the submenu of `NOTE`, its first setting, open on its
/// input, read from nothing.
fn note_submenu() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    click(&mut engine, Button::RightEncoder);
    assert_eq!(line(&engine), Some(AssignLine::Input));
    engine
}

/// Picks the setting `label` on the page of the source shown.
fn pick(engine: &mut MockEngine, label: &str) {
    for _ in 0..10 {
        if engine.clock_cells_page().setting(engine.apps()) == Some(label) {
            return;
        }
        turn(engine, 0, 1);
    }
    panic!(
        "no {label} on the page of {:?}",
        engine.clock_cells_page().shown()
    );
}

/// The field picked in `SUPERSAW`'s submenu, `None` while it is closed.
fn line(engine: &MockEngine) -> Option<AssignLine> {
    engine.app::<SupersawApp>().assigning()
}

fn note(engine: &MockEngine) -> Assign {
    let host = engine.apps();
    host.assign(0, param(host, 0, "NOTE")).unwrap()
}

#[test]
fn the_submenu_opens_the_cell_it_reads_and_comes_back_to_it() {
    let mut engine = note_submenu();
    set_cell(&mut engine, 0, lfo(LfoShape::Sine));
    // Past CV4, the cells in use.
    turn(&mut engine, 1, 5);
    assert_eq!(note(&engine).input, Some(Source::Cell(cell(0))));
    assert_eq!(note(&engine).effect, Effect::Set, "as any source picked");
    click(&mut engine, Button::RightEncoder);
    assert!(engine.clock_cells_is_open());
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(cell(0)))
    );
    // Its settings, and none of the submenu's.
    turn(&mut engine, 0, 4);
    let assigned = note(&engine);
    let rate = engine.apps().cells().settings(cell(0)).rate_mhz;
    turn(&mut engine, 1, 2);
    assert!(engine.apps().cells().settings(cell(0)).rate_mhz > rate);
    click(&mut engine, Button::LeftEncoder);
    assert!(!engine.clock_cells_is_open() && !engine.global_is_open());
    assert_eq!(line(&engine), Some(AssignLine::Input), "as it was left");
    assert_eq!(note(&engine), assigned);
    // An operation's click goes to its value, not to the cell.
    turn(&mut engine, 0, 2);
    turn(&mut engine, 1, 1);
    click(&mut engine, Button::RightEncoder);
    assert!(!engine.clock_cells_is_open());
    assert_eq!(line(&engine), Some(AssignLine::Value(0)));
    // A jack has no page.
    let mut engine = note_submenu();
    turn(&mut engine, 1, 1);
    click(&mut engine, Button::RightEncoder);
    assert!(!engine.clock_cells_is_open());
    assert_eq!(line(&engine), Some(AssignLine::Input));
}

#[test]
fn a_free_cell_is_made_from_the_submenu() {
    let mut engine = note_submenu();
    set_cell(&mut engine, 0, number(3));
    set_cell(&mut engine, 1, lfo(LfoShape::Sine));
    // The last of the list: G3, the first one free.
    for _ in 0..12 {
        turn(&mut engine, 1, 5);
    }
    let free = cell(2);
    assert_eq!(note(&engine).input, Some(Source::Cell(free)));
    click(&mut engine, Button::RightEncoder);
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(free))
    );
    assert_eq!(
        engine.clock_cells_page().setting(engine.apps()),
        Some("KIND")
    );
    // To the right, what gives a level; whatever it is, it sets the note.
    for kind in [CellKind::Volts, CellKind::Lfo] {
        turn(&mut engine, 1, 1);
        assert_eq!(engine.apps().cells().settings(free).kind, kind);
        assert_eq!(note(&engine).effect, Effect::Set);
    }
    // To the left of OFF, NUM.
    turn(&mut engine, 1, -3);
    assert_eq!(engine.apps().cells().settings(free).kind, CellKind::Number);
    assert_eq!(note(&engine).effect, Effect::Set);
    turn(&mut engine, 1, 3);
    assert_eq!(engine.apps().cells().settings(free).kind, CellKind::Lfo);
    click(&mut engine, Button::LeftEncoder);
    assert_eq!(line(&engine), Some(AssignLine::Input));
    assert_eq!(note(&engine).input, Some(Source::Cell(free)));

    // One set by hand stays, whatever the cell becomes.
    for _ in 0..8 {
        if line(&engine) != Some(AssignLine::Mode) {
            turn(&mut engine, 0, 1);
        }
    }
    assert_eq!(line(&engine), Some(AssignLine::Mode));
    turn(&mut engine, 1, 2);
    assert_eq!(note(&engine).effect, Effect::Mul);
    set_cell(&mut engine, 2, number(1));
    run(&mut engine, 5);
    assert_eq!(note(&engine).effect, Effect::Mul);
}

#[test]
fn an_operation_on_a_number_counts_in_whole_units() {
    let mut engine = note_submenu();
    set_cell(&mut engine, 0, number(60));
    turn(&mut engine, 1, 5);
    // MULT x0.50, then ADD +3, a detent a unit.
    for (at, kind, turns) in [(0, 2, -10), (1, 1, 3)] {
        let asked = Some(AssignLine::Op(at));
        for _ in 0..2 + MAX_OPS {
            if line(&engine) != asked {
                turn(&mut engine, 0, 1);
            }
        }
        assert_eq!(line(&engine), asked);
        turn(&mut engine, 1, kind);
        click(&mut engine, Button::RightEncoder);
        // Slowly after the kind: a fast turn goes further a detent.
        run(&mut engine, 500);
        turn(&mut engine, 1, turns);
        click(&mut engine, Button::LeftEncoder);
    }
    let (half, three) = (Op::new(OpKind::Mult, 50), Op::new(OpKind::Add, 300));
    assert_eq!(note(&engine).ops, Ops::of(&[half, three]));
    assert_eq!(three.value(true).as_str(), "+3");
    tick(&mut engine);
    let played = |engine: &MockEngine| note(engine).number(&engine.apps().bus());
    assert_eq!(played(&engine), Some(33));
    // Rounded at the end, not at each step.
    set_cell(&mut engine, 0, number(5));
    tick(&mut engine);
    assert_eq!(played(&engine), Some(6), "2.5 + 3");
    // MIN and MAX start past every setting, and bound it in its units.
    let note_at = param(engine.apps(), 0, "NOTE");
    for (kind, value, expected) in [(OpKind::Min, 4_000, 40), (OpKind::Max, 400, 4)] {
        let start = Op::starting(kind, true);
        assert_eq!(start.hundredths.abs(), 999_900, "as far as a number goes");
        let bounded = Assign {
            ops: Ops::of(&[Op::new(kind, value)]),
            ..note(&engine)
        };
        engine.apps_mut().set_assign(0, note_at, bounded).unwrap();
        tick(&mut engine);
        assert_eq!(played(&engine), Some(expected));
    }
    // A fraction is offered none: past CV4, nothing but the free G2.
    let detune = param(engine.apps(), 0, "DETUNE");
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    set_cell(&mut engine, 0, number(60));
    turn(&mut engine, 0, 1);
    click(&mut engine, Button::RightEncoder);
    turn(&mut engine, 1, 5);
    assert_eq!(
        engine.apps().assign(0, detune).unwrap().input,
        Some(Source::Cell(cell(1)))
    );
}

#[test]
fn ratchet_fires_no_burst_from_its_submenu() {
    let mut engine = ratchet_on(InputSource::Off);
    let bursts = |engine: &mut MockEngine| {
        let mut high = 0;
        click(engine, Button::LeftEncoder);
        for _ in 0..500 {
            tick(engine);
            high += u32::from(engine.apps().bus().level(0, 1) > 1_000);
        }
        high
    };
    assert!(bursts(&mut engine) > 0, "by hand, its own gesture");
    // COUNT, its first setting: the left click closes its submenu, and fires
    // nothing on its way out.
    let assigning = |engine: &MockEngine| engine.app::<RatchetApp>().assigning();
    click(&mut engine, Button::RightEncoder);
    assert_eq!(assigning(&engine), Some(AssignLine::Input));
    assert_eq!(bursts(&mut engine), 0);
    assert_eq!(assigning(&engine), None);
    assert!(bursts(&mut engine) > 0);
    // Nor on the way out of a cell's page opened from it.
    set_cell(&mut engine, 0, number(3));
    click(&mut engine, Button::RightEncoder);
    turn(&mut engine, 1, 5);
    click(&mut engine, Button::RightEncoder);
    assert!(engine.clock_cells_is_open());
    assert_eq!(bursts(&mut engine), 0);
    assert!(!engine.clock_cells_is_open());
    assert_eq!(assigning(&engine), Some(AssignLine::Input));
    assert_eq!(bursts(&mut engine), 0);
    assert_eq!(assigning(&engine), None);
    assert!(bursts(&mut engine) > 0);
}

#[test]
fn a_row_of_the_routing_page_offers_the_cells_and_opens_them() {
    let mut engine = ratchet_on(InputSource::Jack(0));
    set_cell(&mut engine, 0, number(4));
    set_cell(&mut engine, 1, gate(times(1), 30));
    hold(&mut engine, Button::Up);
    turn(&mut engine, 0, 2);
    let source = |engine: &MockEngine| {
        let inputs = engine.apps().inputs_at(0).unwrap();
        let port = engine.apps().at(0).unwrap().input_ports()[CLOCK];
        inputs.source(port.kind, port.lane).unwrap()
    };
    // TR1, TR2 to TR4, CLK, RST: then G2, G1 giving no level.
    turn(&mut engine, 1, 6);
    assert_eq!(source(&engine), reads(1));
    // Past RATCHET's two ports, the first free cell.
    turn(&mut engine, 1, 3);
    assert_eq!(source(&engine), reads(2));
    turn(&mut engine, 1, 5);
    assert_eq!(source(&engine), reads(2), "the last");
    click(&mut engine, Button::RightEncoder);
    assert!(engine.clock_cells_is_open());
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(cell(2)))
    );
    click(&mut engine, Button::LeftEncoder);
    assert!(engine.routing_is_open());
    assert_eq!(
        engine.routing_page().selected(engine.apps()),
        RouteRow::Input(CLOCK)
    );
}

#[test]
fn a_source_read_by_another_opens_from_it_and_comes_back() {
    let mut engine = note_submenu();
    set_cell(&mut engine, 0, gate(reads(1), 20));
    set_cell(&mut engine, 1, gate(times(4), 20));
    turn(&mut engine, 1, 5);
    click(&mut engine, Button::RightEncoder);
    let shown = |engine: &MockEngine| engine.clock_cells_page().shown();
    let setting = |engine: &MockEngine| engine.clock_cells_page().setting(engine.apps());
    let cells = [0, 1].map(|index| Some(SharedId::Cell(cell(index))));
    assert_eq!(shown(&engine), cells[0]);
    // KIND, MODE, IN: only IN reads something.
    click(&mut engine, Button::RightEncoder);
    assert_eq!(shown(&engine), cells[0]);
    turn(&mut engine, 0, 2);
    assert_eq!(setting(&engine), Some("IN"));
    click(&mut engine, Button::RightEncoder);
    assert_eq!(shown(&engine), cells[1]);
    // IN reads the clock there: its ratio has a line of its own.
    turn(&mut engine, 0, 3);
    assert_eq!(setting(&engine), Some("RATIO"));
    turn(&mut engine, 1, 2);
    assert_eq!(engine.apps().cells().settings(cell(1)).input, times(8));
    turn(&mut engine, 0, -1);
    // The ratio found again by an encoder that passes over the clock.
    turn(&mut engine, 1, 2);
    assert_ne!(engine.apps().cells().settings(cell(1)).input, times(8));
    turn(&mut engine, 1, -2);
    assert_eq!(engine.apps().cells().settings(cell(1)).input, times(8));
    click(&mut engine, Button::RightEncoder);
    assert_eq!(shown(&engine), Some(SharedId::Clock));
    // Back, one at a time, each on the line it was left on.
    click(&mut engine, Button::LeftEncoder);
    assert_eq!((shown(&engine), setting(&engine)), (cells[1], Some("IN")));
    click(&mut engine, Button::LeftEncoder);
    assert_eq!((shown(&engine), setting(&engine)), (cells[0], Some("IN")));
    click(&mut engine, Button::LeftEncoder);
    assert!(!engine.clock_cells_is_open());
    assert_eq!(line(&engine), Some(AssignLine::Input));
}

#[test]
fn a_cells_source_is_picked_among_the_levels() {
    let mut engine = note_submenu();
    assert!(engine.select_app_at(1, AppId::Ratchet));
    set_cell(&mut engine, 0, vca(CV1, InputSource::Jack(0)));
    set_cell(&mut engine, 1, number(3));
    set_cell(&mut engine, 2, lfo(LfoShape::Sine));
    turn(&mut engine, 1, 5);
    click(&mut engine, Button::RightEncoder);
    pick(&mut engine, "SOURCE");
    let signal = |engine: &MockEngine| engine.apps().cells().settings(cell(0)).signal;
    turn(&mut engine, 1, -3);
    let mut offered = vec![signal(&engine)];
    for _ in 0..20 {
        turn(&mut engine, 1, 1);
        offered.push(signal(&engine));
    }
    offered.dedup();
    let lane = |port| InputSource::Lane { slot: 1, port };
    let jacks = [0, 1, 2, 3].map(InputSource::Jack);
    // No clock, and no number.
    let mut expected = vec![InputSource::Off];
    expected.extend(jacks);
    expected.extend([reads(0), reads(2), lane(0), lane(1), reads(3)]);
    assert_eq!(offered, expected);
    // The free one opens, as everywhere else.
    click(&mut engine, Button::RightEncoder);
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(cell(3)))
    );
    click(&mut engine, Button::LeftEncoder);
    assert_eq!(
        engine.clock_cells_page().setting(engine.apps()),
        Some("SOURCE")
    );
    // `MODE` is that of the kind shown, not the one of `ENV`, kept beside.
    set_cell(&mut engine, 0, sample(CV1, InputSource::Jack(0)));
    pick(&mut engine, "MODE");
    let mode = |engine: &MockEngine| {
        let settings = engine.apps().cells().settings(cell(0));
        let mut text = oc_core::fmt::TextBuf::<16>::new();
        settings.write(CellLine::Mode, &mut text);
        (settings.taking, settings.gated, text.as_str().to_owned())
    };
    assert_eq!(mode(&engine), (Taking::Sample, false, "SAMPLE".to_owned()));
    turn(&mut engine, 1, 1);
    assert_eq!(mode(&engine), (Taking::Track, false, "TRACK".to_owned()));
    turn(&mut engine, 1, -1);
    assert_eq!(mode(&engine).0, Taking::Sample);
    // `IN` still reads any trigger, the clock among them.
    pick(&mut engine, "IN");
    turn(&mut engine, 1, 4);
    assert_eq!(engine.apps().cells().settings(cell(0)).input, times(1));
    pick(&mut engine, "RATIO");
}

#[test]
fn two_cells_that_read_each_other_do_not_pile_up() {
    let mut engine = note_submenu();
    set_cell(&mut engine, 0, gate(reads(1), 20));
    set_cell(&mut engine, 1, gate(reads(0), 20));
    turn(&mut engine, 1, 5);
    click(&mut engine, Button::RightEncoder);
    turn(&mut engine, 0, 2);
    for _ in 0..21 {
        pick(&mut engine, "IN");
        click(&mut engine, Button::RightEncoder);
    }
    turn(&mut engine, 0, 2);
    click(&mut engine, Button::RightEncoder);
    // From G2, G1 is the one it was opened from.
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(cell(0)))
    );
    click(&mut engine, Button::LeftEncoder);
    assert!(!engine.clock_cells_is_open(), "back to the submenu at once");
}

#[test]
fn the_list_turns_the_main_value_of_every_source() {
    let mut engine = mock_engine(0);
    set_cell(&mut engine, 0, number(16));
    set_cell(&mut engine, 2, gate(InputSource::Jack(0), 50));
    hold(&mut engine, Button::Down);
    click(&mut engine, Button::RightEncoder);
    turn(&mut engine, 0, 1);
    turn(&mut engine, 1, -4);
    turn(&mut engine, 0, 1);
    turn(&mut engine, 1, 3);
    turn(&mut engine, 0, 1);
    for _ in 0..5 {
        run(&mut engine, 200);
        turn(&mut engine, 1, 1);
    }
    let cells = engine.apps().cells();
    assert_eq!(cells.settings(cell(0)).number, 12);
    assert_eq!(
        *cells.settings(cell(1)),
        CellSettings::DEFAULT,
        "a free cell has no value to turn"
    );
    assert_eq!(cells.settings(cell(2)).hold_ms, 55);
    // What a cell holds or lets through, and a click opens its settings.
    for settings in [
        sample(CV1, InputSource::Jack(0)),
        vca(CV1, InputSource::Jack(0)),
    ] {
        set_cell(&mut engine, 2, settings);
        turn(&mut engine, 1, 1);
        let turned = engine.apps().cells().settings(cell(2)).signal;
        assert_eq!(turned, InputSource::Jack(1), "{:?}", settings.kind);
    }
    click(&mut engine, Button::RightEncoder);
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(cell(2)))
    );
    click(&mut engine, Button::LeftEncoder);
    assert!(engine.clock_cells_is_open(), "the list again");
    assert_eq!(engine.clock_cells_page().shown(), None);
}

// --- Twelve cells -------------------------------------------------------

/// Whether `frame` shows `words` in the screen's font somewhere in its left
/// third, lit or dark on a lit row, nothing else over the box it takes.
fn shows_on_the_left(frame: &FrameBuffer, words: &str) -> bool {
    let width = FONT_5X8.width_of(words);
    (0..40).any(|left| {
        let mut expected = FrameBuffer::new();
        text::draw(
            &mut expected,
            words,
            Point::new(left, 0),
            TextStyle::lit(&FONT_5X8),
        );
        (0..=64 - ROW_HEIGHT).any(|top| {
            let lit = |x: i32, y: i32| frame.pixel(x, top + y) == expected.pixel(x, y);
            let dark = |x: i32, y: i32| frame.pixel(x, top + y) != expected.pixel(x, y);
            let all = |same: &dyn Fn(i32, i32) -> bool| {
                (left..left + width).all(|x| (0..ROW_HEIGHT - 1).all(|y| same(x, y)))
            };
            all(&lit) || all(&dark)
        })
    })
}

#[test]
fn the_module_has_twelve_cells_named_g1_to_g12() {
    let names: Vec<&str> = CellId::ALL.iter().map(|cell| cell.name()).collect();
    let expected: Vec<String> = (1..=12).map(|number| format!("G{number}")).collect();
    assert_eq!(names, expected);
    assert_eq!(CellId::new(12), None, "none past G12");
    assert_eq!(SharedId::COUNT, 13, "the clock, then twelve cells");
    assert_eq!(SharedId::new(12), Some(SharedId::Cell(cell(11))));
}

#[test]
fn the_twelfth_cell_moves_a_setting_and_reads_the_others() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    let volts = CellSettings {
        kind: CellKind::Volts,
        volts_mv: 1_000,
        ..CellSettings::DEFAULT
    };
    set_cell(&mut engine, 8, volts);
    // G12 lets G9 through while TR1 is high: a cell reads one before it.
    set_cell(&mut engine, 11, vca(reads(8), InputSource::Jack(0)));
    set(&mut engine, TriggerChannel::One, true);
    run(&mut engine, 3);
    assert_eq!(level(&engine, 11), 1_000, "G12 gives G9's level");
    let frequency = |engine: &mut MockEngine| {
        run(engine, 2);
        let app = engine.app::<SupersawApp>();
        i64::from(app.frequency(&engine.assigned::<SupersawApp>()))
    };
    let before = frequency(&mut engine);
    assign(&mut engine, 0, "NOTE", 11, Effect::Add);
    let after = frequency(&mut engine);
    assert!((after - 2 * before).abs() < before / 100, "an octave up");
}

#[test]
fn the_page_scrolls_to_the_twelfth_cell_and_turns_it() {
    let mut engine = mock_engine(0);
    set_cell(&mut engine, 11, number(7));
    hold(&mut engine, Button::Down);
    click(&mut engine, Button::RightEncoder);
    assert!(engine.clock_cells_is_open());
    // Back from the clock, round to the last line (journal/D-069).
    turn(&mut engine, 0, -1);
    assert_eq!(engine.clock_cells_page().line(), SharedId::Cell(cell(11)));
    turn(&mut engine, 1, 2);
    assert_eq!(engine.apps().cells().settings(cell(11)).number, 9);
    run(&mut engine, 40);
    assert!(shows_on_the_left(engine.frame(), "G12"), "its line in view");
    assert!(!shows_on_the_left(engine.frame(), "CLK"), "scrolled");
    // And on round to the clock.
    turn(&mut engine, 0, 1);
    assert_eq!(engine.clock_cells_page().line(), SharedId::Clock);
    run(&mut engine, 40);
    assert!(shows_on_the_left(engine.frame(), "CLK"));
    assert!(!shows_on_the_left(engine.frame(), "G12"));
}
