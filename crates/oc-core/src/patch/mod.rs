//! Patches kept on the module itself (journal/D-060): what runs in each
//! slot, where it goes, what it reads, how it is set, under a name, in one
//! of [`PATCH_SLOTS`] places of a flash of their own.
//!
//! A patch is written as a stream of small `postcard` values rather than as
//! one structure: the whole of four applets' settings, assignments and own
//! states weighs a few KiB, which `postcard` and `sequential-storage` would
//! hand back by value, on a main stack with a few KiB to spare. The stream
//! is written straight into the store's buffer ([`crate::apps::AppHost::capture`])
//! and read back in place, a value at a time
//! ([`crate::apps::AppHost::restore`]).
//!
//! Applets, settings and ports are found by the hash of their name
//! ([`NameKey`]), as the probe's file finds them by name (journal/D-050):
//! a setting added or moved by a firmware update leaves the patches saved
//! before it readable, and one removed is passed over.

pub(crate) mod record;
pub mod store;

use core::fmt::Write as _;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub use store::{PatchBuffers, PatchStore, serve, start};

/// How many patches the module keeps.
pub const PATCH_SLOTS: usize = 8;

/// The longest name a patch takes, in characters of the screen's font.
pub const NAME_LEN: usize = 10;

/// The version of a patch's layout, its first byte: raised on a change a
/// reader of the last one would misread, which then says it cannot read the
/// patch. The formats of the releases before are read behind a feature each
/// ([`reads`], journal/D-new-format-support); the probe reads a patch's file
/// of the ones before (journal/D-050, D-060).
///
/// After the slots and the module's shared sources the stream is open: what a
/// later version of this format adds goes there, and a patch that ends before
/// it takes its defaults. The clock and each cell are written with their
/// length ([`record`]), so that a setting or a kind added to them
/// needs no new format (journal/D-074).
pub const FORMAT: u8 = 3;

/// Whether this build reads a patch of `format`: [`FORMAT`], and those of
/// the releases whose feature it has, converted ([`crate::formats`]; with
/// `formats-0.8`, formats 1 and 2).
#[must_use]
pub const fn reads(format: u8) -> bool {
    format == FORMAT || crate::formats::reads_patch(format)
}

/// The symbols a name is spelt with, in the order the right encoder runs
/// through them: what the screen's font draws, the space first.
pub const NAME_SYMBOLS: &[u8] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_.+#/*!?";

/// One of the [`PATCH_SLOTS`] places a patch is kept in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatchSlot(u8);

impl PatchSlot {
    /// Every slot, in the order the page lists them.
    pub const ALL: [Self; PATCH_SLOTS] = {
        let mut all = [Self(0); PATCH_SLOTS];
        let mut index = 0;
        while index < PATCH_SLOTS {
            #[expect(clippy::cast_possible_truncation, reason = "PATCH_SLOTS is 8")]
            {
                all[index] = Self(index as u8);
            }
            index += 1;
        }
        all
    };

    /// Slot `index`, from 0; `None` past the last.
    #[must_use]
    pub fn new(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// Its index, from 0.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Its number on the page, from 1.
    #[must_use]
    pub const fn number(self) -> usize {
        self.index() + 1
    }

    /// The key the store keeps it under.
    pub(crate) const fn key(self) -> u8 {
        self.0
    }
}

/// The hash of a name (FNV-1a, 32 bits): how a patch finds an applet, a
/// setting or a port again whatever its rank in the firmware that reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NameKey(u32);

impl NameKey {
    /// The key of `name`.
    #[must_use]
    pub const fn of(name: &str) -> Self {
        let bytes = name.as_bytes();
        let mut hash: u32 = 0x811C_9DC5;
        let mut index = 0;
        while index < bytes.len() {
            hash ^= bytes[index] as u32;
            hash = hash.wrapping_mul(0x0100_0193);
            index += 1;
        }
        Self(hash)
    }
}

/// A patch's name: up to [`NAME_LEN`] of the [`NAME_SYMBOLS`], spaces
/// after them.
///
/// Read back only as one this firmware could have written
/// ([`StoredName`]): the bytes come from a flash, a Rack patch or a file,
/// and a length past [`NAME_LEN`] would make [`Self::pop`] index past the
/// last place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "StoredName")]
pub struct PatchName {
    len: u8,
    bytes: [u8; NAME_LEN],
}

/// A name as the stream holds it, checked before it becomes a
/// [`PatchName`]: the same fields, in the same order.
#[derive(Deserialize)]
struct StoredName {
    len: u8,
    bytes: [u8; NAME_LEN],
}

/// A stored name no [`PatchName`] could have written: too long, a byte
/// outside [`NAME_SYMBOLS`], or one past its end that is no space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BadName;

impl core::fmt::Display for BadName {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("not a patch name")
    }
}

impl TryFrom<StoredName> for PatchName {
    type Error = BadName;

    fn try_from(stored: StoredName) -> Result<Self, BadName> {
        let len = usize::from(stored.len);
        let (name, rest) = stored.bytes.split_at_checked(len).ok_or(BadName)?;
        let spelt = name.iter().all(|byte| NAME_SYMBOLS.contains(byte));
        let blank_after = rest.iter().all(|&byte| byte == b' ');
        if spelt && blank_after {
            Ok(Self {
                len: stored.len,
                bytes: stored.bytes,
            })
        } else {
            Err(BadName)
        }
    }
}

impl PatchName {
    /// No name at all.
    pub const EMPTY: Self = Self {
        len: 0,
        bytes: [b' '; NAME_LEN],
    };

    /// The name a patch saved in `slot` takes until renamed: `PATCH 1`.
    #[must_use]
    pub fn default_for(slot: PatchSlot) -> Self {
        let mut name = Self::EMPTY;
        let mut text = crate::fmt::TextBuf::<NAME_LEN>::new();
        let _ = write!(text, "PATCH {}", slot.number());
        for &byte in text.as_str().as_bytes() {
            name.push(byte);
        }
        name
    }

    /// `text` as a name, in upper case, a byte that is no symbol as a space, cut to
    /// [`NAME_LEN`].
    #[must_use]
    pub fn from_text(text: &str) -> Self {
        let mut name = Self::EMPTY;
        for byte in text.bytes() {
            name.push(byte);
        }
        name
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len()]).unwrap_or("")
    }

    /// How many symbols it has.
    #[must_use]
    pub const fn len(&self) -> usize {
        if (self.len as usize) < NAME_LEN {
            self.len as usize
        } else {
            NAME_LEN
        }
    }

    /// Whether it has none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The symbol at `index`, a space past the end.
    #[must_use]
    pub fn symbol(&self, index: usize) -> u8 {
        if index < self.len() {
            self.bytes[index]
        } else {
            b' '
        }
    }

    /// Puts `symbol` at `index`, which may be the position just past the
    /// end, lengthening it; `false`, and nothing changes, further on or
    /// when full. A letter is put in upper case, the font's; another byte outside
    /// [`NAME_SYMBOLS`] becomes a space.
    pub fn set(&mut self, index: usize, symbol: u8) -> bool {
        if index > self.len() || index >= NAME_LEN {
            return false;
        }
        let symbol = symbol.to_ascii_uppercase();
        self.bytes[index] = if NAME_SYMBOLS.contains(&symbol) {
            symbol
        } else {
            b' '
        };
        if index == self.len() {
            self.len += 1;
        }
        true
    }

    /// Adds `symbol` at the end; `false` when full.
    pub fn push(&mut self, symbol: u8) -> bool {
        self.set(self.len(), symbol)
    }

    /// Takes its last symbol off, if any.
    pub fn pop(&mut self) {
        if self.len > 0 {
            self.len -= 1;
            self.bytes[self.len()] = b' ';
        }
    }

    /// Whether it says nothing but spaces: a name to replace by the slot's
    /// default.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.as_str().bytes().all(|byte| byte == b' ')
    }
}

/// What a slot holds, as the page lists it and the probe reads it
/// (protocol 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotContent {
    /// Nothing: never saved, or deleted.
    Empty,
    /// A patch this firmware reads, under its name.
    Patch(PatchName),
    /// A record this firmware does not read: another format's (an earlier
    /// firmware's or a later one's), or damaged. Not empty for all that: a `SAVE`
    /// asks before it writes over it (journal/D-060).
    Unreadable,
}

impl SlotContent {
    /// What `record`, a slot's bytes as the store hands them, holds.
    #[must_use]
    pub fn of(record: Option<&[u8]>) -> Self {
        match record {
            None | Some([]) => Self::Empty,
            Some(bytes) => name_of(bytes).map_or(Self::Unreadable, Self::Patch),
        }
    }

    /// The patch's name, `None` for no patch this firmware reads.
    #[must_use]
    pub const fn name(self) -> Option<PatchName> {
        match self {
            Self::Patch(name) => Some(name),
            Self::Empty | Self::Unreadable => None,
        }
    }
}

/// What each slot holds: what the page lists, read from the store when the
/// module starts and kept up to date after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchDirectory {
    slots: [SlotContent; PATCH_SLOTS],
    /// The format each slot's record starts with, `None` for an empty one:
    /// what the page `VERSION` compares with [`FORMAT`]
    /// (journal/D-new-version-page).
    formats: [Option<u8>; PATCH_SLOTS],
}

impl PatchDirectory {
    /// Every slot empty.
    pub const EMPTY: Self = Self {
        slots: [SlotContent::Empty; PATCH_SLOTS],
        formats: [None; PATCH_SLOTS],
    };

    /// Records what `record`, the bytes of `slot` as the store hands them,
    /// holds, and its format: none for a first byte of 0, which no format
    /// has ever been, a damaged record rather than an older one.
    pub fn read(&mut self, slot: PatchSlot, record: Option<&[u8]>) {
        self.slots[slot.index()] = SlotContent::of(record);
        self.formats[slot.index()] = record
            .and_then(|bytes| bytes.first().copied())
            .filter(|&format| format != 0);
    }

    /// Whether `slot` holds a record of a format before [`FORMAT`]: one
    /// this build reads with the feature of its release
    /// ([`crate::formats`]), for `MIGRATE` (journal/D-060).
    #[must_use]
    pub const fn older(&self, slot: PatchSlot) -> bool {
        matches!(self.formats[slot.index()], Some(format) if format < FORMAT)
    }

    /// The oldest format among the slots, `None` when they are all empty.
    #[must_use]
    pub fn oldest_format(&self) -> Option<u8> {
        self.formats.iter().flatten().copied().min()
    }

    /// What `slot` holds.
    #[must_use]
    pub const fn content(&self, slot: PatchSlot) -> SlotContent {
        self.slots[slot.index()]
    }

    /// The name of the patch in `slot`, `None` for none this firmware reads.
    #[must_use]
    pub const fn name(&self, slot: PatchSlot) -> Option<PatchName> {
        self.content(slot).name()
    }

    /// Records that the patch in `slot` is now named `name`, renamed in
    /// place: of the format it had, an older one too (journal/D-060).
    pub const fn rename(&mut self, slot: PatchSlot, name: PatchName) {
        self.slots[slot.index()] = SlotContent::Patch(name);
    }

    /// Records what `slot` now holds: a patch written by this firmware, in
    /// [`FORMAT`], or nothing. A record it cannot read keeps the format it
    /// was read with ([`Self::read`]).
    pub const fn set(&mut self, slot: PatchSlot, content: SlotContent) {
        self.slots[slot.index()] = content;
        match content {
            SlotContent::Patch(_) => self.formats[slot.index()] = Some(FORMAT),
            SlotContent::Empty => self.formats[slot.index()] = None,
            SlotContent::Unreadable => {}
        }
    }
}

impl Default for PatchDirectory {
    fn default() -> Self {
        Self::EMPTY
    }
}

/// What the page asks the backend to do with its store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchRequest {
    /// Write the patch playing into the slot, under the name.
    Save(PatchSlot, PatchName),
    /// Put the patch in the slot in the place of the one playing.
    Load(PatchSlot),
    /// Empty the slot.
    Delete(PatchSlot),
    /// Give the patch in the slot a new name, nothing else changed.
    Rename(PatchSlot, PatchName),
    /// Write the patch in the slot, of a format before, back there in
    /// [`FORMAT`], converted by the feature of its release
    /// ([`crate::formats`]); nothing playing changes (journal/D-060).
    Migrate(PatchSlot),
}

/// How a request went, as a toast says it, and as the probe hears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatchOutcome {
    /// Written.
    Saved,
    /// Loaded whole.
    Loaded,
    /// Loaded, but a name the firmware no longer knows was passed over, or
    /// a value it refused (journal/D-060).
    Partial,
    /// Emptied.
    Deleted,
    /// Renamed.
    Renamed,
    /// The patch playing emptied, the module as it starts without one.
    Reset,
    /// Nothing was in the slot, or what was there could not be read.
    Unreadable,
    /// The store refused it, or there is none.
    Failed,
}

impl PatchOutcome {
    /// The two lines its toast shows.
    #[must_use]
    pub const fn lines(self) -> [&'static str; 2] {
        match self {
            Self::Saved => ["PATCH", "SAVED"],
            Self::Loaded => ["PATCH", "LOADED"],
            Self::Partial => ["PATCH LOADED", "IN PART"],
            Self::Deleted => ["PATCH", "DELETED"],
            Self::Renamed => ["PATCH", "RENAMED"],
            Self::Reset => ["PATCH", "RESET"],
            Self::Unreadable => ["PATCH", "UNREADABLE"],
            Self::Failed => ["PATCH FAILED!", "NOT STORED"],
        }
    }

    /// One word for a log, without the formatting machinery of `Debug`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Saved => "saved",
            Self::Loaded => "loaded",
            Self::Partial => "loaded in part",
            Self::Deleted => "deleted",
            Self::Renamed => "renamed",
            Self::Reset => "reset",
            Self::Unreadable => "unreadable",
            Self::Failed => "failed",
        }
    }

    /// Whether the patch playing was replaced.
    #[must_use]
    pub const fn loaded(self) -> bool {
        matches!(self, Self::Loaded | Self::Partial)
    }
}

/// A patch that does not fit the buffer it is written into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overflow;

/// Bytes that are not a patch this firmware reads: another format, or cut
/// short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

/// A record rewritten from another (a format before converted) that does
/// not fit: the bytes it came from are no patch this firmware can hold.
#[cfg(feature = "converters")]
impl From<Overflow> for Malformed {
    fn from(_: Overflow) -> Self {
        Self
    }
}

/// What a load passed over: names this firmware does not know, values it
/// refused. Zero for a patch loaded whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Restored {
    /// How many entries were passed over.
    pub skipped: usize,
}

/// Writes a patch's values one after the other into a buffer.
#[derive(Debug)]
pub(crate) struct Writer<'a> {
    out: &'a mut [u8],
    used: usize,
}

impl<'a> Writer<'a> {
    /// A writer at the start of `out`.
    pub(crate) const fn new(out: &'a mut [u8]) -> Self {
        Self { out, used: 0 }
    }

    /// Appends `value`.
    pub(crate) fn put<T: Serialize>(&mut self, value: &T) -> Result<(), Overflow> {
        let rest = self.out.get_mut(self.used..).ok_or(Overflow)?;
        let written = postcard::to_slice(value, rest).map_err(|_| Overflow)?.len();
        self.used += written;
        Ok(())
    }

    /// Appends `bytes` as they are, after their length.
    pub(crate) fn put_bytes(&mut self, bytes: &[u8]) -> Result<(), Overflow> {
        let len = u16::try_from(bytes.len()).map_err(|_| Overflow)?;
        self.put(&len)?;
        let end = self.used + bytes.len();
        self.out
            .get_mut(self.used..end)
            .ok_or(Overflow)?
            .copy_from_slice(bytes);
        self.used = end;
        Ok(())
    }

    /// Keeps a byte for a count known later ([`Self::fill_count`]).
    pub(crate) fn reserve_count(&mut self) -> Result<usize, Overflow> {
        let at = self.used;
        self.put(&0_u8)?;
        Ok(at)
    }

    /// Writes `count` into the byte kept at `at`.
    pub(crate) fn fill_count(&mut self, at: usize, count: u8) {
        if let Some(byte) = self.out.get_mut(at) {
            *byte = count;
        }
    }

    /// Appends `bytes` as they are, nothing before them.
    #[cfg(feature = "converters")]
    pub(crate) fn put_raw(&mut self, bytes: &[u8]) -> Result<(), Overflow> {
        let end = self.used + bytes.len();
        self.out
            .get_mut(self.used..end)
            .ok_or(Overflow)?
            .copy_from_slice(bytes);
        self.used = end;
        Ok(())
    }

    /// How many bytes are written.
    pub(crate) const fn used(&self) -> usize {
        self.used
    }
}

/// Reads a patch's values back one after the other, borrowing them from
/// the bytes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// A reader at the start of `bytes`.
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    /// The next value.
    pub(crate) fn take<T: DeserializeOwned>(&mut self) -> Result<T, Malformed> {
        let (value, rest) = postcard::take_from_bytes(self.rest).map_err(|_| Malformed)?;
        self.rest = rest;
        Ok(value)
    }

    /// What is left, not read.
    #[cfg(feature = "converters")]
    pub(crate) const fn rest(&self) -> &'a [u8] {
        self.rest
    }

    /// Whether nothing is left.
    pub(crate) const fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    /// The next field of a record, `default` past its end: the firmware that
    /// wrote it did not have it. One that has more than is read says nothing
    /// here.
    #[inline(never)]
    pub(crate) fn take_or<T: DeserializeOwned>(&mut self, default: T) -> Result<T, Malformed> {
        if self.is_empty() {
            Ok(default)
        } else {
            self.take()
        }
    }

    /// The next field of a record, the one of `all` whose `number` it holds,
    /// as [`Self::take_or`].
    pub(crate) fn take_one_of<T: Copy>(
        &mut self,
        all: &[T],
        number: impl Fn(T) -> u8,
        default: T,
    ) -> Result<T, Malformed> {
        let held = self.take_or(number(default))?;
        let named = all.iter().copied().find(|value| number(*value) == held);
        named.ok_or(Malformed)
    }

    /// The next bytes written by [`Writer::put_bytes`].
    pub(crate) fn take_bytes(&mut self) -> Result<&'a [u8], Malformed> {
        let len = usize::from(self.take::<u16>()?);
        if len > self.rest.len() {
            return Err(Malformed);
        }
        let (bytes, rest) = self.rest.split_at(len);
        self.rest = rest;
        Ok(bytes)
    }

    /// The next list of `T`, its count first: a reader over its entries
    /// alone, `count` of them, the list then passed over.
    pub(crate) fn take_list<T: DeserializeOwned>(&mut self) -> Result<List<'a, T>, Malformed> {
        let count = self.take::<u8>()?;
        let start = *self;
        for _ in 0..count {
            self.take::<T>()?;
        }
        Ok(List {
            reader: start,
            count,
            entry: core::marker::PhantomData,
        })
    }
}

/// A list of a patch, checked whole when read ([`Reader::take_list`]), its
/// entries read again each time it is walked.
#[derive(Debug, Clone, Copy)]
pub(crate) struct List<'a, T> {
    reader: Reader<'a>,
    count: u8,
    entry: core::marker::PhantomData<T>,
}

impl<T: DeserializeOwned> List<'_, T> {
    /// How many entries it holds.
    #[cfg(feature = "converters")]
    pub(crate) const fn count(&self) -> u8 {
        self.count
    }

    /// Its entries, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = T> + '_ {
        let mut reader = self.reader;
        (0..self.count).filter_map(move |_| reader.take::<T>().ok())
    }
}

/// The name of the patch in `bytes`, if they hold one this firmware reads.
#[must_use]
pub fn name_of(bytes: &[u8]) -> Option<PatchName> {
    let mut reader = Reader::new(bytes);
    reads(reader.take::<u8>().ok()?)
        .then(|| reader.take::<PatchName>().ok())
        .flatten()
}

/// Renames the patch in `bytes` in place: the name sits at a fixed place,
/// after the format byte, and keeps its size. `false` for bytes that are
/// not a patch.
pub fn rename_in(bytes: &mut [u8], name: &PatchName) -> bool {
    if name_of(bytes).is_none() {
        return false;
    }
    let Some(body) = bytes.get_mut(1..) else {
        return false;
    };
    postcard::to_slice(name, body).is_ok()
}

#[cfg(test)]
mod tests {
    use super::{NAME_LEN, NameKey, PatchName, PatchSlot, name_of, rename_in};

    #[test]
    fn a_key_is_the_fnv_1a_hash_of_the_name() {
        assert_eq!(NameKey::of(""), NameKey(0x811C_9DC5));
        assert_eq!(NameKey::of("a"), NameKey(0xE40C_292C));
    }

    #[test]
    fn a_default_name_numbers_its_slot_from_one() {
        let name = PatchName::default_for(PatchSlot::ALL[2]);
        assert_eq!(name.as_str(), "PATCH 3");
    }

    #[test]
    fn a_name_keeps_to_its_symbols_and_length() {
        let mut name = PatchName::from_text("ab-cdefghijkl");
        assert_eq!(name.len(), NAME_LEN);
        assert_eq!(name.as_str(), "AB-CDEFGHI");
        assert!(!name.push(b'X'), "full");
        name.pop();
        assert_eq!(name.as_str(), "AB-CDEFGH");
        assert!(name.set(1, b'~'), "not a symbol: a space");
        assert_eq!(name.as_str(), "A -CDEFGH");
        assert!(!name.set(11, b'X'));
    }

    #[test]
    fn a_name_is_renamed_in_place() {
        let mut bytes = [0_u8; 32];
        bytes[0] = super::FORMAT;
        let used = postcard::to_slice(&PatchName::from_text("OLD"), &mut bytes[1..])
            .unwrap()
            .len();
        assert!(used < 31);
        assert!(rename_in(&mut bytes, &PatchName::from_text("NEW ONE")));
        assert_eq!(name_of(&bytes).unwrap().as_str(), "NEW ONE");
        for another in [super::FORMAT - 1, super::FORMAT + 1] {
            bytes[0] = another;
            // The format before reads with the feature `formats-0.8`.
            let reads = cfg!(feature = "formats-0.8") && another < super::FORMAT;
            assert_eq!(name_of(&bytes).is_some(), reads, "format {another}");
        }
    }

    /// A name as the stream holds it: the format, its length, its ten
    /// places.
    fn named(len: u8, places: &[u8; NAME_LEN]) -> [u8; 2 + NAME_LEN] {
        let mut bytes = [0; 2 + NAME_LEN];
        bytes[0] = super::FORMAT;
        bytes[1] = len;
        bytes[2..].copy_from_slice(places);
        bytes
    }

    #[test]
    fn a_name_this_firmware_could_not_have_written_does_not_read() {
        assert_eq!(
            name_of(&named(10, b"ABCDEFGHIJ")).unwrap().as_str(),
            "ABCDEFGHIJ",
            "a full name reads"
        );
        // Longer than its room: `pop` would index past the last place.
        assert_eq!(name_of(&named(11, b"ABCDEFGHIJ")), None);
        assert_eq!(name_of(&named(u8::MAX, b"ABCDEFGHIJ")), None);
        assert_eq!(name_of(&named(3, b"ABc       ")), None, "not a symbol");
        assert_eq!(name_of(&named(3, b"ABC\xFF      ")), None, "not a symbol");
        assert_eq!(name_of(&named(3, b"ABCDEFGHIJ")), None, "past its end");
    }
}
