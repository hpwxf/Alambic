//! Integration tests for the `CONTOUR` applet (journal/D-066) driven through
//! `Engine::tick`, including internal routing (D-048), cascading `EOC -> GATE`,
//! clock-synced `TRIG` spans, two-quadrant `MOD` CV modulation, and the probe
//! parameter / observable model.

use oc_core::apps::contour::{ContourApp, Model, Phase, Setting};
use oc_core::apps::param::ParamValue;
use oc_core::apps::supersaw::{Setting as SawSetting, SupersawApp};
use oc_core::apps::{AppId, InputSource};
use oc_core::modulation::{Assign, Effect, Source};
use oc_core::platform::{Button, CvChannel, TriggerChannel};
use oc_core::testing::{MockEngine, mock_engine};

fn tick(engine: &mut MockEngine) {
    engine.clock().advance(1_000);
    engine.tick();
}

fn run_ms(engine: &mut MockEngine, ms: usize) {
    for _ in 0..ms {
        tick(engine);
    }
}

fn contour_engine() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Contour);
    tick(&mut engine);
    engine
}

#[test]
fn env_inv_mod_and_eoc_outputs_and_two_quadrant_vca() {
    let mut engine = contour_engine();
    // Route `IN` (input port index 2) to CV1 so MOD scales CV1 in two quadrants.
    engine
        .apps_mut()
        .set_input(0, 2, InputSource::Jack(0))
        .unwrap();
    // Linear ADSR: fast 1 ms attack, 1 ms decay, 50 % sustain, 10 ms release.
    {
        let app = engine.apps_mut().at_mut(0).unwrap();
        app.set(Setting::Attack as usize, ParamValue::Number(0))
            .unwrap();
        app.set(Setting::Decay as usize, ParamValue::Number(0))
            .unwrap();
        app.set(Setting::Sustain as usize, ParamValue::Number(500))
            .unwrap();
        app.set(Setting::Release as usize, ParamValue::Number(330))
            .unwrap();
        app.set(Setting::Shape as usize, ParamValue::Number(0))
            .unwrap();
    }

    // Patch +4.0 V on CV1, raise TR1 gate.
    {
        let (analog_in, _, triggers, _, _) = engine.parts_mut();
        analog_in.patch(CvChannel::One, 4_000);
        triggers.set(TriggerChannel::One, true);
    }
    run_ms(&mut engine, 10);

    let out = engine.app::<ContourApp>().outputs();
    assert_eq!(out.env_mv, 2_500);
    assert_eq!(out.inv_mv, 2_500);
    assert!(
        (out.mod_mv - 2_000).abs() <= 15,
        "4 V * 50 % = +2 V (12-bit quantised), got {}",
        out.mod_mv
    );
    assert_eq!(out.eoc_mv, 0);

    // Negative CV1 (-2.0 V) preserves sign in two quadrants.
    {
        let (analog_in, ..) = engine.parts_mut();
        analog_in.patch(CvChannel::One, -2_000);
    }
    tick(&mut engine);
    let out = engine.app::<ContourApp>().outputs();
    assert!(
        (out.mod_mv - (-1_000)).abs() <= 15,
        "expected ~-1000 mV (12-bit quantised), got {}",
        out.mod_mv
    );

    // Drop gate, wait for release to finish and verify EOC fires.
    {
        let (_, _, triggers, _, _) = engine.parts_mut();
        triggers.set(TriggerChannel::One, false);
    }
    let mut saw_eoc = false;
    for _ in 0..25 {
        tick(&mut engine);
        if engine.app::<ContourApp>().outputs().eoc_mv == 5_000 {
            saw_eoc = true;
        }
    }
    assert!(saw_eoc, "EOC must fire when release completes");
    assert_eq!(engine.app::<ContourApp>().phase(), Phase::Idle);
}

#[test]
fn internal_routing_drives_supersaw_level_as_internal_vca() {
    let mut engine = contour_engine();
    assert!(engine.select_app_at(1, AppId::Supersaw));

    // All four CONTOUR ports are offered on the internal bus.
    let offered: Vec<_> = engine.apps().bus().sources().collect();
    for port in 0..4 {
        assert!(
            offered.contains(&Source::Lane { slot: 0, port }),
            "port {port} must be offered on the internal bus"
        );
    }

    // Fast ADSR with 100 % sustain in slot 0.
    {
        let app = engine.apps_mut().at_mut(0).unwrap();
        app.set(Setting::Attack as usize, ParamValue::Number(0))
            .unwrap();
        app.set(Setting::Decay as usize, ParamValue::Number(0))
            .unwrap();
        app.set(Setting::Sustain as usize, ParamValue::Number(1_000))
            .unwrap();
        app.set(Setting::Release as usize, ParamValue::Number(0))
            .unwrap();
    }

    // Assign slot 1's SUPERSAW `LEVEL` to read `1:ENV` (slot 0, port 0) with SET.
    let level_index = SawSetting::Level as usize;
    let assign = Assign {
        input: Some(Source::Lane { slot: 0, port: 0 }),
        effect: Effect::Set,
        ..Assign::NONE
    };
    engine
        .apps_mut()
        .set_assign(1, level_index, assign)
        .unwrap();

    // At rest, CONTOUR:ENV is 0 V so SUPERSAW plays at 0 mV.
    run_ms(&mut engine, 5);
    let saw_assigned = engine.assigned::<SupersawApp>();
    assert_eq!(engine.app::<SupersawApp>().played_level(&saw_assigned), 0);

    // Raise TR1: CONTOUR:ENV rises to 5.0 V, sweeping SUPERSAW's LEVEL to 3.0 V.
    {
        let (_, _, triggers, _, _) = engine.parts_mut();
        triggers.set(TriggerChannel::One, true);
    }
    run_ms(&mut engine, 5);
    let saw_assigned = engine.assigned::<SupersawApp>();
    assert_eq!(
        engine.app::<SupersawApp>().played_level(&saw_assigned),
        3_000
    );
}

#[test]
fn chaining_two_contours_via_eoc_to_gate_works_without_cables() {
    let mut engine = contour_engine();
    assert!(engine.select_app_at(1, AppId::Contour));

    // Slot 0: fast AD (1 ms attack, 10 ms decay) in TRIG mode.
    {
        let app0 = engine.apps_mut().at_mut(0).unwrap();
        app0.set(Setting::Model as usize, ParamValue::Choice(1))
            .unwrap(); // AD
        app0.set(Setting::Attack as usize, ParamValue::Number(0))
            .unwrap();
        app0.set(Setting::Decay as usize, ParamValue::Number(330))
            .unwrap();
        app0.set(Setting::Mode as usize, ParamValue::Choice(1))
            .unwrap(); // SPAN
        app0.set(Setting::Span as usize, ParamValue::Number(0))
            .unwrap();
    }
    // Slot 1: AD triggered by slot 0's `EOC` (port 3).
    {
        let app1 = engine.apps_mut().at_mut(1).unwrap();
        app1.set(Setting::Model as usize, ParamValue::Choice(1))
            .unwrap(); // AD
        app1.set(Setting::Attack as usize, ParamValue::Number(0))
            .unwrap();
        app1.set(Setting::Decay as usize, ParamValue::Number(600))
            .unwrap();
        app1.set(Setting::Mode as usize, ParamValue::Choice(1))
            .unwrap(); // SPAN
        app1.set(Setting::Span as usize, ParamValue::Number(0))
            .unwrap();
    }
    // Input port 0 is `GATE`.
    engine
        .apps_mut()
        .set_input(1, 0, InputSource::Lane { slot: 0, port: 3 })
        .unwrap();

    // Pulse TR1 for 1 ms to fire slot 0.
    {
        let (_, _, triggers, _, _) = engine.parts_mut();
        triggers.set(TriggerChannel::One, true);
    }
    tick(&mut engine);
    {
        let (_, _, triggers, _, _) = engine.parts_mut();
        triggers.set(TriggerChannel::One, false);
    }

    // While slot 0 is running, slot 1 stays idle (PHASE observable = 0 -> IDLE).
    run_ms(&mut engine, 4);
    assert_eq!(engine.apps().observe(1, 2), Some(ParamValue::Choice(0)));

    // Once slot 0 finishes and emits EOC, slot 1 fires automatically.
    let mut slot1_peaked = false;
    for _ in 0..30 {
        tick(&mut engine);
        if let Some(ParamValue::Number(mv)) = engine.apps().observe(1, 0)
            && mv >= 4_500
        {
            slot1_peaked = true;
        }
    }
    assert!(slot1_peaked, "slot 1 must fire from slot 0's EOC");
}

#[test]
fn a_contour_gated_by_its_own_eoc_starts_again_at_each_end() {
    let mut engine = contour_engine();
    {
        let app = engine.apps_mut().at_mut(0).unwrap();
        for (setting, value) in [
            (Setting::Model, ParamValue::Choice(1)), // AD
            (Setting::Mode, ParamValue::Choice(1)),  // SPAN
            (Setting::Span, ParamValue::Number(0)),
            (Setting::Attack, ParamValue::Number(0)),
            (Setting::Decay, ParamValue::Number(600)),
        ] {
            app.set(setting as usize, value).unwrap();
        }
    }
    let ends = |engine: &mut MockEngine, millis: usize| {
        let mut high = false;
        let mut count = 0;
        for _ in 0..millis {
            tick(engine);
            let now = engine.apps().bus().level(0, 3) > 0;
            count += usize::from(now && !high);
            high = now;
        }
        count
    };
    // Fired once from TR1, it plays once.
    engine.parts_mut().2.set(TriggerChannel::One, true);
    tick(&mut engine);
    engine.parts_mut().2.set(TriggerChannel::One, false);
    assert_eq!(ends(&mut engine, 1_000), 1);
    // Plugged into its own EOC while it plays, it goes on by itself.
    engine.parts_mut().2.set(TriggerChannel::One, true);
    tick(&mut engine);
    engine.parts_mut().2.set(TriggerChannel::One, false);
    engine
        .apps_mut()
        .set_input(0, 0, InputSource::Lane { slot: 0, port: 3 })
        .unwrap();
    assert!(ends(&mut engine, 1_000) > 5, "a cycle after the other");
}

#[test]
fn clock_port_overrides_gate_for_synced_span() {
    let mut engine = contour_engine();
    // Route `CLOCK` (input port index 1) to TR2.
    engine
        .apps_mut()
        .set_input(0, 1, InputSource::Jack(1))
        .unwrap();
    {
        let app = engine.apps_mut().at_mut(0).unwrap();
        app.set(Setting::Mode as usize, ParamValue::Choice(2))
            .unwrap(); // SYNC
        app.set(Setting::Division as usize, ParamValue::Choice(7))
            .unwrap(); // /1 = full clock period
        app.set(Setting::Attack as usize, ParamValue::Number(0))
            .unwrap();
        app.set(Setting::Decay as usize, ParamValue::Number(0))
            .unwrap();
        app.set(Setting::Sustain as usize, ParamValue::Number(1_000))
            .unwrap();
        app.set(Setting::Release as usize, ParamValue::Number(0))
            .unwrap();
    }

    // Feed 80 ms clock on TR2 without touching TR1 until tick 165.
    for ms in 0..170 {
        {
            let (_, _, triggers, _, _) = engine.parts_mut();
            triggers.set(TriggerChannel::Two, ms % 80 == 0);
            triggers.set(TriggerChannel::One, ms == 165);
        }
        tick(&mut engine);
    }
    assert_eq!(
        engine.app::<ContourApp>().tempo().period_micros(),
        Some(80_000)
    );
    // 50 ms after the trigger on TR1, the 80 ms synced SPAN is still holding sustain.
    run_ms(&mut engine, 50);
    assert_eq!(engine.app::<ContourApp>().phase(), Phase::Sustain);
    // 40 ms later (90 ms after trigger), it has finished releasing.
    run_ms(&mut engine, 40);
    assert_eq!(engine.app::<ContourApp>().phase(), Phase::Idle);
}

#[test]
fn all_nine_models_render_distinct_silhouettes_and_expose_observables() {
    let mut engine = contour_engine();
    let mut shapes = Vec::new();
    for (index, model) in Model::ALL.iter().enumerate() {
        {
            let app = engine.apps_mut().at_mut(0).unwrap();
            app.set(
                Setting::Model as usize,
                ParamValue::Choice(u8::try_from(index).unwrap()),
            )
            .unwrap();
        }
        run_ms(&mut engine, 25);
        assert_eq!(engine.app::<ContourApp>().model(), *model);
        assert!(engine.apps().observe(0, 0).is_some());
        assert!(engine.apps().observe(0, 1).is_some());
        assert!(engine.apps().observe(0, 2).is_some());
        shapes.push(engine.app::<ContourApp>().silhouette().heights);
    }
    // The curve itself, not the `MODEL` row's text, tells every model from
    // every other.
    for (i, shape) in shapes.iter().enumerate() {
        for (j, other) in shapes.iter().enumerate().skip(i + 1) {
            assert_ne!(
                shape,
                other,
                "{:?} and {:?} draw the same silhouette",
                Model::ALL[i],
                Model::ALL[j]
            );
        }
    }
}

/// `ENV` once `LEVEL` is assigned (`SET`) to `jack` at +2 V, `IN` left at
/// its starting `OFF`, the gate held on a default `ADSR`.
fn level_assigned_to(jack: CvChannel) -> i32 {
    let mut engine = contour_engine();
    let assign = Assign {
        input: Some(Source::Jack(jack)),
        effect: Effect::Set,
        ..Assign::NONE
    };
    engine
        .apps_mut()
        .set_assign(0, Setting::Level as usize, assign)
        .expect("LEVEL takes a CV input and the pool has room");
    {
        let (analog_in, _, triggers, _, _) = engine.parts_mut();
        analog_in.patch(jack, 2_000);
        triggers.set(TriggerChannel::One, true);
    }
    run_ms(&mut engine, 50);
    engine.app::<ContourApp>().outputs().env_mv
}

#[test]
fn an_assignment_reads_its_jack_whatever_the_in_port_is_routed_to() {
    // An assignment names the jack it reads, not the applet's input map
    // (journal/D-046): `IN`, plugged into nothing, must not mask `CV1`.
    let on_cv1 = level_assigned_to(CvChannel::One);
    let on_cv2 = level_assigned_to(CvChannel::Two);
    assert!(on_cv2 > 0, "LEVEL on CV2 at 2 V moves ENV, got {on_cv2} mV");
    assert_eq!(on_cv1, on_cv2, "CV1 and CV2 read alike");
}

#[test]
fn mod_carries_the_gate_played_while_in_reads_nothing() {
    let mut engine = contour_engine();
    // `MODE SPAN`, a span of about 20 ms (100ths of an octave above 1 ms),
    // a long release that outlasts it.
    {
        let app = engine.apps_mut().at_mut(0).unwrap();
        app.set(Setting::Mode as usize, ParamValue::Choice(1))
            .unwrap();
        app.set(Setting::Span as usize, ParamValue::Number(432))
            .unwrap();
        app.set(Setting::Release as usize, ParamValue::Number(900))
            .unwrap();
    }
    let pulse = |engine: &mut MockEngine| {
        engine.parts_mut().2.set(TriggerChannel::One, true);
        tick(engine);
        engine.parts_mut().2.set(TriggerChannel::One, false);
    };

    // `IN` reads nothing at start: `MOD` is the span's gate, at +5 V.
    pulse(&mut engine);
    assert_eq!(engine.app::<ContourApp>().outputs().mod_mv, 5_000);
    run_ms(&mut engine, 15);
    assert_eq!(engine.app::<ContourApp>().outputs().mod_mv, 5_000);
    run_ms(&mut engine, 10);
    let out = engine.app::<ContourApp>().outputs();
    assert_eq!(out.mod_mv, 0, "the gate closes with the span");
    assert!(out.env_mv > 0, "while the release goes on");

    // `IN` on a jack: `MOD` is `IN x ENV` again, 0 V for 0 V in.
    engine
        .apps_mut()
        .set_input(0, 2, InputSource::Jack(0))
        .unwrap();
    pulse(&mut engine);
    run_ms(&mut engine, 5);
    assert_eq!(engine.app::<ContourApp>().outputs().mod_mv, 0);

    // `IN` back to nothing: the gate again.
    engine.apps_mut().set_input(0, 2, InputSource::Off).unwrap();
    tick(&mut engine);
    assert_eq!(engine.app::<ContourApp>().outputs().mod_mv, 5_000);
}

/// `MODEL` set by the host while the submenu is open on a setting it hides:
/// the selection moves to `MODEL`, which takes no input.
#[test]
fn a_model_set_from_afar_closes_the_submenu_of_a_setting_it_hides() {
    let mut engine = contour_engine();
    let sustain = Setting::Sustain as usize;
    while engine.app::<ContourApp>().selected() != Setting::Sustain {
        engine.parts_mut().3.turn(0, 1);
        run_ms(&mut engine, 60);
    }
    for held in [true, false] {
        engine.parts_mut().3.hold(Button::RightEncoder, held);
        run_ms(&mut engine, 60);
    }
    assert!(engine.app::<ContourApp>().assigning().is_some());
    let contour = engine.app_mut(AppId::Contour).unwrap();
    contour
        .set(Setting::Model as usize, ParamValue::Choice(1))
        .unwrap();
    run_ms(&mut engine, 60);
    assert_eq!(engine.app::<ContourApp>().selected(), Setting::Model);
    assert_eq!(engine.app::<ContourApp>().assigning(), None);
    engine.parts_mut().3.turn(1, 1);
    run_ms(&mut engine, 60);
    let hidden = engine.apps().assign(0, sustain).unwrap();
    assert_eq!(hidden.input, None, "nothing given to what is not shown");
}
