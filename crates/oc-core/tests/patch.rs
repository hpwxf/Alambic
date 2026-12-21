//! Patches kept on the module (journal/D-060): the patch playing written
//! down and put back whole, kept in a store over a NOR flash, and the page's
//! requests served as every backend serves them.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::param::{Kind, ParamValue};
use oc_core::apps::{AppHost, AppId, InputSource, MAX_INSTANCES, Port, STATE_MAX};
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::modulation::ops::{MAX_OPS, Op, OpKind, Ops};
use oc_core::modulation::{Assign, Effect, Source};
use oc_core::patch::store::{BANK_MAX, RECORD_MAX, Started};
use oc_core::patch::{
    FORMAT, NameKey, PATCH_SLOTS, PatchBuffers, PatchName, PatchOutcome, PatchRequest, PatchSlot,
    PatchStore, name_of, rename_in, serve, start,
};
use oc_core::platform::{Button, CvChannel};
use oc_core::shared::cell::{CellId, CellKind, CellSettings, LfoShape, Taking};
use oc_core::shared::clock::{ClockSettings, PulsesPerBeat, Ratio};
use oc_core::testing::{MockEngine, PatchMemoryFlash, bare_mock_engine_at_boot, mock_engine};
use oc_core::toast::Notice;

/// One tick of a millisecond.
fn tick(engine: &mut MockEngine) {
    engine.clock().advance(1_000);
    engine.tick();
}

/// Everything a patch keeps of the slot at `position`, to compare.
#[derive(Debug, PartialEq)]
struct Kept {
    app: AppId,
    route: Option<oc_core::apps::PortRoute>,
    inputs: Option<oc_core::apps::InputRoute>,
    params: Vec<Option<ParamValue>>,
    assigns: Vec<Option<Assign>>,
    state: Vec<u8>,
}

fn kept(host: &AppHost, position: usize) -> Kept {
    let app = host.at(position).unwrap();
    let count = app.param_specs().len();
    let mut state = [0; STATE_MAX];
    let len = app.save_state(&mut state).unwrap_or(0);
    Kept {
        app: app.id(),
        route: host.route_at(position),
        inputs: host.inputs_at(position),
        params: (0..count).map(|index| app.get(index)).collect(),
        assigns: (0..count)
            .map(|index| host.assign(position, index))
            .collect(),
        state: state[..len].to_vec(),
    }
}

/// An operation of each kind: half of it inverted, 1.2 V up, between −2 V
/// and 3 V.
fn four_operations() -> Ops {
    Ops::of(&[
        Op::new(OpKind::Mult, -50),
        Op::new(OpKind::Add, 120),
        Op::new(OpKind::Min, -200),
        Op::new(OpKind::Max, 300),
    ])
}

fn all_kept(host: &AppHost) -> Vec<Kept> {
    (0..MAX_INSTANCES)
        .map(|position| kept(host, position))
        .collect()
}

/// What a patch keeps of the module's shared sources, to compare.
fn shared_kept(host: &AppHost) -> (ClockSettings, Vec<CellSettings>) {
    let cells = CellId::ALL.map(|cell| *host.cells().settings(cell));
    (*host.clock().settings(), cells.to_vec())
}

/// Every setting of a cell away from its default, each at what takes the most
/// room in a patch.
fn fullest_cell() -> CellSettings {
    CellSettings {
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
        signal: InputSource::Lane { slot: 1, port: 0 },
        taking: Taking::Track,
    }
}

/// Sets every setting of the slot at `position` away from its default:
/// a number to its greatest, a choice to its last, a toggle turned.
fn move_every_setting(host: &mut AppHost, position: usize) {
    let app = host.at_mut(position).unwrap();
    for round in 0..2 {
        for (index, spec) in app.param_specs().iter().enumerate() {
            let value = match spec.kind {
                Kind::Number { min, max, .. } => ParamValue::Number(if round == 0 {
                    max
                } else {
                    i32::midpoint(min, max)
                }),
                Kind::Choice(names) => ParamValue::Choice(u8::try_from(names.len() - 1).unwrap()),
                Kind::Toggle => match app.get(index) {
                    Some(ParamValue::Toggle(on)) if round == 0 => ParamValue::Toggle(!on),
                    _ => continue,
                },
            };
            let _ = app.set(index, value);
        }
    }
}

/// A patch that uses every part of one: `WEAVE` clocking `NOTES` through
/// an input port, `SUPERSAW` with its `NOTE` assigned to `NOTES`' pitch
/// and another setting to a shaped jack, `MELODY` with its own steps, every
/// setting moved, the focus on the third slot.
fn rich_engine() -> MockEngine {
    let mut engine = mock_engine(0);
    for (position, id) in [AppId::Weave, AppId::Notes, AppId::Supersaw, AppId::Melody]
        .into_iter()
        .enumerate()
    {
        assert!(engine.select_app_at(position, id));
    }
    let host = engine.apps_mut();
    for position in 0..MAX_INSTANCES {
        move_every_setting(host, position);
    }
    let notes_ports = host.at(1).unwrap().input_ports();
    assert!(!notes_ports.is_empty(), "NOTES reads a clock");
    host.set_input(1, 0, InputSource::lane(0, 0).unwrap())
        .expect("NOTES clocked by WEAVE");

    let specs = host.at(2).unwrap().param_specs();
    let note = specs.iter().position(|spec| spec.name == "NOTE").unwrap();
    host.set_assign(2, note, Assign::starting(Source::lane(1, 0)))
        .unwrap();
    let other = specs
        .iter()
        .enumerate()
        .rposition(|(index, spec)| spec.assignable && index != note)
        .unwrap();
    let shaped = Assign {
        input: Some(Source::Jack(CvChannel::Three)),
        effect: Effect::Mul,
        ops: four_operations(),
    };
    host.set_assign(2, other, shaped).unwrap();

    // The clock and two of the cells, one of them free but for what it was
    // set to before.
    host.set_clock(ClockSettings {
        source: InputSource::Jack(2),
        bpm: 97,
        ppb: PulsesPerBeat::new(24).unwrap(),
        run: false,
        reset: InputSource::lane(0, 0).unwrap(),
    })
    .unwrap();
    host.set_cell(CellId::ALL[1], fullest_cell()).unwrap();
    let free = CellSettings {
        kind: CellKind::Off,
        ..fullest_cell()
    };
    host.set_cell(CellId::ALL[7], free).unwrap();

    // Outputs moved off their defaults: the last port of SUPERSAW to
    // nowhere.
    let ports = host.at(2).unwrap().output_ports().len();
    host.set_route(2, ports - 1, None).unwrap();
    assert!(host.set_focus(2));
    tick(&mut engine);
    engine
}

fn capture(engine: &MockEngine, name: &str) -> Vec<u8> {
    let mut out = vec![0; RECORD_MAX];
    let len = engine
        .apps()
        .capture(&PatchName::from_text(name), &mut out)
        .expect("a patch fits its record");
    out.truncate(len);
    out
}

#[test]
fn a_patch_comes_back_whole_in_a_module_that_played_another() {
    let engine = rich_engine();
    let bytes = capture(&engine, "RICH");
    let before = all_kept(engine.apps());
    let shared = shared_kept(engine.apps());

    let mut other = mock_engine(0);
    other.select_app(AppId::Ratchet);
    let playing = CellSettings {
        kind: CellKind::Env,
        ..CellSettings::DEFAULT
    };
    let host = other.apps_mut();
    host.set_cell(CellId::ALL[0], playing).unwrap();
    assert!(
        other.select_app_at(3, AppId::Melody),
        "same kind, other state"
    );
    let restored = other
        .restore_patch(&bytes)
        .expect("a patch of this firmware");
    assert_eq!(restored.skipped, 0);
    assert_eq!(all_kept(other.apps()), before);
    assert_eq!(shared_kept(other.apps()), shared, "none of the other's");
    assert_eq!(other.apps().focus(), 2);
    assert_eq!(
        oc_core::patch::name_of(&bytes).unwrap().as_str(),
        "RICH",
        "the name is the patch's"
    );
}

#[test]
fn every_applet_comes_back_with_every_setting_moved() {
    for id in AppId::ALL {
        let mut engine = mock_engine(0);
        assert!(engine.select_app_at(0, id));
        move_every_setting(engine.apps_mut(), 0);
        let bytes = capture(&engine, "ONE");
        let before = all_kept(engine.apps());
        let mut other = mock_engine(0);
        let restored = other.restore_patch(&bytes).unwrap();
        assert_eq!(restored.skipped, 0, "{id:?}");
        assert_eq!(all_kept(other.apps()), before, "{id:?}");
    }
}

#[test]
fn no_two_names_of_an_applet_share_a_key() {
    let mut apps: Vec<NameKey> = AppId::ALL.iter().map(|id| NameKey::of(id.name())).collect();
    apps.sort_by_key(|key| format!("{key:?}"));
    apps.dedup();
    assert_eq!(apps.len(), AppId::ALL.len(), "applets");
    for id in AppId::ALL {
        let mut engine = mock_engine(0);
        engine.select_app_at(0, id);
        let app = engine.apps().at(0).unwrap();
        for names in [
            app.param_specs()
                .iter()
                .map(|spec| spec.name)
                .collect::<Vec<_>>(),
            app.output_ports().iter().map(Port::name).collect(),
            app.input_ports().iter().map(|port| port.name).collect(),
        ] {
            let mut keys: Vec<String> = names
                .iter()
                .map(|name| format!("{:?}", NameKey::of(name)))
                .collect();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), names.len(), "{id:?}: {names:?}");
        }
    }
}

#[test]
fn the_fullest_patch_fits_its_record() {
    let mut largest = 0;
    for id in AppId::ALL {
        let mut engine = mock_engine(0);
        for position in 0..MAX_INSTANCES {
            engine.select_app_at(position, id);
            move_every_setting(engine.apps_mut(), position);
        }
        // Every cell and every assignable setting, as many as the pool
        // holds, read from an applet's port wherever the host takes one:
        // a lane is the longest source to write.
        let host = engine.apps_mut();
        let lane = InputSource::lane(0, 0).expect("a lane");
        for cell in CellId::ALL {
            let on_lanes = CellSettings {
                reset: lane,
                input: lane,
                signal: lane,
                ..fullest_cell()
            };
            if host.set_cell(cell, on_lanes).is_err() {
                let full = CellSettings {
                    signal: InputSource::Cell(cell),
                    ..fullest_cell()
                };
                host.set_cell(cell, full).unwrap();
            }
        }
        for position in 0..MAX_INSTANCES {
            let other = (position + 1) % MAX_INSTANCES;
            let count = host.at(position).unwrap().param_specs().len();
            for index in 0..count {
                let shaped = |input| Assign {
                    input: Some(input),
                    effect: Effect::Mul,
                    ops: Ops::of(&[Op::new(OpKind::Min, -400_000); MAX_OPS]),
                };
                let on_lane = Source::lane(other, 0).map(shaped);
                if on_lane.is_none_or(|assign| host.set_assign(position, index, assign).is_err()) {
                    let _ = host.set_assign(position, index, shaped(Source::Jack(CvChannel::Four)));
                }
            }
        }
        // The applets' own states are in the record already: counted apart,
        // at their largest, below.
        let mut states = 0;
        for position in 0..MAX_INSTANCES {
            let mut state = [0_u8; STATE_MAX];
            let app = engine.apps().at(position).unwrap();
            states += app.save_state(&mut state).unwrap_or(0);
        }
        let len = capture(&engine, "FULLEST ONE").len();
        largest = largest.max(len - states);
    }
    // Each state at most STATE_MAX, and its length on two bytes at most.
    assert!(
        largest + MAX_INSTANCES * (STATE_MAX + 2) < RECORD_MAX,
        "{largest} bytes"
    );
}

#[test]
fn an_unknown_setting_is_passed_over_and_counted() {
    let engine = rich_engine();
    let mut bytes = capture(&engine, "OLD");
    // Rename SUPERSAW's first setting's key in the bytes: a setting this
    // firmware no longer has.
    let specs = engine.apps().at(2).unwrap().param_specs();
    let mut buffer = [0_u8; 8];
    let key = postcard::to_slice(&NameKey::of(specs[0].name), &mut buffer).unwrap();
    let at = bytes
        .windows(key.len())
        .position(|window| window == &*key)
        .unwrap();
    bytes[at] ^= 0x01;
    let mut other = mock_engine(0);
    let restored = other.restore_patch(&bytes).unwrap();
    assert!(restored.skipped >= 1);
    assert_eq!(
        other.apps().at(2).unwrap().id(),
        AppId::Supersaw,
        "the rest loads"
    );
}

/// The bytes `value` is written in.
fn written<T: serde::Serialize>(value: &T) -> Vec<u8> {
    let mut buffer = [0; 64];
    postcard::to_slice(value, &mut buffer).unwrap().to_vec()
}

/// The fields of `settings`, as a patch holds them after their length.
fn fields<T: serde::Serialize>(settings: &T) -> Vec<u8> {
    let written = written(settings);
    assert_eq!(
        usize::from(written[0]),
        written.len() - 1,
        "their length first"
    );
    written[1..].to_vec()
}

/// `bytes`, the record of `settings` in it replaced by `record`.
fn with_record<T: serde::Serialize>(bytes: &[u8], settings: &T, record: &[u8]) -> Vec<u8> {
    let held = written(settings);
    let at = bytes
        .windows(held.len())
        .position(|window| window == held)
        .unwrap();
    let len = u8::try_from(record.len()).unwrap();
    [&bytes[..at], &[len], record, &bytes[at + held.len()..]].concat()
}

#[test]
fn an_unknown_cell_kind_is_passed_over() {
    let engine = rich_engine();
    let (clock, mut cells) = shared_kept(engine.apps());
    let bytes = capture(&engine, "LATER");
    // A kind a later firmware has.
    let mut record = fields(&cells[1]);
    record[0] = 0x7F;
    let mut other = mock_engine(0);
    let restored = other
        .restore_patch(&with_record(&bytes, &cells[1], &record))
        .unwrap();
    assert_eq!(restored.skipped, 1, "IN PART");
    cells[1] = CellSettings::DEFAULT;
    assert_eq!(shared_kept(other.apps()), (clock, cells), "the rest loads");
    assert_eq!(all_kept(other.apps()), all_kept(engine.apps()));
}

#[test]
fn a_cells_settings_may_grow_without_a_new_format() {
    let engine = rich_engine();
    let (_, cells) = shared_kept(engine.apps());
    let bytes = capture(&engine, "GROWN");
    let loaded = |record: &[u8]| {
        let mut other = mock_engine(0);
        let restored = other
            .restore_patch(&with_record(&bytes, &cells[1], record))
            .unwrap();
        assert_eq!(restored.skipped, 0);
        let (_, loaded) = shared_kept(other.apps());
        assert_eq!(loaded[7], cells[7], "the next one reads");
        loaded[1]
    };
    let record = fields(&cells[1]);
    // One written by a firmware that had two settings less: their defaults.
    let last = written(&cells[1].signal).len() + 1;
    let older = CellSettings {
        signal: CellSettings::DEFAULT.signal,
        taking: CellSettings::DEFAULT.taking,
        ..cells[1]
    };
    assert_eq!(loaded(&record[..record.len() - last]), older);
    // One with a setting more, which says nothing here.
    let longer = [record.as_slice(), &[1, 2, 3]].concat();
    assert_eq!(loaded(&longer), cells[1]);
}

#[test]
fn a_shared_source_keeps_a_link_to_a_port_that_is_gone() {
    let mut engine = mock_engine(0);
    assert!(engine.select_app_at(1, AppId::Ratchet));
    let burst = InputSource::lane(1, 1).unwrap();
    let held = CellSettings {
        kind: CellKind::Sample,
        signal: burst,
        input: InputSource::Jack(1),
        reset: burst,
        ..CellSettings::DEFAULT
    };
    let host = engine.apps_mut();
    host.set_cell(CellId::ALL[0], held).unwrap();
    host.set_clock(ClockSettings {
        source: burst,
        ..ClockSettings::DEFAULT
    })
    .unwrap();
    // Replaced, its links kept, as an assignment's are (journal/D-048):
    // SUPERSAW's port there carries sound.
    assert!(host.select_at(1, AppId::Supersaw));
    let kept = shared_kept(engine.apps());
    assert_eq!((kept.0.source, kept.1[0].signal), (burst, burst));
    let bytes = capture(&engine, "GONE");
    let mut other = mock_engine(0);
    assert_eq!(other.restore_patch(&bytes).unwrap().skipped, 0);
    assert_eq!(shared_kept(other.apps()), kept);

    // A source no module has is let go of, and said if it was read: the
    // reset of an S&H is not.
    let nowhere = CellSettings {
        signal: InputSource::Jack(4),
        input: InputSource::Lane { slot: 4, port: 0 },
        reset: InputSource::Jack(200),
        ..held
    };
    let bytes = with_record(&bytes, &held, &fields(&nowhere));
    let mut other = mock_engine(0);
    assert_eq!(other.restore_patch(&bytes).unwrap().skipped, 2);
    let unplugged = CellSettings {
        signal: InputSource::Off,
        input: InputSource::Off,
        reset: InputSource::Off,
        ..held
    };
    assert_eq!(shared_kept(other.apps()).1[0], unplugged);
    // A number out of its bounds: the cell is passed over.
    let far = CellSettings {
        hold_ms: 10_001,
        ..held
    };
    let bytes = with_record(&capture(&engine, "FAR"), &held, &fields(&far));
    assert_eq!(other.restore_patch(&bytes).unwrap().skipped, 1);
    assert_eq!(shared_kept(other.apps()).1[0], CellSettings::DEFAULT);
}

#[test]
fn a_clock_the_module_could_not_have_is_not_taken() {
    let mut engine = mock_engine(0);
    let held = ClockSettings {
        source: InputSource::Jack(1),
        bpm: 97,
        ..ClockSettings::DEFAULT
    };
    engine.apps_mut().set_clock(held).unwrap();
    let bytes = capture(&engine, "CLOCK");
    let loaded = |settings: ClockSettings| {
        let mut other = mock_engine(0);
        let bytes = with_record(&bytes, &held, &fields(&settings));
        let restored = other.restore_patch(&bytes).unwrap();
        (restored.skipped, shared_kept(other.apps()).0)
    };
    assert_eq!(loaded(held), (0, held));
    // Out of its bounds: as the module starts.
    let fast = ClockSettings { bpm: 301, ..held };
    assert_eq!(loaded(fast), (1, ClockSettings::DEFAULT));
    // Fed by itself: on its own.
    let looped = ClockSettings {
        source: InputSource::ClockReset,
        ..held
    };
    let alone = ClockSettings {
        source: InputSource::Off,
        ..held
    };
    assert_eq!(loaded(looped), (1, alone));
}

#[test]
fn bytes_that_are_no_patch_change_nothing() {
    let mut engine = rich_engine();
    let before = all_kept(engine.apps());
    let shared = shared_kept(engine.apps());
    let bytes = capture(&engine, "CUT");
    assert!(engine.restore_patch(&bytes[..bytes.len() - 3]).is_err());
    let mut other_format = bytes.clone();
    other_format[0] = 0xEE;
    assert!(engine.restore_patch(&other_format).is_err());
    assert_eq!(all_kept(engine.apps()), before);
    assert_eq!(shared_kept(engine.apps()), shared);
}

fn store() -> PatchStore<PatchMemoryFlash, Box<PatchBuffers>> {
    PatchStore::new(PatchMemoryFlash::erased(), Box::default())
}

#[test]
fn a_new_store_is_empty_and_starts_nothing() {
    let mut store = store();
    let mut engine = bare_mock_engine_at_boot(0);
    engine.skip_splash();
    assert_eq!(start(&mut engine, &mut store), Started::Fresh);
    for slot in PatchSlot::ALL {
        assert_eq!(engine.patch_directory().name(slot), None);
    }
    assert_eq!(
        engine.apps().occupied(),
        [false; MAX_INSTANCES],
        "every slot empty"
    );
}

/// Asks the page of `engine` for `request` and serves it from `store`.
fn ask(
    engine: &mut MockEngine,
    store: &mut PatchStore<PatchMemoryFlash, Box<PatchBuffers>>,
    request: PatchRequest,
) -> PatchOutcome {
    engine.request_patch(request);
    serve(engine, Some(store)).expect("a request was waiting")
}

#[test]
fn a_saved_patch_is_loaded_when_the_module_starts_again() {
    let mut store = store();
    let mut engine = rich_engine();
    let before = all_kept(engine.apps());
    let slot = PatchSlot::ALL[5];
    let name = PatchName::from_text("LIVE");
    assert_eq!(
        ask(&mut engine, &mut store, PatchRequest::Save(slot, name)),
        PatchOutcome::Saved
    );
    assert_eq!(engine.patch_directory().name(slot), Some(name));
    assert_eq!(engine.toast(), Some(Notice::Patch(PatchOutcome::Saved)));

    // A power cut: a new store over the same bytes, a new engine.
    let image = *store.flash().as_bytes();
    let mut store = PatchStore::new(PatchMemoryFlash::from_image(image), Box::default());
    let mut fresh = mock_engine(0);
    assert_eq!(
        start(&mut fresh, &mut store),
        Started::Loaded(slot, PatchOutcome::Loaded)
    );
    assert_eq!(all_kept(fresh.apps()), before);
    assert_eq!(fresh.patch_directory().name(slot), Some(name));
}

#[test]
fn load_delete_and_rename_keep_the_directory_and_the_last_slot() {
    let mut store = store();
    let mut engine = rich_engine();
    let first = PatchSlot::ALL[0];
    let second = PatchSlot::ALL[1];
    ask(
        &mut engine,
        &mut store,
        PatchRequest::Save(first, PatchName::default_for(first)),
    );
    let rich = all_kept(engine.apps());
    engine.select_app_at(0, AppId::Tone);
    ask(
        &mut engine,
        &mut store,
        PatchRequest::Save(second, PatchName::from_text("TONE")),
    );
    assert_eq!(store.last().unwrap(), Some(second));

    assert_eq!(
        ask(&mut engine, &mut store, PatchRequest::Load(first)),
        PatchOutcome::Loaded
    );
    assert_eq!(all_kept(engine.apps()), rich);
    assert_eq!(store.last().unwrap(), Some(first));

    let renamed = PatchName::from_text("RICH ONE");
    assert_eq!(
        ask(
            &mut engine,
            &mut store,
            PatchRequest::Rename(first, renamed)
        ),
        PatchOutcome::Renamed
    );
    assert_eq!(engine.patch_directory().name(first), Some(renamed));
    assert_eq!(store.directory().unwrap().name(first), Some(renamed));

    assert_eq!(
        ask(&mut engine, &mut store, PatchRequest::Delete(first)),
        PatchOutcome::Deleted
    );
    assert_eq!(engine.patch_directory().name(first), None);
    assert_eq!(store.last().unwrap(), None, "the last slot went with it");
    assert_eq!(store.load(first).unwrap(), None);
    assert_eq!(
        ask(&mut engine, &mut store, PatchRequest::Load(first)),
        PatchOutcome::Unreadable
    );
    assert_eq!(
        ask(
            &mut engine,
            &mut store,
            PatchRequest::Rename(first, renamed)
        ),
        PatchOutcome::Unreadable
    );
    assert!(store.load(second).unwrap().is_some(), "the other stays");
}

#[test]
fn eight_full_patches_saved_again_and_again_keep_fitting() {
    let mut store = store();
    let mut engine = rich_engine();
    for round in 0..12 {
        for slot in PatchSlot::ALL {
            assert_eq!(
                ask(
                    &mut engine,
                    &mut store,
                    PatchRequest::Save(slot, PatchName::default_for(slot))
                ),
                PatchOutcome::Saved,
                "round {round}, {slot:?}"
            );
        }
    }
    let directory = store.directory().unwrap();
    for slot in PatchSlot::ALL {
        assert_eq!(directory.name(slot), Some(PatchName::default_for(slot)));
    }
    assert_eq!(PATCH_SLOTS, 8);
}

#[test]
fn without_a_store_every_request_fails() {
    let mut engine = mock_engine(0);
    engine.request_patch(PatchRequest::Load(PatchSlot::ALL[0]));
    assert_eq!(
        serve::<_, _, _, _, _, _, PatchMemoryFlash, Box<PatchBuffers>>(&mut engine, None),
        Some(PatchOutcome::Failed)
    );
    assert_eq!(
        serve::<_, _, _, _, _, _, PatchMemoryFlash, Box<PatchBuffers>>(&mut engine, None),
        None
    );
}

/// Holds `button` long enough for a long press, then lets it go.
fn long_press(engine: &mut MockEngine, button: Button) {
    engine.parts_mut().3.hold(button, true);
    for _ in 0..=LONG_PRESS_TICKS {
        tick(engine);
    }
    engine.parts_mut().3.hold(button, false);
    tick(engine);
}

/// Turns the left or right encoder by `detents`.
fn turn(engine: &mut MockEngine, encoder: usize, detents: i8) {
    engine.parts_mut().3.turn(encoder, detents);
    tick(engine);
}

/// Clicks an encoder's switch.
fn press(engine: &mut MockEngine, button: Button) {
    engine.parts_mut().3.hold(button, true);
    for _ in 0..5 {
        tick(engine);
    }
    engine.parts_mut().3.hold(button, false);
    for _ in 0..5 {
        tick(engine);
    }
}

/// Clicks the right encoder: it opens a line of the global page, and does
/// the action it picked on a slot.
fn click(engine: &mut MockEngine) {
    press(engine, Button::RightEncoder);
}

/// Clicks the left encoder: it leaves the page.
fn left_click(engine: &mut MockEngine) {
    press(engine, Button::LeftEncoder);
}

#[test]
fn the_panel_saves_then_loads_a_patch_from_the_global_page() {
    let mut store = store();
    let mut engine = rich_engine();
    let rich = all_kept(engine.apps());
    long_press(&mut engine, Button::Down);
    assert!(engine.global_is_open());
    turn(&mut engine, 0, 1);
    click(&mut engine);
    assert!(
        engine.patches_is_open(),
        "PATCH SAVE/LOAD is the second line"
    );

    turn(&mut engine, 0, 2);
    click(&mut engine);
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        Some(PatchOutcome::Saved)
    );
    let slot = PatchSlot::ALL[2];
    assert_eq!(
        engine.patch_directory().name(slot),
        Some(PatchName::default_for(slot))
    );
    assert!(engine.patches_is_open(), "a save stays on the page");

    engine.select_app_at(0, AppId::Tone);
    // The slot now holds a patch: `LOAD` is its first action.
    click(&mut engine);
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        Some(PatchOutcome::Loaded)
    );
    assert!(!engine.patches_is_open(), "a load goes back to the applet");
    assert_eq!(all_kept(engine.apps()), rich);
}

#[test]
fn the_left_click_goes_back_to_the_global_page_and_a_long_down_closes_neither() {
    let mut engine = mock_engine(0);
    long_press(&mut engine, Button::Down);
    turn(&mut engine, 0, 1);
    click(&mut engine);
    assert!(engine.patches_is_open());
    left_click(&mut engine);
    assert!(engine.global_is_open(), "from a slot, nothing done");
    click(&mut engine);
    assert!(engine.patches_is_open());
    long_press(&mut engine, Button::Down);
    assert!(engine.patches_is_open(), "the left switch alone leaves");
    left_click(&mut engine);
    left_click(&mut engine);
    assert!(!engine.patches_is_open() && !engine.global_is_open());
}

#[test]
fn a_bank_exported_comes_back_in_another_store() {
    let mut store = store();
    let mut engine = rich_engine();
    let rich = all_kept(engine.apps());
    ask(
        &mut engine,
        &mut store,
        PatchRequest::Save(PatchSlot::ALL[1], PatchName::from_text("B")),
    );
    ask(
        &mut engine,
        &mut store,
        PatchRequest::Save(PatchSlot::ALL[6], PatchName::from_text("G")),
    );
    let mut bank = vec![0; BANK_MAX];
    let len = store.export(&mut bank).unwrap();
    bank.truncate(len);

    let mut other = self::store();
    assert_eq!(other.import(&bank), Ok(true));
    let directory = other.directory().unwrap();
    assert_eq!(
        directory.name(PatchSlot::ALL[1]),
        Some(PatchName::from_text("B"))
    );
    assert_eq!(
        directory.name(PatchSlot::ALL[6]),
        Some(PatchName::from_text("G"))
    );
    assert_eq!(directory.name(PatchSlot::ALL[0]), None);
    let mut fresh = mock_engine(0);
    assert_eq!(
        start(&mut fresh, &mut other),
        Started::Loaded(PatchSlot::ALL[6], PatchOutcome::Loaded)
    );
    assert_eq!(all_kept(fresh.apps()), rich);

    assert_eq!(other.import(&bank[..len - 1]), Ok(false), "cut short");
    assert_eq!(
        other.directory().unwrap(),
        oc_core::patch::PatchDirectory::EMPTY
    );
    assert_eq!(other.import(&[]), Ok(false));
}

#[test]
fn patch_reset_empties_the_module_but_keeps_the_stored_patches() {
    let mut store = store();
    let mut engine = rich_engine();
    ask(
        &mut engine,
        &mut store,
        PatchRequest::Save(PatchSlot::ALL[0], PatchName::from_text("KEPT")),
    );
    long_press(&mut engine, Button::Down);
    turn(&mut engine, 0, 2);
    click(&mut engine);
    assert!(engine.global_is_open(), "SURE? first");
    assert_eq!(engine.apps().at(1).unwrap().id(), AppId::Notes);
    click(&mut engine);
    assert!(!engine.global_is_open(), "back to the applet");
    assert_eq!(engine.toast(), Some(Notice::Patch(PatchOutcome::Reset)));
    let fresh = bare_mock_engine_at_boot(0);
    assert_eq!(all_kept(engine.apps()), all_kept(fresh.apps()));
    assert_eq!(
        engine.apps().occupied(),
        [false; MAX_INSTANCES],
        "every slot empty"
    );
    assert_eq!(engine.apps().focus(), 0);
    assert_eq!(
        store.last().unwrap(),
        Some(PatchSlot::ALL[0]),
        "the flash untouched"
    );
}

/// A bank as [`PatchStore::export`] writes it, holding `record` in the first
/// slot alone, none last loaded.
fn bank_of(record: &[u8]) -> Vec<u8> {
    let mut bank = vec![0xFF];
    bank.extend_from_slice(&u16::try_from(record.len()).unwrap().to_le_bytes());
    bank.extend_from_slice(record);
    for _ in 1..PATCH_SLOTS {
        bank.extend_from_slice(&[0, 0]);
    }
    bank
}

#[test]
fn a_bank_whose_patch_names_do_not_read_is_refused() {
    // The format, then a name 11 symbols long in a room of 10: renaming it
    // and taking a letter off would index past its last place.
    let mut record = vec![oc_core::patch::FORMAT, 11];
    record.extend_from_slice(b"ABCDEFGHIJ");
    let mut store = store();
    assert_eq!(store.import(&bank_of(&record)), Ok(false));
    assert_eq!(store.load(PatchSlot::ALL[0]).unwrap(), None, "nothing kept");

    // A patch of another format is not this firmware's to judge: kept.
    let foreign = [oc_core::patch::FORMAT + 1, 0xAB, 0xCD];
    assert_eq!(store.import(&bank_of(&foreign)), Ok(true));
    assert_eq!(
        store.load(PatchSlot::ALL[0]).unwrap(),
        Some(&foreign[..]),
        "kept as it came"
    );
}

#[test]
fn a_slot_holding_a_patch_this_firmware_cannot_read_asks_before_a_save() {
    let mut store = store();
    let slot = PatchSlot::ALL[0];
    // A later firmware's patch, of a format this one does not read.
    let foreign = [oc_core::patch::FORMAT + 1, 1, 2, 3];
    store
        .save_with(slot, |out| {
            out[..foreign.len()].copy_from_slice(&foreign);
            Ok(foreign.len())
        })
        .unwrap();
    let mut engine = mock_engine(0);
    assert_eq!(start(&mut engine, &mut store), Started::Fresh);
    long_press(&mut engine, Button::Down);
    turn(&mut engine, 0, 1);
    click(&mut engine);
    assert!(engine.patches_is_open());
    assert_eq!(engine.patch_page().slot(), slot);

    click(&mut engine);
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        None,
        "SURE? first: the slot is not empty"
    );
    assert_eq!(store.load(slot).unwrap(), Some(&foreign[..]), "untouched");
    click(&mut engine);
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        Some(PatchOutcome::Saved)
    );
    assert_eq!(
        engine.patch_directory().name(slot),
        Some(PatchName::default_for(slot))
    );
}

#[test]
fn an_assignment_on_a_port_no_instance_can_have_is_passed_over() {
    let engine = rich_engine();
    let note = engine
        .apps()
        .at(2)
        .unwrap()
        .param_specs()
        .iter()
        .position(|spec| spec.name == "NOTE")
        .unwrap();
    let from_notes = engine.apps().assign(2, note).unwrap();
    assert_eq!(from_notes.input, Source::lane(1, 0));
    let mut bytes = capture(&engine, "PAST");
    // `SUPERSAW`'s `NOTE` read from a fifth slot, in the bytes: an input the
    // submenu never offers, which would read 0 V.
    let mut buffer = [0_u8; 32];
    let was = postcard::to_slice(&from_notes, &mut buffer)
        .unwrap()
        .to_vec();
    let past = Assign {
        input: Some(Source::Lane { slot: 4, port: 0 }),
        ..from_notes
    };
    let mut buffer = [0_u8; 32];
    let now = postcard::to_slice(&past, &mut buffer).unwrap().to_vec();
    assert_eq!(was.len(), now.len());
    let at = bytes
        .windows(was.len())
        .position(|window| window == was)
        .unwrap();
    bytes[at..at + now.len()].copy_from_slice(&now);

    let mut other = mock_engine(0);
    let restored = other.restore_patch(&bytes).unwrap();
    assert_eq!(restored.skipped, 1, "counted, as a value refused");
    assert_ne!(other.apps().assign(2, note).unwrap().input, past.input);
}

#[test]
fn a_patch_saved_before_an_output_was_renamed_loses_its_route_alone() {
    let mut engine = mock_engine(0);
    let host = engine.apps_mut();
    let ids = [
        AppId::Entropic,
        AppId::Ratchet,
        AppId::Acidity,
        AppId::Melody,
    ];
    for (slot, id) in ids.into_iter().enumerate() {
        host.select_at(slot, id);
    }
    for slot in 0..MAX_INSTANCES {
        for port in 0..host.at(slot).unwrap().output_ports().len() {
            host.set_route(slot, port, None).unwrap();
        }
    }
    // `RAND` and `BRST` on a jack each, beside an output of their own app,
    // and read: a setting, an input, the clock.
    let jacks = [(0, 0), (0, 1), (1, 0), (1, 1)];
    for ((slot, port), jack) in jacks.into_iter().zip(CvChannel::ALL) {
        host.set_route(slot, port, Some(jack)).unwrap();
    }
    let burst = InputSource::Lane { slot: 1, port: 1 };
    let reso = host.at(2).unwrap().param_specs();
    let reso = reso.iter().position(|spec| spec.name == "RESO").unwrap();
    host.set_assign(2, reso, Assign::starting(Source::lane(0, 1)))
        .unwrap();
    host.set_input(3, 0, burst).unwrap();
    host.set_clock(ClockSettings {
        source: burst,
        ..ClockSettings::DEFAULT
    })
    .unwrap();

    // As a firmware that named them otherwise wrote it.
    let mut bytes = capture(&engine, "BEFORE");
    for (now, before) in [("RAND", "RANDOM"), ("BRST", "BURST")] {
        let (now, before) = (written(&NameKey::of(now)), written(&NameKey::of(before)));
        assert_eq!(now.len(), before.len());
        let found: Vec<_> = (0..bytes.len())
            .filter(|&at| bytes[at..].starts_with(&now))
            .collect();
        assert_eq!(found.len(), 1);
        bytes[found[0]..][..now.len()].copy_from_slice(&before);
    }
    let mut other = mock_engine(0);
    assert_eq!(other.restore_patch(&bytes).unwrap().skipped, 2);

    let host = engine.apps_mut();
    host.set_route(0, 1, None).unwrap();
    host.set_route(1, 1, None).unwrap();
    assert_eq!(all_kept(other.apps()), all_kept(engine.apps()));
    assert_eq!(shared_kept(other.apps()), shared_kept(engine.apps()));
    assert_eq!(shared_kept(other.apps()).0.source, burst);
}

/// Patches captured by the firmwares of formats 1 and 2, by their own code
/// (journal/D-060).
const OLDER: [&[u8]; 2] = [
    include_bytes!("patches/format-1.record"),
    include_bytes!("patches/format-2.record"),
];

#[test]
fn the_directory_knows_the_oldest_format_it_holds() {
    let slot = PatchSlot::ALL[0];
    for (older, format) in OLDER.into_iter().zip(1..) {
        let mut store = store();
        assert_eq!(store.directory().unwrap().oldest_format(), None, "empty");
        assert_eq!(store.import(&bank_of(older)), Ok(true));
        let mut engine = rich_engine();
        engine.set_patch_directory(store.directory().unwrap());
        assert_eq!(engine.patch_directory().oldest_format(), Some(format));

        // A patch of this firmware's beside it leaves it the oldest.
        engine.request_patch(PatchRequest::Save(
            PatchSlot::ALL[1],
            PatchName::from_text("NOW"),
        ));
        assert_eq!(
            serve(&mut engine, Some(&mut store)),
            Some(PatchOutcome::Saved)
        );
        assert_eq!(engine.patch_directory().oldest_format(), Some(format));
        // Written over, the oldest is this firmware's.
        engine.request_patch(PatchRequest::Delete(slot));
        assert_eq!(
            serve(&mut engine, Some(&mut store)),
            Some(PatchOutcome::Deleted)
        );
        assert_eq!(
            engine.patch_directory().oldest_format(),
            Some(oc_core::patch::FORMAT)
        );
        assert_eq!(store.directory().unwrap(), engine.patch_directory());
    }
}

#[cfg(not(feature = "formats-0.8"))]
#[test]
fn a_patch_of_an_older_format_is_kept_but_not_read() {
    let slot = PatchSlot::ALL[0];
    for (older, format) in OLDER.into_iter().zip(1..) {
        assert_eq!(older[0], format);
        assert_eq!(name_of(older), None);
        let mut renamed = older.to_vec();
        assert!(!rename_in(&mut renamed, &PatchName::from_text("NEW")));
        assert_eq!(renamed, older, "left as it is");

        let mut store = store();
        assert_eq!(store.import(&bank_of(older)), Ok(true), "kept");
        assert_eq!(
            store.directory().unwrap().content(slot),
            oc_core::patch::SlotContent::Unreadable,
            "`????`"
        );

        // Loaded, it says so and changes nothing of what plays.
        let mut engine = rich_engine();
        let before = (all_kept(engine.apps()), shared_kept(engine.apps()));
        assert!(engine.restore_patch(older).is_err());
        engine.request_patch(PatchRequest::Load(slot));
        let outcome = serve(&mut engine, Some(&mut store));
        assert_eq!(outcome, Some(PatchOutcome::Unreadable));
        let after = (all_kept(engine.apps()), shared_kept(engine.apps()));
        assert_eq!(after, before);
        // Nothing to migrate in a format this build does not read.
        engine.request_patch(PatchRequest::Migrate(slot));
        assert_eq!(
            serve(&mut engine, Some(&mut store)),
            Some(PatchOutcome::Unreadable)
        );
        assert_eq!(store.load(slot).unwrap().unwrap(), older, "untouched");

        // The one the module starts with, it starts empty.
        store.set_last(Some(slot)).unwrap();
        let mut engine = bare_mock_engine_at_boot(0);
        assert_eq!(
            start(&mut engine, &mut store),
            Started::Loaded(slot, PatchOutcome::Unreadable)
        );
        assert_eq!(engine.apps().at(0).unwrap().id(), AppId::Nothing);
        // For the firmware that wrote it to start with again.
        assert_eq!(store.load(slot).unwrap().unwrap(), older, "untouched");
        assert_eq!(store.last().unwrap(), Some(slot));
    }
}

/// With nothing assigned, a patch reads the same in formats 2 and 3: only its
/// first byte tells which firmware wrote it.
#[test]
fn a_patch_is_read_in_its_own_format_alone() {
    let mut bytes = capture(&mock_engine(0), "PLAIN");
    let mut engine = rich_engine();
    let before = all_kept(engine.apps());
    // The formats before are read with the feature `formats-0.8`.
    let refused: &[u8] = if cfg!(feature = "formats-0.8") {
        &[FORMAT + 1]
    } else {
        &[FORMAT - 2, FORMAT - 1, FORMAT + 1]
    };
    for &format in refused {
        bytes[0] = format;
        assert!(engine.restore_patch(&bytes).is_err(), "format {format}");
        assert_eq!(all_kept(engine.apps()), before, "format {format}");
    }
    bytes[0] = FORMAT;
    assert!(engine.restore_patch(&bytes).is_ok());
}

#[test]
fn a_port_shaped_by_hand_comes_back_shaped() {
    let mut engine = rich_engine();
    let specs = engine.apps().at(2).unwrap().param_specs();
    let note = specs.iter().position(|spec| spec.name == "NOTE").unwrap();
    let shaped = Assign {
        input: Source::lane(2, 1),
        effect: Effect::Add,
        ops: Ops::of(&[Op::new(OpKind::Mult, 50)]),
    };
    engine.apps_mut().set_assign(2, note, shaped).unwrap();
    let bytes = capture(&engine, "SHAPED");
    let mut other = mock_engine(0);
    assert_eq!(other.restore_patch(&bytes).unwrap().skipped, 0);
    assert_eq!(other.apps().assign(2, note), Some(shaped));
}

#[test]
fn an_assignment_on_a_port_that_reads_0_v_comes_back_as_it_was() {
    // `SUPERSAW`'s `NOTE` reads `NOTES`' first port; `NOTES` then goes. The
    // assignment stays and reads 0 V (journal/D-048), and a patch saved
    // so keeps it whole.
    let mut engine = rich_engine();
    let note = engine
        .apps()
        .at(2)
        .unwrap()
        .param_specs()
        .iter()
        .position(|spec| spec.name == "NOTE")
        .unwrap();
    assert!(engine.select_app_at(1, AppId::Nothing));
    let live = engine.apps().assign(2, note).unwrap();
    assert_eq!(live.input, Source::lane(1, 0), "it stays as it is");
    let before = all_kept(engine.apps());
    let bytes = capture(&engine, "GONE");

    let mut other = mock_engine(0);
    let restored = other.restore_patch(&bytes).unwrap();
    assert_eq!(restored.skipped, 0, "loaded whole");
    assert_eq!(other.apps().assign(2, note), Some(live));
    assert_eq!(all_kept(other.apps()), before);
}

/// A patch captured by the firmware before format 2, by its own code:
/// `MELODY`, and `SUPERSAW` with `NOTE` on `MELODY`'s `NOTE` under a shaping
/// that format kept but did not apply, and `DETUNE` on `CV3`, shaped.
#[cfg(feature = "formats-0.8")]
const FORMAT_1: &[u8] = OLDER[0];

/// What is passed over in it: `SUPERSAW`'s `L/MONO` and `R/MONO`, named `L`
/// and `R` since (journal/D-048). Nothing is lost, both being at `OFF`.
#[cfg(feature = "formats-0.8")]
const RENAMED_OUTPUTS: usize = 2;

#[cfg(feature = "formats-0.8")]
#[test]
fn a_format_1_patch_sounds_as_before() {
    assert_eq!(FORMAT_1[0], 1);
    assert_eq!(name_of(FORMAT_1).unwrap().as_str(), "FORMAT ONE");
    let mut engine = mock_engine(0);
    assert_eq!(
        engine.restore_patch(&converted(FORMAT_1)).unwrap().skipped,
        RENAMED_OUTPUTS
    );

    let host = engine.apps();
    let specs = host.at(1).unwrap().param_specs();
    let index = |name: &str| specs.iter().position(|spec| spec.name == name).unwrap();
    // A port set the parameter to the level it carried, the shaping kept
    // without effect (journal/D-048): what `SET` does, neutral.
    let note = host.assign(1, index("NOTE")).unwrap();
    assert_eq!(
        note,
        Assign {
            input: Source::lane(0, 0),
            effect: Effect::Set,
            ..Assign::NONE
        }
    );
    assert_eq!(note.reading(4_250), Some((4_250, Effect::Set)));
    // A jack was shaped, and still is.
    assert_eq!(
        host.assign(1, index("DETUNE")).unwrap(),
        Assign {
            input: Some(Source::Jack(CvChannel::Three)),
            effect: Effect::Mul,
            ops: four_operations(),
        }
    );

    // Saved again, it is of this format, its ports shaped as they say.
    let saved = capture(&engine, "AGAIN");
    assert_eq!(saved[0], FORMAT);
    let before = all_kept(engine.apps());
    let mut other = mock_engine(0);
    assert_eq!(other.restore_patch(&saved).unwrap().skipped, 0);
    assert_eq!(all_kept(other.apps()), before);
}

/// A patch captured by the firmware of format 2, by its own code: `MELODY`
/// with `LENGTH` on `G1`, a number of 16, at half its scale; `SUPERSAW` with
/// `NOTE` on `MELODY`'s `NOTE`, added at half its scale and 1 V up, and
/// `DETUNE` on `CV3`, shaped by every field.
#[cfg(feature = "formats-0.8")]
const FORMAT_2: &[u8] = OLDER[1];

#[cfg(feature = "formats-0.8")]
#[test]
fn an_old_patch_shapes_as_before() {
    // Format 1's, `a_format_1_patch_sounds_as_before`.
    assert_eq!(FORMAT_2[0], 2);
    assert_eq!(name_of(FORMAT_2).unwrap().as_str(), "FORMAT TWO");
    let mut engine = mock_engine(0);
    assert_eq!(
        engine.restore_patch(&converted(FORMAT_2)).unwrap().skipped,
        0
    );
    let host = engine.apps();
    let assign = |position: usize, name: &str| {
        let specs = host.at(position).unwrap().param_specs();
        let index = specs.iter().position(|spec| spec.name == name).unwrap();
        host.assign(position, index).unwrap()
    };
    let half = Op::new(OpKind::Mult, 50);
    let length = assign(0, "LENGTH");
    assert_eq!(
        length,
        Assign {
            ops: Ops::of(&[half]),
            ..Assign::starting(Some(Source::Cell(CellId::ALL[0])))
        }
    );
    let note = assign(1, "NOTE");
    assert_eq!(
        note,
        Assign {
            input: Source::lane(0, 0),
            effect: Effect::Add,
            ops: Ops::of(&[half, Op::new(OpKind::Add, 100)]),
        }
    );
    assert_eq!(note.reading(2_000), Some((2_000, Effect::Add)));
    assert_eq!(
        assign(1, "DETUNE"),
        Assign {
            input: Some(Source::Jack(CvChannel::Three)),
            effect: Effect::Mul,
            ops: four_operations(),
        }
    );
    tick(&mut engine);
    assert_eq!(length.number(&engine.apps().bus()), Some(8), "half of 16");

    // Saved again, it is of this format.
    let saved = capture(&engine, "AGAIN");
    assert_eq!(saved[0], FORMAT);
    let before = all_kept(engine.apps());
    let mut other = mock_engine(0);
    assert_eq!(other.restore_patch(&saved).unwrap().skipped, 0);
    assert_eq!(all_kept(other.apps()), before);
}

#[cfg(feature = "formats-0.8")]
#[test]
fn a_format_1_patch_is_listed_renamed_and_loaded_from_the_store() {
    let slot = PatchSlot::ALL[0];
    let mut store = store();
    assert_eq!(store.import(&bank_of(FORMAT_1)), Ok(true));
    assert_eq!(
        store.directory().unwrap().name(slot),
        Some(PatchName::from_text("FORMAT ONE")),
        "listed, not `????`"
    );
    let mut engine = mock_engine(0);
    engine.request_patch(PatchRequest::Load(slot));
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        Some(PatchOutcome::Partial),
        "but for the outputs renamed since"
    );
    assert_eq!(engine.apps().at(1).unwrap().id(), AppId::Supersaw);

    let mut record = FORMAT_1.to_vec();
    assert!(rename_in(&mut record, &PatchName::from_text("KEPT")));
    assert_eq!(record[0], 1, "renamed as it is");
    assert_eq!(name_of(&record).unwrap().as_str(), "KEPT");

    // A name that does not read is refused in this format too.
    record[1] = 11;
    assert_eq!(store.import(&bank_of(&record)), Ok(false));
}

/// `older` converted to this firmware's format, as the store does before a
/// load (journal/D-060).
#[cfg(feature = "formats-0.8")]
fn converted(older: &[u8]) -> Vec<u8> {
    let mut out = vec![0; RECORD_MAX];
    let len = oc_core::formats::v0_8::convert_patch(older, &mut out).unwrap();
    out.truncate(len);
    assert_eq!(out[0], FORMAT);
    out
}

#[cfg(feature = "formats-0.8")]
#[test]
fn the_core_restores_this_format_alone_the_older_ones_converted_first() {
    for older in OLDER {
        let mut engine = rich_engine();
        let before = all_kept(engine.apps());
        assert!(engine.restore_patch(older).is_err(), "format {}", older[0]);
        assert_eq!(all_kept(engine.apps()), before);
        assert!(engine.restore_patch(&converted(older)).is_ok());
    }
    // This format's is not converted.
    let current = capture(&rich_engine(), "NOW");
    let mut out = vec![0; RECORD_MAX];
    assert!(oc_core::formats::v0_8::convert_patch(&current, &mut out).is_err());
}

#[cfg(feature = "formats-0.8")]
#[test]
fn migrate_writes_an_older_patch_again_in_this_format() {
    let slot = PatchSlot::ALL[0];
    for (older, format) in OLDER.into_iter().zip(1..) {
        let mut store = store();
        assert_eq!(store.import(&bank_of(older)), Ok(true));
        let mut engine = rich_engine();
        engine.set_patch_directory(store.directory().unwrap());
        assert!(engine.patch_directory().older(slot), "format {format}");
        let playing = all_kept(engine.apps());

        engine.request_patch(PatchRequest::Migrate(slot));
        assert_eq!(
            serve(&mut engine, Some(&mut store)),
            Some(PatchOutcome::Saved)
        );
        assert_eq!(all_kept(engine.apps()), playing, "nothing playing changes");
        let record = store.load(slot).unwrap().unwrap().to_vec();
        assert_eq!(record, converted(older), "written again in this format");
        assert_eq!(name_of(&record), name_of(older), "under its name");
        assert!(!engine.patch_directory().older(slot));
        assert_eq!(store.directory().unwrap(), engine.patch_directory());

        // Nothing left to migrate.
        engine.request_patch(PatchRequest::Migrate(slot));
        assert_eq!(
            serve(&mut engine, Some(&mut store)),
            Some(PatchOutcome::Unreadable)
        );
        assert_eq!(store.load(slot).unwrap().unwrap(), record);
    }
}

#[cfg(feature = "formats-0.8")]
#[test]
fn a_rename_leaves_an_older_patch_to_migrate() {
    let slot = PatchSlot::ALL[0];
    let mut store = store();
    assert_eq!(store.import(&bank_of(OLDER[1])), Ok(true));
    let mut engine = rich_engine();
    engine.set_patch_directory(store.directory().unwrap());
    engine.request_patch(PatchRequest::Rename(slot, PatchName::from_text("KEPT")));
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        Some(PatchOutcome::Renamed)
    );
    assert!(engine.patch_directory().older(slot), "still of its format");
    assert_eq!(store.directory().unwrap(), engine.patch_directory());
}

/// Format 2 before the module's clock and cells followed the slots: a record
/// that ends with them, as format 1's.
#[cfg(feature = "formats-0.8")]
fn format_2_without_its_tail() -> Vec<u8> {
    let mut record = OLDER[0].to_vec();
    record[0] = 2;
    record
}

#[cfg(feature = "formats-0.8")]
#[test]
fn a_format_2_patch_ending_with_its_slots_converts_with_the_clock_as_it_starts() {
    let mut engine = rich_engine();
    let restored = engine.restore_patch(&converted(&format_2_without_its_tail()));
    assert!(restored.is_ok());
    assert_eq!(
        shared_kept(engine.apps()),
        shared_kept(mock_engine(0).apps()),
        "the clock and the cells as they start"
    );
    // Format 1's, the same.
    let mut engine = rich_engine();
    engine.restore_patch(&converted(FORMAT_1)).unwrap();
    assert_eq!(
        shared_kept(engine.apps()),
        shared_kept(mock_engine(0).apps())
    );
}

#[cfg(feature = "formats-0.8")]
#[test]
fn migrate_writes_nothing_that_would_not_load() {
    let slot = PatchSlot::ALL[0];
    // Cut in its shared tail: it converts, but would not load.
    let mut cut = OLDER[1].to_vec();
    cut.pop();
    let mut store = store();
    assert_eq!(store.import(&bank_of(&cut)), Ok(true));
    let mut engine = rich_engine();
    engine.set_patch_directory(store.directory().unwrap());
    engine.request_patch(PatchRequest::Migrate(slot));
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        Some(PatchOutcome::Unreadable)
    );
    assert_eq!(store.load(slot).unwrap().unwrap(), cut, "untouched");
    assert!(engine.patch_directory().older(slot));
}

/// What the patch `patches/format-3-eight-cells.record` sets each of its
/// cells to, every kind among them.
fn eight_cells() -> [CellSettings; 8] {
    let clock = InputSource::Clock(Ratio::times(4).unwrap());
    let base = CellSettings::DEFAULT;
    [
        CellSettings {
            kind: CellKind::Number,
            number: 16,
            ..base
        },
        CellSettings {
            kind: CellKind::Volts,
            volts_mv: -2_500,
            ..base
        },
        CellSettings {
            kind: CellKind::Lfo,
            shape: LfoShape::Random,
            synced: true,
            ratio: Ratio::every(4).unwrap(),
            ..base
        },
        CellSettings {
            kind: CellKind::Env,
            input: clock,
            attack_ms: 0,
            hold_ms: 80,
            decay_ms: 0,
            ..base
        },
        CellSettings {
            kind: CellKind::Sample,
            input: InputSource::Jack(1),
            signal: InputSource::Cell(CellId::ALL[2]),
            taking: Taking::Track,
            ..base
        },
        CellSettings {
            kind: CellKind::Vca,
            input: InputSource::Cell(CellId::ALL[3]),
            signal: InputSource::Jack(0),
            ..base
        },
        CellSettings {
            kind: CellKind::Number,
            number: -9_999,
            ..base
        },
        CellSettings {
            kind: CellKind::Lfo,
            shape: LfoShape::Triangle,
            bipolar: true,
            rate_mhz: 2_500,
            ..base
        },
    ]
}

/// A patch captured by the firmware of eight cells (the commit before
/// journal/D-074's revision for twelve), its cells as [`eight_cells`] sets
/// them: no other cell is in it.
const EIGHT_CELLS: &[u8] = include_bytes!("patches/format-3-eight-cells.record");

/// Every cell set, a different way each: the eight of [`eight_cells`], then
/// four more.
fn twelve_cells() -> Vec<CellSettings> {
    let mut cells = eight_cells().to_vec();
    cells.extend([
        CellSettings {
            kind: CellKind::Number,
            number: 12,
            ..CellSettings::DEFAULT
        },
        CellSettings {
            kind: CellKind::Vca,
            signal: InputSource::Cell(CellId::new(8).unwrap()),
            input: InputSource::Cell(CellId::ALL[1]),
            ..CellSettings::DEFAULT
        },
        CellSettings {
            kind: CellKind::Env,
            gated: true,
            input: InputSource::Jack(3),
            sustain: 40,
            ..CellSettings::DEFAULT
        },
        fullest_cell(),
    ]);
    cells
}

#[test]
fn every_one_of_twelve_cells_comes_back_from_the_store() {
    assert_eq!(CellId::ALL.len(), 12);
    let mut store = store();
    let mut engine = rich_engine();
    let host = engine.apps_mut();
    for (cell, settings) in CellId::ALL.into_iter().zip(twelve_cells()) {
        host.set_cell(cell, settings).unwrap();
    }
    tick(&mut engine);
    let shared = shared_kept(engine.apps());
    let slot = PatchSlot::ALL[0];
    let name = PatchName::from_text("TWELVE");
    assert_eq!(
        ask(&mut engine, &mut store, PatchRequest::Save(slot, name)),
        PatchOutcome::Saved
    );
    engine.apps_mut().reset_patch();
    assert_ne!(shared_kept(engine.apps()), shared);
    assert_eq!(
        ask(&mut engine, &mut store, PatchRequest::Load(slot)),
        PatchOutcome::Loaded
    );
    assert_eq!(shared_kept(engine.apps()), shared);
}

#[test]
fn a_patch_of_eight_cells_reads_with_the_others_free() {
    assert_eq!(EIGHT_CELLS[0], FORMAT, "no new format");
    let mut engine = rich_engine();
    // Every cell busy before: those the patch leaves out are freed.
    let host = engine.apps_mut();
    for (cell, settings) in CellId::ALL.into_iter().zip(twelve_cells()) {
        host.set_cell(cell, settings).unwrap();
    }
    let restored = engine.restore_patch(EIGHT_CELLS).unwrap();
    assert_eq!(restored.skipped, 0);
    let (_, cells) = shared_kept(engine.apps());
    assert_eq!(cells[..8], eight_cells());
    assert_eq!(cells[8..], [CellSettings::DEFAULT; 4], "G9 to G12 free");
}

#[test]
fn a_cell_past_the_last_is_passed_over_and_counted() {
    let engine = mock_engine(0);
    let free = capture(&engine, "LATER");
    // The count of cells is the last byte of a patch with none.
    assert_eq!(free.last(), Some(&0));
    let mut engine = mock_engine(0);
    let last = CellId::ALL[CellId::ALL.len() - 1];
    engine.apps_mut().set_cell(last, eight_cells()[0]).unwrap();
    let mut bytes = capture(&engine, "LATER");
    let at = free.len();
    assert_eq!((bytes[at - 1], bytes[at]), (1, 11), "one cell, G12");
    // As a firmware of more cells would write its thirteenth.
    bytes[at] = 12;
    let mut other = mock_engine(0);
    let restored = other.restore_patch(&bytes).unwrap();
    assert_eq!(restored.skipped, 1);
    let (_, cells) = shared_kept(other.apps());
    assert!(cells.iter().all(|cell| *cell == CellSettings::DEFAULT));
}
