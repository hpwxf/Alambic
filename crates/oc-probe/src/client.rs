//! The host's side of a probe session, over any byte stream: the module's
//! second serial port in use, an in-memory loopback in the tests.
//!
//! Requests are answered in order; samples arrive on their own while a
//! stream is on, so waiting for an answer sets the samples it meets aside
//! for [`Client::next_sample`].
//!
//! Answers carry no request number: they are matched by their order. A
//! request left without its whole answer (a timeout, a port failure, an
//! answer of another shape) leaves the session out of step, and the next
//! request first sends a `Hello` and drops everything up to its answer, the
//! late answers included (issue #83): the module never drops a reply, so
//! they all come, and come before it.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read, Write};

use oc_core::framebuffer::LEN;
use oc_core::platform::{CvChannel, MilliVolts};
use oc_protocol::{
    Assign, CellSettings, ClockSettings, Error, FrameReader, Group, InputSource, MAX_FRAME,
    ParamKind, ParamValue, Profile, Reply, Request, SCREEN_PAGES, STATE_CHUNK, Sample, SlotContent,
    SlotOp, Stored, Target, VERSION, decode, encode,
};

/// How many of the port's timeouts a write to the module's flash may take
/// before its answer (journal/D-060): an erase takes tens of milliseconds,
/// and a save may first move what a full sector holds, then erase. Ten of
/// the serial port's 500 ms are far past either, far short of a user's
/// patience. Counted rather than timed: the browser's tool shares this
/// client, and has no clock there.
pub const STORE_PATIENCE: u32 = 10;

/// The index of `NOTHING`, what an empty slot runs (journal/D-046).
#[expect(
    clippy::cast_possible_truncation,
    reason = "the apps fit a byte: the protocol names them by one"
)]
const NOTHING: u8 = oc_core::apps::AppId::Nothing.index() as u8;

/// What went wrong talking to the module.
#[derive(Debug)]
pub enum ProbeError {
    /// The port failed.
    Io(io::Error),
    /// Nothing came back in time.
    Timeout,
    /// The module refused the request.
    Refused(Error),
    /// The module answered something else than the request calls for.
    Unexpected(&'static str),
}

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "serial port: {error}"),
            Self::Timeout => f.write_str("no answer from the module"),
            Self::Refused(Error::Version(module)) => write!(
                f,
                "the module speaks protocol {module}, this tool {VERSION}: flash a matching firmware"
            ),
            Self::Refused(error) => write!(f, "the module refused: {error:?}"),
            Self::Unexpected(wanted) => write!(f, "unexpected answer, wanted {wanted}"),
        }
    }
}

impl std::error::Error for ProbeError {}

impl From<io::Error> for ProbeError {
    fn from(error: io::Error) -> Self {
        if matches!(
            error.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
        ) {
            Self::Timeout
        } else {
            Self::Io(error)
        }
    }
}

/// Short for this module's results.
pub type Result<T> = std::result::Result<T, ProbeError>;

/// Who answered the hello.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleInfo {
    /// Firmware version.
    pub firmware: String,
    /// Build identifier.
    pub build: String,
}

/// One applet, as the module lists it (journal/D-043).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    /// Its index, which names it in every other request.
    pub index: u8,
    /// Its name, as the app menu lists it.
    pub name: String,
    /// Whether it drives the outputs and the screen now.
    pub running: bool,
}

/// One parameter or observable of an applet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecEntry {
    /// Its index in its list.
    pub index: u8,
    /// Its name, which finds it whatever another setting does to its label.
    pub name: String,
    /// How the screen labels it now.
    pub label: String,
    /// What values it takes.
    pub kind: ParamKind,
    /// A choice's names, in order; empty otherwise.
    pub choices: Vec<String>,
    /// Whether it takes a CV input.
    pub assignable: bool,
    /// Whether it acts now: false for a face of a setting the screen does
    /// not show.
    pub active: bool,
    /// Its value when described; `None` for an observable not known yet.
    pub value: Option<ParamValue>,
    /// Its CV input when described; `None` for a parameter that takes none
    /// and for an observable (journal/D-045).
    pub input: Option<InputEntry>,
}

/// The CV input of an assignable parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputEntry {
    /// The input and how its signal is shaped.
    pub assign: Assign,
    /// The signal that sweeps the parameter end to end when it follows its
    /// input, from which `CENTER` fits an input to it.
    pub sweep: Option<(MilliVolts, MilliVolts)>,
    /// Whether the parameter takes the number of a cell that gives one
    /// (journal/D-new-shared-sources).
    pub numbers: bool,
}

/// One output an applet writes, which its routing sends to a jack or
/// nowhere (journal/D-046).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputPortEntry {
    /// Its name, as the routing page shows it.
    pub name: String,
    /// Whether it carries a level, which an instance's input can read
    /// (journal/D-048).
    pub level: bool,
}

/// One input an applet reads by itself, which its routing plugs into a
/// jack (journal/D-046).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputPortEntry {
    /// Its name, as the routing page shows it.
    pub name: String,
    /// Whether it reads a trigger rather than a CV.
    pub trigger: bool,
}

/// Everything an applet declares, with its values when described.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppDescription {
    /// What it is set by.
    pub params: Vec<SpecEntry>,
    /// What it can be read for.
    pub observables: Vec<SpecEntry>,
    /// What it can be asked to do, by index.
    pub actions: Vec<String>,
    /// The outputs it writes, in the order of its lanes.
    pub outputs: Vec<OutputPortEntry>,
    /// The inputs it reads by itself.
    pub inputs: Vec<InputPortEntry>,
}

/// One running instance (journal/D-046).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceEntry {
    /// Its position on the panel, left to right.
    pub position: u8,
    /// Its applet's index.
    pub app: u8,
    /// Whether it has the screen and the panel.
    pub focused: bool,
    /// The output each output port goes to (0 for A), `None` for nowhere.
    pub outputs: [Option<u8>; 4],
    /// What each input port reads: a jack (0 for `CV1` or `TR1`) or a port
    /// of an instance (journal/D-048).
    pub inputs: [InputSource; 4],
    /// Whether each output port carries a level an instance can read
    /// (journal/D-048).
    pub levels: [bool; 4],
    /// Each output port's name, empty past the last: what another
    /// instance's input names it by (`1:NOTE`).
    pub names: [String; 4],
}

/// The module's clock (journal/D-new-shared-sources).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockEntry {
    /// What it is set to.
    pub settings: ClockSettings,
    /// The tempo it goes at, in beats per minute, once known.
    pub bpm: Option<u32>,
    /// Whether it runs.
    pub running: bool,
}

/// One of the module's cells (journal/D-new-shared-sources).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellEntry {
    /// Which one, 0 for `G1`.
    pub index: u8,
    /// What it is set to.
    pub settings: CellSettings,
    /// What it gives now: its number, or its level in millivolts.
    pub value: i32,
}

/// What the module's applets share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedEntry {
    /// Its clock.
    pub clock: ClockEntry,
    /// Its cells, in order.
    pub cells: Vec<CellEntry>,
}

impl AppDescription {
    /// Adds a parameter or an observable, in the order the module sends them.
    pub fn add_spec(&mut self, group: Group, spec: SpecEntry) {
        match group {
            Group::Param => self.params.push(spec),
            Group::Observable => self.observables.push(spec),
        }
    }

    /// Adds a choice's next name to the entry it follows.
    ///
    /// # Errors
    ///
    /// When it does not follow that entry, the order the module keeps.
    pub fn add_choice_name(
        &mut self,
        group: Group,
        index: u8,
        name: String,
    ) -> std::result::Result<(), &'static str> {
        let list = match group {
            Group::Param => &mut self.params,
            Group::Observable => &mut self.observables,
        };
        match list.last_mut() {
            Some(spec) if spec.index == index => {
                spec.choices.push(name);
                Ok(())
            }
            _ => Err("a name after its choice"),
        }
    }

    /// Gives parameter `index` the input that follows its entry.
    ///
    /// # Errors
    ///
    /// When it does not follow that parameter, the order the module keeps.
    pub fn add_input(
        &mut self,
        index: u8,
        input: InputEntry,
    ) -> std::result::Result<(), &'static str> {
        match self.params.last_mut() {
            Some(spec) if spec.index == index && spec.assignable => {
                spec.input = Some(input);
                Ok(())
            }
            _ => Err("an input after its parameter"),
        }
    }
}

/// An answer, copied out of the frame it was decoded from.
enum Answer {
    Hello(ModuleInfo),
    Profile(Box<Profile>),
    ScreenPage {
        page: u8,
        bytes: Vec<u8>,
    },
    Done,
    App(AppEntry),
    Spec(Group, SpecEntry),
    ChoiceName {
        group: Group,
        index: u8,
        name: String,
    },
    Action(String),
    Value(ParamValue),
    Observed(Option<ParamValue>),
    Input(u8, InputEntry),
    Port {
        output: bool,
        name: String,
        trigger: bool,
        level: bool,
    },
    Instance(InstanceEntry),
    State {
        total: u16,
        offset: u16,
        bytes: Vec<u8>,
    },
    Slot(u8, SlotContent),
    Stored(Stored),
    Clock(ClockEntry),
    Cell(CellEntry),
}

/// A session with one module.
#[derive(Debug)]
pub struct Client<T> {
    port: T,
    reader: FrameReader,
    received: VecDeque<u8>,
    samples: VecDeque<Sample>,
    /// Whether a request was left without its whole answer: what comes
    /// next may be the rest of it, so the next request resynchronises
    /// first ([`Self::resync`]).
    stale: bool,
    /// The `Hello`s sent whose answer has not been read yet: a resync waits
    /// for them all, its own last, so that a late answer to a timed out
    /// `Hello` is not taken for its own.
    owed_hellos: usize,
}

impl<T: Read + Write> Client<T> {
    /// Wraps an open port; nothing is sent until [`Self::hello`].
    pub fn new(port: T) -> Self {
        Self {
            port,
            reader: FrameReader::new(),
            received: VecDeque::new(),
            samples: VecDeque::new(),
            stale: false,
            owed_hellos: 0,
        }
    }

    /// Gives the port back, ending the session from this side.
    pub fn into_inner(self) -> T {
        self.port
    }

    /// Opens the session and checks both sides speak the same protocol.
    ///
    /// # Errors
    ///
    /// A port failure, no answer, or another protocol version.
    pub fn hello(&mut self) -> Result<ModuleInfo> {
        match self.ask(&Request::Hello { protocol: VERSION })? {
            Answer::Hello(info) => Ok(info),
            _ => Err(self.unexpected("hello")),
        }
    }

    /// The engine's profile.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn profile(&mut self) -> Result<Profile> {
        match self.ask(&Request::GetProfile)? {
            Answer::Profile(profile) => Ok(*profile),
            _ => Err(self.unexpected("profile")),
        }
    }

    /// Forgets the profile's durations.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn clear_profile(&mut self) -> Result<()> {
        self.done(&Request::ClearProfile)
    }

    /// Asks for a sample every `every_ticks` ticks; zero stops.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn stream(&mut self, every_ticks: u16) -> Result<()> {
        self.done(&Request::Stream { every_ticks })?;
        if every_ticks == 0 {
            self.samples.clear();
        }
        Ok(())
    }

    /// The next sample of the stream.
    ///
    /// # Errors
    ///
    /// A port failure, or no sample in time.
    pub fn next_sample(&mut self) -> Result<Sample> {
        loop {
            if let Some(sample) = self.samples.pop_front() {
                return Ok(sample);
            }
            // An answer here belongs to no request: dropped.
            let _ = self.next_message()?;
        }
    }

    /// Holds `channel` at `millivolts`, or releases it (`None`), for as long
    /// as the session lasts.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn force_output(
        &mut self,
        channel: CvChannel,
        millivolts: Option<MilliVolts>,
    ) -> Result<()> {
        let channel = u8::try_from(channel.index()).unwrap_or(u8::MAX);
        self.done(&Request::ForceOutput {
            channel,
            millivolts,
        })
    }

    /// The screen, as it reads on the module, in the controller's byte order.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`], or a page missing.
    pub fn screen(&mut self) -> Result<[u8; LEN]> {
        self.send(&Request::GetScreen)?;
        let mut screen = [0; LEN];
        let page_bytes = LEN / usize::from(SCREEN_PAGES);
        for expected in 0..SCREEN_PAGES {
            match self.next_answer()? {
                Answer::ScreenPage { page, bytes }
                    if page == expected && bytes.len() == page_bytes =>
                {
                    let start = usize::from(page) * page_bytes;
                    screen[start..start + page_bytes].copy_from_slice(&bytes);
                }
                _ => return Err(self.unexpected("the next screen page")),
            }
        }
        Ok(screen)
    }

    /// Restarts the module into its bootloader. The port goes away with it.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; a secure chip refuses.
    pub fn reboot_to_loader(&mut self) -> Result<()> {
        self.done(&Request::RebootToLoader)
    }

    /// Every applet the module runs, in its order.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn apps(&mut self) -> Result<Vec<AppEntry>> {
        self.send(&Request::ListApps)?;
        let mut apps = Vec::new();
        loop {
            match self.next_answer()? {
                Answer::App(app) => apps.push(app),
                Answer::Done => return Ok(apps),
                _ => return Err(self.unexpected("an applet")),
            }
        }
    }

    /// What applet `app` declares, with its values now: an applet's index
    /// names its first instance (or a fresh one while none runs), a
    /// [`Target::Instance`] one instance.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no applet at that index.
    pub fn describe(&mut self, app: impl Into<Target>) -> Result<AppDescription> {
        self.send(&Request::DescribeApp { app: app.into() })?;
        let mut description = AppDescription::default();
        loop {
            match self.next_answer()? {
                Answer::Spec(group, spec) => description.add_spec(group, spec),
                Answer::ChoiceName { group, index, name } => description
                    .add_choice_name(group, index, name)
                    .map_err(|wanted| self.unexpected(wanted))?,
                Answer::Action(name) => description.actions.push(name),
                Answer::Input(index, input) => description
                    .add_input(index, input)
                    .map_err(|wanted| self.unexpected(wanted))?,
                Answer::Port {
                    output: true,
                    name,
                    level,
                    ..
                } => description.outputs.push(OutputPortEntry { name, level }),
                Answer::Port {
                    output: false,
                    name,
                    trigger,
                    ..
                } => description.inputs.push(InputPortEntry { name, trigger }),
                Answer::Done => return Ok(description),
                _ => return Err(self.unexpected("a description")),
            }
        }
    }

    /// The value parameter `param` of applet `app` holds.
    ///
    /// # Errors
    ///
    /// As [`Self::describe`]; no such parameter.
    pub fn get_param(&mut self, app: impl Into<Target>, param: u8) -> Result<ParamValue> {
        match self.ask(&Request::GetParam {
            app: app.into(),
            param,
        })? {
            Answer::Value(value) => Ok(value),
            _ => Err(self.unexpected("a value")),
        }
    }

    /// Sets parameter `param` of applet `app`, as a detent would: what the
    /// applet applied, which another setting may have narrowed.
    ///
    /// # Errors
    ///
    /// As [`Self::get_param`]; a value of another kind or out of range.
    pub fn set_param(
        &mut self,
        app: impl Into<Target>,
        param: u8,
        value: ParamValue,
    ) -> Result<ParamValue> {
        match self.ask(&Request::SetParam {
            app: app.into(),
            param,
            value,
        })? {
            Answer::Value(value) => Ok(value),
            _ => Err(self.unexpected("a value")),
        }
    }

    /// Observable `index` of applet `app` now, `None` while unknown.
    ///
    /// # Errors
    ///
    /// As [`Self::get_param`].
    pub fn observe(&mut self, app: impl Into<Target>, index: u8) -> Result<Option<ParamValue>> {
        match self.ask(&Request::Observe {
            app: app.into(),
            index,
        })? {
            Answer::Observed(value) => Ok(value),
            _ => Err(self.unexpected("an observed value")),
        }
    }

    /// Asks applet `app` for action `action`.
    ///
    /// # Errors
    ///
    /// As [`Self::get_param`].
    pub fn act(&mut self, app: impl Into<Target>, action: u8) -> Result<()> {
        self.done(&Request::Act {
            app: app.into(),
            action,
        })
    }

    /// Puts a fresh applet `app` in the slot at `instance`, or in the one
    /// with the focus (journal/D-046).
    ///
    /// # Errors
    ///
    /// As [`Self::describe`]; no such slot.
    pub fn select_app(&mut self, app: u8, instance: Option<u8>) -> Result<()> {
        self.done(&Request::SelectApp { app, instance })
    }

    /// The CV input parameter `param` of applet `app` takes.
    ///
    /// # Errors
    ///
    /// As [`Self::get_param`]; a parameter that takes none.
    pub fn get_assign(&mut self, app: impl Into<Target>, param: u8) -> Result<InputEntry> {
        match self.ask(&Request::GetAssign {
            app: app.into(),
            param,
        })? {
            Answer::Input(_, input) => Ok(input),
            _ => Err(self.unexpected("an input")),
        }
    }

    /// What applet `app` keeps beside its parameters (`MELODY`'s steps),
    /// read piece by piece; `None` for an applet with no such state
    /// (journal/D-050).
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no applet at that target.
    pub fn get_state(&mut self, app: impl Into<Target>) -> Result<Option<Vec<u8>>> {
        let app = app.into();
        let mut state = Vec::new();
        loop {
            let offset = u16::try_from(state.len()).unwrap_or(u16::MAX);
            match self.ask(&Request::GetState { app, offset }) {
                Ok(Answer::State {
                    total,
                    offset: at,
                    bytes,
                }) => {
                    if usize::from(at) != state.len()
                        || (bytes.is_empty() && state.len() < usize::from(total))
                    {
                        return Err(self.unexpected("the rest of a state"));
                    }
                    state.extend_from_slice(&bytes);
                    if state.len() >= usize::from(total) {
                        return Ok(Some(state));
                    }
                }
                Err(ProbeError::Refused(Error::Refused(oc_protocol::Refused::NoSuch))) => {
                    return Ok(None);
                }
                Err(error) => return Err(error),
                Ok(_) => return Err(self.unexpected("a state")),
            }
        }
    }

    /// Gives applet `app` back the state `state` read by [`Self::get_state`],
    /// piece by piece.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no applet at that target, one with no such
    /// state, or bytes it cannot read.
    pub fn set_state(&mut self, app: impl Into<Target>, state: &[u8]) -> Result<()> {
        let app = app.into();
        let pieces = state.chunks(STATE_CHUNK).count().max(1);
        for (index, piece) in state
            .chunks(STATE_CHUNK)
            .chain(
                // An empty state is still one, last, piece.
                core::iter::once(&[][..]).take(usize::from(state.is_empty())),
            )
            .enumerate()
        {
            let mut bytes = [0; STATE_CHUNK];
            bytes[..piece.len()].copy_from_slice(piece);
            let request = Request::SetState {
                app,
                offset: u16::try_from(index * STATE_CHUNK).unwrap_or(u16::MAX),
                length: u8::try_from(piece.len()).unwrap_or(0),
                bytes,
                last: index + 1 == pieces,
            };
            match self.ask(&request)? {
                Answer::Done => {}
                _ => return Err(self.unexpected("done")),
            }
        }
        Ok(())
    }

    /// Gives parameter `param` of applet `app` the CV input `assign`, as
    /// the submenu could: what the applet applied.
    ///
    /// # Errors
    ///
    /// As [`Self::get_assign`]; a value the submenu stops short of.
    pub fn set_assign(
        &mut self,
        app: impl Into<Target>,
        param: u8,
        assign: Assign,
    ) -> Result<InputEntry> {
        match self.ask(&Request::SetAssign {
            app: app.into(),
            param,
            assign,
        })? {
            Answer::Input(_, input) => Ok(input),
            _ => Err(self.unexpected("an input")),
        }
    }

    /// What each of the module's patch slots holds, in their order
    /// (journal/D-060).
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn slots(&mut self) -> Result<Vec<SlotContent>> {
        self.send(&Request::ListSlots)?;
        let mut slots = Vec::new();
        loop {
            match self.next_answer()? {
                Answer::Slot(slot, content) if usize::from(slot) == slots.len() => {
                    slots.push(content);
                }
                Answer::Done => return Ok(slots),
                _ => return Err(self.unexpected("a slot")),
            }
        }
    }

    /// Has the module write or read one of its patch slots, as its patch
    /// page does, and waits for the outcome, up to [`STORE_PATIENCE`]
    /// timeouts of the port.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no such slot, a request of the panel waiting
    /// ([`Error::Busy`]), or a module that stores nothing.
    pub fn slot(&mut self, op: SlotOp) -> Result<Stored> {
        self.stored(&Request::SlotOp(op))
    }

    /// Has the module store its settings, as `SAVE` on its settings screen
    /// does, and waits for the outcome, as [`Self::slot`].
    ///
    /// # Errors
    ///
    /// As [`Self::slot`].
    pub fn save_settings(&mut self) -> Result<Stored> {
        self.stored(&Request::SaveSettings)
    }

    /// Starts the module's screensaver, as its line of the global page
    /// does; any button or a turn of an encoder stops it.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; [`Error::Busy`] while the settings screen or the
    /// wizard is open.
    pub fn start_screensaver(&mut self) -> Result<()> {
        self.done(&Request::StartScreensaver)
    }

    /// Sends a write the module answers once its flash has done it: the
    /// port's own timeout passes, maybe several times, before the answer.
    fn stored(&mut self, request: &Request) -> Result<Stored> {
        self.send(request)?;
        let mut patience = STORE_PATIENCE;
        loop {
            match self.next_message() {
                Ok(Some(Answer::Stored(stored))) => return Ok(stored),
                Ok(Some(_)) => return Err(self.unexpected("a write's outcome")),
                Ok(None) => {}
                Err(ProbeError::Timeout) if patience > 1 => patience -= 1,
                Err(error) => {
                    if !matches!(error, ProbeError::Refused(_)) {
                        self.stale = true;
                    }
                    return Err(error);
                }
            }
        }
    }

    /// Every running instance, left to right (journal/D-046).
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn instances(&mut self) -> Result<Vec<InstanceEntry>> {
        self.send(&Request::ListInstances)?;
        let mut instances = Vec::new();
        loop {
            match self.next_answer()? {
                Answer::Instance(instance) => instances.push(instance),
                Answer::Done => return Ok(instances),
                _ => return Err(self.unexpected("an instance")),
            }
        }
    }

    /// Puts applet `app` in the first empty slot, left to right: the
    /// instance it now is. The slots are fixed (journal/D-046, revision of
    /// 2026-11-25): this only finds one holding `NOTHING`.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; [`ProbeError::Refused`] with
    /// [`Error::NoSuchApp`] when no slot is empty.
    pub fn add_instance(&mut self, app: u8) -> Result<InstanceEntry> {
        let free = self
            .instances()?
            .into_iter()
            .find(|instance| instance.app == NOTHING)
            .ok_or(ProbeError::Refused(Error::NoSuchApp))?;
        self.select_app(app, Some(free.position))?;
        self.instances()?
            .into_iter()
            .find(|instance| instance.position == free.position)
            .ok_or(ProbeError::Unexpected("an instance"))
    }

    /// Empties the slot at `instance`: `NOTHING` in it, its outputs free.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no such slot.
    pub fn remove_instance(&mut self, instance: u8) -> Result<()> {
        self.select_app(NOTHING, Some(instance))
    }

    /// Gives the screen and the panel to the instance at `instance`.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no such instance.
    pub fn focus(&mut self, instance: u8) -> Result<()> {
        self.done(&Request::Focus { instance })
    }

    /// Sends output port `port` of the instance at `instance` to `output`
    /// (0 for A), or nowhere: the instance as it now is.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; an output another port holds.
    pub fn set_route(
        &mut self,
        instance: u8,
        port: u8,
        output: Option<u8>,
    ) -> Result<InstanceEntry> {
        self.instance_answer(&Request::SetRoute {
            instance,
            port,
            output,
        })
    }

    /// Plugs input port `port` of the instance at `instance` into `source`,
    /// a jack of its kind or an instance's port: the instance as it
    /// now is.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no such port or jack, or a port it may not read.
    pub fn set_input(
        &mut self,
        instance: u8,
        port: u8,
        source: InputSource,
    ) -> Result<InstanceEntry> {
        self.instance_answer(&Request::SetInput {
            instance,
            port,
            source,
        })
    }

    /// The module's clock and its cells (journal/D-new-shared-sources).
    ///
    /// # Errors
    ///
    /// As [`Self::hello`].
    pub fn shared(&mut self) -> Result<SharedEntry> {
        let Answer::Clock(clock) = self.ask(&Request::ListShared)? else {
            return Err(self.unexpected("the clock"));
        };
        let mut cells = Vec::new();
        loop {
            match self.next_answer()? {
                Answer::Cell(cell) if usize::from(cell.index) == cells.len() => cells.push(cell),
                Answer::Done => return Ok(SharedEntry { clock, cells }),
                _ => return Err(self.unexpected("a cell")),
            }
        }
    }

    /// Sets the module's clock: the clock as it now is.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; a source it cannot read, a tempo it does not go at.
    pub fn set_clock(&mut self, settings: ClockSettings) -> Result<ClockEntry> {
        match self.ask(&Request::SetClock(settings))? {
            Answer::Clock(clock) => Ok(clock),
            _ => Err(self.unexpected("the clock")),
        }
    }

    /// Sets cell `cell` of the module, 0 for `G1`: the cell as it now is.
    ///
    /// # Errors
    ///
    /// As [`Self::hello`]; no such cell, a source it cannot read, a value out
    /// of its bounds.
    pub fn set_cell(&mut self, cell: u8, settings: CellSettings) -> Result<CellEntry> {
        match self.ask(&Request::SetCell { cell, settings })? {
            Answer::Cell(cell) => Ok(cell),
            _ => Err(self.unexpected("a cell")),
        }
    }

    fn instance_answer(&mut self, request: &Request) -> Result<InstanceEntry> {
        match self.ask(request)? {
            Answer::Instance(instance) => Ok(instance),
            _ => Err(self.unexpected("an instance")),
        }
    }

    fn done(&mut self, request: &Request) -> Result<()> {
        match self.ask(request)? {
            Answer::Done => Ok(()),
            _ => Err(self.unexpected("done")),
        }
    }

    fn ask(&mut self, request: &Request) -> Result<Answer> {
        self.send(request)?;
        self.next_answer()
    }

    /// Sends a request, once the session is in step again if a request
    /// before it was left without its whole answer.
    fn send(&mut self, request: &Request) -> Result<()> {
        if self.stale {
            self.resync()?;
        }
        self.write(request)
    }

    fn write(&mut self, request: &Request) -> Result<()> {
        let mut buffer = [0; MAX_FRAME];
        let frame = encode(request, &mut buffer).map_err(ProbeError::Refused)?;
        let written = self.port.write_all(frame);
        // Only a whole frame is answered: a `Hello` cut short is not owed.
        if written.is_ok() && matches!(request, Request::Hello { .. }) {
            self.owed_hellos += 1;
        }
        written.and_then(|()| self.port.flush()).map_err(|error| {
            // Part of the request may have gone: its answer may come.
            self.stale = true;
            error.into()
        })
    }

    /// Brings the session back in step: sends a `Hello` and drops every
    /// answer up to the last `Hello` owed, its own. The module answers in
    /// order and drops no reply, so whatever a request left behind comes
    /// before it. A timeout here leaves the session out of step, and the
    /// next request tries again, still owed the answers not come yet.
    ///
    /// A lone frame delimiter goes first: a request cut by a failed write
    /// ends there, refused as garbled, rather than swallow the `Hello` into
    /// one frame that might decode as a request and would leave its
    /// answer owed for ever. The module skips an empty frame.
    fn resync(&mut self) -> Result<()> {
        self.port.write_all(&[0]).and_then(|()| self.port.flush())?;
        self.write(&Request::Hello { protocol: VERSION })?;
        while self.owed_hellos > 0 {
            match self.next_message() {
                Ok(_) | Err(ProbeError::Refused(_) | ProbeError::Unexpected(_)) => {}
                Err(error) => return Err(error),
            }
        }
        self.stale = false;
        Ok(())
    }

    /// The error for an answer of another shape than the request calls
    /// for: the rest of it, or of the answer it belongs to, may follow.
    fn unexpected(&mut self, wanted: &'static str) -> ProbeError {
        self.stale = true;
        ProbeError::Unexpected(wanted)
    }

    /// The next answer that is not a sample; samples met on the way are
    /// set aside. A refusal is returned as an error; any other error leaves
    /// the request without its whole answer.
    fn next_answer(&mut self) -> Result<Answer> {
        loop {
            match self.next_message() {
                Ok(Some(answer)) => return Ok(answer),
                Ok(None) => {}
                Err(error) => {
                    if !matches!(error, ProbeError::Refused(_)) {
                        self.stale = true;
                    }
                    return Err(error);
                }
            }
        }
    }

    /// Reads one message: an answer, or `None` for a sample, set aside.
    fn next_message(&mut self) -> Result<Option<Answer>> {
        let mut frame = self.next_frame()?;
        let reply = decode::<Reply<'_>>(&mut frame)
            .map_err(|_| ProbeError::Unexpected("a frame that decodes"))?;
        let answer = match reply {
            Reply::Sample(sample) => {
                self.samples.push_back(sample);
                if self.samples.len() > 10_000 {
                    self.samples.pop_front();
                }
                return Ok(None);
            }
            Reply::Hello {
                firmware, build, ..
            } => {
                self.owed_hellos = self.owed_hellos.saturating_sub(1);
                Answer::Hello(ModuleInfo {
                    firmware: firmware.to_owned(),
                    build: build.to_owned(),
                })
            }
            Reply::Profile(profile) => Answer::Profile(Box::new(profile)),
            Reply::ScreenPage { page, bytes } => Answer::ScreenPage {
                page,
                bytes: bytes.to_vec(),
            },
            Reply::Done => Answer::Done,
            Reply::Error(error) => {
                if matches!(error, Error::Version(_)) {
                    // A `Hello`'s answer too.
                    self.owed_hellos = self.owed_hellos.saturating_sub(1);
                }
                return Err(ProbeError::Refused(error));
            }
            Reply::App {
                app, name, running, ..
            } => Answer::App(AppEntry {
                index: app,
                name: name.to_owned(),
                running,
            }),
            Reply::Spec {
                group,
                index,
                name,
                label,
                kind,
                assignable,
                active,
                value,
            } => Answer::Spec(
                group,
                SpecEntry {
                    index,
                    name: name.to_owned(),
                    label: label.to_owned(),
                    kind,
                    choices: Vec::new(),
                    assignable,
                    active,
                    value,
                    input: None,
                },
            ),
            Reply::ChoiceName {
                group, index, name, ..
            } => Answer::ChoiceName {
                group,
                index,
                name: name.to_owned(),
            },
            Reply::Action { name, .. } => Answer::Action(name.to_owned()),
            Reply::Value(value) => Answer::Value(value),
            Reply::Observed(value) => Answer::Observed(value),
            Reply::Assign {
                index,
                assign,
                sweep,
                numbers,
            } => Answer::Input(
                index,
                InputEntry {
                    assign,
                    sweep,
                    numbers,
                },
            ),
            reply @ (Reply::Port { .. } | Reply::Instance { .. } | Reply::State { .. }) => {
                instance_answer(&reply)
            }
            Reply::Slot { slot, content } => Answer::Slot(slot, content),
            Reply::Stored(stored) => Answer::Stored(stored),
            reply @ (Reply::Clock { .. } | Reply::Cell { .. }) => shared_answer(&reply),
        };
        Ok(Some(answer))
    }

    /// The next complete frame, read from the port as needed.
    fn next_frame(&mut self) -> Result<Vec<u8>> {
        loop {
            while let Some(byte) = self.received.pop_front() {
                match self.reader.push(byte) {
                    None => {}
                    Some(Ok(frame)) => return Ok(frame.to_vec()),
                    Some(Err(error)) => {
                        // A frame lost: what it belonged to is not whole.
                        self.stale = true;
                        return Err(ProbeError::Refused(error));
                    }
                }
            }
            let mut chunk = [0; 512];
            let count = self.port.read(&mut chunk)?;
            if count == 0 {
                return Err(ProbeError::Timeout);
            }
            self.received.extend(&chunk[..count]);
        }
    }
}

/// What a reply about the module's clock or one of its cells says.
fn shared_answer(reply: &Reply<'_>) -> Answer {
    match *reply {
        Reply::Clock {
            settings,
            bpm,
            running,
        } => Answer::Clock(ClockEntry {
            settings,
            bpm: (bpm > 0).then_some(bpm),
            running,
        }),
        Reply::Cell {
            cell,
            settings,
            value,
        } => Answer::Cell(CellEntry {
            index: cell,
            settings,
            value,
        }),
        _ => Answer::Done,
    }
}

/// What a reply about the instances says: a port of a description, an
/// instance and where its ports go, or a piece of an applet's own state.
fn instance_answer(reply: &Reply<'_>) -> Answer {
    match *reply {
        Reply::Port {
            output,
            name,
            trigger,
            level,
            ..
        } => Answer::Port {
            output,
            name: name.to_owned(),
            trigger,
            level,
        },
        Reply::Instance {
            position,
            app,
            focused,
            outputs,
            inputs,
            levels,
            names,
        } => Answer::Instance(InstanceEntry {
            position,
            app,
            focused,
            outputs,
            inputs,
            levels,
            names: names.map(str::to_owned),
        }),
        Reply::State {
            total,
            offset,
            bytes,
        } => Answer::State {
            total,
            offset,
            bytes: bytes.to_vec(),
        },
        _ => Answer::Done,
    }
}
