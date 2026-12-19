//! The applets reached through the probe (journal/D-043): listed,
//! described, set and asked through the model the panel uses.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::{AppId, Instance, MAX_INSTANCES};
use oc_core::testing::{MockEngine, mock_engine};
use oc_protocol::server::{Identity, Server};
use oc_protocol::{
    CellSettings, ClockSettings, Error, FrameReader, Group, InputSource, MAX_FRAME, ParamKind,
    ParamValue, Refused, Reply, Request, Target, VERSION, decode, encode,
};

const IDENTITY: Identity = Identity {
    firmware: "0.6.0",
    build: "abc1234",
    can_reboot: false,
    can_store: false,
};

const RATCHET: u8 = AppId::Ratchet as u8;

/// A session open on a fresh engine.
fn opened() -> (Server, MockEngine) {
    let mut server = Server::new(IDENTITY);
    let mut engine = mock_engine(0);
    replies(
        &mut server,
        &mut engine,
        &Request::Hello { protocol: VERSION },
    );
    (server, engine)
}

/// A session open on a fresh engine running `RATCHET`: an applet is set
/// only while it runs (journal/D-046).
fn running_ratchet() -> (Server, MockEngine) {
    let (server, mut engine) = opened();
    engine.select_app(AppId::Ratchet);
    (server, engine)
}

/// Every frame the server queued for `request`, still encoded.
fn replies(server: &mut Server, engine: &mut MockEngine, request: &Request) -> Vec<Vec<u8>> {
    let mut buffer = [0; MAX_FRAME];
    let frame = encode(request, &mut buffer).unwrap();
    server.receive(frame, engine);
    let mut reader = FrameReader::new();
    let mut out = Vec::new();
    let queue = server.outgoing();
    while !queue.is_empty() {
        let piece = queue.peek(64).to_vec();
        queue.consume(piece.len());
        for byte in piece {
            if let Some(frame) = reader.push(byte) {
                out.push(frame.unwrap().to_vec());
            }
        }
    }
    out
}

/// The one reply `request` gets, decoded.
fn ask(server: &mut Server, engine: &mut MockEngine, request: &Request) -> Reply<'static> {
    let mut frames = replies(server, engine, request);
    assert_eq!(frames.len(), 1, "{request:?} gets one reply");
    let frame: &'static mut [u8] = frames.remove(0).leak();
    decode(frame).unwrap()
}

#[test]
fn every_applet_is_listed_with_what_it_declares() {
    let (mut server, mut engine) = opened();
    let mut frames = replies(&mut server, &mut engine, &Request::ListApps);
    assert_eq!(frames.len(), AppId::ALL.len() + 1);
    for (id, frame) in AppId::ALL.into_iter().zip(&mut frames) {
        let fresh = Instance::new(id);
        let app = fresh.app();
        assert_eq!(
            decode::<Reply<'_>>(frame),
            Ok(Reply::App {
                app: u8::try_from(id.index()).unwrap(),
                name: id.name(),
                running: id == AppId::Diagnostic,
                params: u8::try_from(app.param_specs().len()).unwrap(),
                observables: u8::try_from(app.observables().len()).unwrap(),
                actions: u8::try_from(app.actions().len()).unwrap(),
            })
        );
    }
    assert_eq!(
        decode::<Reply<'_>>(frames.last_mut().unwrap()),
        Ok(Reply::Done)
    );
}

#[test]
fn an_applet_is_described_with_its_values_and_choice_names() {
    let (mut server, mut engine) = opened();
    let mut frames = replies(
        &mut server,
        &mut engine,
        &Request::DescribeApp {
            app: Target::App(RATCHET),
        },
    );
    let decoded: Vec<Reply<'_>> = frames
        .iter_mut()
        .map(|frame| decode(frame).unwrap())
        .collect();
    assert_eq!(
        decoded[0],
        Reply::Spec {
            group: Group::Param,
            index: 0,
            name: "COUNT",
            label: "COUNT",
            kind: ParamKind::Number {
                min: 1,
                max: 32,
                step: 1,
                decimals: 0,
                unit: oc_core::apps::param::Unit::None,
            },
            assignable: true,
            active: true,
            value: Some(ParamValue::Number(4)),
        }
    );
    let mode_names: Vec<_> = decoded
        .iter()
        .filter_map(|reply| match reply {
            Reply::ChoiceName {
                group: Group::Param,
                index: 8,
                name,
                ..
            } => Some(*name),
            _ => None,
        })
        .collect();
    assert_eq!(mode_names, ["FIRST", "SPAN"]);
    assert!(decoded.contains(&Reply::Spec {
        group: Group::Observable,
        index: 0,
        name: "RATE",
        label: "RATE",
        kind: ParamKind::Number {
            min: 0,
            max: 999,
            step: 1,
            decimals: 0,
            unit: oc_core::apps::param::Unit::Bpm,
        },
        assignable: false,
        active: true,
        value: None,
    }));
    assert!(decoded.contains(&Reply::Action {
        index: 0,
        name: "BURST"
    }));
    assert_eq!(decoded.last(), Some(&Reply::Done));
}

#[test]
fn a_parameter_set_from_afar_is_the_applets() {
    let (mut server, mut engine) = running_ratchet();
    let prob = 5;
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetParam {
                app: Target::App(RATCHET),
                param: prob,
                value: ParamValue::Number(40),
            }
        ),
        Reply::Value(ParamValue::Number(40))
    );
    assert_eq!(engine.app::<RatchetApp>().settings().chance_percent, 40);
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::GetParam {
                app: Target::App(RATCHET),
                param: prob
            }
        ),
        Reply::Value(ParamValue::Number(40))
    );
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetParam {
                app: Target::App(RATCHET),
                param: 2,
                value: ParamValue::Number(5_000),
            }
        ),
        Reply::Value(ParamValue::Number(2_000)),
        "FIRST is narrowed by MODE FIRST and says so"
    );
}

#[test]
fn refusals_say_why() {
    let (mut server, mut engine) = running_ratchet();
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::DescribeApp {
                app: Target::App(99)
            }
        ),
        Reply::Error(Error::NoSuchApp)
    );
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetParam {
                app: Target::App(RATCHET),
                param: 5,
                value: ParamValue::Number(0),
            }
        ),
        Reply::Error(Error::Refused(Refused::OutOfRange))
    );
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::GetParam {
                app: Target::App(RATCHET),
                param: 99
            }
        ),
        Reply::Error(Error::Refused(Refused::NoSuch))
    );
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::Observe {
                app: Target::App(RATCHET),
                index: 99
            }
        ),
        Reply::Error(Error::Refused(Refused::NoSuch))
    );
}

#[test]
fn an_action_and_a_selection_act_as_the_panel_does() {
    let (mut server, mut engine) = opened();
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SelectApp {
                app: RATCHET,
                instance: None
            }
        ),
        Reply::Done
    );
    assert_eq!(engine.current_app(), AppId::Ratchet);
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::Act {
                app: Target::App(RATCHET),
                action: 0
            }
        ),
        Reply::Done
    );
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::Observe {
                app: Target::App(RATCHET),
                index: 1
            }
        ),
        Reply::Observed(Some(ParamValue::Number(0))),
        "a burst runs, none of its repeats sent yet"
    );
}

#[test]
fn a_label_follows_the_setting_that_changes_it() {
    let (mut server, mut engine) = running_ratchet();
    let label_of_first = |server: &mut Server, engine: &mut MockEngine| {
        let mut frames = replies(
            server,
            engine,
            &Request::DescribeApp {
                app: Target::App(RATCHET),
            },
        );
        frames
            .iter_mut()
            .find_map(|frame| match decode::<Reply<'_>>(frame).unwrap() {
                Reply::Spec {
                    group: Group::Param,
                    index: 2,
                    name,
                    label,
                    ..
                } => Some((name.to_owned(), label.to_owned())),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(
        label_of_first(&mut server, &mut engine),
        ("FIRST".to_owned(), "FIRST".to_owned())
    );
    ask(
        &mut server,
        &mut engine,
        &Request::SetParam {
            app: Target::App(RATCHET),
            param: 8,
            value: ParamValue::Choice(1),
        },
    );
    assert_eq!(
        label_of_first(&mut server, &mut engine),
        ("FIRST".to_owned(), "SPAN".to_owned()),
        "MODE SPAN: the screen says SPAN, the name stays"
    );
}

#[test]
fn an_input_is_read_and_set_from_afar_by_its_parameters_index() {
    use oc_core::apps::ratchet::Setting;
    use oc_core::platform::CvChannel;
    use oc_protocol::{Assign, Effect};

    let (mut server, mut engine) = running_ratchet();
    let count = 0;
    let Reply::Assign {
        index,
        assign,
        sweep,
        numbers,
    } = ask(
        &mut server,
        &mut engine,
        &Request::GetAssign {
            app: Target::App(RATCHET),
            param: count,
        },
    )
    else {
        panic!("COUNT takes an input");
    };
    assert_eq!((index, assign), (count, Assign::NONE));
    assert!(sweep.is_some(), "COUNT says what sweeps it");
    assert!(numbers, "and counts in whole numbers");
    let specs = RatchetApp::new();
    let specs = oc_core::apps::App::param_specs(&specs);
    let first = specs.iter().position(|spec| spec.name == "FIRST");
    let rate = Request::GetAssign {
        app: Target::App(RATCHET),
        param: u8::try_from(first.unwrap()).unwrap(),
    };
    assert!(
        matches!(
            ask(&mut server, &mut engine, &rate),
            Reply::Assign { numbers: false, .. }
        ),
        "FIRST, halved by each volt, takes no number"
    );

    let wanted = Assign {
        input: Some(CvChannel::Three.into()),
        effect: Effect::Set,
        scale_percent: 50,
        ..Assign::NONE
    };
    assert!(matches!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetAssign {
                app: Target::App(RATCHET),
                param: count,
                assign: wanted,
            }
        ),
        Reply::Assign { assign, .. } if assign == wanted
    ));
    assert_eq!(
        RatchetApp::assign(Setting::Count, &engine.assigned::<RatchetApp>()),
        Some(wanted)
    );

    let gate = 1;
    for request in [
        Request::GetAssign {
            app: Target::App(RATCHET),
            param: gate,
        },
        Request::SetAssign {
            app: Target::App(RATCHET),
            param: gate,
            assign: wanted,
        },
    ] {
        assert_eq!(
            ask(&mut server, &mut engine, &request),
            Reply::Error(Error::Refused(Refused::NoSuch)),
            "GATE takes no input: {request:?}"
        );
    }
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetAssign {
                app: Target::App(RATCHET),
                param: count,
                assign: Assign {
                    min_mv: 1_000,
                    max_mv: 0,
                    ..wanted
                },
            }
        ),
        Reply::Error(Error::Refused(Refused::OutOfRange))
    );
}

#[test]
fn a_description_gives_each_input_after_its_parameter() {
    let (mut server, mut engine) = opened();
    let frames = replies(
        &mut server,
        &mut engine,
        &Request::DescribeApp {
            app: Target::App(RATCHET),
        },
    );
    let mut last_param = None;
    let mut inputs = Vec::new();
    for mut frame in frames {
        match decode::<Reply<'_>>(&mut frame).unwrap() {
            Reply::Spec {
                group: Group::Param,
                index,
                assignable,
                ..
            } => last_param = Some((index, assignable)),
            Reply::Assign { index, .. } => {
                assert_eq!(last_param, Some((index, true)), "after its own spec");
                inputs.push(index);
            }
            _ => {}
        }
    }
    assert_eq!(inputs, [0, 2, 4, 5], "COUNT, FIRST, SHAPE, PROB");
}

#[test]
fn slots_are_listed_filled_routed_focused_and_emptied() {
    let (mut server, mut engine) = running_ratchet();
    let supersaw = u8::try_from(AppId::Supersaw.index()).unwrap();
    let frames = replies(&mut server, &mut engine, &Request::ListInstances);
    assert_eq!(frames.len(), MAX_INSTANCES + 1, "every slot, then done");

    // SUPERSAW in the second slot gets C and D; its SUB, nothing.
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SelectApp {
                app: supersaw,
                instance: Some(1)
            }
        ),
        Reply::Done
    );
    let mut frames = replies(&mut server, &mut engine, &Request::ListInstances);
    assert_eq!(
        decode::<Reply<'_>>(&mut frames[1]).unwrap(),
        Reply::Instance {
            position: 1,
            app: supersaw,
            focused: false,
            outputs: [Some(2), Some(3), None, None],
            inputs: [InputSource::Jack(0); 4],
            levels: [false; 4],
            names: ["L/MONO", "R/MONO", "SUB", ""],
        }
    );

    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetRoute {
                instance: 1,
                port: 2,
                output: Some(0),
            }
        ),
        Reply::Error(Error::Refused(Refused::Taken)),
        "A is RATCHET's"
    );
    assert!(matches!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetInput {
                instance: 0,
                port: 0,
                source: InputSource::Jack(1),
            }
        ),
        Reply::Instance {
            inputs: [InputSource::Jack(1), ..],
            ..
        }
    ));
    // A parameter of the instance at a position, not of the first of a kind.
    let level = 5;
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::GetParam {
                app: Target::Instance(1),
                param: level,
            }
        ),
        ask(
            &mut server,
            &mut engine,
            &Request::GetParam {
                app: Target::App(supersaw),
                param: level,
            }
        )
    );
    assert_eq!(
        ask(&mut server, &mut engine, &Request::Focus { instance: 0 }),
        Reply::Done
    );
    assert_eq!(engine.current_app(), AppId::Ratchet);
}

#[test]
fn an_input_port_reads_its_own_ports_but_no_sound() {
    let (mut server, mut engine) = running_ratchet();
    let supersaw = u8::try_from(AppId::Supersaw.index()).unwrap();
    assert_eq!(
        ask(
            &mut server,
            &mut engine,
            &Request::SelectApp {
                app: supersaw,
                instance: Some(1)
            }
        ),
        Reply::Done
    );
    // RATCHET's CLOCK may read its own BURST, a tick late, but neither
    // SUPERSAW's ports, which carry sound, nor one it has not (journal/D-048).
    assert!(matches!(
        ask(
            &mut server,
            &mut engine,
            &Request::SetInput {
                instance: 0,
                port: 0,
                source: InputSource::Lane { slot: 0, port: 1 },
            }
        ),
        Reply::Instance {
            inputs: [InputSource::Lane { slot: 0, port: 1 }, ..],
            ..
        }
    ));
    for source in [
        InputSource::Lane { slot: 1, port: 0 },
        InputSource::Lane { slot: 0, port: 2 },
    ] {
        assert_eq!(
            ask(
                &mut server,
                &mut engine,
                &Request::SetInput {
                    instance: 0,
                    port: 0,
                    source,
                }
            ),
            Reply::Error(Error::Refused(Refused::NoSuch)),
            "{source:?}"
        );
    }
}

#[test]
fn a_trigger_input_reads_the_clock_and_a_cv_input_does_not() {
    use oc_core::shared::clock::Ratio;

    let (mut server, mut engine) = running_ratchet();
    let contour = u8::try_from(AppId::Contour.index()).unwrap();
    let placed = Request::SelectApp {
        app: contour,
        instance: Some(1),
    };
    assert_eq!(ask(&mut server, &mut engine, &placed), Reply::Done);
    let ports = engine.apps().at(1).unwrap().input_ports();
    let cv = ports.iter().position(|port| port.name == "IN").unwrap();
    for source in [
        InputSource::Clock(Ratio::times(4).unwrap()),
        InputSource::ClockReset,
    ] {
        let mut plug = |instance, port| {
            let request = Request::SetInput {
                instance,
                port,
                source,
            };
            ask(&mut server, &mut engine, &request)
        };
        assert!(matches!(
            plug(0, 0),
            Reply::Instance { inputs, .. } if inputs[0] == source
        ));
        assert_eq!(
            plug(1, u8::try_from(cv).unwrap()),
            Reply::Error(Error::Refused(Refused::NoSuch))
        );
    }
}

#[test]
fn the_clock_and_the_cells_are_listed_and_set_from_afar() {
    use oc_core::shared::cell::{CellId, CellKind, LfoShape};
    use oc_core::shared::clock::{PulsesPerBeat, Ratio};

    let (mut server, mut engine) = running_ratchet();
    let burst = InputSource::Lane { slot: 0, port: 1 };
    let clock = ClockSettings {
        source: InputSource::Jack(3),
        bpm: 97,
        ppb: PulsesPerBeat::new(24).unwrap(),
        run: false,
        reset: burst,
    };
    let set = ask(&mut server, &mut engine, &Request::SetClock(clock));
    assert_eq!(
        set,
        Reply::Clock {
            settings: clock,
            bpm: 0,
            running: false,
        }
    );
    // Every setting of the cell, whatever its kind shows.
    let cell = CellSettings {
        kind: CellKind::Number,
        number: -9_999,
        shape: LfoShape::Random,
        rate_mhz: 99_000,
        ratio: Ratio::every(64).unwrap(),
        input: burst,
        signal: InputSource::Global(CellId::ALL[6]),
        ..CellSettings::DEFAULT
    };
    let request = Request::SetCell {
        cell: 7,
        settings: cell,
    };
    let number = Reply::Cell {
        cell: 7,
        settings: cell,
        value: -9_999,
    };
    assert_eq!(ask(&mut server, &mut engine, &request), number);
    let level = CellSettings {
        kind: CellKind::Volts,
        volts_mv: 1_250,
        ..cell
    };
    let request = Request::SetCell {
        cell: 0,
        settings: level,
    };
    ask(&mut server, &mut engine, &request);

    let host = engine.apps();
    assert_eq!(*host.clock().settings(), clock);
    assert_eq!(*host.cells().settings(CellId::ALL[7]), cell);
    let mut listed = replies(&mut server, &mut engine, &Request::ListShared);
    let listed: Vec<Reply<'_>> = listed
        .iter_mut()
        .map(|frame| decode(frame).unwrap())
        .collect();
    assert_eq!(listed.len(), 1 + 8 + 1);
    assert_eq!(listed[0], set);
    assert!(
        matches!(listed[1], Reply::Cell { cell: 0, settings, value: 1_250 } if settings == level)
    );
    assert!(matches!(
        listed[2],
        Reply::Cell { cell: 1, settings, value: 0 } if settings == CellSettings::DEFAULT
    ));
    assert_eq!(listed[8], number);
    assert_eq!(listed[9], Reply::Done);
}

#[test]
fn a_clock_or_a_cell_its_page_would_not_set_is_refused() {
    use oc_core::shared::cell::{CellId, CellKind};

    let (mut server, mut engine) = running_ratchet();
    let clock = ClockSettings::DEFAULT;
    let cell = CellSettings {
        kind: CellKind::Vca,
        ..CellSettings::DEFAULT
    };
    let refused = |refused| Reply::Error(Error::Refused(refused));
    for (request, why) in [
        (
            Request::SetClock(ClockSettings {
                source: InputSource::ClockReset,
                ..clock
            }),
            Refused::NoSuch,
        ),
        (
            Request::SetClock(ClockSettings { bpm: 301, ..clock }),
            Refused::OutOfRange,
        ),
        (
            Request::SetCell {
                cell: 8,
                settings: cell,
            },
            Refused::NoSuch,
        ),
        (
            Request::SetCell {
                cell: 1,
                settings: CellSettings {
                    signal: InputSource::Jack(4),
                    ..cell
                },
            },
            Refused::NoSuch,
        ),
        (
            Request::SetCell {
                cell: 1,
                settings: CellSettings {
                    sustain: 101,
                    ..cell
                },
            },
            Refused::OutOfRange,
        ),
    ] {
        assert_eq!(ask(&mut server, &mut engine, &request), refused(why));
    }
    let host = engine.apps();
    assert_eq!(*host.clock().settings(), clock);
    assert_eq!(
        *host.cells().settings(CellId::ALL[1]),
        CellSettings::DEFAULT
    );
}

#[test]
fn nothing_empties_a_slot_and_a_slot_past_the_last_is_refused() {
    let (mut server, mut engine) = running_ratchet();
    let supersaw = u8::try_from(AppId::Supersaw.index()).unwrap();
    let nothing = u8::try_from(AppId::Nothing.index()).unwrap();
    for (app, instance, reply) in [
        (supersaw, 1, Reply::Done),
        (nothing, 1, Reply::Done),
        (
            supersaw,
            u8::try_from(MAX_INSTANCES).unwrap(),
            Reply::Error(Error::NoSuchApp),
        ),
    ] {
        let request = Request::SelectApp {
            app,
            instance: Some(instance),
        };
        assert_eq!(ask(&mut server, &mut engine, &request), reply);
    }
    assert_eq!(
        engine.apps().occupied(),
        [true, false, false, false],
        "NOTHING emptied the slot"
    );
}

#[test]
fn a_description_ends_with_the_ports() {
    let (mut server, mut engine) = running_ratchet();
    let mut frames = replies(
        &mut server,
        &mut engine,
        &Request::DescribeApp {
            app: Target::Instance(0),
        },
    );
    let ports: Vec<_> = frames
        .iter_mut()
        .filter_map(|frame| match decode::<Reply<'_>>(frame).unwrap() {
            Reply::Port {
                output,
                name,
                trigger,
                ..
            } => Some((output, name.to_owned(), trigger)),
            _ => None,
        })
        .collect();
    assert_eq!(
        ports,
        [
            (true, "THRU".to_owned(), false),
            (true, "BURST".to_owned(), false),
            (false, "CLOCK".to_owned(), true),
        ]
    );
}

#[test]
fn an_input_reads_only_a_level_port() {
    use oc_core::modulation::Source;
    use oc_protocol::Assign;

    let (mut server, mut engine) = running_ratchet();
    assert!(engine.select_app_at(1, AppId::Melody));
    assert!(engine.select_app_at(2, AppId::Supersaw));
    let count = 0;
    let set = |server: &mut Server, engine: &mut MockEngine, slot: u8, port: u8| {
        ask(
            server,
            engine,
            &Request::SetAssign {
                app: Target::Instance(0),
                param: count,
                assign: Assign {
                    input: Some(Source::Lane { slot, port }),
                    ..Assign::NONE
                },
            },
        )
    };
    assert!(
        matches!(
            set(&mut server, &mut engine, 1, 3),
            Reply::Assign { assign, .. } if assign.input == Source::lane(1, 3)
        ),
        "MELODY's GATE, though no jack is left for it"
    );
    assert!(
        matches!(
            set(&mut server, &mut engine, 0, 1),
            Reply::Assign { assign, .. } if assign.input == Source::lane(0, 1)
        ),
        "RATCHET's own BURST"
    );
    for (slot, port, why) in [
        (2, 0, "SUPERSAW's L/MONO, a sound"),
        (1, 3 + 1, "past MELODY's last port"),
        (3, 0, "an empty slot"),
    ] {
        assert_eq!(
            set(&mut server, &mut engine, slot, port),
            Reply::Error(Error::Refused(Refused::NoSuch)),
            "{why}"
        );
    }
    let mut frames = replies(&mut server, &mut engine, &Request::ListInstances);
    assert!(
        matches!(
            decode::<Reply<'_>>(&mut frames[1]).unwrap(),
            Reply::Instance {
                position: 1,
                levels: [true, true, true, true],
                ..
            }
        ),
        "MELODY's four ports carry levels"
    );
}

#[test]
fn a_state_s_pieces_reach_only_the_applet_they_began_for() {
    use oc_core::apps::STATE_MAX;
    use oc_protocol::STATE_CHUNK;

    // Two MELODY instances, made to differ: pieces begun for the first and
    // ended for the second must not load the first's bytes into the second
    // (issue #83).
    let (mut server, mut engine) = opened();
    assert!(engine.select_app_at(0, AppId::Melody));
    assert!(engine.select_app_at(1, AppId::Melody));
    engine.apps_mut().act(0, 0).unwrap();
    let state = |engine: &MockEngine, position: usize| {
        let mut buffer = [0; STATE_MAX];
        let len = engine
            .apps()
            .at(position)
            .unwrap()
            .save_state(&mut buffer)
            .unwrap();
        buffer[..len].to_vec()
    };
    let first = state(&engine, 0);
    let second = state(&engine, 1);
    assert_ne!(first, second, "REROLL drew another sequence");
    assert!(first.len() > STATE_CHUNK, "more than one piece");

    let pieces: Vec<&[u8]> = first.chunks(STATE_CHUNK).collect();
    let mut answers = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let mut bytes = [0; STATE_CHUNK];
        bytes[..piece.len()].copy_from_slice(piece);
        let request = Request::SetState {
            app: Target::Instance(u8::from(index != 0)),
            offset: u16::try_from(index * STATE_CHUNK).unwrap(),
            length: u8::try_from(piece.len()).unwrap(),
            bytes,
            last: index + 1 == pieces.len(),
        };
        answers.push(ask(&mut server, &mut engine, &request));
    }
    assert_eq!(answers[0], Reply::Done);
    assert_eq!(
        answers[1],
        Reply::Error(Error::Refused(Refused::OutOfRange)),
        "a piece for another applet does not follow"
    );
    assert_eq!(state(&engine, 1), second, "the second keeps its own");
    assert_eq!(state(&engine, 0), first);
}

#[test]
fn a_state_half_sent_is_forgotten_when_its_session_ends() {
    use oc_core::apps::STATE_MAX;
    use oc_protocol::STATE_CHUNK;

    // The rest of a state sent in another session must not complete the
    // first part (issue #83, review).
    let (mut server, mut engine) = opened();
    assert!(engine.select_app_at(0, AppId::Melody));
    let mut buffer = [0; STATE_MAX];
    let len = engine
        .apps()
        .at(0)
        .unwrap()
        .save_state(&mut buffer)
        .unwrap();
    assert!(len > STATE_CHUNK, "more than one piece");
    let piece = |offset: usize, last: bool| {
        let end = (offset + STATE_CHUNK).min(len);
        let mut bytes = [0; STATE_CHUNK];
        bytes[..end - offset].copy_from_slice(&buffer[offset..end]);
        Request::SetState {
            app: Target::Instance(0),
            offset: u16::try_from(offset).unwrap(),
            length: u8::try_from(end - offset).unwrap(),
            bytes,
            last,
        }
    };
    let hello = |protocol| Request::Hello { protocol };
    for end_session in [
        &[hello(VERSION + 1), hello(VERSION)][..],
        &[], // closed by the backend
    ] {
        assert_eq!(ask(&mut server, &mut engine, &piece(0, false)), Reply::Done);
        if end_session.is_empty() {
            server.close(&mut engine);
            replies(&mut server, &mut engine, &hello(VERSION));
        } else {
            for request in end_session {
                replies(&mut server, &mut engine, request);
            }
        }
        // The rest, whole: without the reset, the state would load.
        let rest: Vec<Reply<'_>> = (STATE_CHUNK..len)
            .step_by(STATE_CHUNK)
            .map(|offset| {
                let last = offset + STATE_CHUNK >= len;
                ask(&mut server, &mut engine, &piece(offset, last))
            })
            .collect();
        assert!(
            rest.iter()
                .all(|reply| *reply == Reply::Error(Error::Refused(Refused::OutOfRange))),
            "{rest:?}"
        );
    }
}
