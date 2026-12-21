//! The messages the firmware and its host probe exchange on the module's
//! second USB serial port, and how they are framed (journal/D-029).
//!
//! Every message is encoded with `postcard` and framed with COBS: a frame
//! is the encoded bytes, none of them zero, followed by one zero byte. A
//! receiver that joins mid-stream, or loses bytes, resynchronises at the next
//! zero. [`FrameReader`] splits the incoming bytes into frames and
//! [`decode`] turns one into a message; [`encode`] does the reverse.
//!
//! The host speaks first ([`Request`]); the module answers with one
//! [`Reply`] per request, in order, and sends [`Reply::Sample`] on its own
//! while a stream is on. Both sides check [`VERSION`] in the hello exchange
//! and refuse to talk across versions rather than misread each other.
//!
//! The applets are reached through the same model the panel uses
//! (journal/D-043): [`Request::ListApps`] and [`Request::DescribeApp`] say
//! what each applet is set by, can be read for and can be asked to do, and
//! [`Request::SetParam`] goes through the bounds a detent goes through.
//! An applet is named by its index in the module's list, a parameter by its
//! index in the applet's. The CV input of an assignable parameter is read
//! and set the same way, by the parameter's index ([`Request::GetAssign`],
//! [`Request::SetAssign`], journal/D-045).
//!
//! The crate is `no_std` and allocation-free, so the firmware and the host
//! tool share the exact same types; replies borrow their text and bytes from
//! the frame they were decoded from.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(test)]
extern crate std;

pub mod queue;
pub mod server;

use serde::{Deserialize, Serialize};

use oc_core::apps::param::{Kind, ParamSpec, Unit};
pub use oc_core::apps::param::{ParamValue, Refused};
pub use oc_core::apps::{InputSource, MAX_INPUT_PORTS, MAX_OUTPUT_PORTS};
pub use oc_core::engine::Stored;
pub use oc_core::modulation::{Assign, Effect};
pub use oc_core::patch::{PatchName, SlotContent};
use oc_core::platform::{CV_CHANNELS, MilliVolts};
pub use oc_core::profile::Profile;
pub use oc_core::shared::cell::CellSettings;
pub use oc_core::shared::clock::ClockSettings;

/// Protocol version, raised on any change to a message's encoding: 11 for
/// an input that reads an instance's port and a port that says
/// whether it carries a level (journal/D-048); 12 for an applet's own
/// state, read and written for a patch file (journal/D-050); 13 for the age
/// of the CV conversions in the profile (journal/D-055); 14 for
/// [`Refused::Full`], an assignment the host's pool has no room for
/// (journal/D-056); 15 for the module's patch slots and its settings
/// stored at the host's request (journal/D-060, D-028); 16 for the
/// screensaver started at the host's request (journal/D-070); 17 for the
/// applets' indices, `RHYTHM` gone and `WEAVE` last (journal/D-073); 18 for
/// an assignment to a port, shaped from then on (journal/D-048), and for the
/// module's clock and its cells, read by an input or an assignment and set at
/// the host's request (journal/D-074); 19 for [`Reply::Assign`]
/// without the signal that sweeps its parameter, `CENTER` gone; 20 for the same
/// without whether its parameter takes a cell's number, every input setting
/// its parameter at first (journal/D-035); 21 for an [`Assign`] that holds
/// operations in place of a scale, a shift and two bounds (journal/D-035); 22
/// for a [`Reply::Instance`] with every input port of its applet, four until
/// then (journal/D-046); 23 for the same with every output port, an applet's
/// being no longer one per jack at most (journal/D-046); 24 for twelve cells
/// where there were eight, [`Request::ListShared`] answering each
/// (journal/D-074).
pub const VERSION: u16 = 24;

/// The most state bytes one [`Request::SetState`] carries.
pub const STATE_CHUNK: usize = 32;

/// The most state bytes one [`Reply::State`] carries.
pub const STATE_REPLY_CHUNK: usize = 64;

/// Longest frame either side sends or accepts, zero byte included. A
/// screen page (128 bytes) and a profile (a few hundred) both fit with room
/// for COBS's one byte in 254.
pub const MAX_FRAME: usize = 512;

/// Pages of a framebuffer, as [`Reply::ScreenPage`] sends them.
pub const SCREEN_PAGES: u8 = 8;

/// Which applet a request is about (protocol 9, journal/D-046).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// The first running instance, left to right, of the applet with this
    /// index in [`Request::ListApps`]; a description or a read of one that
    /// does not run reads a fresh one, what it would be once started.
    App(u8),
    /// The instance at this position on the panel, left to right
    /// ([`Request::ListInstances`]).
    Instance(u8),
}

impl From<u8> for Target {
    /// An applet's index: its first instance.
    fn from(app: u8) -> Self {
        Self::App(app)
    }
}

/// What the host asks.
///
/// A new variant goes last: `postcard` encodes a variant by its rank, and
/// a tool of any version must still open with `Hello`, read a module's
/// refusal of its version (`Reply::Error(Error::Version)`) and restart it
/// with `RebootToLoader`, whatever the module's version
/// (`tests/stable.rs`). From protocol 10 on these ranks never move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// Opens a session: the module answers [`Reply::Hello`].
    Hello {
        /// The host's [`VERSION`].
        protocol: u16,
    },
    /// The engine's profile since the boot splash ended or the last clear.
    GetProfile,
    /// Forgets the profile's durations.
    ClearProfile,
    /// Sends a [`Reply::Sample`] every `every_ticks` ticks; zero stops.
    Stream {
        /// Ticks between two samples.
        every_ticks: u16,
    },
    /// Holds one output at a level, overriding whatever drives it, or
    /// releases it (`None`). Every output is released when the session
    /// closes or the module restarts.
    ForceOutput {
        /// Output index, 0 for A to 3 for D.
        channel: u8,
        /// The level, or `None` to release.
        millivolts: Option<MilliVolts>,
    },
    /// The framebuffer as last presented, as [`SCREEN_PAGES`] replies, with
    /// the screen's rotation and shift undone: as it reads on the module.
    GetScreen,
    /// Restarts into the Teensy's bootloader, ready to be flashed.
    RebootToLoader,
    /// Every applet the module runs: one [`Reply::App`] each, then
    /// [`Reply::Done`].
    ListApps,
    /// What applet `app` is set by, can be read for and can be asked to do:
    /// one [`Reply::Spec`] per parameter then per observable, a
    /// [`Reply::ChoiceName`] after each choice for each of its names, a
    /// [`Reply::Assign`] after each assignable parameter, one
    /// [`Reply::Action`] per action, then [`Reply::Done`].
    DescribeApp {
        /// The applet.
        app: Target,
    },
    /// The value parameter `param` of applet `app` holds:
    /// [`Reply::Value`].
    GetParam {
        /// The applet.
        app: Target,
        /// The parameter's index.
        param: u8,
    },
    /// Sets parameter `param` of applet `app` as a detent would, within the
    /// same bounds: [`Reply::Value`] with what it applied. Other parameters
    /// may move with it (`App::set`); a host reads them back with
    /// [`Request::DescribeApp`].
    SetParam {
        /// The applet.
        app: Target,
        /// The parameter's index.
        param: u8,
        /// The value asked for.
        value: ParamValue,
    },
    /// Observable `index` of applet `app` now: [`Reply::Observed`].
    Observe {
        /// The applet.
        app: Target,
        /// The observable's index.
        index: u8,
    },
    /// Asks applet `app` for action `action`: [`Reply::Done`].
    Act {
        /// The applet.
        app: Target,
        /// The action's index.
        action: u8,
    },
    /// Puts a fresh applet `app` in the slot at `instance`, or in the one
    /// with the focus, as the app menu does; `NOTHING` empties it
    /// (journal/D-046): [`Reply::Done`], or [`Error::NoSuchApp`] for no such
    /// applet or slot.
    SelectApp {
        /// The applet's index.
        app: u8,
        /// The slot's position; `None` for the one with the focus.
        instance: Option<u8>,
    },
    /// The CV input parameter `param` of applet `app` takes:
    /// [`Reply::Assign`].
    GetAssign {
        /// The applet.
        app: Target,
        /// The parameter's index.
        param: u8,
    },
    /// Gives parameter `param` of applet `app` the CV input `assign`, within
    /// the bounds the submenu stops at: [`Reply::Assign`] with what it
    /// applied, or [`Refused::Full`] when the host's pool of assignments has
    /// no room for a new one (journal/D-056).
    SetAssign {
        /// The applet.
        app: Target,
        /// The parameter's index.
        param: u8,
        /// The input asked for.
        assign: Assign,
    },
    /// Every slot, `NOTHING` in an empty one: one [`Reply::Instance`] each,
    /// left to right, then [`Reply::Done`] (journal/D-046).
    ListInstances,
    /// Gives the screen and the panel to the instance at `instance`, as
    /// `up` and `down` do: [`Reply::Done`].
    Focus {
        /// Its position.
        instance: u8,
    },
    /// Sends output port `port` of the instance at `instance` to output
    /// `output` (0 for A), or nowhere: [`Reply::Instance`], or
    /// [`Refused::Taken`] for an output another port reaches.
    SetRoute {
        /// Its position.
        instance: u8,
        /// The port's index.
        port: u8,
        /// The output, or `None`.
        output: Option<u8>,
    },
    /// Plugs input port `port` of the instance at `instance` into a jack
    /// of its kind (0 for `CV1` or `TR1`) or a port that carries a level,
    /// its own or another instance's (protocol 11, journal/D-048), or, for
    /// a trigger input, the module's clock or its reset, or one of its cells
    /// (protocol 18, journal/D-074): [`Reply::Instance`].
    SetInput {
        /// Its position.
        instance: u8,
        /// The port's index.
        port: u8,
        /// What it reads.
        source: InputSource,
    },
    /// What applet `app` keeps beside its parameters, from byte `offset`
    /// (protocol 12, journal/D-050): [`Reply::State`].
    GetState {
        /// The applet.
        app: Target,
        /// The first byte wanted.
        offset: u16,
    },
    /// Bytes `offset` to `offset + length` of applet `app`'s own state; on
    /// the `last` piece, the module reads the whole back into the applet
    /// (protocol 12): [`Reply::Done`].
    SetState {
        /// The applet.
        app: Target,
        /// Where the piece goes; 0 starts a new state.
        offset: u16,
        /// How many of `bytes` count.
        length: u8,
        /// The piece, [`STATE_CHUNK`] bytes at most.
        bytes: [u8; STATE_CHUNK],
        /// Whether it is the last piece.
        last: bool,
    },
    /// What each of the module's patch slots holds (protocol 15,
    /// journal/D-060): one [`Reply::Slot`] each, then [`Reply::Done`].
    ListSlots,
    /// Writes or reads one of the module's patch slots, as the patch page
    /// does (protocol 15): [`Reply::Stored`] once the module has done it,
    /// between two ticks, the requests sent after it waiting meanwhile;
    /// [`Error::Busy`] while one of the panel waits.
    SlotOp(SlotOp),
    /// Stores the settings, as `SAVE` on the settings screen does
    /// (protocol 15, journal/D-028): [`Reply::Stored`] once done;
    /// [`Error::Busy`] while the settings screen or the wizard is open.
    SaveSettings,
    /// Starts the screensaver, as its line of the global page does
    /// (protocol 16, journal/D-070): [`Reply::Done`];
    /// [`Error::Busy`] while the settings screen or the wizard is open.
    StartScreensaver,
    /// The module's shared sources (protocol 18,
    /// journal/D-074): a [`Reply::Clock`], one
    /// [`Reply::Cell`] each, then [`Reply::Done`].
    ListShared,
    /// Sets the module's clock, within the bounds its page stops at
    /// (protocol 18): [`Reply::Clock`].
    SetClock(ClockSettings),
    /// Sets one of the module's cells, within the bounds its page stops at
    /// (protocol 18): [`Reply::Cell`].
    SetCell {
        /// The cell, 0 for `G1`.
        cell: u8,
        /// Everything it is set to, its kind first.
        settings: CellSettings,
    },
}

/// What [`Request::SlotOp`] does with a patch slot, numbered from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotOp {
    /// Writes the patch playing into the slot, under the name.
    Save {
        /// The slot.
        slot: u8,
        /// The patch's name.
        name: PatchName,
    },
    /// Puts the patch in the slot in the place of the one playing.
    Load {
        /// The slot.
        slot: u8,
    },
    /// Gives the patch in the slot a new name.
    Rename {
        /// The slot.
        slot: u8,
        /// The new name.
        name: PatchName,
    },
    /// Empties the slot.
    Delete {
        /// The slot.
        slot: u8,
    },
}

/// Which of an applet's lists a [`Reply::Spec`] or a [`Reply::ChoiceName`]
/// belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Group {
    /// Its parameters.
    Param,
    /// Its observables.
    Observable,
}

/// What values a parameter takes, as it travels: a choice's names follow
/// in [`Reply::ChoiceName`]s, so a reply borrows only one string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamKind {
    /// An integer from `min` to `max`, read with `decimals` digits after the
    /// point.
    Number {
        /// The least value.
        min: i32,
        /// The greatest value.
        max: i32,
        /// One detent's change on the panel.
        step: i32,
        /// Digits after the point when the value is read.
        decimals: u8,
        /// What it counts.
        unit: Unit,
    },
    /// One of `count` names.
    Choice {
        /// How many names.
        count: u8,
    },
    /// On or off.
    Toggle,
}

impl ParamKind {
    /// How `spec`'s values travel.
    #[must_use]
    pub fn of(spec: &ParamSpec) -> Self {
        match spec.kind {
            Kind::Number {
                min,
                max,
                step,
                decimals,
                unit,
            } => Self::Number {
                min,
                max,
                step,
                decimals,
                unit,
            },
            Kind::Choice(names) => Self::Choice {
                count: u8::try_from(names.len()).unwrap_or(u8::MAX),
            },
            Kind::Toggle => Self::Toggle,
        }
    }
}

/// What the module answers, or sends on its own.
///
/// A new variant goes last, after [`Reply::Error`]: `postcard` encodes a
/// variant by its rank, and a tool of any version must read a module's
/// refusal of its version (`tests/stable.rs`). Until protocol 10 replies were
/// added before `Done` and `Error`, which moved them: the refusal read right
/// only between neighbouring versions. From protocol 10 on these ranks never
/// move.
#[expect(
    clippy::large_enum_variant,
    reason = "no heap to box the profile into, and a reply only lives while it is encoded or matched, so the size of the largest variant costs nothing"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply<'a> {
    /// Answer to [`Request::Hello`].
    Hello {
        /// The module's [`VERSION`].
        protocol: u16,
        /// Firmware version (`CARGO_PKG_VERSION`).
        firmware: &'a str,
        /// Build identifier (journal/D-025).
        build: &'a str,
    },
    /// Answer to [`Request::GetProfile`].
    Profile(Profile),
    /// One page of the screen, in the controller's byte order.
    ScreenPage {
        /// Page index, 0 at the top.
        page: u8,
        /// The page's 128 column bytes, least significant bit at the top.
        bytes: &'a [u8],
    },
    /// The state of the module on one tick, while a stream is on.
    Sample(Sample),
    /// One applet, answering [`Request::ListApps`].
    App {
        /// Its index.
        app: u8,
        /// Its name, as the app menu lists it.
        name: &'a str,
        /// Whether it drives the outputs and the screen now.
        running: bool,
        /// How many parameters it has.
        params: u8,
        /// How many observables.
        observables: u8,
        /// How many actions.
        actions: u8,
    },
    /// One parameter or observable, answering [`Request::DescribeApp`].
    Spec {
        /// Its list.
        group: Group,
        /// Its index in that list.
        index: u8,
        /// Its name, which finds it whatever another setting does to its
        /// label.
        name: &'a str,
        /// How the screen labels it now (`SPAN` for `RATCHET`'s `FIRST` in
        /// `MODE SPAN`); its name for an observable.
        label: &'a str,
        /// What values it takes.
        kind: ParamKind,
        /// Whether it takes a CV input.
        assignable: bool,
        /// Whether it acts now; false for the face of a setting the screen
        /// does not show (`App::param_active`); always true for an
        /// observable.
        active: bool,
        /// Its value now; `None` for an observable not known yet.
        value: Option<ParamValue>,
    },
    /// One name of a choice, after its [`Reply::Spec`].
    ChoiceName {
        /// The choice's list.
        group: Group,
        /// The choice's index in that list.
        index: u8,
        /// The name's index among the choice's.
        choice: u8,
        /// The name.
        name: &'a str,
    },
    /// One action, answering [`Request::DescribeApp`].
    Action {
        /// Its index.
        index: u8,
        /// Its name.
        name: &'a str,
    },
    /// One port, answering [`Request::DescribeApp`], after the actions:
    /// its outputs, then the inputs it reads by itself (journal/D-046).
    Port {
        /// An output port, or an input one.
        output: bool,
        /// Its index among its kind.
        index: u8,
        /// Its name, as the routing page shows it.
        name: &'a str,
        /// For an input, whether it reads a trigger rather than a CV.
        trigger: bool,
        /// For an output, whether it carries a level, which another
        /// instance's input can read (protocol 11, journal/D-048).
        level: bool,
    },
    /// One running instance, answering [`Request::ListInstances`] and the
    /// requests that start or route one.
    Instance {
        /// Its position, left to right.
        position: u8,
        /// Its applet's index in [`Request::ListApps`].
        app: u8,
        /// Whether it has the screen and the panel.
        focused: bool,
        /// The output each output port goes to (0 for A), `None` for one
        /// routed nowhere or past its last port.
        outputs: [Option<u8>; MAX_OUTPUT_PORTS],
        /// What each input port reads: a jack (0 for `CV1` or `TR1`) or an
        /// instance's port (protocol 11); past its last port jack 0.
        inputs: [InputSource; MAX_INPUT_PORTS],
        /// Whether each output port carries a level, which an input can
        /// read; past its last port `false`
        /// (protocol 11, journal/D-048).
        levels: [bool; MAX_OUTPUT_PORTS],
        /// Each output port's name, by which an input names it (`1:NOTE`);
        /// past its last port empty (protocol 11).
        #[serde(borrow)]
        names: [&'a str; MAX_OUTPUT_PORTS],
    },
    /// A parameter's value, answering [`Request::GetParam`] or
    /// [`Request::SetParam`].
    Value(ParamValue),
    /// An observable's value, `None` while unknown, answering
    /// [`Request::Observe`].
    Observed(Option<ParamValue>),
    /// The CV input of an assignable parameter, answering
    /// [`Request::GetAssign`] or [`Request::SetAssign`], or after the
    /// parameter's [`Reply::Spec`] in a description.
    Assign {
        /// The parameter's index.
        index: u8,
        /// Its input.
        assign: Assign,
    },
    /// The request was carried out and has nothing else to say.
    Done,
    /// The request was refused.
    Error(Error),
    /// Part of an applet's own state, answering [`Request::GetState`]
    /// (protocol 12).
    State {
        /// The whole state's length.
        total: u16,
        /// Where `bytes` start in it.
        offset: u16,
        /// [`STATE_REPLY_CHUNK`] bytes at most.
        bytes: &'a [u8],
    },
    /// What a patch slot holds, answering [`Request::ListSlots`]
    /// (protocol 15).
    Slot {
        /// The slot, numbered from 0.
        slot: u8,
        /// What it holds.
        content: SlotContent,
    },
    /// How a write the host asked for went, answering [`Request::SlotOp`]
    /// or [`Request::SaveSettings`] (protocol 15).
    Stored(Stored),
    /// The module's clock, answering [`Request::ListShared`] or
    /// [`Request::SetClock`] (protocol 18).
    Clock {
        /// What it is set to.
        settings: ClockSettings,
        /// The tempo it goes at, in beats per minute, 0 until the source it
        /// follows tells: not an `Option`, whose code no other reply uses.
        bpm: u32,
        /// Whether it runs: not stopped, nor its source silent.
        running: bool,
    },
    /// One of the module's cells, answering [`Request::ListShared`] or
    /// [`Request::SetCell`] (protocol 18).
    Cell {
        /// The cell, 0 for `G1`.
        cell: u8,
        /// What it is set to.
        settings: CellSettings,
        /// What it gives now: its number, or its level in millivolts.
        value: i32,
    },
}

/// The state of the module on one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Sample {
    /// The engine's tick count.
    pub tick: u64,
    /// The module's clock at the start of that tick, microseconds: ticks
    /// are not all the same length (a tick that redraws the screen may
    /// overrun), so durations are measured on this, not on tick counts.
    pub micros: u64,
    /// Each CV input, calibrated.
    pub cv_in: [MilliVolts; CV_CHANNELS],
    /// Each CV input's raw ADC code.
    pub cv_codes: [u16; CV_CHANNELS],
    /// Each CV output, as written.
    pub cv_out: [MilliVolts; CV_CHANNELS],
    /// The trigger inputs, bit `n` for trigger `n + 1`, set when high.
    pub triggers: u8,
}

/// Why a request was refused, or a frame dropped.
///
/// A new variant goes last: `postcard` encodes a variant by its rank, and
/// a tool of any version must still open with `Hello`, read a module's
/// refusal of its version (`Reply::Error(Error::Version)`) and restart it
/// with `RebootToLoader`, whatever the module's version
/// (`tests/stable.rs`). From protocol 10 on these ranks never move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Error {
    /// The frame did not decode as a request.
    Malformed,
    /// The frame was longer than [`MAX_FRAME`].
    Overflow,
    /// The host speaks another [`VERSION`]; the module's is given.
    Version(u16),
    /// No session: [`Request::Hello`] comes first.
    NoSession,
    /// An output index out of range.
    BadChannel,
    /// This module cannot do it.
    Unsupported,
    /// No applet at that index, no instance at that position, or none
    /// running of the applet named: a write reaches only a running one.
    NoSuchApp,
    /// The applet did not take the value or the action.
    Refused(Refused),
    /// The panel holds what the request would write: a request of the
    /// patch page waits for the flash, or the settings screen or the
    /// calibration wizard is open with a draft (protocol 15).
    Busy,
    /// No patch slot with that number (protocol 15).
    NoSuchSlot,
}

/// Encodes `message` as one frame, zero byte included, into `buffer`.
///
/// # Errors
///
/// [`Error::Overflow`] if the frame does not fit in `buffer`.
pub fn encode<'b, T: Serialize>(message: &T, buffer: &'b mut [u8]) -> Result<&'b [u8], Error> {
    postcard::to_slice_cobs(message, buffer)
        .map(|frame| &*frame)
        .map_err(|_| Error::Overflow)
}

/// Decodes one frame, as [`FrameReader::push`] hands it out, in place; the
/// message may borrow from it.
///
/// # Errors
///
/// [`Error::Malformed`] if the bytes are not a valid frame of a `T`.
pub fn decode<'de, T: Deserialize<'de>>(frame: &'de mut [u8]) -> Result<T, Error> {
    postcard::from_bytes_cobs(frame).map_err(|_| Error::Malformed)
}

/// Splits a byte stream into frames at each zero byte.
#[derive(Debug, Clone)]
pub struct FrameReader {
    buffer: [u8; MAX_FRAME],
    len: usize,
    overflowed: bool,
}

impl Default for FrameReader {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameReader {
    /// Nothing received yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buffer: [0; MAX_FRAME],
            len: 0,
            overflowed: false,
        }
    }

    /// Takes one byte; at the end of a frame, hands out its bytes (zero
    /// excluded), or [`Error::Overflow`] if it was too long and was dropped.
    /// Empty frames (two zeros in a row) are skipped.
    pub fn push(&mut self, byte: u8) -> Option<Result<&mut [u8], Error>> {
        if byte != 0 {
            if self.len < self.buffer.len() {
                self.buffer[self.len] = byte;
                self.len += 1;
            } else {
                self.overflowed = true;
            }
            return None;
        }
        let len = core::mem::take(&mut self.len);
        if core::mem::take(&mut self.overflowed) {
            return Some(Err(Error::Overflow));
        }
        if len == 0 {
            return None;
        }
        Some(Ok(&mut self.buffer[..len]))
    }
}
