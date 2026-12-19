//! The module's cells as the applets and the panel meet them
//! (journal/D-new-shared-sources): a number set in one place for several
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
use oc_core::modulation::{Assign, AssignLine, Effect, Source};
use oc_core::platform::{Button, CvChannel, MilliVolts, TriggerChannel};
use oc_core::routing::RouteRow;
use oc_core::shared::SharedId;
use oc_core::shared::cell::{CellId, CellKind, CellSettings, LfoShape};
use oc_core::shared::clock::{ClockSettings, Ratio};
use oc_core::testing::{MockEngine, mock_engine};
use oc_core::text::fonts::FONT_5X8;
use oc_core::text::{self, TextStyle};

/// `CLOCK`, the input port of `RATCHET` whose level its port `THRU` copies
/// on the same tick, and that port.
const CLOCK: usize = 0;
const THRU: usize = 0;

fn cell(index: usize) -> CellId {
    CellId::new(index).unwrap()
}

/// The source an input port reads cell `index` by.
fn reads(index: usize) -> InputSource {
    InputSource::Global(cell(index))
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
        ..Assign::starting(Some(Source::Global(cell(index))))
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

/// Puts the instance in slot 0 in a mode that shows parameter `index`
/// (`CONTOUR`'s `COUNT` under another `MODEL`).
fn show(host: &mut AppHost, index: usize) {
    let app = host.at_mut(0).unwrap();
    for (at, spec) in app.param_specs().iter().enumerate() {
        if app.param_active(index) {
            return;
        }
        let Kind::Choice(names) = spec.kind else {
            continue;
        };
        let before = app.get(at).unwrap();
        for choice in 0..names.len() {
            let choice = ParamValue::Choice(u8::try_from(choice).unwrap());
            app.set(at, choice).unwrap();
            if app.param_active(index) {
                return;
            }
        }
        app.set(at, before).unwrap();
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
            let given = |value: i32, effect: Effect, scale_percent: i32| {
                move |host: &mut AppHost| {
                    let value = i16::try_from(value).unwrap();
                    host.set_cell(cell(0), number(value)).unwrap();
                    let assign = Assign {
                        effect,
                        scale_percent,
                        ..Assign::starting(Some(Source::Global(cell(0))))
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
            // `MUL` on a note multiplies its frequency, as from a jack.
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
                        ..Assign::starting(Some(Source::Global(cell(0))))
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
fn every_setting_that_reads_a_cell_follows_what_it_becomes() {
    let mut engine = mock_engine(0);
    for (slot, id) in [AppId::Melody, AppId::Weave].into_iter().enumerate() {
        assert!(engine.select_app_at(slot, id));
        engine.apps_mut().set_input(slot, 0, times(4)).unwrap();
        // As it comes when it is picked, before anything says what G3 is.
        assign(&mut engine, slot, "LENGTH", 2, Effect::Add);
    }
    let effect = |engine: &MockEngine, slot: usize, name: &str| {
        let host = engine.apps();
        host.assign(slot, param(host, slot, name)).unwrap().effect
    };
    set_cell(&mut engine, 2, number(12));
    assert_eq!(lengths(&mut engine), [12; 2], "set, not added to 16");
    set_cell(&mut engine, 2, lfo(LfoShape::Sine));
    for slot in 0..2 {
        assert_eq!(effect(&engine, slot, "LENGTH"), Effect::Add, "a level");
    }
    // One set by hand keeps all of it, and one that reads another cell.
    let host = engine.apps_mut();
    let length = param(host, 0, "LENGTH");
    let half = Assign {
        scale_percent: 50,
        ..host.assign(0, length).unwrap()
    };
    host.set_assign(0, length, half).unwrap();
    assign(&mut engine, 1, "LENGTH", 4, Effect::Add);
    set_cell(&mut engine, 2, number(12));
    assert_eq!(engine.apps().assign(0, length).unwrap(), half);
    assert_eq!(effect(&engine, 1, "LENGTH"), Effect::Add);

    // What a freeze holds back is a setting of the same applet.
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    hold(&mut engine, Button::RightEncoder);
    click(&mut engine, Button::RightEncoder);
    turn(&mut engine, 1, 5);
    let frozen = engine.apps().frozen();
    assert_eq!(frozen, Some(0));
    set_cell(&mut engine, 0, number(57));
    click(&mut engine, Button::RightEncoder);
    hold(&mut engine, Button::RightEncoder);
    assert_eq!(note(&engine).input, Some(Source::Global(cell(0))));
    assert_eq!(note(&engine).effect, Effect::Set);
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
    // Its submenu is a level's: every field walked is one drawn.
    let mut fields = Vec::new();
    for _ in 0..7 {
        fields.push(line(&engine).unwrap());
        turn(&mut engine, 0, 1);
    }
    assert_eq!(fields.len(), 7);
    assert!(fields.contains(&AssignLine::Shift) && fields.contains(&AssignLine::Center));
    assert_eq!(line(&engine), Some(AssignLine::Input), "round");
    // A port picked next sets, as it does from any input left as it came.
    engine.select_app_at(1, AppId::Melody);
    turn(&mut engine, 1, 5);
    let picked = engine.apps().assign(0, detune).unwrap();
    assert!(matches!(picked.input, Some(Source::Lane { .. })));
    assert_eq!(picked.effect, Effect::Set);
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
        scale_percent: 50,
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

// --- The order of a tick ------------------------------------------------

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
    let host = engine.apps_mut();
    let note = param(host, 0, "NOTE");
    host.set_assign(0, note, Assign::NONE).unwrap();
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
    let wires: Vec<_> = engine.apps().wires(1).collect();
    let wire = |index, theirs| Wire {
        other: Other::Shared(SharedId::Cell(cell(index))),
        own: End::Port(1),
        theirs: End::Setting(theirs),
    };
    assert_eq!(wires, [wire(3, "IN"), wire(5, "RESET")]);
    assert_eq!(engine.apps().wires(0).count(), 0);

    // `KEEP`: the cell can still be set. `UNPLUG`: it lets go.
    let host = engine.apps_mut();
    assert!(host.select_at(1, AppId::Supersaw));
    host.set_cell(cell(3), gate(burst, 20)).unwrap();
    assert_eq!(
        host.set_cell(cell(4), gate(burst, 20)),
        Err(Refused::NoSuch)
    );
    host.unplug(1);
    assert_eq!(host.cells().settings(cell(3)).input, InputSource::Off);
    assert_eq!(host.cells().settings(cell(5)).reset, InputSource::Off);
}

#[test]
fn a_patch_reset_frees_every_cell() {
    let mut engine = mock_engine(0);
    for index in 0..8 {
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
    let host = engine.apps_mut();
    let note = param(host, 0, "NOTE");
    host.set_assign(0, note, Assign::NONE).unwrap();
    click(&mut engine, Button::RightEncoder);
    assert_eq!(line(&engine), Some(AssignLine::Input));
    engine
}

/// Picks the setting `label` on the page of the source shown.
fn pick(engine: &mut MockEngine, label: &str) {
    for _ in 0..10 {
        if engine.shared_page().setting(engine.apps()) == Some(label) {
            return;
        }
        turn(engine, 0, 1);
    }
    panic!(
        "no {label} on the page of {:?}",
        engine.shared_page().shown()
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
    assert_eq!(note(&engine).input, Some(Source::Global(cell(0))));
    assert_eq!(note(&engine).effect, Effect::Add, "a level, as a jack");
    // Whatever field is picked.
    for picks in 0..3 {
        let before = line(&engine);
        click(&mut engine, Button::LeftEncoder);
        assert!(engine.shared_is_open());
        assert_eq!(
            engine.shared_page().shown(),
            Some(SharedId::Cell(cell(0))),
            "{picks}"
        );
        // Its settings, and none of the submenu's.
        turn(&mut engine, 0, 4);
        let assigned = note(&engine);
        let rate = engine.apps().cells().settings(cell(0)).rate_mhz;
        turn(&mut engine, 1, 2);
        assert!(engine.apps().cells().settings(cell(0)).rate_mhz > rate);
        click(&mut engine, Button::RightEncoder);
        assert!(!engine.shared_is_open() && !engine.global_is_open());
        assert_eq!(line(&engine), before, "the submenu as it was left");
        assert_eq!(note(&engine), assigned);
        turn(&mut engine, 0, 2);
    }
    // A jack has no page.
    let mut engine = note_submenu();
    turn(&mut engine, 1, 1);
    click(&mut engine, Button::LeftEncoder);
    assert!(!engine.shared_is_open());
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
    assert_eq!(note(&engine).input, Some(Source::Global(free)));
    click(&mut engine, Button::LeftEncoder);
    assert_eq!(engine.shared_page().shown(), Some(SharedId::Cell(free)));
    assert_eq!(engine.shared_page().setting(engine.apps()), Some("KIND"));
    // To the right, what gives a level: on the way to LFO, no number sets the
    // note, for a moment, to another.
    for kind in [CellKind::Volts, CellKind::Lfo] {
        turn(&mut engine, 1, 1);
        assert_eq!(engine.apps().cells().settings(free).kind, kind);
        assert_eq!(note(&engine).effect, Effect::Add);
    }
    // To the left of OFF, NUM: the note it gives, not so many more.
    turn(&mut engine, 1, -3);
    assert_eq!(engine.apps().cells().settings(free).kind, CellKind::Number);
    assert_eq!(note(&engine).effect, Effect::Set);
    turn(&mut engine, 1, 3);
    assert_eq!(engine.apps().cells().settings(free).kind, CellKind::Lfo);
    assert_eq!(note(&engine).effect, Effect::Add);
    click(&mut engine, Button::RightEncoder);
    assert_eq!(line(&engine), Some(AssignLine::Input));
    assert_eq!(note(&engine).input, Some(Source::Global(free)));

    // An effect neither sort of source starts with stays, whatever the cell
    // becomes.
    for _ in 0..8 {
        if line(&engine) != Some(AssignLine::Effect) {
            turn(&mut engine, 0, 1);
        }
    }
    assert_eq!(line(&engine), Some(AssignLine::Effect));
    turn(&mut engine, 1, 1);
    assert_eq!(note(&engine).effect, Effect::Mul);
    set_cell(&mut engine, 2, number(1));
    run(&mut engine, 5);
    assert_eq!(note(&engine).effect, Effect::Mul);
}

#[test]
fn the_submenu_of_a_number_has_three_fields() {
    let mut engine = note_submenu();
    set_cell(&mut engine, 0, number(60));
    turn(&mut engine, 1, 5);
    let mut fields = Vec::new();
    for _ in 0..4 {
        fields.push(line(&engine).unwrap());
        turn(&mut engine, 0, 1);
    }
    let round = [
        AssignLine::Input,
        AssignLine::Scale,
        AssignLine::Effect,
        AssignLine::Input,
    ];
    assert_eq!(fields, round);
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
        Some(Source::Global(cell(1)))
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
    // COUNT, its first setting.
    click(&mut engine, Button::RightEncoder);
    assert_eq!(
        engine.app::<RatchetApp>().assigning(),
        Some(AssignLine::Input)
    );
    assert_eq!(bursts(&mut engine), 0);
    assert!(!engine.shared_is_open());
    set_cell(&mut engine, 0, number(3));
    turn(&mut engine, 1, 5);
    assert_eq!(bursts(&mut engine), 0);
    assert!(engine.shared_is_open());
    click(&mut engine, Button::RightEncoder);
    click(&mut engine, Button::RightEncoder);
    assert_eq!(engine.app::<RatchetApp>().assigning(), None);
    assert!(bursts(&mut engine) > 0);
}

#[test]
fn a_freeze_opens_no_cell() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    set_cell(&mut engine, 0, lfo(LfoShape::Sine));
    assign(&mut engine, 0, "NOTE", 0, Effect::Add);
    hold(&mut engine, Button::RightEncoder);
    assert_eq!(engine.apps().frozen(), Some(0));
    click(&mut engine, Button::RightEncoder);
    click(&mut engine, Button::LeftEncoder);
    run(&mut engine, 50);
    assert!(!engine.shared_is_open());
    assert_eq!(engine.apps().frozen(), Some(0));
    // Published, the gesture is back, and the one made meanwhile forgotten.
    click(&mut engine, Button::RightEncoder);
    hold(&mut engine, Button::RightEncoder);
    assert_eq!(engine.apps().frozen(), None);
    assert!(!engine.shared_is_open());
    click(&mut engine, Button::RightEncoder);
    click(&mut engine, Button::LeftEncoder);
    assert!(engine.shared_is_open());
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
    click(&mut engine, Button::LeftEncoder);
    assert!(engine.shared_is_open());
    assert_eq!(engine.shared_page().shown(), Some(SharedId::Cell(cell(2))));
    click(&mut engine, Button::RightEncoder);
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
    click(&mut engine, Button::LeftEncoder);
    let shown = |engine: &MockEngine| engine.shared_page().shown();
    let setting = |engine: &MockEngine| engine.shared_page().setting(engine.apps());
    let cells = [0, 1].map(|index| Some(SharedId::Cell(cell(index))));
    assert_eq!(shown(&engine), cells[0]);
    // KIND, MODE, IN: only IN reads something.
    click(&mut engine, Button::LeftEncoder);
    assert_eq!(shown(&engine), cells[0]);
    turn(&mut engine, 0, 2);
    assert_eq!(setting(&engine), Some("IN"));
    click(&mut engine, Button::LeftEncoder);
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
    click(&mut engine, Button::LeftEncoder);
    assert_eq!(shown(&engine), Some(SharedId::Clock));
    // Back, one at a time, each on the line it was left on.
    click(&mut engine, Button::RightEncoder);
    assert_eq!((shown(&engine), setting(&engine)), (cells[1], Some("IN")));
    click(&mut engine, Button::RightEncoder);
    assert_eq!((shown(&engine), setting(&engine)), (cells[0], Some("IN")));
    click(&mut engine, Button::RightEncoder);
    assert!(!engine.shared_is_open());
    assert_eq!(line(&engine), Some(AssignLine::Input));
}

#[test]
fn two_cells_that_read_each_other_do_not_pile_up() {
    let mut engine = note_submenu();
    set_cell(&mut engine, 0, gate(reads(1), 20));
    set_cell(&mut engine, 1, gate(reads(0), 20));
    turn(&mut engine, 1, 5);
    click(&mut engine, Button::LeftEncoder);
    turn(&mut engine, 0, 2);
    for _ in 0..21 {
        pick(&mut engine, "IN");
        click(&mut engine, Button::LeftEncoder);
    }
    turn(&mut engine, 0, 2);
    click(&mut engine, Button::LeftEncoder);
    // From G2, G1 is the one it was opened from.
    assert_eq!(engine.shared_page().shown(), Some(SharedId::Cell(cell(0))));
    click(&mut engine, Button::RightEncoder);
    assert!(!engine.shared_is_open(), "back to the submenu at once");
}

#[test]
fn the_list_turns_the_main_value_of_every_source() {
    let mut engine = mock_engine(0);
    set_cell(&mut engine, 0, number(16));
    set_cell(&mut engine, 2, gate(InputSource::Jack(0), 50));
    hold(&mut engine, Button::Down);
    turn(&mut engine, 0, 2);
    click(&mut engine, Button::LeftEncoder);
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
    click(&mut engine, Button::LeftEncoder);
    assert_eq!(engine.shared_page().shown(), Some(SharedId::Cell(cell(2))));
    click(&mut engine, Button::RightEncoder);
    assert!(engine.shared_is_open(), "the list again");
    assert_eq!(engine.shared_page().shown(), None);
}

#[test]
fn a_cell_is_offered_to_no_jack_by_default() {
    // The assignments an applet starts with, and its input ports, read jacks:
    // a patch made before the cells plays the same.
    for id in AppId::ALL {
        let mut host = AppHost::new();
        host.select_at(0, id);
        let app = host.at(0).unwrap();
        for index in 0..app.param_specs().len() {
            let input = host.assign(0, index).and_then(|assign| assign.input);
            assert!(!matches!(input, Some(Source::Global(_))), "{id:?}");
        }
        let one = Some(Source::Jack(CvChannel::One));
        if id == AppId::Supersaw {
            assert_eq!(host.assign(0, 0).unwrap().input, one);
        }
    }
}
