//! `CATALYST` through the host (journal/D-new-catalyst-applet): a port
//! another instance reads, whatever its setting makes it carry.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::catalyst::{CatalystApp, Setting, Signal};
use oc_core::apps::notes::NotesApp;
use oc_core::apps::param::ParamValue;
use oc_core::apps::{AppId, InputSource};
use oc_core::platform::TriggerChannel;
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond, `TR1` as given.
fn tick(engine: &mut MockEngine, clock: bool) {
    engine.parts_mut().2.set(TriggerChannel::One, clock);
    engine.clock().advance(1_000);
    engine.tick();
}

/// Sets `CATALYST`'s `setting`, in slot 0, to `value`.
fn set(engine: &mut MockEngine, setting: Setting, value: ParamValue) {
    let app = engine.apps_mut().at_mut(0).unwrap();
    app.set(setting.param(), value).unwrap();
}

#[test]
fn an_out_clocks_notes_through_an_internal_port() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Catalyst);
    assert!(engine.select_app_at(1, AppId::Notes));
    // OUT2 carries lane 3: four on the floor two steps late, on steps 3,
    // 7, 11 and 15.
    set(
        &mut engine,
        Setting::Out(1),
        ParamValue::Choice(u8::try_from(Signal::Hits(2).index()).unwrap()),
    );
    engine
        .apps_mut()
        .set_input(1, 0, InputSource::lane(0, 1).unwrap())
        .unwrap();

    let mut moves = Vec::new();
    let mut before = engine.app::<NotesApp>().sequence().position();
    // Sixteen clocks of 20 ms, 5 ms high.
    for ms in 0..320 {
        tick(&mut engine, ms % 20 < 5);
        let now = engine.app::<NotesApp>().sequence().position();
        if now != before {
            let step = engine.app::<CatalystApp>().step().unwrap();
            assert!(
                engine.app::<CatalystApp>().outputs()[1] > 0,
                "NOTES moves on the tick OUT2 rises"
            );
            moves.push(step);
            before = now;
        }
    }
    assert_eq!(moves, [2, 6, 10, 14], "on lane 3's hits alone");
}

#[test]
fn loop_resets_notes_on_prime_s_first_step() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Catalyst);
    assert!(engine.select_app_at(1, AppId::Notes));
    // NOTES clocked by lane 1 (OUT1) and reset by LOOP (OUT4), with a loop
    // longer than PRIME's four hits: it comes back to its first step each
    // pass.
    set(
        &mut engine,
        Setting::Out(3),
        ParamValue::Choice(u8::try_from(Signal::Loop.index()).unwrap()),
    );
    let apps = engine.apps_mut();
    apps.set_input(1, 0, InputSource::lane(0, 0).unwrap())
        .unwrap();
    apps.set_input(1, 1, InputSource::lane(0, 3).unwrap())
        .unwrap();
    for ms in 0..(3 * 16 * 20) {
        tick(&mut engine, ms % 20 < 5);
        let catalyst = engine.app::<CatalystApp>();
        if catalyst.outputs()[3] > 0 {
            assert_eq!(catalyst.step(), Some(0));
            assert_eq!(
                engine.app::<NotesApp>().sequence().position(),
                Some(0),
                "NOTES back on its first step with PRIME's"
            );
        }
    }
}
