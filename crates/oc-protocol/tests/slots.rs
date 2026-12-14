//! The module's patch slots and its settings stored at the host's request
//! (protocol 15, journal/D-060 and D-028): the request is left with the
//! engine, the backend serves it between two ticks as it serves the panel's,
//! and the reply waits for its outcome, the requests behind it too.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::AppId;
use oc_core::patch::{
    PATCH_SLOTS, PatchBuffers, PatchName, PatchOutcome, PatchRequest, PatchSlot, PatchStore,
    SlotContent,
};
use oc_core::settings::SettingsStore;
use oc_core::testing::{MemoryFlash, MockEngine, PatchMemoryFlash, mock_engine};
use oc_core::toast::SaveOutcome;
use oc_protocol::server::{Identity, Server};
use oc_protocol::{
    Error, FrameReader, MAX_FRAME, Reply, Request, SlotOp, Stored, VERSION, decode, encode,
};

const IDENTITY: Identity = Identity {
    firmware: "0.3.0",
    build: "abc1234",
    can_reboot: false,
    can_store: true,
};

/// The module's side: its server, its engine and the stores a backend owns.
struct Module {
    server: Server,
    engine: MockEngine,
    patches: PatchStore<PatchMemoryFlash, Box<PatchBuffers>>,
    settings: SettingsStore<MemoryFlash>,
}

impl Module {
    fn opened(identity: Identity) -> Self {
        let mut module = Self {
            server: Server::new(identity),
            engine: mock_engine(0),
            patches: PatchStore::new(PatchMemoryFlash::erased(), Box::default()),
            settings: SettingsStore::new(MemoryFlash::erased()),
        };
        module.send(&[Request::Hello { protocol: VERSION }]);
        let mut hello = module.frames();
        assert!(matches!(
            decode::<Reply<'_>>(&mut hello[0]),
            Ok(Reply::Hello { .. })
        ));
        module
    }

    fn send(&mut self, requests: &[Request]) {
        for request in requests {
            let mut buffer = [0; MAX_FRAME];
            let frame = encode(request, &mut buffer).unwrap();
            self.server.receive(frame, &mut self.engine);
        }
    }

    /// Every frame the server queued, still encoded.
    fn frames(&mut self) -> Vec<Vec<u8>> {
        let mut reader = FrameReader::new();
        let mut out = Vec::new();
        let queue = self.server.outgoing();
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

    /// What the firmware's loop does between two ticks: the flash served,
    /// then the probe's port, which finds the outcome waiting.
    fn serve_flash(&mut self) {
        if self.engine.take_save_request() {
            let outcome = match self.settings.save(self.engine.settings()) {
                Ok(()) => SaveOutcome::Stored,
                Err(_) => SaveOutcome::Failed,
            };
            self.engine.report_save(outcome);
        }
        let _ = oc_core::patch::serve(&mut self.engine, Some(&mut self.patches));
        self.server.receive(&[], &mut self.engine);
    }

    /// Sends `request`, checks that nothing comes back before the flash is
    /// served, then the one reply after.
    fn stored(&mut self, request: Request) -> Reply<'static> {
        self.send(&[request]);
        assert!(self.frames().is_empty(), "{request:?} answered early");
        self.serve_flash();
        let mut replies = self.frames();
        assert_eq!(replies.len(), 1, "{request:?}");
        owned(decode::<Reply<'_>>(&mut replies[0]).unwrap())
    }

    /// The slots as [`Request::ListSlots`] reads them.
    fn slots(&mut self) -> Vec<SlotContent> {
        self.send(&[Request::ListSlots]);
        let mut replies = self.frames();
        let mut slots = Vec::new();
        let (done, listed) = replies.split_last_mut().unwrap();
        assert_eq!(decode::<Reply<'_>>(done), Ok(Reply::Done));
        for (index, frame) in listed.iter_mut().enumerate() {
            match decode::<Reply<'_>>(frame).unwrap() {
                Reply::Slot { slot, content } => {
                    assert_eq!(usize::from(slot), index);
                    slots.push(content);
                }
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(slots.len(), PATCH_SLOTS);
        slots
    }
}

/// The replies these tests read borrow nothing.
fn owned(reply: Reply<'_>) -> Reply<'static> {
    match reply {
        Reply::Stored(stored) => Reply::Stored(stored),
        Reply::Error(error) => Reply::Error(error),
        Reply::Done => Reply::Done,
        other => panic!("unexpected {other:?}"),
    }
}

fn name(text: &str) -> PatchName {
    PatchName::from_text(text)
}

#[test]
fn a_slot_saved_renamed_and_deleted_reads_back_after_each_write() {
    let mut module = Module::opened(IDENTITY);
    assert_eq!(module.slots(), vec![SlotContent::Empty; PATCH_SLOTS]);

    assert_eq!(
        module.stored(Request::SlotOp(SlotOp::Save {
            slot: 2,
            name: name("PROBE")
        })),
        Reply::Stored(Stored::Patch(PatchOutcome::Saved))
    );
    assert_eq!(module.slots()[2], SlotContent::Patch(name("PROBE")));

    assert_eq!(
        module.stored(Request::SlotOp(SlotOp::Rename {
            slot: 2,
            name: name("OTHER")
        })),
        Reply::Stored(Stored::Patch(PatchOutcome::Renamed))
    );
    assert_eq!(module.slots()[2], SlotContent::Patch(name("OTHER")));

    assert_eq!(
        module.stored(Request::SlotOp(SlotOp::Delete { slot: 2 })),
        Reply::Stored(Stored::Patch(PatchOutcome::Deleted))
    );
    assert_eq!(module.slots()[2], SlotContent::Empty);
    assert_eq!(
        module.stored(Request::SlotOp(SlotOp::Load { slot: 2 })),
        Reply::Stored(Stored::Patch(PatchOutcome::Unreadable))
    );
}

#[test]
fn a_slot_loaded_brings_back_the_patch_saved() {
    let mut module = Module::opened(IDENTITY);
    assert!(module.engine.select_app_at(0, AppId::Tone));
    module.stored(Request::SlotOp(SlotOp::Save {
        slot: 0,
        name: name("TONE"),
    }));
    assert!(module.engine.select_app_at(0, AppId::Nothing));
    assert_eq!(module.engine.apps().position_of(AppId::Tone), None);

    assert_eq!(
        module.stored(Request::SlotOp(SlotOp::Load { slot: 0 })),
        Reply::Stored(Stored::Patch(PatchOutcome::Loaded))
    );
    assert_eq!(module.engine.apps().position_of(AppId::Tone), Some(0));
}

#[test]
fn the_requests_behind_a_stored_one_wait_for_its_outcome() {
    let mut module = Module::opened(IDENTITY);
    module.send(&[
        Request::SlotOp(SlotOp::Save {
            slot: 1,
            name: name("A"),
        }),
        Request::ListSlots,
    ]);
    assert!(
        module.frames().is_empty(),
        "the list went ahead of the save"
    );
    module.serve_flash();
    let mut replies = module.frames();
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Stored(Stored::Patch(PatchOutcome::Saved)))
    );
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[2]),
        Ok(Reply::Slot {
            slot: 1,
            content: SlotContent::Patch(name("A"))
        }),
        "the list reads the slot just written"
    );
    assert_eq!(replies.len(), 1 + PATCH_SLOTS + 1);
}

#[test]
fn a_request_of_the_panel_waiting_makes_the_host_s_busy() {
    let mut module = Module::opened(IDENTITY);
    module
        .engine
        .request_patch(PatchRequest::Delete(PatchSlot::ALL[0]));
    module.send(&[Request::SlotOp(SlotOp::Save {
        slot: 0,
        name: name("A"),
    })]);
    let mut replies = module.frames();
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Error(Error::Busy))
    );
    // The panel's outcome is the panel's: the host hears nothing of it.
    module.serve_flash();
    assert_eq!(module.frames(), Vec::<Vec<u8>>::new());
    assert_eq!(module.slots()[0], SlotContent::Empty);
}

#[test]
fn the_panel_does_not_take_the_place_of_a_host_s_request() {
    let mut module = Module::opened(IDENTITY);
    module.send(&[Request::SlotOp(SlotOp::Save {
        slot: 3,
        name: name("HOST"),
    })]);
    module
        .engine
        .request_patch(PatchRequest::Delete(PatchSlot::ALL[3]));
    module.serve_flash();
    let mut replies = module.frames();
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Stored(Stored::Patch(PatchOutcome::Saved)))
    );
    assert_eq!(module.slots()[3], SlotContent::Patch(name("HOST")));
}

#[test]
fn a_slot_out_of_range_is_refused_at_once() {
    let mut module = Module::opened(IDENTITY);
    let past = u8::try_from(PATCH_SLOTS).unwrap();
    module.send(&[Request::SlotOp(SlotOp::Load { slot: past })]);
    let mut replies = module.frames();
    assert_eq!(
        decode::<Reply<'_>>(&mut replies[0]),
        Ok(Reply::Error(Error::NoSuchSlot))
    );
    assert!(!module.engine.patch_requested());
}

#[test]
fn a_module_with_nothing_to_store_in_refuses_at_once() {
    let mut module = Module::opened(Identity {
        can_store: false,
        ..IDENTITY
    });
    module.send(&[
        Request::SlotOp(SlotOp::Load { slot: 0 }),
        Request::SaveSettings,
    ]);
    let mut replies = module.frames();
    for reply in &mut replies {
        assert_eq!(
            decode::<Reply<'_>>(reply),
            Ok(Reply::Error(Error::Unsupported))
        );
    }
    assert_eq!(replies.len(), 2);
    assert!(!module.engine.patch_requested());
}

#[test]
fn the_settings_are_stored_at_the_host_s_request() {
    let mut module = Module::opened(IDENTITY);
    assert_eq!(
        module.stored(Request::SaveSettings),
        Reply::Stored(Stored::Settings(SaveOutcome::Stored))
    );
    assert_eq!(
        module.settings.load().unwrap(),
        Some(*module.engine.settings())
    );
}

#[test]
fn a_session_closed_while_waiting_leaves_the_next_one_clean() {
    let mut module = Module::opened(IDENTITY);
    module.send(&[Request::SlotOp(SlotOp::Save {
        slot: 0,
        name: name("A"),
    })]);
    module.server.close(&mut module.engine);
    module.serve_flash();
    assert_eq!(module.frames(), Vec::<Vec<u8>>::new());

    module.send(&[Request::Hello { protocol: VERSION }]);
    let mut hello = module.frames();
    assert_eq!(hello.len(), 1);
    assert!(matches!(
        decode::<Reply<'_>>(&mut hello[0]),
        Ok(Reply::Hello { .. })
    ));
    assert_eq!(module.slots()[0], SlotContent::Patch(name("A")));
}

#[test]
fn the_slots_list_fits_the_room_kept_for_replies() {
    use oc_protocol::server::REPLY_ROOM;

    let mut module = Module::opened(IDENTITY);
    for slot in PatchSlot::ALL {
        module
            .engine
            .request_patch(PatchRequest::Save(slot, name("ABCDEFGHIJ")));
        module.serve_flash();
    }
    module.send(&[Request::ListSlots]);
    assert!(module.server.outgoing().len() <= REPLY_ROOM);
}

#[test]
fn the_new_messages_round_trip_and_a_bad_name_does_not_decode() {
    let requests = [
        Request::ListSlots,
        Request::SaveSettings,
        Request::SlotOp(SlotOp::Save {
            slot: 7,
            name: name("A-B_C.D+#/"),
        }),
        Request::SlotOp(SlotOp::Rename {
            slot: 0,
            name: PatchName::EMPTY,
        }),
        Request::SlotOp(SlotOp::Load { slot: 4 }),
        Request::SlotOp(SlotOp::Delete { slot: 5 }),
    ];
    for request in requests {
        let mut buffer = [0; MAX_FRAME];
        let mut frame = encode(&request, &mut buffer).unwrap().to_vec();
        assert_eq!(decode::<Request>(&mut frame), Ok(request));
    }
    let replies = [
        Reply::Slot {
            slot: 1,
            content: SlotContent::Patch(name("X")),
        },
        Reply::Slot {
            slot: 2,
            content: SlotContent::Unreadable,
        },
        Reply::Stored(Stored::Patch(PatchOutcome::Partial)),
        Reply::Stored(Stored::Settings(SaveOutcome::SessionOnly)),
        Reply::Error(Error::Busy),
        Reply::Error(Error::NoSuchSlot),
    ];
    for reply in replies {
        let mut buffer = [0; MAX_FRAME];
        let mut frame = encode(&reply, &mut buffer).unwrap().to_vec();
        assert_eq!(decode::<Reply<'_>>(&mut frame), Ok(reply));
    }

    // A name spelt with a symbol the screen's font lacks is no name.
    let mut buffer = [0; MAX_FRAME];
    let bytes = postcard::to_slice(
        &Request::SlotOp(SlotOp::Rename {
            slot: 0,
            name: name("AB"),
        }),
        &mut buffer,
    )
    .unwrap();
    let at = bytes.iter().rposition(|&byte| byte == b'A').unwrap();
    bytes[at] = b'a';
    assert!(postcard::from_bytes::<Request>(bytes).is_err());
}
