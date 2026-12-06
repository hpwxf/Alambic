//! `ENTROPIC` in the engine (journal/D-061): its `RANDOM` port is a level
//! another instance's setting reads without a cable, which its audio `OUT`
//! is not.

use oc_core::apps::AppId;
use oc_core::apps::acidity::{AcidityApp, Setting};
use oc_core::apps::entropic::EntropicApp;
use oc_core::modulation::{Assign, Effect, Source};
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond.
fn tick(engine: &mut MockEngine) {
    engine.clock().advance(1_000);
    engine.tick();
}

/// `ENTROPIC` in the first slot (`OUT` on A, `RANDOM` on B), `ACIDITY` in
/// the second.
fn entropic_and_acidity() -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Entropic);
    assert!(engine.select_app_at(1, AppId::Acidity));
    tick(&mut engine);
    engine
}

#[test]
fn acidity_s_resonance_follows_entropic_s_random() {
    let mut engine = entropic_and_acidity();
    let random = Assign {
        input: Some(Source::Lane { slot: 0, port: 1 }),
        effect: Effect::Set,
        ..Assign::NONE
    };
    let resonance = Setting::Resonance as usize;
    assert!(engine.apps_mut().set_assign(1, resonance, random).is_ok());
    let mut followed = 0;
    for _ in 0..2_000 {
        tick(&mut engine);
        let held = engine.app::<EntropicApp>().random();
        let acidity = engine.app::<AcidityApp>();
        let played = acidity.played(Setting::Resonance, &engine.assigned::<AcidityApp>());
        // A port assigns strictly: the setting takes its level as `SET`
        // would, 20 % a volt from 0 V, within its course.
        // Rounded to the nearest unit.
        let expected = ((held + 2) / 5).clamp(0, 1_000);
        followed += usize::from(played == expected);
    }
    assert_eq!(followed, 2_000, "every tick");
}

#[test]
fn the_audio_out_is_not_offered_the_random_is() {
    let engine = entropic_and_acidity();
    let offered: Vec<_> = engine.apps().bus(Some(1)).sources().collect();
    assert!(
        offered.contains(&Source::Lane { slot: 0, port: 1 }),
        "RANDOM"
    );
    assert!(!offered.contains(&Source::Lane { slot: 0, port: 0 }), "OUT");
}
