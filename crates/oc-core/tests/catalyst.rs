//! `CATALYST` through the host (journal/D-068): a port another instance
//! reads, with or without a jack of its own.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::catalyst::{CatalystApp, Signal};
use oc_core::apps::notes::NotesApp;
use oc_core::apps::{AppId, InputSource};
use oc_core::platform::TriggerChannel;
use oc_core::testing::{MockEngine, mock_engine};

/// One millisecond, `TR1` as given.
fn tick(engine: &mut MockEngine, clock: bool) {
    engine.parts_mut().2.set(TriggerChannel::One, clock);
    engine.clock().advance(1_000);
    engine.tick();
}

/// `CATALYST`'s `signal`, in slot 0, as an input reads it.
fn reads(signal: Signal) -> InputSource {
    InputSource::lane(0, signal.port()).unwrap()
}

#[test]
fn a_lane_clocks_notes_through_an_internal_port() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Catalyst);
    assert!(engine.select_app_at(1, AppId::Notes));
    // Lane 3: four on the floor two steps late, on steps 3, 7, 11 and 15.
    let lane = Signal::Hits(2);
    engine.apps_mut().set_input(1, 0, reads(lane)).unwrap();

    let mut moves = Vec::new();
    let mut before = engine.app::<NotesApp>().sequence().position();
    // Sixteen clocks of 20 ms, 5 ms high.
    for ms in 0..320 {
        tick(&mut engine, ms % 20 < 5);
        let now = engine.app::<NotesApp>().sequence().position();
        if now != before {
            let step = engine.app::<CatalystApp>().step().unwrap();
            assert!(
                engine.app::<CatalystApp>().outputs().get(lane.port()) > 0,
                "NOTES moves on the tick TRG3 rises"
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
    // NOTES clocked by lane 1 and reset by LOOP, the ninth port, which no
    // jack is left for, with a loop longer than PRIME's four hits: it comes
    // back to its first step each pass.
    let apps = engine.apps_mut();
    apps.set_input(1, 0, reads(Signal::Hits(0))).unwrap();
    apps.set_input(1, 1, reads(Signal::Loop)).unwrap();
    let (mut passes, mut was) = (0, false);
    for ms in 0..(3 * 16 * 20) {
        tick(&mut engine, ms % 20 < 5);
        let catalyst = engine.app::<CatalystApp>();
        let first = catalyst.outputs().get(Signal::Loop.port()) > 0;
        passes += u32::from(first && !was);
        was = first;
        if first {
            assert_eq!(catalyst.step(), Some(0));
            assert_eq!(
                engine.app::<NotesApp>().sequence().position(),
                Some(0),
                "NOTES back on its first step with PRIME's"
            );
        }
    }
    assert_eq!(passes, 3, "LOOP rises once a pass");
}
