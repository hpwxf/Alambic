//! The module's patch slots driven from the host (protocol 15,
//! journal/D-060) against the module's real server over a mock engine whose
//! backend serves the flash between ticks, as the firmware's loop does; and
//! `slot check`, which must pass over a sound store and fail over one that
//! answers without having written, as a stale cache line would read.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::io::{self, Read, Write};

use oc_core::patch::{
    PATCH_SLOTS, PatchBuffers, PatchName, PatchOutcome, PatchRequest, PatchStore, SlotContent,
};
use oc_core::settings::SettingsStore;
use oc_core::testing::{MemoryFlash, MockEngine, PatchMemoryFlash, mock_engine};
use oc_core::toast::SaveOutcome;
use oc_probe::apps::find_app;
use oc_probe::client::{Client, ProbeError};
use oc_probe::slots::{self, CheckError};
use oc_protocol::server::{Identity, Server};
use oc_protocol::{Error, ParamValue, SlotOp, Stored, Target};

/// The module end of the cable, with the stores its backend owns.
struct Loopback {
    server: Server,
    engine: MockEngine,
    patches: PatchStore<PatchMemoryFlash, Box<PatchBuffers>>,
    settings: SettingsStore<MemoryFlash>,
    /// What the backend reports without having done it.
    lie: Lie,
}

/// A backend that answers for the flash without doing the work.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lie {
    /// Every request done.
    None,
    /// Saves and renames reported done, not written: what the host would
    /// read through a stale cache.
    Writes,
    /// Loads reported unreadable, the patch saved there or not.
    Loads,
}

impl Loopback {
    /// What the firmware's loop does after a tick: the flash served.
    fn serve_flash(&mut self) {
        if self.engine.take_save_request() {
            let outcome = match self.settings.save(self.engine.settings()) {
                Ok(()) => SaveOutcome::Stored,
                Err(_) => SaveOutcome::Failed,
            };
            self.engine.report_save(outcome);
        }
        match (self.lie, self.engine.take_patch_request()) {
            (_, None) => {}
            (Lie::Writes, Some(PatchRequest::Save(..))) => {
                self.engine.report_patch(PatchOutcome::Saved);
            }
            (Lie::Writes, Some(PatchRequest::Rename(..))) => {
                self.engine.report_patch(PatchOutcome::Renamed);
            }
            (Lie::Loads, Some(PatchRequest::Load(..))) => {
                self.engine.report_patch(PatchOutcome::Unreadable);
            }
            (_, Some(request)) => {
                // Put back as it came, the host's still: served for real.
                self.engine.request_patch_from_host(request).unwrap();
                let _ = oc_core::patch::serve(&mut self.engine, Some(&mut self.patches));
            }
        }
    }
}

impl Write for Loopback {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.server.receive(bytes, &mut self.engine);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Loopback {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        for _ in 0..1_000 {
            let waiting = self.server.outgoing().peek(out.len());
            if !waiting.is_empty() {
                let count = waiting.len();
                out[..count].copy_from_slice(waiting);
                self.server.outgoing().consume(count);
                self.server.serve_waiting(&mut self.engine);
                return Ok(count);
            }
            self.engine.clock().advance(1_000);
            let report = self.engine.tick();
            self.server.after_tick(&report, &mut self.engine);
            self.serve_flash();
            self.server.serve_waiting(&mut self.engine);
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

fn session() -> Client<Loopback> {
    let mut client = Client::new(Loopback {
        server: Server::new(Identity {
            firmware: "0.8.0",
            build: "abc1234",
            can_reboot: false,
            can_store: true,
        }),
        engine: mock_engine(0),
        patches: PatchStore::new(PatchMemoryFlash::erased(), Box::default()),
        settings: SettingsStore::new(MemoryFlash::erased()),
        lie: Lie::None,
    });
    client.hello().unwrap();
    client
}

/// TONE and RATCHET, one setting away from its default.
fn patched() -> Client<Loopback> {
    let mut client = session();
    let apps = client.apps().unwrap();
    let tone = find_app(&apps, "tone").unwrap().index;
    let ratchet = find_app(&apps, "ratchet").unwrap().index;
    client.select_app(tone, Some(0)).unwrap();
    client.select_app(ratchet, Some(1)).unwrap();
    let count = client
        .describe(Target::Instance(1))
        .unwrap()
        .params
        .iter()
        .find(|spec| spec.name == "COUNT")
        .unwrap()
        .index;
    client
        .set_param(Target::Instance(1), count, ParamValue::Number(3))
        .unwrap();
    client
}

fn name(text: &str) -> PatchName {
    PatchName::from_text(text)
}

#[test]
fn a_slot_is_saved_listed_renamed_and_deleted() {
    let mut client = patched();
    assert_eq!(
        client
            .slot(SlotOp::Save {
                slot: 4,
                name: name("MINE")
            })
            .unwrap(),
        Stored::Patch(PatchOutcome::Saved)
    );
    let listed = client.slots().unwrap();
    assert_eq!(listed.len(), PATCH_SLOTS);
    assert_eq!(listed[4], SlotContent::Patch(name("MINE")));
    assert_eq!(
        slots::listing(&listed).lines().nth(4),
        Some("5 MINE"),
        "numbered from 1, as the panel"
    );
    assert_eq!(slots::listing(&listed).lines().next(), Some("1 -"));
    assert_eq!(
        client
            .slot(SlotOp::Rename {
                slot: 4,
                name: name("YOURS")
            })
            .unwrap(),
        Stored::Patch(PatchOutcome::Renamed)
    );
    assert_eq!(
        client.slot(SlotOp::Delete { slot: 4 }).unwrap(),
        Stored::Patch(PatchOutcome::Deleted)
    );
    assert_eq!(client.slots().unwrap()[4], SlotContent::Empty);
}

#[test]
fn the_settings_are_saved_and_a_bad_slot_refused() {
    let mut client = session();
    assert_eq!(
        client.save_settings().unwrap(),
        Stored::Settings(SaveOutcome::Stored)
    );
    assert!(matches!(
        client.slot(SlotOp::Load { slot: 8 }),
        Err(ProbeError::Refused(Error::NoSuchSlot))
    ));
    // The session goes on.
    assert_eq!(client.slots().unwrap().len(), PATCH_SLOTS);
}

#[test]
fn slot_numbers_and_names_are_read_as_the_panel_shows_them() {
    assert_eq!(slots::parse_slot("1"), Ok(0));
    assert_eq!(slots::parse_slot("8"), Ok(7));
    assert!(slots::parse_slot("0").is_err());
    assert!(slots::parse_slot("9").is_err());
    assert_eq!(slots::parse_name("my-patch"), Ok(name("MY-PATCH")));
    assert!(slots::parse_name("ELEVEN CHAR").is_err(), "too long");
    assert!(slots::parse_name("É").is_err(), "not in the font");
}

#[test]
fn the_check_passes_over_a_sound_store_and_leaves_the_module_as_it_was() {
    let mut client = patched();
    let before = oc_probe::patch::save(&mut client).unwrap();
    slots::check(&mut client, 2, 3, |_| {}).unwrap();
    assert_eq!(oc_probe::patch::save(&mut client).unwrap(), before);
    assert_eq!(client.slots().unwrap()[2], SlotContent::Empty);
}

#[test]
fn the_check_refuses_a_slot_that_holds_a_patch() {
    let mut client = patched();
    client
        .slot(SlotOp::Save {
            slot: 0,
            name: name("KEEP"),
        })
        .unwrap();
    assert!(matches!(
        slots::check(&mut client, 0, 1, |_| {}),
        Err(CheckError::Occupied(SlotContent::Patch(kept))) if kept == name("KEEP")
    ));
    assert_eq!(client.slots().unwrap()[0], SlotContent::Patch(name("KEEP")));
}

#[test]
fn the_check_fails_over_a_store_that_did_not_write() {
    let mut port = patched().into_inner();
    port.lie = Lie::Writes;
    let mut client = Client::new(port);
    client.hello().unwrap();
    assert!(matches!(
        slots::check(&mut client, 1, 1, |_| {}),
        Err(CheckError::Mismatch { round: 1, .. })
    ));
}

#[test]
fn a_check_that_fails_puts_back_the_patch_playing_and_empties_its_slot() {
    let mut client = patched();
    let before = oc_probe::patch::save(&mut client).unwrap();
    let mut port = client.into_inner();
    port.lie = Lie::Loads;
    let mut client = Client::new(port);
    client.hello().unwrap();
    // The load fails once the module was emptied for it.
    assert!(matches!(
        slots::check(&mut client, 5, 1, |_| {}),
        Err(CheckError::Mismatch { round: 1, .. })
    ));
    assert_eq!(oc_probe::patch::save(&mut client).unwrap(), before);
    assert_eq!(client.slots().unwrap()[5], SlotContent::Empty);
}
