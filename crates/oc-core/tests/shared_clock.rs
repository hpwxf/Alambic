//! The module's clock as the applets and the panel meet it
//! (journal/D-new-shared-sources): a trigger input reading `CLK` at a ratio
//! or `RST`, the trigger delay, the pages that set it and how they are
//! reached, and a patch that comes or goes.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::param::Refused;
use oc_core::apps::{AppId, InputSource};
use oc_core::platform::{Button, TriggerChannel};
use oc_core::routing::RouteRow;
use oc_core::settings::Settings;
use oc_core::shared::SharedId;
use oc_core::shared::clock::{ClockSettings, Ratio};
use oc_core::shared::page::SharedLine;
use oc_core::testing::{MockEngine, mock_engine};

/// `CLOCK`, the input port of `RATCHET` whose level its port `THRU` copies
/// on the same tick.
const CLOCK: usize = 0;
const THRU: usize = 0;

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

fn times(pulses: u8) -> InputSource {
    InputSource::Clock(Ratio::times(pulses).unwrap())
}

/// What the first input port of the instance in slot `slot` reads.
fn source(engine: &MockEngine, slot: usize) -> Option<InputSource> {
    let spec = engine.apps().at(slot)?.input_ports()[CLOCK];
    engine.apps().inputs_at(slot)?.source(spec.kind, spec.lane)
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

/// How many times the first slot's clock rises over `ticks`.
fn rises(engine: &mut MockEngine, ticks: u32) -> u32 {
    let mut high = is_high(engine, 0);
    let mut count = 0;
    for _ in 0..ticks {
        tick(engine);
        let now = is_high(engine, 0);
        count += u32::from(now && !high);
        high = now;
    }
    count
}

#[test]
fn a_trigger_input_reads_the_clock_at_its_ratio() {
    for (input, expected) in [(times(1), 8), (times(4), 32), (times(24), 192)] {
        // 120 BPM: eight beats in four seconds.
        assert_eq!(rises(&mut ratchet_on(input), 4_000), expected, "{input:?}");
    }
    let slow = InputSource::Clock(Ratio::every(4).unwrap());
    assert_eq!(rises(&mut ratchet_on(slow), 4_000), 2);
}

#[test]
fn the_clock_is_delayed_once() {
    for delay in [0, 1, 7, 20] {
        let mut engine = ratchet_on(InputSource::Jack(0));
        engine.apply_settings(Settings {
            trigger_delay_micros: delay * 1_000,
            ..Settings::DEFAULT
        });
        assert!(engine.select_app_at(1, AppId::Ratchet));
        let apps = engine.apps_mut();
        apps.set_input(1, CLOCK, times(1)).unwrap();
        apps.set_clock(ClockSettings {
            source: InputSource::Jack(0),
            ..ClockSettings::DEFAULT
        })
        .unwrap();
        run(&mut engine, 50);
        // Two applets, one on the jack and one on the clock that follows it,
        // hear the edge on the same tick, the delay after it.
        set(&mut engine, TriggerChannel::One, true);
        for tick_after in 0..=delay {
            assert!(!is_high(&engine, 0) && !is_high(&engine, 1));
            tick(&mut engine);
            let due = tick_after == delay;
            assert_eq!((is_high(&engine, 0), is_high(&engine, 1)), (due, due));
        }
    }
}

#[test]
fn rst_is_high_as_the_clock_starts_again() {
    let mut engine = ratchet_on(InputSource::ClockReset);
    engine
        .apps_mut()
        .set_clock(ClockSettings {
            reset: InputSource::Jack(1),
            ..ClockSettings::DEFAULT
        })
        .unwrap();
    assert_eq!(rises(&mut engine, 1_000), 0);
    set(&mut engine, TriggerChannel::Two, true);
    assert_eq!(rises(&mut engine, 1_000), 1);
    assert!(!is_high(&engine, 0), "a pulse, however long TR2 stays high");
}

#[test]
fn the_clock_follows_an_applets_port() {
    // RATCHET's THRU, a copy of TR1, drives the clock that a second one
    // reads at x2.
    let mut engine = ratchet_on(InputSource::Jack(0));
    assert!(engine.select_app_at(1, AppId::Ratchet));
    let apps = engine.apps_mut();
    apps.set_input(1, CLOCK, times(2)).unwrap();
    apps.set_clock(ClockSettings {
        source: InputSource::Lane { slot: 0, port: 0 },
        ..ClockSettings::DEFAULT
    })
    .unwrap();
    let mut count = 0;
    let mut high = false;
    for ms in (0..10).flat_map(|_| 0..300) {
        set(&mut engine, TriggerChannel::One, ms < 5);
        tick(&mut engine);
        let now = is_high(&engine, 1);
        count += u32::from(now && !high);
        high = now;
    }
    assert_eq!(count, 20);
    assert_eq!(engine.apps().clock().bpm(), Some(200));
}

#[test]
fn the_clock_refuses_what_it_cannot_read_or_play() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Supersaw);
    let mut given = |change: fn(&mut ClockSettings)| {
        let mut settings = ClockSettings::DEFAULT;
        change(&mut settings);
        engine.apps_mut().set_clock(settings)
    };
    assert_eq!(given(|s| s.source = times(1)), Err(Refused::NoSuch));
    assert_eq!(
        given(|s| s.reset = InputSource::ClockReset),
        Err(Refused::NoSuch)
    );
    assert_eq!(
        given(|s| s.source = InputSource::Jack(4)),
        Err(Refused::NoSuch)
    );
    assert_eq!(
        given(|s| s.source = InputSource::Lane { slot: 0, port: 0 }),
        Err(Refused::NoSuch),
        "SUPERSAW's sound"
    );
    assert_eq!(given(|s| s.bpm = 0), Err(Refused::OutOfRange));
    assert_eq!(given(|s| s.bpm = 301), Err(Refused::OutOfRange));
    assert_eq!(
        *engine.apps().clock().settings(),
        ClockSettings::DEFAULT,
        "nothing has changed"
    );
}

#[test]
fn a_clock_whose_port_is_gone_can_still_be_set_and_unplugged() {
    let mut engine = mock_engine(0);
    assert!(engine.select_app_at(1, AppId::Ratchet));
    let burst = InputSource::Lane { slot: 1, port: 1 };
    let host = engine.apps_mut();
    let follows = ClockSettings {
        source: burst,
        reset: burst,
        ..ClockSettings::DEFAULT
    };
    host.set_clock(follows).unwrap();
    // `KEEP`: the link stays, to a port the new applet has not.
    assert!(host.select_at(1, AppId::Supersaw));
    let stopped = ClockSettings {
        run: false,
        bpm: 90,
        ..follows
    };
    host.set_clock(stopped).unwrap();
    assert_eq!(*host.clock().settings(), stopped);
    // Either can go, the other one still there.
    let reset = InputSource::Jack(2);
    host.set_clock(ClockSettings { reset, ..stopped }).unwrap();
    assert_eq!(host.clock().settings().source, burst);
    host.unplug(1);
    let settings = host.clock().settings();
    assert_eq!((settings.source, settings.reset), (InputSource::Off, reset));
    // Not picked again.
    assert_eq!(host.set_clock(follows), Err(Refused::NoSuch));
}

#[test]
fn a_cv_input_is_not_offered_the_clock() {
    let mut engine = mock_engine(0);
    engine.select_app(AppId::Contour);
    let ports = engine.apps().focused().input_ports();
    let cv = ports.iter().position(|port| port.name == "IN").unwrap();
    for source in [times(1), InputSource::ClockReset] {
        assert_eq!(
            engine.apps_mut().set_input(0, cv, source),
            Err(Refused::NoSuch)
        );
    }
}

/// The routing page of a lone `RATCHET`, on its `CLOCK` row.
fn routing_on_clock() -> MockEngine {
    let mut engine = ratchet_on(InputSource::Jack(0));
    hold(&mut engine, Button::Up);
    assert!(engine.routing_is_open());
    turn(&mut engine, 0, 2);
    engine
}

#[test]
fn the_routing_page_offers_the_clock_and_turns_its_ratio() {
    let mut engine = routing_on_clock();
    // TR1, then TR2 to TR4, CLK, RST, and RATCHET's own ports.
    turn(&mut engine, 1, 4);
    assert_eq!(source(&engine, 0), Some(times(1)));
    // The ratio is the left encoder's next place, on the row.
    turn(&mut engine, 0, 1);
    turn(&mut engine, 1, 3);
    assert_eq!(source(&engine, 0), Some(times(4)), "x2, x3, x4");
    turn(&mut engine, 1, -4);
    assert_eq!(
        source(&engine, 0),
        Some(InputSource::Clock(Ratio::every(2).unwrap()))
    );
    turn(&mut engine, 0, -1);
    turn(&mut engine, 1, 1);
    assert_eq!(source(&engine, 0), Some(InputSource::ClockReset));
    // Nothing to turn on RST: the next place is the next row.
    let clock = engine.routing_page().selected(engine.apps());
    turn(&mut engine, 0, 1);
    assert_ne!(engine.routing_page().selected(engine.apps()), clock);
    turn(&mut engine, 0, -1);
    assert_eq!(engine.routing_page().selected(engine.apps()), clock);
    turn(&mut engine, 1, 1);
    assert_eq!(
        source(&engine, 0),
        Some(InputSource::Lane { slot: 0, port: 0 })
    );
}

#[test]
fn passing_over_the_clock_keeps_its_ratio() {
    let mut engine = routing_on_clock();
    engine.apps_mut().set_input(0, CLOCK, times(4)).unwrap();
    for away in [1, -1, 3, -3] {
        turn(&mut engine, 1, away);
        assert_ne!(source(&engine, 0), Some(times(4)));
        turn(&mut engine, 1, -away);
        assert_eq!(source(&engine, 0), Some(times(4)), "{away} and back");
    }
    // Another row starts from its own.
    turn(&mut engine, 1, 1);
    turn(&mut engine, 0, 1);
    turn(&mut engine, 0, -1);
    turn(&mut engine, 1, -1);
    assert_eq!(source(&engine, 0), Some(times(1)));
}

#[test]
fn a_right_click_on_a_clock_row_opens_it_and_the_left_one_comes_back() {
    let mut engine = routing_on_clock();
    click(&mut engine, Button::RightEncoder);
    assert!(engine.routing_is_open(), "TR1 has no page");
    for source in [times(1), InputSource::ClockReset] {
        engine.apps_mut().set_input(0, CLOCK, source).unwrap();
        click(&mut engine, Button::RightEncoder);
        assert!(engine.shared_is_open());
        assert_eq!(engine.shared_page().shown(), Some(SharedId::Clock));
        click(&mut engine, Button::LeftEncoder);
        assert!(engine.routing_is_open());
        let host = engine.apps();
        assert_eq!(
            engine.routing_page().selected(host),
            RouteRow::Input(CLOCK),
            "on the row it left"
        );
    }
}

#[test]
fn the_global_page_opens_the_shared_sources_and_the_clock_is_set_there() {
    let mut engine = ratchet_on(times(1));
    hold(&mut engine, Button::Down);
    click(&mut engine, Button::RightEncoder);
    assert!(engine.shared_is_open());
    assert_eq!(
        engine.shared_page().line(),
        SharedLine::Source(SharedId::Clock)
    );
    // The main value from the list.
    turn(&mut engine, 1, 5);
    assert_eq!(engine.apps().clock().settings().bpm, 125);
    click(&mut engine, Button::RightEncoder);
    assert_eq!(engine.shared_page().setting(engine.apps()), Some("SOURCE"));
    // TR1: the tempo is no longer its own to set, the pulses per beat are.
    turn(&mut engine, 1, 1);
    turn(&mut engine, 0, 1);
    turn(&mut engine, 1, 5);
    turn(&mut engine, 0, 1);
    turn(&mut engine, 1, 2);
    turn(&mut engine, 0, 1);
    turn(&mut engine, 1, -1);
    turn(&mut engine, 0, 1);
    turn(&mut engine, 1, 2);
    let settings = *engine.apps().clock().settings();
    assert_eq!(settings.source, InputSource::Jack(0));
    assert_eq!((settings.bpm, settings.ppb.get()), (125, 4));
    assert!(!settings.run);
    assert_eq!(settings.reset, InputSource::Jack(1));
    // Back to the list, then to the global page.
    click(&mut engine, Button::LeftEncoder);
    assert!(engine.shared_is_open());
    assert_eq!(engine.shared_page().shown(), None);
    click(&mut engine, Button::LeftEncoder);
    assert!(engine.global_is_open());
}

#[test]
fn the_shared_page_is_left_by_exit_a_long_down_and_the_chord() {
    let open = || {
        let mut engine = mock_engine(0);
        engine.select_app(AppId::Ratchet);
        hold(&mut engine, Button::Down);
        click(&mut engine, Button::RightEncoder);
        assert!(engine.shared_is_open(), "the first line");
        engine
    };
    // `EXIT`, a detent back from the first line.
    let mut engine = open();
    turn(&mut engine, 0, -1);
    assert_eq!(engine.shared_page().line(), SharedLine::Exit);
    click(&mut engine, Button::RightEncoder);
    assert!(engine.global_is_open());

    let mut engine = open();
    hold(&mut engine, Button::Down);
    assert!(!engine.shared_is_open() && !engine.global_is_open());

    let mut engine = open();
    for down in [true, false] {
        engine.parts_mut().3.hold(Button::Up, down);
        engine.parts_mut().3.hold(Button::Down, down);
        run(&mut engine, 1_000);
    }
    assert!(!engine.shared_is_open() && !engine.global_is_open());
}

#[test]
fn a_patch_reset_gives_the_clock_its_defaults() {
    let mut engine = ratchet_on(times(1));
    engine
        .apps_mut()
        .set_clock(ClockSettings {
            bpm: 77,
            run: false,
            ..ClockSettings::DEFAULT
        })
        .unwrap();
    engine.apps_mut().reset_patch();
    assert_eq!(*engine.apps().clock().settings(), ClockSettings::DEFAULT);
}
