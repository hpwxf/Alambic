//! The module's side of a session, served from a mock engine.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::MAX_INSTANCES;
use oc_core::platform::{CV_CHANNELS, CvChannel, Display as _, TriggerChannel};
use oc_core::profile::Stage;
use oc_core::testing::{MockEngine, mock_engine, mock_engine_at_boot};
use oc_protocol::server::{HOST_PACKET, Identity, OUTGOING_BYTES, Server};
use oc_protocol::{
    Error, FrameReader, MAX_FRAME, Reply, Request, SCREEN_PAGES, VERSION, decode, encode,
};

const IDENTITY: Identity = Identity {
    firmware: "0.3.0",
    build: "abc1234",
    can_reboot: true,
    can_store: false,
};

fn send(server: &mut Server, engine: &mut MockEngine, requests: &[Request]) {
    for request in requests {
        let mut buffer = [0; MAX_FRAME];
        let frame = encode(request, &mut buffer).unwrap();
        server.receive(frame, engine);
    }
}

/// Every frame the server queued, still encoded (zero excluded).
fn frames(server: &mut Server) -> Vec<Vec<u8>> {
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

fn opened() -> (Server, MockEngine) {
    let mut server = Server::new(IDENTITY);
    let mut engine = mock_engine(0);
    send(
        &mut server,
        &mut engine,
        &[Request::Hello { protocol: VERSION }],
    );
    let mut replies = frames(&mut server);
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Hello {
            protocol: VERSION,
            firmware: "0.3.0",
            build: "abc1234"
        })
    );
    (server, engine)
}

#[test]
fn a_whole_host_packet_is_let_in_even_behind_one_waiting() {
    // The firmware reads the probe port only when the inbox has room for a
    // whole packet: an inbox smaller than one left the module mute.
    let (mut server, mut engine) = opened();
    assert!(server.has_room_for(HOST_PACKET));
    // A host that does not read: requests pile up in the inbox.
    send(
        &mut server,
        &mut engine,
        &[Request::Stream { every_ticks: 1 }],
    );
    for _ in 0..1_000 {
        let report = engine.tick();
        server.after_tick(&report, &mut engine);
    }
    let mut waiting = 0;
    while server.has_room_for(HOST_PACKET) && waiting < HOST_PACKET {
        send(&mut server, &mut engine, &[Request::GetScreen]);
        waiting += 1;
    }
    assert!(waiting > 0, "no packet let in behind the samples");
}

#[test]
fn nothing_is_served_before_the_hello() {
    let mut server = Server::new(IDENTITY);
    let mut engine = mock_engine(0);
    send(&mut server, &mut engine, &[Request::GetProfile]);
    let mut replies = frames(&mut server);
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Error(Error::NoSession))
    );
}

#[test]
fn another_version_is_refused() {
    let mut server = Server::new(IDENTITY);
    let mut engine = mock_engine(0);
    send(
        &mut server,
        &mut engine,
        &[Request::Hello {
            protocol: VERSION + 1,
        }],
    );
    let mut replies = frames(&mut server);
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Error(Error::Version(VERSION)))
    );
    assert!(!server.in_session());
    // No session, but a host heard: the backend closes when it leaves, so
    // that the next host does not read this one's refusal as its own.
    assert!(server.needs_close());
    server.close(&mut engine);
    assert!(!server.needs_close());
}

#[test]
fn a_hello_of_another_version_ends_an_open_session() {
    // Another host took the port: its requests must not be served in a
    // layout it does not speak, nor the first host's outputs stay forced
    // (issue #83).
    let (mut server, mut engine) = opened();
    send(
        &mut server,
        &mut engine,
        &[
            Request::ForceOutput {
                channel: 0,
                millivolts: Some(-500),
            },
            Request::Stream { every_ticks: 1 },
            // The first host's replies are still queued when it comes.
            Request::Hello {
                protocol: VERSION + 1,
            },
            Request::GetProfile,
        ],
    );
    let mut queued = frames(&mut server);
    let replies: Vec<Reply<'_>> = queued
        .iter_mut()
        .map(|frame| decode(frame).unwrap())
        .collect();
    assert_eq!(
        replies,
        [
            Reply::Done,
            Reply::Done,
            Reply::Error(Error::Version(VERSION)),
            Reply::Error(Error::NoSession),
        ],
        "the replies queued before stay, in order"
    );
    assert!(!server.in_session());
    assert!(server.needs_close(), "its replies are left for close");
    assert_eq!(engine.forced_outputs(), &[None; CV_CHANNELS]);
    let report = engine.tick();
    server.after_tick(&report, &mut engine);
    assert_eq!(frames(&mut server), Vec::<Vec<u8>>::new(), "no sample");
}

#[test]
fn the_profile_comes_from_the_engine_and_can_be_cleared() {
    let (mut server, mut engine) = opened();
    engine.tick();
    send(
        &mut server,
        &mut engine,
        &[
            Request::GetProfile,
            Request::ClearProfile,
            Request::GetProfile,
        ],
    );
    let mut replies = frames(&mut server);
    let Ok(Reply::Profile(before)) = decode::<Reply<'_>>(&mut replies[0]) else {
        panic!("no profile");
    };
    assert_eq!(before.stage(Stage::Tick).count(), 1);
    assert_eq!(decode::<Reply<'_>>(&mut replies[1]), Ok(Reply::Done));
    let Ok(Reply::Profile(after)) = decode::<Reply<'_>>(&mut replies[2]) else {
        panic!("no profile");
    };
    assert_eq!(after.stage(Stage::Tick).count(), 0);
}

#[test]
fn the_screensaver_waits_for_the_boot_to_end() {
    let mut server = Server::new(IDENTITY);
    let mut engine = mock_engine_at_boot(0);
    send(
        &mut server,
        &mut engine,
        &[
            Request::Hello { protocol: VERSION },
            Request::StartScreensaver,
        ],
    );
    let mut replies = frames(&mut server);
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[1]),
        Ok(Reply::Error(Error::Busy))
    );
    assert!(!engine.screensaver_is_on());
}

#[test]
fn the_screensaver_starts_at_the_host_s_request() {
    let (mut server, mut engine) = opened();
    send(&mut server, &mut engine, &[Request::StartScreensaver]);
    let mut replies = frames(&mut server);
    assert_eq!(decode::<Reply<'_>>(&mut replies[0]), Ok(Reply::Done));
    assert!(engine.screensaver_is_on());
}

#[test]
fn a_forced_output_reaches_the_engine_and_a_bad_channel_is_refused() {
    let (mut server, mut engine) = opened();
    send(
        &mut server,
        &mut engine,
        &[
            Request::ForceOutput {
                channel: 2,
                millivolts: Some(1_000),
            },
            Request::ForceOutput {
                channel: 4,
                millivolts: Some(1_000),
            },
        ],
    );
    let mut replies = frames(&mut server);
    assert_eq!(decode::<Reply<'_>>(&mut replies[0]), Ok(Reply::Done));
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[1]),
        Ok(Reply::Error(Error::BadChannel))
    );
    assert_eq!(engine.forced_outputs()[2], Some(1_000));
}

#[test]
fn closing_the_session_releases_the_outputs_and_stops_the_stream() {
    let (mut server, mut engine) = opened();
    send(
        &mut server,
        &mut engine,
        &[
            Request::ForceOutput {
                channel: 0,
                millivolts: Some(-500),
            },
            Request::Stream { every_ticks: 1 },
        ],
    );
    server.close(&mut engine);
    assert_eq!(engine.forced_outputs(), &[None; CV_CHANNELS]);
    let report = engine.tick();
    server.after_tick(&report, &mut engine);
    assert_eq!(frames(&mut server), Vec::<Vec<u8>>::new());
}

#[test]
fn the_stream_samples_every_nth_tick() {
    let (mut server, mut engine) = opened();
    send(
        &mut server,
        &mut engine,
        &[Request::Stream { every_ticks: 3 }],
    );
    let _ = frames(&mut server);
    engine.parts_mut().2.set(TriggerChannel::Two, true);
    engine.force_output(CvChannel::One, Some(1_234));
    for _ in 0..9 {
        let report = engine.tick();
        server.after_tick(&report, &mut engine);
    }
    let mut samples = frames(&mut server);
    assert_eq!(samples.len(), 3);
    let Ok(Reply::Sample(sample)) = decode::<Reply<'_>>(&mut samples[2]) else {
        panic!("no sample");
    };
    assert_eq!(sample.tick, 9);
    assert_eq!(sample.cv_out[0], 1_234);
    assert_eq!(sample.triggers, 0b0010);
}

#[test]
fn the_screen_comes_as_eight_pages_of_the_framebuffer() {
    let (mut server, mut engine) = opened();
    engine.tick();
    let expected = *engine.parts_mut().4.frame_mut().as_bytes();
    send(&mut server, &mut engine, &[Request::GetScreen]);
    let replies = frames(&mut server);
    assert_eq!(replies.len(), usize::from(SCREEN_PAGES));
    let mut screen = Vec::new();
    for (index, mut frame) in replies.into_iter().enumerate() {
        let Ok(Reply::ScreenPage { page, bytes }) = decode::<Reply<'_>>(&mut frame) else {
            panic!("no page");
        };
        assert_eq!(usize::from(page), index);
        screen.extend_from_slice(bytes);
    }
    assert_eq!(screen, expected);
}

#[test]
fn a_reboot_is_requested_once_or_refused_where_it_cannot_be_done() {
    let (mut server, mut engine) = opened();
    send(&mut server, &mut engine, &[Request::RebootToLoader]);
    assert!(server.take_reboot_request());
    assert!(!server.take_reboot_request());

    let mut server = Server::new(Identity {
        can_reboot: false,
        ..IDENTITY
    });
    send(
        &mut server,
        &mut engine,
        &[
            Request::Hello { protocol: VERSION },
            Request::RebootToLoader,
        ],
    );
    let mut replies = frames(&mut server);
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[1]),
        Ok(Reply::Error(Error::Unsupported))
    );
    assert!(!server.take_reboot_request());
}

#[test]
fn a_garbled_frame_gets_an_error_and_the_session_goes_on() {
    let (mut server, mut engine) = opened();
    server.receive(&[0x55, 0x01, 0], &mut engine);
    send(&mut server, &mut engine, &[Request::ClearProfile]);
    let mut replies = frames(&mut server);
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Error(Error::Malformed))
    );
    assert_eq!(decode::<Reply<'_>>(&mut replies[1]), Ok(Reply::Done));
}

#[test]
fn the_screen_is_captured_upright_whatever_the_mounting() {
    use oc_core::settings::Settings;

    let (mut server, mut engine) = opened();
    let mut settings = Settings::DEFAULT;
    settings.display.rotated = true;
    engine.apply_settings(settings);
    engine.tick();
    // The frame as sent is turned; what the module shows is it turned back.
    let mut upright = engine.parts_mut().4.frame_mut().clone();
    upright.rotate_half_turn();
    let upright = *upright.as_bytes();
    assert_ne!(
        *engine.parts_mut().4.frame_mut().as_bytes(),
        upright,
        "sent turned"
    );

    send(&mut server, &mut engine, &[Request::GetScreen]);
    let mut screen = Vec::new();
    for mut frame in frames(&mut server) {
        let Ok(Reply::ScreenPage { bytes, .. }) = decode::<Reply<'_>>(&mut frame) else {
            panic!("no page");
        };
        screen.extend_from_slice(bytes);
    }
    assert_eq!(screen, upright);
}

/// What one request queues, in bytes, the queue drained before.
fn burst(server: &mut Server, engine: &mut MockEngine, request: &Request) -> usize {
    let _ = frames(server);
    send(server, engine, &[*request]);
    server.outgoing().len()
}

#[test]
fn every_request_s_replies_fit_the_room_kept_for_them() {
    use oc_core::apps::AppId;
    use oc_protocol::Target;
    use oc_protocol::server::REPLY_ROOM;

    let (mut server, mut engine) = opened();
    engine.tick();
    let mut requests = vec![
        Request::GetScreen,
        Request::ListApps,
        Request::ListInstances,
    ];
    for app in AppId::ALL {
        let index = u8::try_from(app.index()).unwrap();
        requests.push(Request::DescribeApp {
            app: Target::App(index),
        });
    }
    for request in &requests {
        let bytes = burst(&mut server, &mut engine, request);
        assert!(bytes <= REPLY_ROOM, "{request:?}: {bytes} bytes");
    }
    assert_eq!(server.outgoing().dropped(), 0);
}

#[test]
fn every_cell_at_its_fullest_fits_the_room_kept_for_a_listing() {
    use oc_core::apps::InputSource;
    use oc_core::shared::cell::{CellId, CellKind, CellSettings, LfoShape};
    use oc_core::shared::clock::Ratio;
    use oc_protocol::server::REPLY_ROOM;

    let (mut server, mut engine) = opened();
    // Every setting off its default, at what takes the most room.
    let fullest = CellSettings {
        kind: CellKind::Vca,
        number: -9_999,
        volts_mv: -10_000,
        shape: LfoShape::Random,
        synced: true,
        rate_mhz: 99_000,
        ratio: Ratio::every(64).unwrap(),
        reset: InputSource::Clock(Ratio::times(24).unwrap()),
        bipolar: true,
        gated: true,
        input: InputSource::Clock(Ratio::every(64).unwrap()),
        attack_ms: 9_900,
        hold_ms: 9_800,
        decay_ms: 9_700,
        sustain: 99,
        release_ms: 9_600,
        signal: InputSource::Jack(3),
        ..CellSettings::DEFAULT
    };
    for cell in CellId::ALL {
        engine.apps_mut().set_cell(cell, fullest).unwrap();
    }
    engine.tick();
    let bytes = burst(&mut server, &mut engine, &Request::ListShared);
    assert!(
        bytes <= REPLY_ROOM,
        "{bytes} bytes for {} cells",
        CellId::ALL.len()
    );
    assert_eq!(server.outgoing().dropped(), 0);
}

#[test]
fn requests_sent_together_wait_for_room_and_lose_no_reply() {
    use oc_core::apps::AppId;
    use oc_protocol::Target;

    let (mut server, mut engine) = opened();
    engine.tick();
    let entropic = u8::try_from(AppId::Entropic.index()).unwrap();
    let describe = Request::DescribeApp {
        app: Target::App(entropic),
    };
    // Far more than the outgoing queue holds, sent before the host reads any.
    let requests = [
        Request::GetScreen,
        describe,
        Request::GetScreen,
        describe,
        Request::GetScreen,
        Request::ListInstances,
    ];
    send(&mut server, &mut engine, &requests);
    assert!(server.outgoing().len() < OUTGOING_BYTES);

    // The host reads; the server serves what waited each time it sends.
    let mut reader = FrameReader::new();
    let mut replies = Vec::new();
    while !server.outgoing().is_empty() {
        let piece = server.outgoing().peek(64).to_vec();
        server.outgoing().consume(piece.len());
        server.serve_waiting(&mut engine);
        for byte in piece {
            if let Some(frame) = reader.push(byte) {
                replies.push(frame.unwrap().to_vec());
            }
        }
    }
    assert_eq!(server.outgoing().dropped(), 0);
    let kinds: Vec<Kind> = replies.into_iter().map(Kind::of).collect();
    let count = |wanted: Kind| kinds.iter().filter(|&&kind| kind == wanted).count();
    assert_eq!(count(Kind::Page), 3 * usize::from(SCREEN_PAGES));
    assert_eq!(
        count(Kind::Done),
        3,
        "two descriptions and the list, each closed"
    );
    // The list comes last and whole: one entry per slot, then its done.
    let listed: Vec<Kind> = (0..MAX_INSTANCES)
        .map(Kind::Instance)
        .chain([Kind::Done])
        .collect();
    assert_eq!(kinds[kinds.len() - listed.len()..], listed);
}

/// What a reply is, for counting them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Page,
    Done,
    Instance(usize),
    Other,
}

impl Kind {
    fn of(mut frame: Vec<u8>) -> Self {
        match decode::<Reply<'_>>(&mut frame) {
            Ok(Reply::ScreenPage { .. }) => Self::Page,
            Ok(Reply::Done) => Self::Done,
            Ok(Reply::Instance { position, .. }) => Self::Instance(usize::from(position)),
            _ => Self::Other,
        }
    }
}

#[test]
fn the_stream_leaves_room_for_the_replies() {
    let (mut server, mut engine) = opened();
    send(
        &mut server,
        &mut engine,
        &[Request::Stream { every_ticks: 1 }],
    );
    let _ = frames(&mut server);
    // A host that does not read: the samples pile up, then stop.
    for _ in 0..1_000 {
        let report = engine.tick();
        server.after_tick(&report, &mut engine);
    }
    let piled = server.outgoing().len();
    assert!(piled > OUTGOING_BYTES / 2, "{piled} bytes of samples");

    send(&mut server, &mut engine, &[Request::GetScreen]);
    let pages = frames(&mut server)
        .into_iter()
        .filter_map(|mut frame| match decode::<Reply<'_>>(&mut frame) {
            Ok(Reply::ScreenPage { page, .. }) => Some(page),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(pages, (0..SCREEN_PAGES).collect::<Vec<_>>());
}
