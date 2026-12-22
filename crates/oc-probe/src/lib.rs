//! `oc-probe`: talks to a running Ornament & Crime module over the second
//! of its two USB serial ports (journal/D-029).
//!
//! [`client`] speaks the protocol over any byte stream, [`apps`] reads and
//! writes the applets' values as text, [`slots`] drives the module's own
//! patch slots, [`map`] draws a patch as a flowchart, [`port`] finds and
//! opens the module's probe port, [`render`] turns what comes back into
//! text or an image. The binary (`src/main.rs`) is the command line on top.
//! [`port`], the PNG output and the binary need the `cli` feature (on by
//! default), the patch file as text its `file` feature, which `cli`
//! takes; the rest has no operating-system dependency and also serves the
//! browser tool (`oc-web`, journal/D-031).

pub mod apps;
pub mod client;
pub mod map;
pub mod measure;
pub mod patch;
#[cfg(feature = "cli")]
pub mod port;
pub mod render;
pub mod shared;
pub mod slots;

/// The module's USB identifiers: the pair of the Rust embedded USB crates'
/// examples and of `imxrt-log`'s USB logger (`usb-device`, `imxrt-usbd`,
/// `imxrt-hal`, `teensy4-bsp`); `0x5824` looks like obdev's shared vendor
/// `0x16C0` (5824 in decimal) written as hex. Nothing allocates them to this
/// project: another module, or any Rust Teensy 4 firmware logging over USB
/// or built from those examples, shows the same, so `port` trusts them for
/// one device only.
pub const VID: u16 = 0x5824;
/// See [`VID`].
pub const PID: u16 = 0x27dd;
