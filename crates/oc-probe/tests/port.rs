//! Which of the host's serial ports the tool opens without being told:
//! only those that identify themselves as the module's. Opening a port is
//! not harmless: at 134 baud it restarts any Teensyduino board into its
//! bootloader, where `teensy_loader_cli` would write this firmware into it.

#![cfg(feature = "cli")]

use oc_probe::port::{Candidates, Kind, Listed, PID, VID};

fn usb(path: &str, vid: u16, pid: u16) -> Listed {
    Listed {
        path: path.to_owned(),
        kind: Kind::Usb { vid, pid },
    }
}

fn unidentified(path: &str) -> Listed {
    Listed {
        path: path.to_owned(),
        kind: Kind::Unidentified,
    }
}

fn other(path: &str) -> Listed {
    Listed {
        path: path.to_owned(),
        kind: Kind::Other,
    }
}

#[test]
fn the_modules_ports_are_chosen_and_no_other() {
    let candidates = Candidates::sort([
        usb("/dev/cu.usbmodem1", VID, PID),
        usb("/dev/tty.usbmodem1", VID, PID),
        // Another Teensyduino board: its serial port's identifiers.
        usb("/dev/cu.usbmodem2", 0x16C0, 0x0483),
        other("/dev/cu.Bluetooth-Incoming-Port"),
        usb("/dev/cu.usbmodem3", VID, PID),
    ]);
    assert_eq!(
        candidates.to_open(),
        Ok(vec![
            "/dev/cu.usbmodem1".to_owned(),
            "/dev/cu.usbmodem3".to_owned()
        ])
    );
}

#[test]
fn an_unidentified_port_is_never_opened_beside_the_modules() {
    let candidates = Candidates::sort([
        unidentified("/dev/ttyS0"),
        usb("/dev/ttyACM0", VID, PID),
        unidentified("/dev/cuaU0"),
    ]);
    assert_eq!(candidates.to_open(), Ok(vec!["/dev/ttyACM0".to_owned()]));
}

#[test]
fn unidentified_ports_alone_are_refused_with_a_request_for_the_port() {
    let candidates = Candidates::sort([
        unidentified("/dev/cuaU0"),
        usb("/dev/cuaU1", 0x16C0, 0x0483),
        unidentified("/dev/cuaU2"),
    ]);
    let refusal = candidates
        .to_open()
        .expect_err("a port that may be another board's is not opened");
    assert_eq!(refusal.paths, ["/dev/cuaU0", "/dev/cuaU2"]);
    let message = refusal.to_string();
    assert!(
        message.contains("`--port`") && message.contains("/dev/cuaU0, /dev/cuaU2"),
        "{message}"
    );
}

#[test]
fn no_port_at_all_is_an_empty_choice() {
    assert_eq!(
        Candidates::sort([other("/dev/cu.debug-console")]).to_open(),
        Ok(Vec::new())
    );
}
