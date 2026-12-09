//! Finding the module's probe port among the host's serial ports.
//!
//! The module shows two ports with the same USB identifiers; only the probe
//! port answers a hello, so each candidate is tried in turn. A port the host
//! lists without its USB identifiers (a platform UART on Linux, every port
//! on FreeBSD, a device Windows cannot describe) is never opened unless the
//! user names it: opening one could restart another board into its
//! bootloader (journal/D-029).

use std::time::Duration;

use serialport::{SerialPort, SerialPortType};

use crate::client::{Client, ModuleInfo, ProbeError};

pub use crate::{PID, VID};

/// How long a read waits before giving up.
pub const TIMEOUT: Duration = Duration::from_millis(500);

/// Any line rate but [`RESTART_BAUD`].
const BAUD: u32 = 115_200;

/// The line rate that restarts the module into its bootloader, on either of
/// its ports: Teensyduino's gesture, which every firmware of this project
/// has honoured since it had USB ports (lot 3b3), whatever its probe
/// protocol. A virtual port has no rate; setting one is a USB request the
/// firmware reads (`oc-firmware`'s `usb.rs`).
pub const RESTART_BAUD: u32 = 134;

/// An open probe session.
pub type Session = Client<Box<dyn SerialPort>>;

/// Opens `path` and says hello.
///
/// # Errors
///
/// When the port cannot be opened or the module does not answer.
pub fn open(path: &str) -> anyhow::Result<(Session, ModuleInfo)> {
    let mut port = serialport::new(path, BAUD).timeout(TIMEOUT).open()?;
    // The module serves the probe only while the host holds DTR.
    port.write_data_terminal_ready(true)?;
    let mut client = Client::new(port);
    let info = client.hello()?;
    Ok((client, info))
}

/// Asks the module to restart into its bootloader by setting `path`, or
/// each port with the module's USB identifiers ([`Candidates::to_open`]),
/// to [`RESTART_BAUD`]: no session, so a firmware speaking another protocol
/// restarts too. The ports set; empty when none could be opened (the module
/// is unplugged, already in its bootloader, or its ports are held
/// elsewhere).
///
/// # Errors
///
/// When the host cannot list its ports, or, `path` left out, lists only
/// ports it cannot identify ([`Refused`]).
pub fn restart_into_loader(path: Option<&str>) -> anyhow::Result<Vec<String>> {
    let paths = match path {
        Some(path) => vec![path.to_owned()],
        None => candidates()?.to_open()?,
    };
    let mut set = Vec::new();
    for path in paths {
        // Opening at that rate is the request; the port goes away with the
        // module, so the second of its two may fail to open: one is enough.
        if serialport::new(&path, RESTART_BAUD)
            .timeout(TIMEOUT)
            .open()
            .is_ok()
        {
            set.push(path);
        }
    }
    Ok(set)
}

/// One of the host's serial ports, as far as choosing the module's goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Where to open it.
    pub path: String,
    /// What the host says it is.
    pub kind: Kind,
}

/// What the host says a serial port is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A USB port, with the identifiers its device declares.
    Usb {
        /// The vendor identifier.
        vid: u16,
        /// The product identifier.
        pid: u16,
        /// The device's serial number, when it declares one and the host
        /// reports it: what tells two devices of one pair apart.
        serial: Option<String>,
    },
    /// A port the host lists without saying on which bus it is.
    Unidentified,
    /// A port on a bus the module is never on (PCI, Bluetooth).
    Other,
}

impl From<serialport::SerialPortInfo> for Listed {
    fn from(port: serialport::SerialPortInfo) -> Self {
        let kind = match port.port_type {
            SerialPortType::UsbPort(usb) => Kind::Usb {
                vid: usb.vid,
                pid: usb.pid,
                serial: usb.serial_number,
            },
            SerialPortType::Unknown => Kind::Unidentified,
            SerialPortType::PciPort | SerialPortType::BluetoothPort => Kind::Other,
        };
        Self {
            path: port.port_name,
            kind,
        }
    }
}

/// The serial ports one module shows: the text log and the probe.
const PORTS_PER_MODULE: usize = 2;

/// A port with the module's USB identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ours {
    /// Where to open it.
    pub path: String,
    /// Its device's serial number, if known.
    pub serial: Option<String>,
}

/// The host's serial ports sorted for the choice of the module's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Candidates {
    /// The ports with the module's USB identifiers.
    pub ours: Vec<Ours>,
    /// The ports the host cannot identify.
    pub unidentified: Vec<String>,
}

impl Candidates {
    /// Sorts `ports`, leaving out the macOS call-in side (`/dev/tty.`) of
    /// each device, whose call-out side (`/dev/cu.`) is listed too, and any
    /// port that says it is something else than the module.
    #[must_use]
    pub fn sort(ports: impl IntoIterator<Item = Listed>) -> Self {
        let mut candidates = Self::default();
        for port in ports {
            if port.path.starts_with("/dev/tty.") {
                continue;
            }
            match port.kind {
                Kind::Usb { vid, pid, serial } if vid == VID && pid == PID => {
                    candidates.ours.push(Ours {
                        path: port.path,
                        serial,
                    });
                }
                Kind::Unidentified => candidates.unidentified.push(port.path),
                Kind::Usb { .. } | Kind::Other => {}
            }
        }
        candidates
    }

    /// The ports a tool may open without being named one: the module's
    /// only. A port the host cannot identify is never among them: opening
    /// it at [`RESTART_BAUD`] restarts any Teensyduino board into its
    /// bootloader, where the loader would then write this firmware.
    ///
    /// The module's identifiers are not this project's alone ([`VID`]), so
    /// they are trusted for one device only: two devices showing them, told
    /// apart by their serial numbers or, without them, by more ports than
    /// one module has, are refused too.
    ///
    /// # Errors
    ///
    /// When no port is the module's but some cannot be identified, or when
    /// the module's identifiers are on more than one device: only the user
    /// can say which port is meant.
    pub fn to_open(self) -> Result<Vec<String>, Refused> {
        if self.ours.is_empty() && !self.unidentified.is_empty() {
            return Err(Refused::Unidentified {
                paths: self.unidentified,
            });
        }
        let several = match self
            .ours
            .iter()
            .map(|port| port.serial.as_deref())
            .collect::<Option<Vec<_>>>()
        {
            Some(mut serials) => {
                serials.sort_unstable();
                serials.dedup();
                serials.len() > 1
            }
            None => self.ours.len() > PORTS_PER_MODULE,
        };
        let paths = self.ours.into_iter().map(|port| port.path).collect();
        if several {
            return Err(Refused::SeveralDevices { paths });
        }
        Ok(paths)
    }
}

/// Why no port is opened without being named: opening the wrong one could
/// restart another board into its bootloader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// No port has the module's identifiers, and some the host lists carry
    /// none: on Linux, platform UARTs (`ttyS*`); elsewhere, possibly the
    /// module.
    Unidentified {
        /// The ports without USB identifiers.
        paths: Vec<String>,
    },
    /// The module's identifiers are on more than one device: they are not
    /// this project's alone ([`VID`]).
    SeveralDevices {
        /// The ports with the module's identifiers.
        paths: Vec<String>,
    },
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unidentified { paths } => write!(
                f,
                "no port of the module found (USB {VID:04x}:{PID:04x}): it may be unplugged, \
                 already in its bootloader, or running a firmware with other identifiers; \
                 press PROGRAM. {} carry no USB identifiers and are left alone; name the \
                 module's port with `--port` only if it is one of them",
                paths.join(", ")
            ),
            Self::SeveralDevices { paths } => write!(
                f,
                "the module's USB identifiers ({VID:04x}:{PID:04x}) are on more than one device \
                 ({}): another module, or another Rust firmware logging over USB or built from \
                 the embedded USB crates' examples, which use the same pair; name the \
                 module's port with `--port`",
                paths.join(", ")
            ),
        }
    }
}

impl std::error::Error for Refused {}

/// The host's serial ports, sorted for the choice of the module's.
///
/// # Errors
///
/// When the host cannot list its ports.
pub fn candidates() -> anyhow::Result<Candidates> {
    Ok(Candidates::sort(
        serialport::available_ports()?.into_iter().map(Listed::from),
    ))
}

/// Opens `path` if given, else the first port with the module's USB
/// identifiers that answers.
///
/// # Errors
///
/// When no port answers, with what each one said, or, `path` left out, when
/// the host lists only ports it cannot identify ([`Refused`]).
pub fn find(path: Option<&str>) -> anyhow::Result<(String, Session, ModuleInfo)> {
    if let Some(path) = path {
        let (session, info) = open(path)?;
        return Ok((path.to_owned(), session, info));
    }
    let mut tried = Vec::new();
    for path in candidates()?.to_open()? {
        match open(&path) {
            Ok((session, info)) => return Ok((path, session, info)),
            Err(error) => {
                // A version mismatch is the answer, not a reason to go on.
                if let Some(ProbeError::Refused(_)) = error.downcast_ref::<ProbeError>() {
                    return Err(error.context(path));
                }
                tried.push(format!("{path}: {error}"));
            }
        }
    }
    if tried.is_empty() {
        anyhow::bail!("no serial port looks like the module: is it plugged in and running?");
    }
    anyhow::bail!(
        "no port answered as the module's probe:\n  {}",
        tried.join("\n  ")
    )
}
