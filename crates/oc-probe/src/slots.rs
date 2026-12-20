//! The module's own patch slots, driven from the host (protocol 15,
//! journal/D-060): read as text, and `check`, which writes, reads back,
//! renames and deletes a slot round after round and compares each step with
//! what it wrote. A write the flash did not keep, or a read served from a
//! stale cache line (journal/D-067), shows there as a name or a patch other
//! than the one just written.
//!
//! Slots are numbered from 1 here, as the patch page shows them, and from 0
//! on the wire.

use std::fmt::{self, Write as _};
use std::io::{Read, Write};

use oc_core::patch::{NAME_LEN, NAME_SYMBOLS, PATCH_SLOTS, PatchName, PatchOutcome, SlotContent};
use oc_protocol::{SlotOp, Stored};

use crate::client::{Client, ProbeError};
use crate::patch::{self, LoadError, Patch};

/// The slot numbered `text`, from 1 as on the panel, as it travels, from 0.
///
/// # Errors
///
/// Not a number from 1 to [`PATCH_SLOTS`].
pub fn parse_slot(text: &str) -> Result<u8, String> {
    text.trim()
        .parse::<u8>()
        .ok()
        .filter(|number| (1..=PATCH_SLOTS).contains(&usize::from(*number)))
        .map(|number| number - 1)
        .ok_or_else(|| format!("no slot {text}: they are numbered 1 to {PATCH_SLOTS}"))
}

/// The patch name `text`, in capitals as the panel spells it.
///
/// # Errors
///
/// Longer than [`NAME_LEN`], or a symbol the module's font lacks.
pub fn parse_name(text: &str) -> Result<PatchName, String> {
    let upper = text.to_ascii_uppercase();
    if upper.len() > NAME_LEN {
        return Err(format!("{text}: a name takes {NAME_LEN} symbols at most"));
    }
    if let Some(bad) = upper
        .chars()
        .find(|symbol| !u8::try_from(*symbol).is_ok_and(|byte| NAME_SYMBOLS.contains(&byte)))
    {
        return Err(format!(
            "{text}: the module cannot spell {bad:?}; it has {}",
            String::from_utf8_lossy(NAME_SYMBOLS).trim_start()
        ));
    }
    Ok(PatchName::from_text(&upper))
}

/// One line per slot, numbered from 1: its patch's name, `-` for none, `?`
/// for a record this firmware does not read.
#[must_use]
pub fn listing(slots: &[SlotContent]) -> String {
    let mut text = String::new();
    for (index, content) in slots.iter().enumerate() {
        let shown = match content {
            SlotContent::Empty => "-",
            SlotContent::Patch(name) => name.as_str(),
            SlotContent::Unreadable => "?",
        };
        let _ = writeln!(text, "{} {shown}", index + 1);
    }
    text
}

/// Why [`check`] stopped.
#[derive(Debug)]
pub enum CheckError {
    /// The slot holds something, which the check would write over.
    Occupied(SlotContent),
    /// A step read back something other than what was written.
    Mismatch {
        /// The round, from 1.
        round: u32,
        /// The step and what it read.
        what: String,
    },
    /// The port failed, or the module refused a request.
    Probe(ProbeError),
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Occupied(content) => write!(
                f,
                "the slot holds {}: pick an empty one, the check writes over it then deletes it",
                listing(&[*content]).trim_start_matches("1 ").trim_end()
            ),
            Self::Mismatch { round, what } => write!(f, "round {round}: {what}"),
            Self::Probe(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for CheckError {}

impl From<ProbeError> for CheckError {
    fn from(error: ProbeError) -> Self {
        Self::Probe(error)
    }
}

impl From<LoadError> for CheckError {
    fn from(error: LoadError) -> Self {
        match error {
            LoadError::Probe(error) => Self::Probe(error),
            LoadError::Patch(what) => Self::Mismatch { round: 0, what },
        }
    }
}

/// Writes the patch playing into `slot`, empty, then for each of `rounds`:
/// saves it there under a name of the round, reads the slots back, empties
/// the module, loads the slot and compares the patch with the one saved,
/// renames it, reads the slots back, deletes it and reads them back again.
/// The module ends with the patch it played and the slot empty, a check
/// that fails too as far as the module still answers; the patch it loads
/// at power-up is forgotten with the slot, as a delete on the page does.
/// `done` hears each round finished.
///
/// # Errors
///
/// [`CheckError::Occupied`] before anything is written if the slot holds
/// something; the first step that reads back something else; a port that
/// fails or a request refused.
pub fn check<T: Read + Write>(
    client: &mut Client<T>,
    slot: u8,
    rounds: u32,
    mut done: impl FnMut(u32),
) -> Result<(), CheckError> {
    let at = usize::from(slot);
    let content = client.slots()?.get(at).copied();
    match content {
        Some(SlotContent::Empty) => {}
        Some(content) => return Err(CheckError::Occupied(content)),
        None => return Err(ProbeError::Refused(oc_protocol::Error::NoSuchSlot).into()),
    }
    let playing = patch::save(client)?;
    let outcome = rounds_on(client, slot, rounds, &playing, &mut done);
    if outcome.is_err() {
        // What failed may have left the module empty and the slot full:
        // put back what played and empty the slot, as far as the module
        // still answers, and report the first failure all the same.
        let _ = patch::load(client, &playing);
        let _ = client.slot(SlotOp::Delete { slot });
    }
    outcome
}

/// [`check`]'s rounds, `playing` being the patch to find again after each
/// load.
fn rounds_on<T: Read + Write>(
    client: &mut Client<T>,
    slot: u8,
    rounds: u32,
    playing: &Patch,
    done: &mut impl FnMut(u32),
) -> Result<(), CheckError> {
    let at = usize::from(slot);
    let empty = Patch::empty();
    for round in 1..=rounds {
        let mismatch = |what: String| CheckError::Mismatch { round, what };
        let saved_as = round_name("CHK", round);
        let renamed = round_name("RNM", round);

        expect(
            client,
            SlotOp::Save {
                slot,
                name: saved_as,
            },
            PatchOutcome::Saved,
        )
        .map_err(|what| mismatch(format!("save: {what}")))?;
        listed(client, at, SlotContent::Patch(saved_as))
            .map_err(|what| mismatch(format!("list after the save: {what}")))?;

        patch::load(client, &empty)?;
        expect(client, SlotOp::Load { slot }, PatchOutcome::Loaded)
            .map_err(|what| mismatch(format!("load: {what}")))?;
        let loaded = patch::save(client)?;
        if loaded != *playing {
            return Err(mismatch(format!(
                "the patch loaded is not the one saved:\n{}",
                differences(playing, &loaded)
            )));
        }

        expect(
            client,
            SlotOp::Rename {
                slot,
                name: renamed,
            },
            PatchOutcome::Renamed,
        )
        .map_err(|what| mismatch(format!("rename: {what}")))?;
        listed(client, at, SlotContent::Patch(renamed))
            .map_err(|what| mismatch(format!("list after the rename: {what}")))?;

        expect(client, SlotOp::Delete { slot }, PatchOutcome::Deleted)
            .map_err(|what| mismatch(format!("delete: {what}")))?;
        listed(client, at, SlotContent::Empty)
            .map_err(|what| mismatch(format!("list after the delete: {what}")))?;
        done(round);
    }
    Ok(())
}

/// `prefix` and the round's number, as a patch name.
fn round_name(prefix: &str, round: u32) -> PatchName {
    PatchName::from_text(&format!("{prefix}{round}"))
}

/// Sends `op`; what came of it, if not `wanted`, a refusal or a port
/// failure included: the step names it.
fn expect<T: Read + Write>(
    client: &mut Client<T>,
    op: SlotOp,
    wanted: PatchOutcome,
) -> Result<(), String> {
    match client.slot(op) {
        Ok(Stored::Patch(outcome)) if outcome == wanted => Ok(()),
        Ok(other) => Err(format!("{other:?}, wanted {wanted:?}")),
        Err(error) => Err(error.to_string()),
    }
}

/// Reads the slots back; what slot `at` holds, if not `wanted`.
fn listed<T: Read + Write>(
    client: &mut Client<T>,
    at: usize,
    wanted: SlotContent,
) -> Result<(), String> {
    let slots = client.slots().map_err(|error| error.to_string())?;
    match slots.get(at) {
        Some(&content) if content == wanted => Ok(()),
        other => Err(format!("{other:?}, wanted {wanted:?}")),
    }
}

/// What differs between the two patches: the focus, the clock, the cells, and
/// the slots, one line each.
fn differences(saved: &Patch, loaded: &Patch) -> String {
    let mut text = String::new();
    if saved.focus != loaded.focus {
        let _ = writeln!(text, "focus {} then {}", saved.focus, loaded.focus);
    }
    if saved.clock != loaded.clock {
        let _ = writeln!(text, "clock {:?} then {:?}", saved.clock, loaded.clock);
    }
    if saved.cells != loaded.cells {
        let _ = writeln!(text, "cells {:?} then {:?}", saved.cells, loaded.cells);
    }
    let longest = saved.slots.len().max(loaded.slots.len());
    for index in 0..longest {
        let (before, after) = (saved.slots.get(index), loaded.slots.get(index));
        if before != after {
            let _ = writeln!(text, "saved {before:?}\nloaded {after:?}");
        }
    }
    text
}
