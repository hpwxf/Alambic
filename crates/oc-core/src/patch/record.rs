//! Settings kept as a record: their fields one after the other, after the
//! length of them all.
//!
//! A patch and the protocol hold the module's clock and its cells so
//! (journal/D-new-shared-sources), in the same bytes, written and read by the
//! same code: the firmware pays for one layout, in an ITCM that is short
//! (journal/D-038). A record that ends before a field is one of a firmware
//! that did not have it, which takes its default; what a record has past the
//! last is of a later one, and says nothing here.

use core::marker::PhantomData;

use serde::de::Visitor;
use serde::ser::Error as _;
use serde::{Deserializer, Serializer};

use super::{Malformed, Overflow, Reader, Writer};

/// The most bytes of one record: over what the settings of a cell take,
/// whatever they are.
const RECORD_LEN: usize = 64;

/// Settings a record holds, field after field, in an order that never changes:
/// a new one goes last.
pub(crate) trait Record: Sized {
    /// Writes every field.
    fn write_fields(&self, fields: &mut Writer<'_>) -> Result<(), Overflow>;

    /// Reads every field, those past the end of `fields` at their default
    /// ([`Reader::take_or`]).
    fn read_fields(fields: &mut Reader<'_>) -> Result<Self, Malformed>;

    /// The settings `record` holds, the bytes of one without its length.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for a field that does not read, a kind another firmware
    /// has among them.
    fn from_record(record: &[u8]) -> Result<Self, Malformed> {
        Self::read_fields(&mut Reader::new(record))
    }
}

/// The record of `settings`, written into `bytes`.
fn written<'a, T: Record>(
    settings: &T,
    bytes: &'a mut [u8; RECORD_LEN],
) -> Result<&'a [u8], Overflow> {
    let mut fields = Writer::new(bytes);
    settings.write_fields(&mut fields)?;
    let used = fields.used();
    Ok(&bytes[..used])
}

/// Appends the record of `settings` to a patch, as `serde` would write it.
pub(crate) fn put<T: Record>(writer: &mut Writer<'_>, settings: &T) -> Result<(), Overflow> {
    writer.put_bytes(written(settings, &mut [0; RECORD_LEN])?)
}

/// `settings` as `serde` writes a record.
pub(crate) fn serialize<T: Record, S: Serializer>(
    settings: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut bytes = [0; RECORD_LEN];
    let record = written(settings, &mut bytes).map_err(|_| S::Error::custom("too long"))?;
    serializer.serialize_bytes(record)
}

/// The settings of a record as `serde` reads one.
pub(crate) fn deserialize<'de, T: Record, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    deserializer.deserialize_bytes(RecordVisitor(PhantomData))
}

/// Reads the bytes of a record of `T`.
struct RecordVisitor<T>(PhantomData<T>);

impl<T: Record> Visitor<'_> for RecordVisitor<T> {
    type Value = T;

    fn expecting(&self, out: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        out.write_str("the bytes of a record")
    }

    fn visit_bytes<E: serde::de::Error>(self, record: &[u8]) -> Result<T, E> {
        T::from_record(record).map_err(|_| E::custom("a field that does not read"))
    }
}
