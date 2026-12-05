//! The global trigger delay, a system setting (journal/D-053): `MELODY`
//! steps that many ticks after the edge, keeps every edge of a clock faster
//! than the delay, and a port of another instance is delayed the same way,
//! so that a cable and an internal route sound alike.

use oc_core::apps::melody::MelodyApp;
use oc_core::apps::{AppId, InputSource, MAX_TRIGGER_DELAY};
use oc_core::platform::TriggerChannel;
use oc_core::settings::Settings;
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond, `TR1` as given.
fn tick(engine: &mut MockEngine, clock: bool) {
    engine.parts_mut().2.set(TriggerChannel::One, clock);
    engine.clock().advance(1_000);
    engine.tick();
}

/// Where the first `MELODY` is in its loop.
fn step(engine: &MockEngine) -> Option<usize> {
    engine.app::<MelodyApp>().sequence().position()
}

/// An engine whose trigger inputs are `delay` ticks late, as settings
/// loaded at power-up make it, starting in `app`.
fn delayed(app: AppId, delay: u8) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.apply_settings(Settings {
        trigger_delay_micros: u16::from(delay) * 1_000,
        startup_app: app,
        ..Settings::DEFAULT
    });
    engine
}

/// `MELODY` alone, its clock on `TR1`, the triggers `delay` ticks late,
/// settled.
fn melody(delay: u8) -> MockEngine {
    let mut engine = delayed(AppId::Melody, delay);
    for _ in 0..40 {
        tick(&mut engine, false);
    }
    engine
}

/// How many ticks after a rising edge on `TR1` `MELODY` steps.
fn ticks_to_step(engine: &mut MockEngine) -> usize {
    let before = step(engine);
    for ticks in 0..=usize::from(MAX_TRIGGER_DELAY) + 1 {
        tick(engine, ticks < 5);
        if step(engine) != before {
            return ticks;
        }
    }
    panic!("MELODY never stepped");
}

#[test]
fn an_edge_reaches_the_applet_its_delay_later() {
    for delay in [0, 1, 2, 7, 31] {
        let mut engine = melody(delay);
        assert_eq!(
            ticks_to_step(&mut engine),
            usize::from(delay),
            "delay {delay}"
        );
    }
}

#[test]
fn a_delay_longer_than_the_period_keeps_every_edge() {
    // A 1 ms pulse every 4 ms, 20 ms late: every pulse in flight at once.
    let steps = |delay| {
        let mut engine = melody(delay);
        let mut moves = 0;
        let mut last = step(&engine);
        for ms in 0..400 + usize::from(delay) {
            tick(&mut engine, ms < 400 && ms % 4 == 0);
            if step(&engine) != last {
                moves += 1;
                last = step(&engine);
            }
        }
        moves
    };
    assert_eq!(steps(20), steps(0), "as many steps, only later");
    assert_eq!(steps(0), 100);
}

#[test]
fn a_port_of_another_instance_is_delayed_too() {
    // RATCHET copies TR1 to THRU 3 ms late; MELODY, in the second slot,
    // reads THRU 3 ms late too: three ticks for each delay, none for the
    // hop, MELODY updated after RATCHET (journal/D-048, revision of
    // 2026-12-05).
    let mut engine = delayed(AppId::Ratchet, 3);
    assert!(engine.select_app_at(1, AppId::Melody));
    engine
        .apps_mut()
        .set_input(1, 0, InputSource::lane(0, 0).unwrap())
        .unwrap();
    for _ in 0..40 {
        tick(&mut engine, false);
    }
    assert_eq!(ticks_to_step(&mut engine), 6);
}

#[test]
fn a_delay_changed_while_playing_reads_the_past_at_once() {
    use oc_core::apps::{AppHost, InputSnapshot};

    let mut host = AppHost::EMPTY;
    host.select(AppId::Melody);
    let tick = |host: &mut AppHost, high: bool| {
        let input = InputSnapshot {
            triggers: [high, false, false, false],
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        host.update(&input);
    };
    let position = |host: &AppHost| host.find::<MelodyApp>().unwrap().sequence().position();
    let before = position(&host);
    tick(&mut host, true);
    let stepped = position(&host);
    assert_ne!(stepped, before, "undelayed: steps at once");
    tick(&mut host, false);
    // The same edge, 2 ticks ago now that the delay is 2: seen again.
    host.set_trigger_delay(2);
    tick(&mut host, false);
    assert_ne!(position(&host), stepped, "the past edge, replayed");
    assert_eq!(host.trigger_delay(), 2);
    host.set_trigger_delay(200);
    assert_eq!(
        host.trigger_delay(),
        MAX_TRIGGER_DELAY,
        "never past the longest"
    );
}
