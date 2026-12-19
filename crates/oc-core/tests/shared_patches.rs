//! Whole patches made of the shared sources and a voice, as `TESTING.md`'s
//! 9.3v has them played on the module (journal/D-new-shared-sources): what
//! the applet hears, where `shared_cells.rs` checks what the cells give.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::param::ParamValue;
use oc_core::apps::{AppId, InputSource};
use oc_core::modulation::{Assign, Source};
use oc_core::platform::{CvChannel, TriggerChannel};
use oc_core::settings::Settings;
use oc_core::shared::cell::{CellId, CellKind, CellSettings};
use oc_core::shared::clock::Ratio;
use oc_core::testing::{MockEngine, mock_engine};

/// `ACIDITY`'s observables these patches listen to.
const FREQ: usize = 0;
const CUTOFF_NOW: usize = 1;
const GATE_NOW: usize = 2;

/// `ACIDITY`'s input `GATE`.
const GATE: usize = 0;

fn tick(engine: &mut MockEngine) {
    engine.clock().advance(1_000);
    engine.tick();
}

fn observed(engine: &MockEngine, index: usize) -> i32 {
    match engine.apps().observe(0, index).unwrap() {
        ParamValue::Number(value) => value,
        ParamValue::Toggle(on) => i32::from(on),
        ParamValue::Choice(choice) => panic!("no choice among them: {choice}"),
    }
}

/// `ACIDITY` in the first slot, its `GATE` on `gate`, `cells` set in order,
/// the last one added to its setting `moved`, if any.
fn acidity(gate: InputSource, cells: &[CellSettings], moved: Option<&str>) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    let host = engine.apps_mut();
    for (cell, settings) in CellId::ALL.into_iter().zip(cells) {
        host.set_cell(cell, *settings).unwrap();
    }
    host.set_input(0, GATE, gate).unwrap();
    let specs = host.at(0).unwrap().param_specs();
    let note = specs.iter().position(|spec| spec.name == "NOTE").unwrap();
    host.set_assign(0, note, Assign::NONE).unwrap();
    if let Some(name) = moved {
        let at = specs.iter().position(|spec| spec.name == name).unwrap();
        let last = CellId::ALL[cells.len() - 1];
        let assign = Assign::starting(Some(Source::Global(last)));
        host.set_assign(0, at, assign).unwrap();
    }
    engine
}

/// An envelope from `input`, up for `hold_ms`, with no slope.
fn gate_of(input: InputSource, hold_ms: u16) -> CellSettings {
    CellSettings {
        kind: CellKind::Env,
        input,
        attack_ms: 0,
        hold_ms,
        decay_ms: 0,
        ..CellSettings::DEFAULT
    }
}

#[test]
fn a_hold_is_the_length_of_every_note() {
    let sixteenths = InputSource::Clock(Ratio::times(4).unwrap());
    let first = InputSource::Global(CellId::ALL[0]);
    for hold_ms in [20, 60, 100] {
        let mut engine = acidity(first, &[gate_of(sixteenths, hold_ms)], None);
        let mut notes = Vec::new();
        let mut held = 0;
        for _ in 0..4_000 {
            tick(&mut engine);
            if observed(&engine, GATE_NOW) == 1 {
                held += 1;
            } else if held > 0 {
                notes.push(std::mem::take(&mut held));
            }
        }
        // 125 ms a sixteenth at 120 BPM.
        assert!((31..=32).contains(&notes.len()), "{notes:?}");
        for note in notes {
            assert!(i32::abs_diff(note, hold_ms.into()) <= 1, "{note}");
        }
    }
}

#[test]
fn a_held_cv_moves_the_note_on_its_trigger_only() {
    let held = CellSettings {
        kind: CellKind::Sample,
        signal: InputSource::Jack(0),
        input: InputSource::Jack(1),
        ..CellSettings::DEFAULT
    };
    let mut engine = acidity(InputSource::Jack(1), &[held], Some("NOTE"));
    let delay = 5;
    engine.apply_settings(Settings {
        trigger_delay_micros: delay * 1_000,
        ..Settings::DEFAULT
    });
    let mut heard = Vec::new();
    for ms in 0..2_000 {
        // A volt up in two seconds, taken every 500 ms.
        engine.parts_mut().0.patch(CvChannel::One, ms / 2);
        engine
            .parts_mut()
            .2
            .set(TriggerChannel::Two, ms % 500 > 400);
        tick(&mut engine);
        heard.push((ms, observed(&engine, FREQ)));
    }
    heard.dedup_by_key(|(_, frequency)| *frequency);
    let moved: Vec<_> = heard.iter().skip(1).map(|(ms, _)| ms % 500).collect();
    assert_eq!(moved.len(), 4, "{heard:?}");
    // On the trigger, the delay over, and nowhere else.
    for ms in moved {
        assert_eq!(ms, 401 + i32::from(delay), "{heard:?}");
    }
    assert!(heard.windows(2).all(|pair| pair[0].1 < pair[1].1));
}

#[test]
fn a_cv_opened_by_an_envelope_moves_the_cutoff_while_it_lasts() {
    let opened = CellSettings {
        kind: CellKind::Vca,
        signal: InputSource::Jack(0),
        input: InputSource::Global(CellId::ALL[0]),
        ..CellSettings::DEFAULT
    };
    let envelope = CellSettings {
        decay_ms: 100,
        ..gate_of(InputSource::Jack(1), 50)
    };
    let mut engine = acidity(InputSource::Off, &[envelope, opened], Some("CUTOFF"));
    for _ in 0..50 {
        tick(&mut engine);
    }
    let rest = observed(&engine, CUTOFF_NOW);
    let mut moved = 0;
    for ms in 0..2_000_i32 {
        // Between 1 and 2 V all along.
        let cv = 1_000 + (ms % 100) * 10;
        engine.parts_mut().0.patch(CvChannel::One, cv);
        engine.parts_mut().2.set(TriggerChannel::Two, ms % 500 < 5);
        tick(&mut engine);
        let now = observed(&engine, CUTOFF_NOW);
        if ms % 500 < 50 {
            assert!(now > rest * 3 / 2, "{ms} ms: {now}, at rest {rest}");
        } else if ms % 500 > 160 {
            assert_eq!(now, rest, "{ms} ms");
        }
        moved += i32::from(now != rest);
    }
    assert!((4 * 50..=4 * 160).contains(&moved), "{moved}");
}
