//! The `ACIDITY` applet in the engine (journal/D-051): its ports, its notes
//! struck by `TR1`, and `MELODY` playing it without a cable, its `LEGATO`
//! sliding as the TB-303's held gate does.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::acidity::dsp::Acidity;
use oc_core::apps::acidity::{AcidityApp, Setting};
use oc_core::apps::melody::{MelodyApp, Setting as MelodySetting};
use oc_core::apps::param::ParamValue;
use oc_core::apps::{AppId, InputSource, PortSignal};
use oc_core::modulation::{Assign, Source};
use oc_core::platform::TriggerChannel;
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond, `TR1` and `TR2` as given.
fn tick(engine: &mut MockEngine, gate: bool, accent: bool) {
    engine.parts_mut().2.set(TriggerChannel::One, gate);
    engine.parts_mut().2.set(TriggerChannel::Two, accent);
    engine.clock().advance(1_000);
    engine.tick();
}

/// What `ACIDITY` publishes now.
fn acidity(engine: &MockEngine) -> Acidity {
    *engine
        .patch()
        .parts()
        .iter()
        .find_map(|part| part.params.as_acidity())
        .expect("ACIDITY publishes its voice")
}

#[test]
fn it_is_a_sound_applet_with_a_sound_a_level_and_four_trigger_inputs() {
    assert_eq!(AppId::Acidity.index(), 8, "persisted: never moves");
    assert_eq!(AppId::Acidity.name(), "ACIDITY");
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    let app = engine.apps().at(0).unwrap();
    let ports: Vec<_> = app
        .output_ports()
        .iter()
        .map(|port| (port.name, port.signal))
        .collect();
    assert_eq!(ports, [("OUT", PortSignal::Audio), ("ENV", PortSignal::Cv)]);
    let inputs: Vec<_> = app.input_ports().iter().map(|port| port.name).collect();
    assert_eq!(inputs, ["GATE", "STRIKE", "ACC", "SLIDE"]);
}

/// `ACIDITY` alone, its input port `port` routed to `source`.
fn acidity_with_input(port: usize, source: InputSource) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    engine.apps_mut().set_input(0, port, source).unwrap();
    engine
}

#[test]
fn gate_off_leaves_the_vca_open_and_strikes_nothing() {
    let mut engine = acidity_with_input(0, InputSource::Off);
    for _ in 0..5 {
        tick(&mut engine, false, false);
        tick(&mut engine, true, false);
    }
    let note = acidity(&engine).note;
    assert!(note.gate, "OPEN: the gate rests high");
    assert_eq!(note.strike, 0, "STRIKE follows GATE, which reads nothing");
}

/// Whether `ACIDITY`'s `VCA DECAY` acts, as the probe reads it.
fn vca_decay_active(engine: &MockEngine) -> bool {
    engine
        .apps()
        .at(0)
        .unwrap()
        .param_active(Setting::VcaDecay as usize)
}

#[test]
fn with_nothing_to_strike_the_vca_is_held_open_and_vca_decay_inactive() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    tick(&mut engine, false, false);
    assert!(vca_decay_active(&engine) && !acidity(&engine).vca_open);
    // `GATE` at `OPEN`, `STRIKE` at `=GATE`: nothing can strike.
    engine.apps_mut().set_input(0, 0, InputSource::Off).unwrap();
    tick(&mut engine, false, false);
    assert!(!vca_decay_active(&engine) && acidity(&engine).vca_open);
    // Its value stays, and the probe still sets it.
    let app = engine.apps_mut().at_mut(0).unwrap();
    assert_eq!(
        app.set(Setting::VcaDecay as usize, ParamValue::Number(500)),
        Ok(ParamValue::Number(500))
    );
    tick(&mut engine, false, false);
    assert_eq!(acidity(&engine).vca_decay_ms, 500);
    // A strike of its own, or a gate again: `VCA DECAY` acts.
    engine
        .apps_mut()
        .set_input(0, 1, InputSource::Jack(0))
        .unwrap();
    tick(&mut engine, false, false);
    assert!(vca_decay_active(&engine) && !acidity(&engine).vca_open);
    engine.apps_mut().set_input(0, 1, InputSource::Off).unwrap();
    engine
        .apps_mut()
        .set_input(0, 0, InputSource::Jack(0))
        .unwrap();
    tick(&mut engine, false, false);
    assert!(vca_decay_active(&engine) && !acidity(&engine).vca_open);
}

#[test]
fn a_strike_on_its_own_jack_plucks_an_open_gate() {
    let mut engine = acidity_with_input(0, InputSource::Off);
    engine
        .apps_mut()
        .set_input(0, 1, InputSource::Jack(0))
        .unwrap();
    for _ in 0..3 {
        tick(&mut engine, true, false);
        tick(&mut engine, false, false);
    }
    let note = acidity(&engine).note;
    assert!(note.gate);
    assert_eq!(note.strike, 3, "one strike a rising TR1");
}

#[test]
fn tr1_strikes_and_tr2_accents_through_the_engine() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    tick(&mut engine, false, false);
    assert_eq!(acidity(&engine).note.strike, 0);
    tick(&mut engine, true, true);
    let note = acidity(&engine).note;
    assert!(note.gate && note.accented && note.strike == 1);
    for _ in 0..10 {
        tick(&mut engine, true, false);
    }
    tick(&mut engine, false, false);
    tick(&mut engine, true, false);
    let note = acidity(&engine).note;
    assert!(note.gate && !note.accented && note.strike == 2);
}

#[test]
fn the_voice_sounds_on_a_and_its_envelope_on_b() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    tick(&mut engine, true, false);
    let mut player = oc_core::playback::Player::new(47_619);
    let samples: Vec<_> = (0..2_000).map(|_| player.play(engine.patch())).collect();
    assert!(samples.iter().any(|lanes| lanes[0].abs() > 100), "a sound");
    assert!(samples.iter().any(|lanes| lanes[1] > 3_000), "an envelope");
    assert!(samples.iter().all(|lanes| lanes[2] == 0 && lanes[3] == 0));
}

#[test]
fn env_is_read_by_another_instance_as_its_jack_carries_it() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    assert!(engine.select_app_at(1, AppId::Entropic));
    let offered: Vec<_> = engine.apps().bus(Some(1)).sources().collect();
    assert_eq!(
        offered,
        [Source::Lane { slot: 0, port: 1 }],
        "ENV, never OUT"
    );
    let mut player = oc_core::playback::Player::new(48_000);
    let (mut highest, mut lowest) = (0, i32::MAX);
    // Two notes, the second accented: each a gate of 50 ms every 400 ms.
    for ms in 0..800 {
        let at = ms % 400;
        tick(&mut engine, at < 50, ms >= 400 && at < 50);
        let jack = (0..48)
            .map(|_| player.play(engine.patch())[1])
            .last()
            .unwrap();
        let read = engine.apps().bus(Some(1)).level(0, 1);
        // Past the 3 ms attack, whose steps are a volt each: the same
        // envelope at the tick rate.
        if at > 5 {
            assert!((read - jack).abs() <= 60, "{ms} ms: {read} for {jack} mV");
        }
        highest = highest.max(read);
        lowest = if at == 399 { lowest.min(read) } else { lowest };
    }
    assert!(highest > 4_000, "the accent's peak: {highest}");
    assert!(lowest < 1_500, "it falls between notes: {lowest}");
}

#[test]
fn env_is_published_when_routed_nowhere() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Acidity);
    engine.apps_mut().set_route(0, 1, None).unwrap();
    let mut highest = 0;
    for _ in 0..10 {
        tick(&mut engine, true, false);
        highest = highest.max(engine.apps().bus(Some(1)).level(0, 1));
    }
    assert!(highest > 3_500, "{highest}");
}

/// `MELODY` in the first slot, all its steps tied (`LEGATO` 100 %), its
/// clock on `TR1`; `ACIDITY` in the second, its gate on `MELODY`'s `GATE` and
/// its note on `MELODY`'s `NOTE`, its outputs on C and D.
fn melody_plays_acidity() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Melody);
    let legato = MelodySetting::ALL
        .iter()
        .position(|&setting| setting == MelodySetting::Legato)
        .unwrap();
    engine
        .apps_mut()
        .at_mut(0)
        .unwrap()
        .set(legato, ParamValue::Number(100))
        .unwrap();
    // MELODY takes A to D; free C and D for ACIDITY.
    engine.apps_mut().set_route(0, 2, None).unwrap();
    engine.apps_mut().set_route(0, 3, None).unwrap();
    assert!(engine.select_app_at(1, AppId::Acidity));
    // GATE is MELODY's fourth port.
    engine
        .apps_mut()
        .set_input(1, 0, InputSource::lane(0, 3).unwrap())
        .unwrap();
    let note = Assign {
        input: Some(Source::Lane { slot: 0, port: 0 }),
        ..Assign::NONE
    };
    engine
        .apps_mut()
        .set_assign(1, Setting::Note as usize, note)
        .unwrap();
    tick(&mut engine, false, false);
    engine
}

#[test]
fn melody_strikes_acid_and_its_tied_steps_slide() {
    let mut engine = melody_plays_acidity();
    let mut strikes = Vec::new();
    let mut glided = false;
    for _ in 0..8 {
        for ms in 0..50 {
            tick(&mut engine, ms < 5, false);
            glided |= acidity(&engine).note.glide;
        }
        strikes.push(acidity(&engine).note.strike);
    }
    assert!(strikes[0] >= 1, "MELODY's gate struck notes: {strikes:?}");
    // STRIKE follows GATE to MELODY's gate, not TR1's clock: tied steps are
    // struck once.
    assert_eq!(strikes[7], strikes[0], "{strikes:?}");
    assert!(glided, "a tied step slides to its note");
    let app = engine.app::<AcidityApp>();
    let note = engine.app::<MelodyApp>().outputs()[0];
    assert_eq!(
        app.frequency(&engine.assigned::<AcidityApp>()),
        oc_core::apps::common::note::frequency_from(
            u8::try_from(app.value(Setting::Note)).unwrap(),
            note,
            oc_core::modulation::Effect::Set
        ),
        "MELODY's pitch, a tick late"
    );
}
