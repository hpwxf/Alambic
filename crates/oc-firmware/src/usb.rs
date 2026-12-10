//! The Teensy's USB device: two serial ports, polled from the loop
//! (journal/D-011, D-029).
//!
//! The first port carries the text log ([`crate::usb_log`]), readable with
//! any serial monitor; the second carries the probe protocol
//! (`oc_protocol`), for `oc-probe`. One composite device, two CDC ACM
//! functions tied to their interfaces by association descriptors, which
//! macOS, Linux and Windows show as two serial ports. Interrupts stay off:
//! everything happens in [`Usb::poll`], as with the previous backend.
//!
//! Setting either port to 134 baud asks for a restart into the bootloader,
//! the gesture Teensyduino's tools use. No serial data is involved: a
//! virtual port has no line rate, but CDC still lets the host set one, and
//! `stty <port> 134` (or any `tcsetattr`) becomes a `SET_LINE_CODING` class
//! request on endpoint 0, seven bytes whose first four carry the rate. The
//! class keeps the last value; [`Usb::poll`] reads it back after each poll.
//! 134 (once 134.5 baud, an IBM 2741 rate) is a value no ordinary program
//! sets, so a terminal cannot restart the module by accident. What happens
//! next is in [`crate::reboot`].

use static_cell::StaticCell;
use teensy4_bsp::usbd::{BusAdapter, EndpointMemory, EndpointState, Instances};
use usb_device::UsbDirection;
use usb_device::bus::UsbBusAllocator;
use usb_device::device::{
    StringDescriptors, UsbDevice, UsbDeviceBuilder, UsbDeviceState, UsbVidPid,
};
use usb_device::endpoint::EndpointAddress;
use usbd_serial::CdcAcmClass;

use oc_core::Engine;
use oc_core::platform::{AnalogIn, AnalogOut, Clock, Controls, DigitalIn, Display};
use oc_protocol::queue::ByteQueue;
use oc_protocol::server::Server;

/// The identifiers the previous backend used, the pair `imxrt-usbd`'s
/// documentation uses (`oc_probe::VID` says what they are): not allocated to
/// this project, so the host tools trust them for one device only.
const VID_PID: UsbVidPid = UsbVidPid(0x5824, 0x27dd);

/// High-speed bulk packets.
const MAX_PACKET: u16 = 512;

/// [`MAX_PACKET`] as a buffer length.
const PACKET_BYTES: usize = MAX_PACKET as usize;

// The probe port is read a packet at a time, only when the server's inbox
// has room for a whole one: a larger packet than it plans for would never
// be read, and the probe would get no reply.
const _: () = assert!(PACKET_BYTES <= oc_protocol::server::HOST_PACKET);

/// The most the probe port sends in one loop period (journal/D-029, R9).
///
/// On macOS, a reader slower to wake than a burst is to arrive, a
/// browser's, got no more than 931 bytes of it: the end of a screen capture
/// sent at once (1,072 bytes) was lost below the browser. Bytes leave in
/// packets of at most 512, so a budget of 1,024 would send two back to back,
/// a burst above that ceiling; 512 would cross it as soon as the reader
/// missed one period; 256 leaves three periods of slack. A margin chosen,
/// not a maximum: 512 and 768 were not measured.
///
/// 256 bytes a millisecond is 256 KB/s, about 22 times a 115,200-baud
/// serial line: a stream at every tick takes about 50 KB/s, the largest
/// reply (an applet's description, 1.3 KB) about 5 ms. A need above it,
/// such as audio, belongs on a USB function of its own (journal/D-029,
/// field 5), not here.
const PROBE_BYTES_PER_TICK: usize = 256;

/// Control packets on endpoint 0.
const EP0_PACKET: u8 = 64;

/// The line rate that asks for the bootloader (Teensyduino's convention).
const REBOOT_BAUD: u32 = 134;

/// Room for every endpoint's packets: two ports of two bulk endpoints and a
/// small interrupt one, plus endpoint 0, with margin.
static ENDPOINT_MEMORY: EndpointMemory<4_096> = EndpointMemory::new();
static ENDPOINT_STATE: EndpointState = EndpointState::max_endpoints();
static BUS: StaticCell<UsbBusAllocator<BusAdapter>> = StaticCell::new();

type Port = CdcAcmClass<'static, BusAdapter>;

/// The device and its two ports.
pub(crate) struct Usb {
    device: UsbDevice<'static, BusAdapter>,
    log: Port,
    probe: Port,
    configured: bool,
    reboot_requested: bool,
    /// What the probe port may still send in this loop period.
    probe_budget: usize,
}

impl Usb {
    /// Brings the device up; the host enumerates it on the following polls.
    pub(crate) fn new(instances: Instances<1>) -> Self {
        let bus = BusAdapter::new(instances, &ENDPOINT_MEMORY, &ENDPOINT_STATE);
        bus.set_interrupts(false);
        let bus = BUS.init(UsbBusAllocator::new(bus));
        let log = CdcAcmClass::new_with_interface_names(
            bus,
            MAX_PACKET,
            Some("Alambic log"),
            Some("Alambic log data"),
        );
        let probe = CdcAcmClass::new_with_interface_names(
            bus,
            MAX_PACKET,
            Some("Alambic probe"),
            Some("Alambic probe data"),
        );
        let device = UsbDeviceBuilder::new(bus, VID_PID)
            .composite_with_iads()
            .strings(&[StringDescriptors::default()
                .manufacturer("Alambic")
                .product("Ornament & Crime (Alambic)")])
            .unwrap_or_else(|_| panic!("USB strings"))
            .max_packet_size_0(EP0_PACKET)
            .unwrap_or_else(|_| panic!("USB endpoint 0 size"))
            .build();
        // CDC needs a zero-length packet after a full one; the controller
        // sends it when asked, on every endpoint the classes may have taken.
        for index in 1..8 {
            for direction in [UsbDirection::In, UsbDirection::Out] {
                device
                    .bus()
                    .enable_zlt(EndpointAddress::from_parts(index, direction));
            }
        }
        Self {
            device,
            log,
            probe,
            configured: false,
            reboot_requested: false,
            probe_budget: PROBE_BYTES_PER_TICK,
        }
    }

    /// Starts a loop period: the probe port may send
    /// [`PROBE_BYTES_PER_TICK`] again.
    pub(crate) const fn start_period(&mut self) {
        self.probe_budget = PROBE_BYTES_PER_TICK;
    }

    /// Serves the bus and sends what the log has queued. Cheap when no host
    /// is there.
    pub(crate) fn poll(&mut self) {
        self.device.poll(&mut [&mut self.log, &mut self.probe]);
        if self.device.state() != UsbDeviceState::Configured {
            self.configured = false;
            return;
        }
        if !self.configured {
            // The controller must be told once it is configured.
            self.device.bus().configure();
            self.configured = true;
        }
        for port in [&self.log, &self.probe] {
            if port.line_coding().data_rate() == REBOOT_BAUD {
                self.reboot_requested = true;
            }
        }
        // Nothing is read from the log port, but what the host sends must
        // be taken, or it is refused forever.
        let mut ignored = [0; PACKET_BYTES];
        let _ = self.log.read_packet(&mut ignored);
        // The log waits until a terminal opens the port (DTR): sent as soon
        // as the host enumerates the device, the boot lines went to a port
        // nobody read and were lost. Held back, they stay at the head of the
        // queue, which drops new lines rather than old ones when full.
        if self.log.dtr() {
            crate::usb_log::with_queue(|queue| {
                send(&mut self.log, queue, PACKET_BYTES);
            });
        }
    }

    /// Exchanges the probe's bytes: requests in, replies and samples out.
    /// A host that closes the port (drops DTR) ends the session.
    pub(crate) fn serve<A, O, D, C, K, S>(
        &mut self,
        server: &mut Server,
        engine: &mut Engine<A, O, D, C, K, S>,
    ) where
        A: AnalogIn,
        O: AnalogOut,
        D: DigitalIn,
        C: Controls,
        K: Clock,
        S: Display,
    {
        if !self.configured || !self.probe.dtr() {
            // A hello refused leaves no session, but its replies wait.
            if server.needs_close() {
                server.close(engine);
            }
            return;
        }
        // A packet is read only when the server can keep it: otherwise it
        // stays with the controller, which holds the host back, while the
        // requests already taken wait for room for their replies
        // (journal/D-029, revision of 2026-12-06).
        let mut received = [0; PACKET_BYTES];
        let count = if server.has_room_for(PACKET_BYTES) {
            self.probe.read_packet(&mut received).unwrap_or(0)
        } else {
            0
        };
        server.receive(&received[..count], engine);
        let sent = send(&mut self.probe, server.outgoing(), self.probe_budget);
        self.probe_budget -= sent;
    }

    /// Whether a host set a port to 134 baud; true once.
    pub(crate) const fn take_reboot_request(&mut self) -> bool {
        core::mem::replace(&mut self.reboot_requested, false)
    }
}

/// Writes one packet of what `queue` holds, at most `max` bytes, if the
/// port takes it; how many bytes went.
fn send<const N: usize>(port: &mut Port, queue: &mut ByteQueue<N>, max: usize) -> usize {
    let waiting = queue.peek(max.min(PACKET_BYTES));
    if waiting.is_empty() {
        return 0;
    }
    let Ok(written) = port.write_packet(waiting) else {
        return 0;
    };
    queue.consume(written);
    written
}
