//! The module's side of the protocol: requests in, replies and samples out,
//! served from the engine (journal/D-029).
//!
//! The backend feeds it the bytes the host sent ([`Server::receive`]), calls
//! [`Server::after_tick`] once a tick for the stream, sends what
//! [`Server::outgoing`] holds, and closes the session when the host goes
//! away ([`Server::close`]). Everything a request changes goes through the
//! engine, so it behaves the same on every backend and is tested here, once.
//!
//! A reply is never dropped (journal/D-029, revision of 2026-12-06): the host
//! matches replies to its requests by their order and their number, so one
//! lost reply makes it read the next request's as the end of this one's. A
//! request waits in [`Server::receive`]'s inbox until the outgoing queue has
//! [`REPLY_ROOM`] free, and the stream's samples, which may be lost, leave
//! that room alone. A backend that reads the host only while
//! [`Server::has_room_for`] its next packet holds the host back.

use oc_core::Engine;
use oc_core::TickReport;
use oc_core::apps::InputSource;
use oc_core::apps::param::{Kind, ParamSpec, Refused};
use oc_core::apps::{
    App, AppHost, AppId, InputKind, Instance, MAX_INSTANCES, Port, PortSignal, STATE_MAX,
};
use oc_core::engine::Busy;
use oc_core::framebuffer::FrameBuffer;
use oc_core::modulation::Source;
use oc_core::modulation::pool::Assignments;
use oc_core::modulation::slots::slot_of;
use oc_core::patch::{PatchRequest, PatchSlot};
use oc_core::platform::{
    AnalogIn, AnalogOut, CV_CHANNELS, Clock, Controls, CvChannel, DigitalIn, Display,
    TriggerChannel,
};
use oc_core::shared::cell::CellId;

use crate::queue::ByteQueue;
use crate::{
    Assign, Error, FrameReader, Group, MAX_FRAME, ParamKind, Reply, Request, SCREEN_PAGES,
    STATE_CHUNK, STATE_REPLY_CHUNK, Sample, SlotOp, Stored, Target, VERSION, decode, encode,
};

/// Room for the frames waiting to go out: a full screen capture (eight
/// pages) and some samples behind it; the stream more than half of it,
/// past [`REPLY_ROOM`] and a frame.
pub const OUTGOING_BYTES: usize = 5_120;

/// The most one request's replies take in the outgoing queue, with a
/// margin: a request is served only once this much is free, and a sample is
/// queued only if it leaves this much free. The largest today is
/// `WEAVE`'s description, about 1.5 KiB, its four ports picking among
/// thirteen signals (`tests/server.rs` checks every applet's).
pub const REPLY_ROOM: usize = 1_792;

/// The largest piece a backend reads from the host at once: a USB
/// high-speed bulk packet, which the firmware takes whole only when
/// [`Server::has_room_for`] it.
pub const HOST_PACKET: usize = 512;

/// Room for the request bytes that wait for [`REPLY_ROOM`]: two
/// [`HOST_PACKET`]s, so that an empty inbox always lets a packet in and one
/// can still arrive while another waits. Smaller than a packet, the
/// firmware would never read the host at all.
pub const INBOX_BYTES: usize = 2 * HOST_PACKET;

const _: () = assert!(REPLY_ROOM + MAX_FRAME <= OUTGOING_BYTES);

/// What the module says about itself in [`Reply::Hello`], and what it can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    /// Firmware version.
    pub firmware: &'static str,
    /// Build identifier (journal/D-025).
    pub build: &'static str,
    /// Whether [`Request::RebootToLoader`] can be carried out here.
    pub can_reboot: bool,
    /// Whether the backend serves the engine's flash requests
    /// ([`oc_core::patch::serve`], the settings save), which
    /// [`Request::SlotOp`] and [`Request::SaveSettings`] wait for: a host
    /// without would wait for ever.
    pub can_store: bool,
}

/// A session with the host probe.
#[derive(Debug, Clone)]
pub struct Server {
    identity: Identity,
    reader: FrameReader,
    /// The host's bytes not served yet, waiting for room for their replies.
    inbox: ByteQueue<INBOX_BYTES>,
    outgoing: ByteQueue<OUTGOING_BYTES>,
    session: bool,
    /// Whether a host sent anything since the last [`Server::close`]: a
    /// hello refused leaves no session but bytes on both sides.
    heard: bool,
    stream_every: u16,
    since_sample: u16,
    reboot_requested: bool,
    /// An applet's own state as [`Request::SetState`] pieces bring it
    /// (journal/D-050), how much of it came, and for which applet: a piece
    /// for another one does not follow.
    state: [u8; STATE_MAX],
    state_len: usize,
    state_target: Option<Target>,
    /// The write the host asked for that waits for the backend
    /// (protocol 15): the requests behind it wait too, so that the
    /// replies keep their order.
    awaiting: Option<Write>,
}

/// A write to the flash the host waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    /// One of the patch slots ([`Request::SlotOp`]).
    Slot,
    /// The settings ([`Request::SaveSettings`]).
    Settings,
}

impl Server {
    /// No session yet.
    #[must_use]
    pub const fn new(identity: Identity) -> Self {
        Self {
            identity,
            reader: FrameReader::new(),
            inbox: ByteQueue::new(),
            outgoing: ByteQueue::new(),
            session: false,
            heard: false,
            stream_every: 0,
            since_sample: 0,
            reboot_requested: false,
            state: [0; STATE_MAX],
            state_len: 0,
            state_target: None,
            awaiting: None,
        }
    }

    /// Says whether [`Request::RebootToLoader`] can be carried out, once the
    /// backend knows (a server built as a constant cannot ask the chip).
    pub const fn set_can_reboot(&mut self, can_reboot: bool) {
        self.identity.can_reboot = can_reboot;
    }

    /// Whether a host opened a session.
    #[must_use]
    pub const fn in_session(&self) -> bool {
        self.session
    }

    /// Whether [`Self::close`] has anything to do: a session open, or a
    /// host heard since, whose bytes and replies would otherwise wait for
    /// the next host, a hello refused included. A backend closes on the
    /// host leaving only then, so that an idle port costs nothing.
    #[must_use]
    pub const fn needs_close(&self) -> bool {
        self.session || self.heard
    }

    /// The bytes waiting for the host.
    pub const fn outgoing(&mut self) -> &mut ByteQueue<OUTGOING_BYTES> {
        &mut self.outgoing
    }

    /// Whether the host asked to restart into the bootloader; true once.
    pub const fn take_reboot_request(&mut self) -> bool {
        core::mem::replace(&mut self.reboot_requested, false)
    }

    /// Whether [`Self::receive`] can take `count` more bytes: a backend
    /// that reads the host only then holds it back, rather than lose what
    /// it sent.
    #[must_use]
    pub const fn has_room_for(&self, count: usize) -> bool {
        self.inbox.free() >= count
    }

    /// Takes `bytes` from the host and serves the requests waiting, as far
    /// as the outgoing queue has room for their replies
    /// ([`Self::serve_waiting`]). Bytes past the inbox's room are lost:
    /// ask [`Self::has_room_for`] first.
    pub fn receive<A, O, D, C, K, S>(&mut self, bytes: &[u8], engine: &mut Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        self.heard |= !bytes.is_empty();
        let _ = self.inbox.push(bytes);
        self.serve_waiting(engine);
    }

    /// Serves the requests waiting in the inbox, one after the other, while
    /// the outgoing queue has [`REPLY_ROOM`] free: the others wait for the
    /// host to read. A backend calls it each time it sends, so that a
    /// request held back is served once there is room.
    pub fn serve_waiting<A, O, D, C, K, S>(&mut self, engine: &mut Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        while self.outgoing.free() >= REPLY_ROOM {
            if self.awaiting.is_some() {
                let Some(stored) = engine.take_host_outcome() else {
                    return;
                };
                let matching = matches!(
                    (self.awaiting, stored),
                    (Some(Write::Slot), Stored::Patch(_))
                        | (Some(Write::Settings), Stored::Settings(_))
                );
                debug_assert!(matching, "the engine kept the outcome of another write");
                self.awaiting = None;
                self.send(&Reply::Stored(stored));
                continue;
            }
            let Some(&byte) = self.inbox.peek(1).first() else {
                return;
            };
            self.inbox.consume(1);
            let request = match self.reader.push(byte) {
                None => continue,
                Some(Ok(frame)) => decode::<Request>(frame),
                Some(Err(error)) => Err(error),
            };
            match request {
                Ok(request) => self.serve(request, engine),
                Err(error) => self.send(&Reply::Error(error)),
            }
        }
    }

    /// Sends a sample when the stream asks for one on this tick.
    pub fn after_tick<A, O, D, C, K, S>(
        &mut self,
        report: &TickReport,
        engine: &mut Engine<A, O, D, C, K, S>,
    ) where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        if !self.session || self.stream_every == 0 {
            return;
        }
        self.since_sample += 1;
        if self.since_sample < self.stream_every {
            return;
        }
        self.since_sample = 0;
        // A sample may be lost, a reply may not: the samples leave the
        // replies their room.
        if self.outgoing.free() < REPLY_ROOM + MAX_FRAME {
            return;
        }
        let sample = sample(report, engine);
        self.send(&Reply::Sample(sample));
    }

    /// Ends the session: the stream stops, every forced output is released
    /// and what was waiting for the host is dropped.
    pub fn close<A, O, D, C, K, S>(&mut self, engine: &mut Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        self.end_session(engine);
        self.heard = false;
        self.reader = FrameReader::new();
        self.inbox.clear();
        self.outgoing.clear();
    }

    /// What the session held ends with it: the stream stops, every forced
    /// output is released and a state half brought is forgotten. The bytes
    /// queued either way are the caller's to keep or drop.
    fn end_session<A, O, D, C, K, S>(&mut self, engine: &mut Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        if self.session {
            for channel in CvChannel::ALL {
                engine.force_output(channel, None);
            }
        }
        if self.awaiting.is_some() {
            engine.forget_host_requests();
        }
        self.session = false;
        self.stream_every = 0;
        self.state_len = 0;
        self.state_target = None;
        self.awaiting = None;
    }

    /// Opens a session with a host that speaks `protocol`, if it is this
    /// one's.
    fn greet<A, O, D, C, K, S>(&mut self, protocol: u16, engine: &mut Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        if protocol == VERSION {
            self.session = true;
            self.send(&Reply::Hello {
                protocol: VERSION,
                firmware: self.identity.firmware,
                build: self.identity.build,
            });
        } else {
            // Another host, or another version of it, took the port: an
            // open session ends rather than serve it in a layout it does
            // not speak. The replies queued before stay, in order.
            self.end_session(engine);
            self.send(&Reply::Error(Error::Version(VERSION)));
        }
    }

    fn serve<A, O, D, C, K, S>(&mut self, request: Request, engine: &mut Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        if let Request::Hello { protocol } = request {
            self.greet(protocol, engine);
            return;
        }
        if !self.session {
            self.send(&Reply::Error(Error::NoSession));
            return;
        }
        let reply = match request {
            Request::Hello { .. } => return,
            Request::GetProfile => Reply::Profile(engine.profile().clone()),
            Request::ClearProfile => {
                engine.profile_mut().clear();
                Reply::Done
            }
            Request::Stream { every_ticks } => {
                self.stream_every = every_ticks;
                self.since_sample = 0;
                Reply::Done
            }
            Request::ForceOutput {
                channel,
                millivolts,
            } => match CvChannel::ALL.get(usize::from(channel)) {
                Some(&channel) => {
                    engine.force_output(channel, millivolts);
                    Reply::Done
                }
                None => Reply::Error(Error::BadChannel),
            },
            Request::GetScreen => {
                self.send_screen(engine);
                return;
            }
            Request::RebootToLoader => {
                if self.identity.can_reboot {
                    self.reboot_requested = true;
                    Reply::Done
                } else {
                    Reply::Error(Error::Unsupported)
                }
            }
            request @ (Request::ListApps
            | Request::DescribeApp { .. }
            | Request::GetParam { .. }
            | Request::SetParam { .. }
            | Request::Observe { .. }
            | Request::Act { .. }
            | Request::SelectApp { .. }
            | Request::GetAssign { .. }
            | Request::SetAssign { .. }
            | Request::ListInstances
            | Request::Focus { .. }
            | Request::SetRoute { .. }
            | Request::SetInput { .. }
            | Request::GetState { .. }
            | Request::SetState { .. }) => match self.serve_app(request, engine) {
                Some(reply) => reply,
                None => return,
            },
            Request::ListShared | Request::SetClock(_) | Request::SetCell { .. } => {
                self.serve_shared(request, engine.apps_mut())
            }
            Request::ListSlots => {
                let directory = engine.patch_directory();
                for slot in PatchSlot::ALL {
                    self.send(&Reply::Slot {
                        slot: slot_number(slot),
                        content: directory.content(slot),
                    });
                }
                Reply::Done
            }
            Request::SlotOp(op) => {
                match self.store(engine, Write::Slot, |engine| slot_op(engine, op)) {
                    Some(reply) => reply,
                    None => return,
                }
            }
            Request::StartScreensaver => match engine.start_screensaver_from_host() {
                Ok(()) => Reply::Done,
                Err(Busy) => Reply::Error(Error::Busy),
            },
            Request::SaveSettings => match self.store(engine, Write::Settings, |engine| {
                engine.request_save_from_host().map_err(|Busy| Error::Busy)
            }) {
                Some(reply) => reply,
                None => return,
            },
        };
        self.send(&reply);
    }

    /// Leaves a write with the engine through `ask` (protocol 15): `None`
    /// once asked, the reply waiting for the backend to serve it
    /// ([`Self::serve_waiting`]), or the refusal.
    fn store<A, O, D, C, K, S>(
        &mut self,
        engine: &mut Engine<A, O, D, C, K, S>,
        write: Write,
        ask: impl FnOnce(&mut Engine<A, O, D, C, K, S>) -> Result<(), Error>,
    ) -> Option<Reply<'static>>
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        if !self.identity.can_store {
            return Some(Reply::Error(Error::Unsupported));
        }
        match ask(engine) {
            Ok(()) => {
                self.awaiting = Some(write);
                None
            }
            Err(error) => Some(Reply::Error(error)),
        }
    }

    /// Serves a request about the applets (journal/D-043): its reply, or
    /// `None` when it sent several itself.
    fn serve_app<A, O, D, C, K, S>(
        &mut self,
        request: Request,
        engine: &mut Engine<A, O, D, C, K, S>,
    ) -> Option<Reply<'static>>
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        let reply = match request {
            Request::ListApps => {
                self.send_apps(engine);
                return None;
            }
            Request::DescribeApp { app } => {
                let mut fresh = None;
                if let Some((app, position)) = read_target(engine.apps(), app, &mut fresh) {
                    self.describe(engine.apps(), app, position);
                    return None;
                }
                Reply::Error(Error::NoSuchApp)
            }
            Request::GetParam { app, param } => match read_target(engine.apps(), app, &mut None) {
                Some((app, _)) => app
                    .get(usize::from(param))
                    .map_or(Reply::Error(Error::Refused(Refused::NoSuch)), Reply::Value),
                None => Reply::Error(Error::NoSuchApp),
            },
            Request::SetParam { app, param, value } => match write_target(engine.apps_mut(), app) {
                Some(app) => match app.set(usize::from(param), value) {
                    Ok(applied) => Reply::Value(applied),
                    Err(refused) => Reply::Error(Error::Refused(refused)),
                },
                None => Reply::Error(Error::NoSuchApp),
            },
            Request::Observe { app, index } => match read_target(engine.apps(), app, &mut None) {
                Some((app, position)) if usize::from(index) < app.observables().len() => {
                    let assigned = assignments(engine.apps(), position);
                    Reply::Observed(app.observe(usize::from(index), &assigned))
                }
                Some(_) => Reply::Error(Error::Refused(Refused::NoSuch)),
                None => Reply::Error(Error::NoSuchApp),
            },
            Request::Act { app, action } => match write_position(engine.apps(), app) {
                Some(position) => match engine.apps_mut().act(position, usize::from(action)) {
                    Ok(()) => Reply::Done,
                    Err(refused) => Reply::Error(Error::Refused(refused)),
                },
                None => Reply::Error(Error::NoSuchApp),
            },
            Request::SelectApp { app, instance } => match (app_id(app), instance) {
                (Some(id), None) => {
                    engine.select_app(id);
                    Reply::Done
                }
                (Some(id), Some(instance)) if engine.select_app_at(usize::from(instance), id) => {
                    Reply::Done
                }
                _ => Reply::Error(Error::NoSuchApp),
            },
            Request::GetState { app, offset } => {
                return self.send_state(engine.apps(), app, offset);
            }
            Request::SetState {
                app,
                offset,
                length,
                bytes,
                last,
            } => self.take_state(
                engine.apps_mut(),
                app,
                offset,
                &bytes[..usize::from(length).min(STATE_CHUNK)],
                last,
            ),
            Request::GetAssign { app, param } => match read_target(engine.apps(), app, &mut None) {
                Some((app, position)) => input_reply(engine.apps(), app, position, param),
                None => Reply::Error(Error::NoSuchApp),
            },
            Request::SetAssign { assign, .. } if !source_offered(engine.apps(), assign) => {
                Reply::Error(Error::Refused(Refused::NoSuch))
            }
            Request::SetAssign { app, param, assign } => {
                set_assign(engine.apps_mut(), app, param, assign)
            }
            Request::ListInstances
            | Request::Focus { .. }
            | Request::SetRoute { .. }
            | Request::SetInput { .. } => self.serve_instances(request, engine.apps_mut()),
            _ => Reply::Error(Error::Unsupported),
        };
        Some(reply)
    }

    /// Serves a request about the instances running (journal/D-046).
    fn serve_instances(&mut self, request: Request, apps: &mut AppHost) -> Reply<'static> {
        match request {
            Request::ListInstances => {
                for position in 0..MAX_INSTANCES {
                    if let Some(reply) = instance_reply(&*apps, position) {
                        self.send(&reply);
                    }
                }
                Reply::Done
            }
            Request::Focus { instance } => {
                if apps.set_focus(usize::from(instance)) {
                    Reply::Done
                } else {
                    Reply::Error(Error::NoSuchApp)
                }
            }
            Request::SetRoute {
                instance,
                port,
                output,
            } => {
                let output = match output {
                    Some(output) => match CvChannel::from_index(usize::from(output)) {
                        Some(channel) => Some(channel),
                        None => return Reply::Error(Error::BadChannel),
                    },
                    None => None,
                };
                let position = usize::from(instance);
                match apps.set_route(position, usize::from(port), output) {
                    Ok(_) => instance_reply(&*apps, position).unwrap_or(Reply::Done),
                    Err(Refused::NoSuch) if apps.at(position).is_none() => {
                        Reply::Error(Error::NoSuchApp)
                    }
                    Err(refused) => Reply::Error(Error::Refused(refused)),
                }
            }
            Request::SetInput {
                instance,
                port,
                source,
            } => {
                let position = usize::from(instance);
                match apps.set_input(position, usize::from(port), source) {
                    Ok(_) => instance_reply(&*apps, position).unwrap_or(Reply::Done),
                    Err(_) if apps.at(position).is_none() => Reply::Error(Error::NoSuchApp),
                    Err(refused) => Reply::Error(Error::Refused(refused)),
                }
            }
            _ => Reply::Error(Error::Unsupported),
        }
    }

    /// Serves a request about the module's clock and its cells
    /// (journal/D-new-shared-sources).
    fn serve_shared(&mut self, request: Request, apps: &mut AppHost) -> Reply<'static> {
        match request {
            Request::ListShared => {
                self.send(&clock_reply(apps));
                for cell in CellId::ALL {
                    self.send(&cell_reply(apps, cell));
                }
                Reply::Done
            }
            Request::SetClock(settings) => match apps.set_clock(settings) {
                Ok(()) => clock_reply(apps),
                Err(refused) => Reply::Error(Error::Refused(refused)),
            },
            Request::SetCell { cell, settings } => {
                let Some(cell) = CellId::new(usize::from(cell)) else {
                    return Reply::Error(Error::Refused(Refused::NoSuch));
                };
                match apps.set_cell(cell, settings) {
                    Ok(()) => cell_reply(apps, cell),
                    Err(refused) => Reply::Error(Error::Refused(refused)),
                }
            }
            _ => Reply::Error(Error::Unsupported),
        }
    }

    /// One [`Reply::App`] per applet, then [`Reply::Done`].
    fn send_apps<A, O, D, C, K, S>(&mut self, engine: &Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        for id in AppId::ALL {
            // An empty slot runs NOTHING: not an applet that runs.
            let running = id != AppId::Nothing && engine.apps().get(id).is_some();
            let mut fresh = None;
            let Some((app, _)) =
                read_target(engine.apps(), Target::App(count(id.index())), &mut fresh)
            else {
                continue;
            };
            self.send(&Reply::App {
                app: count(id.index()),
                name: app.name(),
                running,
                params: count(app.param_specs().len()),
                observables: count(app.observables().len()),
                actions: count(app.actions().len()),
            });
        }
        self.send(&Reply::Done);
    }

    /// Everything `app` declares, with the values it holds now, then
    /// [`Reply::Done`]; `position`, where it runs, finds its assignments in
    /// `apps` (journal/D-056), `None` for a fresh one.
    fn describe(&mut self, apps: &AppHost, app: &dyn App, position: Option<usize>) {
        for (index, spec) in app.param_specs().iter().enumerate() {
            let shown = Shown {
                label: app.param_label(index),
                active: app.param_active(index),
                value: app.get(index),
            };
            self.send_spec(Group::Param, index, spec, shown);
            self.send_input(apps, app, position, count(index));
        }
        for (index, spec) in app.observables().iter().enumerate() {
            let shown = Shown {
                label: spec.name,
                active: true,
                value: app.observe(index, &assignments(apps, position)),
            };
            self.send_spec(Group::Observable, index, spec, shown);
        }
        for (index, name) in app.actions().iter().enumerate() {
            self.send(&Reply::Action {
                index: count(index),
                name,
            });
        }
        for (index, port) in app.output_ports().iter().enumerate() {
            self.send(&Reply::Port {
                output: true,
                index: count(index),
                name: port.name(),
                trigger: false,
                level: port.signal() == PortSignal::Cv,
            });
        }
        for (index, port) in app.input_ports().iter().enumerate() {
            self.send(&Reply::Port {
                output: false,
                index: count(index),
                name: port.name,
                trigger: port.kind == InputKind::Trigger,
                level: false,
            });
        }
        self.send(&Reply::Done);
    }

    /// One [`Reply::Spec`], and the names of a choice after it.
    fn send_spec(&mut self, group: Group, index: usize, spec: &ParamSpec, shown: Shown<'_>) {
        self.send(&Reply::Spec {
            group,
            index: count(index),
            name: spec.name,
            label: shown.label,
            kind: ParamKind::of(spec),
            assignable: spec.assignable,
            active: shown.active,
            value: shown.value,
        });
        if let Kind::Choice(names) = spec.kind {
            for (choice, name) in names.iter().enumerate() {
                self.send(&Reply::ChoiceName {
                    group,
                    index: count(index),
                    choice: count(choice),
                    name,
                });
            }
        }
    }

    /// The [`Reply::Assign`] of parameter `param` of `app`, if it takes an
    /// input. Not inlined: a [`Reply`] is the size of its largest variant
    /// (the profile, ≈ 460 bytes), and built in [`Self::describe`] it would
    /// sit on its frame under every reply the description sends, on the
    /// deepest path of the main stack.
    #[inline(never)]
    fn send_input(&mut self, apps: &AppHost, app: &dyn App, position: Option<usize>, param: u8) {
        if slot_of(app.param_specs(), usize::from(param)).is_some() {
            self.send(&input_reply(apps, app, position, param));
        }
    }

    // Not inlined: its two copies of the framebuffer (2 KiB) would sit on
    // the frame of `Usb::serve` under every other request, `DescribeApp`
    // included, on the deepest path of the main stack (16 KiB).
    #[inline(never)]
    fn send_screen<A, O, D, C, K, S>(&mut self, engine: &mut Engine<A, O, D, C, K, S>)
    where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        // The frame last presented, not the framebuffer, which may hold the
        // screensaver's next frame partly drawn (journal/D-070).
        // It was sent turned and shifted for the panel's mounting; undone
        // here, so the capture reads as the module's face does.
        let screen = engine.settings().display;
        let (.., display) = engine.parts_mut();
        let mut upright = FrameBuffer::new();
        display.copy_shown(&mut upright);
        upright.shift_columns(-i32::from(screen.column_shift));
        if screen.rotated {
            upright.rotate_half_turn();
        }
        let frame = upright.as_bytes();
        for (page, bytes) in
            (0..SCREEN_PAGES).zip(frame.chunks(frame.len() / usize::from(SCREEN_PAGES)))
        {
            self.send(&Reply::ScreenPage { page, bytes });
        }
    }

    /// Sends the piece of `target`'s own state from `offset` (journal/D-050):
    /// `None` once sent, the refusal otherwise.
    fn send_state(
        &mut self,
        apps: &AppHost,
        target: Target,
        offset: u16,
    ) -> Option<Reply<'static>> {
        let mut fresh = None;
        let Some((app, _)) = read_target(apps, target, &mut fresh) else {
            return Some(Reply::Error(Error::NoSuchApp));
        };
        let mut buffer = [0; STATE_MAX];
        let Some(total) = app.save_state(&mut buffer) else {
            return Some(Reply::Error(Error::Refused(Refused::NoSuch)));
        };
        let start = usize::from(offset).min(total);
        let end = (start + STATE_REPLY_CHUNK).min(total);
        self.send(&Reply::State {
            total: u16::try_from(total).unwrap_or(u16::MAX),
            offset: u16::try_from(start).unwrap_or(u16::MAX),
            bytes: &buffer[start..end],
        });
        None
    }

    /// Keeps a piece of an applet's own state, and on the last one reads the
    /// whole back into `target` (journal/D-050). A piece that does not
    /// follow the last one, for the same target, or overflows
    /// [`STATE_MAX`], is refused and starts nothing: pieces begun for one
    /// applet never end in another's.
    fn take_state(
        &mut self,
        apps: &mut AppHost,
        target: Target,
        offset: u16,
        piece: &[u8],
        last: bool,
    ) -> Reply<'static> {
        let start = usize::from(offset);
        if start == 0 {
            self.state_len = 0;
            self.state_target = Some(target);
        }
        let end = start + piece.len();
        if start != self.state_len || self.state_target != Some(target) || end > STATE_MAX {
            self.state_len = 0;
            self.state_target = None;
            return Reply::Error(Error::Refused(Refused::OutOfRange));
        }
        self.state[start..end].copy_from_slice(piece);
        self.state_len = end;
        if !last {
            return Reply::Done;
        }
        let len = core::mem::take(&mut self.state_len);
        self.state_target = None;
        let state = &self.state[..len];
        match write_target(apps, target) {
            Some(app) => match app.load_state(state) {
                Ok(()) => Reply::Done,
                Err(refused) => Reply::Error(Error::Refused(refused)),
            },
            None => Reply::Error(Error::NoSuchApp),
        }
    }

    /// Queues one reply whole. A request is served only with
    /// [`REPLY_ROOM`] free, so a reply fits; a sample may not, and is
    /// dropped.
    fn send(&mut self, reply: &Reply<'_>) {
        let mut buffer = [0; MAX_FRAME];
        if let Ok(frame) = encode(reply, &mut buffer) {
            self.outgoing.push(frame);
        }
    }
}

/// What an entry looks like now, beside its descriptor.
#[derive(Debug, Clone, Copy)]
struct Shown<'a> {
    label: &'a str,
    active: bool,
    value: Option<oc_core::apps::param::ParamValue>,
}

/// The answer to a request about the input of parameter `param` of `app`: the
/// host's assignment where it runs at `position`, its default for a fresh one
/// (journal/D-056).
fn input_reply(
    apps: &AppHost,
    app: &dyn App,
    position: Option<usize>,
    param: u8,
) -> Reply<'static> {
    let index = usize::from(param);
    let Some(slot) = slot_of(app.param_specs(), index) else {
        return Reply::Error(Error::Refused(Refused::NoSuch));
    };
    let assign = match position.and_then(|position| apps.assignments(position)) {
        Some(assigned) => assigned.assign(slot),
        None => app
            .default_assigns()
            .iter()
            .find(|(default, _)| *default == slot)
            .map_or(Assign::NONE, |(_, assign)| *assign),
    };
    Reply::Assign {
        index: param,
        assign,
        sweep: app.assign_sweep(index),
        numbers: app.number_bounds(index).is_some(),
    }
}

/// Gives parameter `param` of the running applet `target` names the input
/// `assign`, through the host that keeps it (journal/D-056): the input it
/// now has, or why not.
fn set_assign(apps: &mut AppHost, target: Target, param: u8, assign: Assign) -> Reply<'static> {
    let Some(position) = write_position(apps, target) else {
        return Reply::Error(Error::NoSuchApp);
    };
    if let Err(refused) = apps.set_assign(position, usize::from(param), assign) {
        return Reply::Error(Error::Refused(refused));
    }
    match apps.at(position) {
        Some(app) => input_reply(apps, app, Some(position), param),
        None => Reply::Error(Error::NoSuchApp),
    }
}

/// The assignments of the instance at `position` in `apps`, none for a
/// fresh one.
fn assignments(apps: &AppHost, position: Option<usize>) -> Assignments<'_> {
    position
        .and_then(|position| apps.assignments(position))
        .unwrap_or(Assignments::none())
}

/// The applet `target` names: the instance at a position, or the first
/// running instance of a kind or, while none runs, a fresh one put in
/// `fresh`, what it would be once started (journal/D-046). One reference,
/// not a closure per request: a closure would be compiled once per branch.
fn read_target<'a>(
    apps: &'a AppHost,
    target: Target,
    fresh: &'a mut Option<Instance>,
) -> Option<(&'a dyn App, Option<usize>)> {
    match target {
        Target::Instance(position) => {
            let position = usize::from(position);
            Some((apps.at(position)?, Some(position)))
        }
        Target::App(app) => {
            let id = app_id(app)?;
            if let Some(position) = apps.position_of(id) {
                return Some((apps.at(position)?, Some(position)));
            }
            // Written in place, not built aside and moved in (issue #38).
            let instance = fresh.insert(Instance::NOTHING);
            instance.restart(id);
            Some((instance.app(), None))
        }
    }
}

/// The running applet `target` names, to change it: a write never reaches
/// a fresh one.
fn write_target(apps: &mut AppHost, target: Target) -> Option<&mut dyn App> {
    let position = write_position(apps, target)?;
    apps.at_mut(position)
}

/// Where the running applet `target` names runs.
fn write_position(apps: &AppHost, target: Target) -> Option<usize> {
    match target {
        Target::Instance(position) => {
            let position = usize::from(position);
            apps.at(position).map(|_| position)
        }
        Target::App(app) => apps.position_of(app_id(app)?),
    }
}

/// Whether an instance may read `assign`'s input: a jack, a port, its own or
/// another's, that carries a level (journal/D-048), or one of the module's
/// cells.
fn source_offered(apps: &AppHost, assign: Assign) -> bool {
    match assign.input {
        Some(Source::Lane { slot, port }) => {
            apps.bus().offers(usize::from(slot), usize::from(port))
        }
        Some(source) => source.is_known(),
        None => true,
    }
}

/// What the instance at `position` runs and where its ports go.
fn instance_reply(apps: &AppHost, position: usize) -> Option<Reply<'static>> {
    let app = apps.at(position)?;
    let route = apps.route_at(position)?;
    let inputs = apps.inputs_at(position)?;
    let ports = app.input_ports();
    let outputs = app.output_ports();
    Some(Reply::Instance {
        position: count(position),
        app: count(app.id().index()),
        focused: apps.focus() == position,
        outputs: core::array::from_fn(|lane| route.output(lane).map(|jack| count(jack.index()))),
        inputs: core::array::from_fn(|port| {
            ports
                .get(port)
                .and_then(|spec| inputs.source(spec.kind, spec.lane))
                .unwrap_or(InputSource::Jack(0))
        }),
        levels: core::array::from_fn(|port| {
            outputs
                .get(port)
                .is_some_and(|port| port.signal() == PortSignal::Cv)
        }),
        names: core::array::from_fn(|port| outputs.get(port).map_or("", Port::name)),
    })
}

/// The module's clock as it travels.
fn clock_reply(apps: &AppHost) -> Reply<'static> {
    Reply::Clock {
        settings: *apps.clock().settings(),
        bpm: apps.clock().bpm().unwrap_or(0),
        running: apps.clock().is_running(),
    }
}

/// One of the module's cells as it travels.
fn cell_reply(apps: &AppHost, cell: CellId) -> Reply<'static> {
    let reading = apps.cells().reading(cell);
    Reply::Cell {
        cell: count(cell.index()),
        settings: *apps.cells().settings(cell),
        value: reading.number().unwrap_or_else(|| reading.level()),
    }
}

fn app_id(app: u8) -> Option<AppId> {
    AppId::from_index(usize::from(app))
}

/// A list's length or index as it travels; no applet lists anywhere near
/// 255 of anything.
fn count(value: usize) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// The module's state on the tick `report` describes.
fn sample<A, O, D, C, K, S>(report: &TickReport, engine: &mut Engine<A, O, D, C, K, S>) -> Sample
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
{
    let codes = *engine.raw_codes();
    let inputs = engine.calibration().inputs;
    let mut cv_in = [0; CV_CHANNELS];
    for (index, millivolts) in cv_in.iter_mut().enumerate() {
        *millivolts = inputs[index].to_millivolts(codes[index]);
    }
    let (_, _, digital_in, ..) = engine.parts_mut();
    let triggers = TriggerChannel::ALL
        .into_iter()
        .enumerate()
        .filter(|&(_, channel)| digital_in.trigger_state(channel))
        .fold(0_u8, |bits, (index, _)| bits | (1 << index));
    Sample {
        tick: report.tick_count,
        micros: report.timestamp_micros,
        cv_in,
        cv_codes: codes,
        cv_out: report.cv_out,
        triggers,
    }
}

/// A slot's number as it travels.
fn slot_number(slot: PatchSlot) -> u8 {
    u8::try_from(slot.index()).expect("PATCH_SLOTS fits in a byte")
}

/// Leaves `op` with the engine for the backend.
fn slot_op<A, O, D, C, K, S>(engine: &mut Engine<A, O, D, C, K, S>, op: SlotOp) -> Result<(), Error>
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
{
    let slot = |number: u8| PatchSlot::new(usize::from(number)).ok_or(Error::NoSuchSlot);
    let request = match op {
        SlotOp::Save { slot: number, name } => PatchRequest::Save(slot(number)?, name),
        SlotOp::Load { slot: number } => PatchRequest::Load(slot(number)?),
        SlotOp::Rename { slot: number, name } => PatchRequest::Rename(slot(number)?, name),
        SlotOp::Delete { slot: number } => PatchRequest::Delete(slot(number)?),
    };
    engine
        .request_patch_from_host(request)
        .map_err(|Busy| Error::Busy)
}
