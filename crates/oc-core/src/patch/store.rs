//! Where the patches are kept (journal/D-060): a `sequential-storage` map
//! over a [`NorFlash`] of their own, as the settings are kept
//! ([`crate::settings::SettingsStore`], journal/D-028): wear levelling, CRCs
//! and repair after a power cut come from there.
//!
//! Key `0` to `7` holds a slot's patch as its bytes, which an empty record
//! marks as deleted (a removal proper needs a flash that takes a second
//! write over a word, which the module's driver does not promise); key
//! `0xFF` holds the slot last loaded or saved, which the module loads
//! when it starts. Every backend provides the flash and calls [`start`]
//! once and [`serve`] on every pass of its loop: what a request does is
//! decided here, once.
//!
//! The map is a log, not a table: a save appends an item of its own size
//! (header with length and CRC, key, bytes) to the page in use, and the
//! newest item of a key is its value. With no cache (`Uncached`), a fetch
//! walks the items of the page in use, then of the closed pages before it,
//! reading each whole to compare its key; there is no index. So the slots'
//! names are read once ([`PatchStore::directory`], nine fetches when the
//! module starts) and the engine keeps them up to date after each request;
//! the page never reads the flash to draw itself. When the page in use
//! fills, the oldest is erased after its live items are copied forward,
//! which a save may pay for (journal/D-060, revision of 2026-12-05).

use core::ops::{DerefMut, Range};

use embedded_storage_async::nor_flash::NorFlash;
use sequential_storage::cache::{Cache, Uncached};
use sequential_storage::map::{MapConfig, MapStorage};

use super::{
    Overflow, PATCH_SLOTS, PatchDirectory, PatchName, PatchOutcome, PatchRequest, PatchSlot,
    SlotContent, name_of, reads, rename_in,
};
use crate::engine::Engine;
use crate::platform::{AnalogIn, AnalogOut, Clock, Controls, DigitalIn, Display};
use crate::settings::{SECTOR_BYTES, StoreError};

/// Number of sectors the patches rotate through: all the module has
/// between its settings and the Teensy's restore program, so that eight
/// full patches, one a page, still leave pages to recycle.
pub const SECTORS: u32 = 11;

/// Size of the flash a backend provides for the patches, in bytes. The
/// store uses addresses `0..FLASH_BYTES` of the [`NorFlash`] it is given.
pub const FLASH_BYTES: u32 = SECTOR_BYTES * SECTORS;

/// The most a patch takes, in bytes: four applets with every setting, an
/// assignment on each and a full own state come well under it, and it
/// leaves a page room for the map's headers.
pub const RECORD_MAX: usize = 3_584;

/// The map's buffer: a record, its key, rounded up to a flash word.
const BUFFER_BYTES: usize = RECORD_MAX + 32;

/// The key of the slot last loaded or saved, past every slot's.
const LAST_KEY: u8 = 0xFF;

/// What [`PatchStore::export`] writes for no last slot.
const NO_LAST: u8 = 0xFF;

/// The most [`PatchStore::export`] writes: the last slot, then every
/// slot's length and bytes.
pub const BANK_MAX: usize = 1 + PATCH_SLOTS * (2 + RECORD_MAX);

/// No RAM cache: a few records, read when asked for.
type NoCache = Cache<Uncached, Uncached, Uncached, u8>;

/// The store's two buffers, ≈ 7 KiB: apart from it, so that a backend
/// lays them out where they stay (a static built in place on the module, a
/// box on a host) rather than on a stack too small for them.
#[derive(Debug)]
pub struct PatchBuffers {
    /// Where a patch is written before it is stored.
    record: [u8; RECORD_MAX],
    /// The map's own buffer, which a patch read is borrowed from.
    buffer: [u8; BUFFER_BYTES],
}

impl PatchBuffers {
    /// Both buffers zeroed: a constant, to build in place.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            record: [0; RECORD_MAX],
            buffer: [0; BUFFER_BYTES],
        }
    }
}

impl Default for PatchBuffers {
    fn default() -> Self {
        Self::new()
    }
}

/// The patches kept in a [`NorFlash`], at addresses `0..FLASH_BYTES`, with
/// buffers `B` owns or borrows.
pub struct PatchStore<F: NorFlash, B: DerefMut<Target = PatchBuffers>> {
    map: MapStorage<u8, F, NoCache>,
    buffers: B,
}

impl<F: NorFlash, B: DerefMut<Target = PatchBuffers>> core::fmt::Debug for PatchStore<F, B> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PatchStore").finish_non_exhaustive()
    }
}

impl<F: NorFlash, B: DerefMut<Target = PatchBuffers>> PatchStore<F, B> {
    /// The flash range the store manages.
    const RANGE: Range<u32> = 0..FLASH_BYTES;

    /// Wraps a flash device and the buffers to work in. Nothing is read
    /// until asked.
    pub const fn new(flash: F, buffers: B) -> Self {
        Self {
            map: MapStorage::new(flash, MapConfig::new(Self::RANGE), Cache::new_uncached()),
            buffers,
        }
    }

    /// What each slot holds.
    ///
    /// # Errors
    ///
    /// When the flash fails or holds what the store cannot make sense of.
    pub fn directory(&mut self) -> Result<PatchDirectory, StoreError> {
        let mut directory = PatchDirectory::EMPTY;
        for slot in PatchSlot::ALL {
            directory.read(slot, self.load(slot)?);
        }
        Ok(directory)
    }

    /// Stores what `write` writes into the buffer it is given, its length,
    /// as the patch in `slot`; it replaces the one there only once fully
    /// written.
    ///
    /// # Errors
    ///
    /// [`StoreError::Full`] for a patch `write` could not fit, or what the
    /// flash reported.
    pub fn save_with(
        &mut self,
        slot: PatchSlot,
        write: impl FnOnce(&mut [u8]) -> Result<usize, Overflow>,
    ) -> Result<(), StoreError> {
        let PatchBuffers { record, buffer } = &mut *self.buffers;
        let len = write(record).map_err(|Overflow| StoreError::Full)?;
        let bytes: &[u8] = record.get(..len).ok_or(StoreError::Full)?;
        embassy_futures::block_on(self.map.store_item(buffer, &slot.key(), &bytes))?;
        Ok(())
    }

    /// The bytes of the patch in `slot`, `None` for an empty one.
    ///
    /// # Errors
    ///
    /// When the flash fails or holds what the store cannot make sense of.
    pub fn load(&mut self, slot: PatchSlot) -> Result<Option<&[u8]>, StoreError> {
        fetch(&mut self.map, &mut self.buffers.buffer, slot)
    }

    /// The patch in `slot` in this firmware's format, `None` for an empty
    /// slot or one that does not convert: a record of a release before that
    /// this build reads is converted in the record buffer first
    /// ([`crate::formats::convert_patch`]; journal/D-new-format-support).
    ///
    /// # Errors
    ///
    /// When the flash fails or holds what the store cannot make sense of.
    pub fn load_current(&mut self, slot: PatchSlot) -> Result<Option<&[u8]>, StoreError> {
        let PatchBuffers { record, buffer } = &mut *self.buffers;
        let Some(bytes) = fetch(&mut self.map, buffer, slot)? else {
            return Ok(None);
        };
        if !is_before(bytes) {
            return Ok(Some(bytes));
        }
        Ok(converted(bytes, record).and_then(|len| record.get(..len)))
    }

    /// Stores the patch in `slot`, of a release before, again in this
    /// firmware's format, converted ([`crate::formats::convert_patch`]):
    /// `false` for an empty slot, one of this format or of a format this
    /// build does not read, or one that does not convert into a record that
    /// loads; nothing is written then.
    ///
    /// # Errors
    ///
    /// What the flash reported.
    pub fn migrate(&mut self, slot: PatchSlot) -> Result<bool, StoreError> {
        let PatchBuffers { record, buffer } = &mut *self.buffers;
        let Some(len) =
            fetch(&mut self.map, buffer, slot)?.and_then(|bytes| converted(bytes, record))
        else {
            return Ok(false);
        };
        let bytes: &[u8] = record.get(..len).ok_or(StoreError::Full)?;
        // The record it replaces is lost: never for one that would not load.
        if !crate::apps::snapshot::reads_whole(bytes) {
            return Ok(false);
        }
        embassy_futures::block_on(self.map.store_item(buffer, &slot.key(), &bytes))?;
        Ok(true)
    }

    /// Empties `slot`.
    ///
    /// # Errors
    ///
    /// What the flash reported.
    pub fn delete(&mut self, slot: PatchSlot) -> Result<(), StoreError> {
        let empty: &[u8] = &[];
        embassy_futures::block_on(self.map.store_item(
            &mut self.buffers.buffer,
            &slot.key(),
            &empty,
        ))?;
        Ok(())
    }

    /// Names the patch in `slot` `name`, nothing else changed: `false` for
    /// an empty slot or one this firmware cannot read.
    ///
    /// # Errors
    ///
    /// What the flash reported.
    pub fn rename(&mut self, slot: PatchSlot, name: &PatchName) -> Result<bool, StoreError> {
        // The patch read is borrowed from the map's buffer, behind its
        // key: copied whole into the record, which the save then writes.
        let PatchBuffers { record, buffer } = &mut *self.buffers;
        let Some(bytes) = fetch(&mut self.map, buffer, slot)? else {
            return Ok(false);
        };
        let len = bytes.len();
        let Some(record) = record.get_mut(..len) else {
            return Ok(false);
        };
        record.copy_from_slice(bytes);
        if !rename_in(record, name) {
            return Ok(false);
        }
        self.save_with(slot, |_| Ok(len))?;
        Ok(true)
    }

    /// The slot last loaded or saved, if it still holds a patch.
    ///
    /// # Errors
    ///
    /// When the flash fails or holds what the store cannot make sense of.
    pub fn last(&mut self) -> Result<Option<PatchSlot>, StoreError> {
        // As bytes, which the map reads for every key already: `[1, slot]`,
        // `[0]` for none, as a typed `Option<u8>` was written.
        let fetched = embassy_futures::block_on(
            self.map
                .fetch_item::<&[u8]>(&mut self.buffers.buffer, &LAST_KEY),
        )?;
        Ok(match fetched {
            Some(&[tag, index, ..]) if tag != 0 => PatchSlot::new(index.into()),
            _ => None,
        })
    }

    /// Remembers `slot` as the one to load when the module starts, or none.
    ///
    /// # Errors
    ///
    /// What the flash reported.
    pub fn set_last(&mut self, slot: Option<PatchSlot>) -> Result<(), StoreError> {
        let some;
        let value: &[u8] = match slot {
            Some(slot) => {
                some = [1, slot.key()];
                &some
            }
            None => &[0],
        };
        embassy_futures::block_on(self.map.store_item(
            &mut self.buffers.buffer,
            &LAST_KEY,
            &value,
        ))?;
        Ok(())
    }

    /// The flash device, for a host that mirrors it elsewhere (a file).
    pub const fn flash(&mut self) -> &mut F {
        self.map.flash()
    }

    /// Writes every patch into `out`, for a host that keeps them in a
    /// document rather than a flash (VCV Rack's patch): the last slot
    /// (`0xFF` for none), then each slot's length, two bytes little end
    /// first, and its bytes, none for an empty one. How many bytes it took;
    /// [`BANK_MAX`] always suffice.
    ///
    /// # Errors
    ///
    /// [`StoreError::Full`] for an `out` too short, or what the flash
    /// reported.
    pub fn export(&mut self, out: &mut [u8]) -> Result<usize, StoreError> {
        let last = self.last()?.map_or(NO_LAST, PatchSlot::key);
        *out.first_mut().ok_or(StoreError::Full)? = last;
        let mut used = 1;
        for slot in PatchSlot::ALL {
            let bytes = self.load(slot)?.unwrap_or(&[]);
            let len = u16::try_from(bytes.len()).map_err(|_| StoreError::Full)?;
            let end = used + 2 + bytes.len();
            let place = out.get_mut(used..end).ok_or(StoreError::Full)?;
            place[..2].copy_from_slice(&len.to_le_bytes());
            place[2..].copy_from_slice(bytes);
            used = end;
        }
        Ok(used)
    }

    /// Replaces every patch by those [`Self::export`] wrote: `false`, and
    /// the store then empty, for bytes it did not write. A patch of a
    /// format this firmware [`reads`] must have a name that reads too, or the
    /// bank is not one it wrote; a patch of another format is kept as it is,
    /// for the firmware that wrote it, and listed as unreadable.
    ///
    /// # Errors
    ///
    /// What the flash reported.
    pub fn import(&mut self, bytes: &[u8]) -> Result<bool, StoreError> {
        embassy_futures::block_on(self.map.erase_all())?;
        let Some((&last, mut rest)) = bytes.split_first() else {
            return Ok(false);
        };
        for slot in PatchSlot::ALL {
            let Some((len, after)) = rest.split_first_chunk::<2>() else {
                return self.clear_after_import();
            };
            let len = usize::from(u16::from_le_bytes(*len));
            if len > after.len() || len > RECORD_MAX {
                return self.clear_after_import();
            }
            let (patch, after) = after.split_at(len);
            if patch.first().is_some_and(|&format| reads(format)) && name_of(patch).is_none() {
                return self.clear_after_import();
            }
            if !patch.is_empty() {
                self.buffers.record[..len].copy_from_slice(patch);
                self.save_with(slot, |_| Ok(len))?;
            }
            rest = after;
        }
        self.set_last(PatchSlot::new(usize::from(last)))?;
        Ok(rest.is_empty() || self.clear_after_import()?)
    }

    /// Empties the store after bytes [`Self::import`] could not read.
    fn clear_after_import(&mut self) -> Result<bool, StoreError> {
        embassy_futures::block_on(self.map.erase_all())?;
        Ok(false)
    }
}

/// Does what the patch page asked of `engine` since the last call, if
/// anything, with `store`, and tells the page how it went: the outcome, for
/// a backend's log. `None` for a store, a backend that has none (a module
/// whose flash driver is missing), fails every request.
///
/// Saving and loading block on the flash, tens of milliseconds for an
/// erase; they only ever follow a click on the page.
pub fn serve<A, O, D, C, K, S, F, B>(
    engine: &mut Engine<A, O, D, C, K, S>,
    store: Option<&mut PatchStore<F, B>>,
) -> Option<PatchOutcome>
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
    F: NorFlash,
    B: DerefMut<Target = PatchBuffers>,
{
    let request = engine.take_patch_request()?;
    let outcome = match store {
        Some(store) => run(engine, store, request),
        None => PatchOutcome::Failed,
    };
    engine.report_patch(outcome);
    Some(outcome)
}

/// Does `request`.
fn run<A, O, D, C, K, S, F, B>(
    engine: &mut Engine<A, O, D, C, K, S>,
    store: &mut PatchStore<F, B>,
    request: PatchRequest,
) -> PatchOutcome
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
    F: NorFlash,
    B: DerefMut<Target = PatchBuffers>,
{
    let mut directory = engine.patch_directory();
    let outcome = match request {
        PatchRequest::Save(slot, name) => {
            match store.save_with(slot, |out| engine.apps().capture(&name, out)) {
                Ok(()) => {
                    directory.set(slot, SlotContent::Patch(name));
                    // Where the module starts is worth less than the patch
                    // itself, which is stored: a failure here is not told.
                    let _ = store.set_last(Some(slot));
                    PatchOutcome::Saved
                }
                Err(_) => PatchOutcome::Failed,
            }
        }
        PatchRequest::Load(slot) => {
            let outcome = load(engine, store, slot);
            if outcome.loaded() {
                let _ = store.set_last(Some(slot));
            }
            outcome
        }
        PatchRequest::Delete(slot) => match store.delete(slot) {
            Ok(()) => {
                directory.set(slot, SlotContent::Empty);
                if store.last().ok().flatten() == Some(slot) {
                    let _ = store.set_last(None);
                }
                PatchOutcome::Deleted
            }
            Err(_) => PatchOutcome::Failed,
        },
        PatchRequest::Migrate(slot) => migrate(store, slot, &mut directory),
        PatchRequest::Rename(slot, name) => match store.rename(slot, &name) {
            Ok(true) => {
                directory.rename(slot, name);
                PatchOutcome::Renamed
            }
            Ok(false) => PatchOutcome::Unreadable,
            Err(_) => PatchOutcome::Failed,
        },
    };
    engine.set_patch_directory(directory);
    outcome
}

/// Stores the patch in `slot`, of a release before, again in this
/// firmware's format; nothing playing changes. [`PatchOutcome::Saved`] once
/// done, [`PatchOutcome::Unreadable`] for a slot with nothing this build can
/// migrate (journal/D-060, D-new-format-support).
fn migrate<F, B>(
    store: &mut PatchStore<F, B>,
    slot: PatchSlot,
    directory: &mut PatchDirectory,
) -> PatchOutcome
where
    F: NorFlash,
    B: DerefMut<Target = PatchBuffers>,
{
    let Some(name) = directory.name(slot) else {
        return PatchOutcome::Unreadable;
    };
    match store.migrate(slot) {
        Ok(true) => {
            directory.set(slot, SlotContent::Patch(name));
            PatchOutcome::Saved
        }
        Ok(false) => PatchOutcome::Unreadable,
        Err(_) => PatchOutcome::Failed,
    }
}

/// The bytes of the patch in `slot`, read into `buffer`; `None` for an empty
/// slot. The one read of a slot, whatever is done with it then.
fn fetch<'b, F: NorFlash>(
    map: &mut MapStorage<u8, F, NoCache>,
    buffer: &'b mut [u8],
    slot: PatchSlot,
) -> Result<Option<&'b [u8]>, StoreError> {
    let fetched = embassy_futures::block_on(map.fetch_item::<&[u8]>(buffer, &slot.key()))?;
    Ok(fetched.filter(|bytes| !bytes.is_empty()))
}

/// `bytes` converted into `record` when they are a record of a release
/// before that this build reads: its length; `None` for any other, or one
/// that does not convert. What loading and migrating share.
fn converted(bytes: &[u8], record: &mut [u8]) -> Option<usize> {
    is_before(bytes)
        .then(|| crate::formats::convert_patch(bytes, record).ok())
        .flatten()
}

/// Whether `bytes` are a record of a format before this firmware's that it
/// reads, converted before anything restores it.
fn is_before(bytes: &[u8]) -> bool {
    bytes
        .first()
        .is_some_and(|&format| format != super::FORMAT && super::reads(format))
}

/// What [`start`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Started {
    /// No patch to load: the module starts as built.
    Fresh,
    /// The patch in the slot, loaded, and how.
    Loaded(PatchSlot, PatchOutcome),
    /// The store could not be read.
    Failed(StoreError),
}

/// Lists the patches in `store` for the page and loads the one last loaded
/// or saved, when the module starts (journal/D-060).
pub fn start<A, O, D, C, K, S, F, B>(
    engine: &mut Engine<A, O, D, C, K, S>,
    store: &mut PatchStore<F, B>,
) -> Started
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
    F: NorFlash,
    B: DerefMut<Target = PatchBuffers>,
{
    match store.directory() {
        Ok(directory) => engine.set_patch_directory(directory),
        Err(error) => return Started::Failed(error),
    }
    let slot = match store.last() {
        Ok(Some(slot)) => slot,
        Ok(None) => return Started::Fresh,
        Err(error) => return Started::Failed(error),
    };
    Started::Loaded(slot, load(engine, store, slot))
}

/// Puts the patch in `slot` in the place of the one playing: what the page's
/// `LOAD` and the start-up share. Not inlined: one copy for both.
#[inline(never)]
fn load<A, O, D, C, K, S, F, B>(
    engine: &mut Engine<A, O, D, C, K, S>,
    store: &mut PatchStore<F, B>,
    slot: PatchSlot,
) -> PatchOutcome
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
    F: NorFlash,
    B: DerefMut<Target = PatchBuffers>,
{
    match store.load_current(slot) {
        Ok(Some(bytes)) => match engine.restore_patch(bytes) {
            Ok(restored) if restored.skipped == 0 => PatchOutcome::Loaded,
            Ok(_) => PatchOutcome::Partial,
            Err(_) => PatchOutcome::Unreadable,
        },
        Ok(None) => PatchOutcome::Unreadable,
        Err(_) => PatchOutcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::boxed::Box;

    use super::{LAST_KEY, PatchBuffers, PatchSlot, PatchStore};
    use crate::testing::PatchMemoryFlash;

    /// The last slot reads as the firmware before wrote it, a typed
    /// `Option<u8>` (`[1, slot]`, `[0]` for none), and is written the same:
    /// a module keeps it across the update.
    #[test]
    fn the_last_slot_keeps_the_bytes_the_firmware_before_wrote() {
        let mut store = PatchStore::new(PatchMemoryFlash::erased(), Box::<PatchBuffers>::default());
        let slot = PatchSlot::ALL[2];
        for written in [Some(slot.key()), None] {
            embassy_futures::block_on(store.map.store_item(
                &mut store.buffers.buffer,
                &LAST_KEY,
                &written,
            ))
            .unwrap();
            assert_eq!(store.last().unwrap().map(PatchSlot::key), written);
        }
        for slot in [Some(slot), None] {
            store.set_last(slot).unwrap();
            let read = embassy_futures::block_on(
                store
                    .map
                    .fetch_item::<Option<u8>>(&mut store.buffers.buffer, &LAST_KEY),
            )
            .unwrap();
            assert_eq!(read, Some(slot.map(PatchSlot::key)));
        }
    }
}
