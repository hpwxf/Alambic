//! The patch formats before [`FORMAT`], converted to it by a firmware built
//! with the feature `older-patches`: a record of theirs is rewritten in
//! memory as one of [`FORMAT`] ([`convert`]), which alone is ever restored,
//! and `MIGRATE` on the patch page stores it so (journal/D-060,
//! R-new-older-feature). Without the feature, their records stay in their
//! slots unread (`????`).
//!
//! Both formats hold the same slots as the current one but for their
//! assignments, whose signal went through a [`Shaping`] instead of
//! operations; format 1 ends with the slots, and a port in it always set its
//! parameter to the level it carried.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::record;
use super::{FORMAT, Malformed, NameKey, PatchName, Reader, Writer};
use crate::apps::MAX_INSTANCES;
use crate::apps::snapshot::{AssignEntry, InputEntry, OutputEntry, ParamEntry};
use crate::modulation::ops::{Op, OpKind, Ops};
use crate::modulation::{Assign, Effect, Source};
use crate::platform::MilliVolts;
use crate::shared::clock::ClockSettings;

/// The format before [`FORMAT`](super::FORMAT), the same but for its
/// assignments, which held a [`Shaping`] instead of operations.
pub const FORMAT_SHAPED: u8 = 2;

/// The format before [`FORMAT_SHAPED`], in which a port always set its
/// parameter to the level it carried, whatever shaping and effect the
/// assignment held: the same slots, and nothing after them.
pub const FORMAT_PORTS_SET: u8 = 1;

/// A volt, in millivolts.
const VOLTS: MilliVolts = 1_000;

/// The shaping a signal had before it went through [`Ops`]:
/// `clamp(signal × scale + shift, min, max)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shaping {
    /// The gain, in percent; negative inverts.
    pub scale_percent: i32,
    /// Added after the gain.
    pub shift_mv: MilliVolts,
    /// The lower bound; −10 V bounded nothing.
    pub min_mv: MilliVolts,
    /// The upper bound; 10 V bounded nothing.
    pub max_mv: MilliVolts,
}

impl Shaping {
    /// The signal as it comes.
    pub const NONE: Self = Self {
        scale_percent: 100,
        shift_mv: 0,
        min_mv: -10 * VOLTS,
        max_mv: 10 * VOLTS,
    };

    /// The operations that do the same: only those that change anything, to
    /// the hundredth of a volt the page counts in.
    #[must_use]
    pub fn ops(self) -> Ops {
        // Saturating: what a patch holds is checked after.
        let volts =
            |millivolts: MilliVolts| millivolts.saturating_add(millivolts.signum() * 5) / 10;
        let mut ops = Ops::NONE;
        for (neutral, op) in [
            (
                self.scale_percent == Self::NONE.scale_percent,
                Op::new(OpKind::Mult, self.scale_percent),
            ),
            (
                self.shift_mv == Self::NONE.shift_mv,
                Op::new(OpKind::Add, volts(self.shift_mv)),
            ),
            (
                self.min_mv <= Self::NONE.min_mv,
                Op::new(OpKind::Min, volts(self.min_mv)),
            ),
            (
                self.max_mv >= Self::NONE.max_mv,
                Op::new(OpKind::Max, volts(self.max_mv)),
            ),
        ] {
            if !neutral {
                ops.push(op);
            }
        }
        ops
    }
}

/// A setting and the input it takes, before its signal went through
/// operations: an assignment of [`FORMAT_SHAPED`] and [`FORMAT_PORTS_SET`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ShapedEntry {
    /// The setting, by its name.
    pub param: NameKey,
    /// What it reads.
    pub input: Option<Source>,
    /// How the reading acts.
    pub effect: Effect,
    /// What the reading went through.
    pub shaping: Shaping,
}

impl ShapedEntry {
    /// The assignment as it is meant now: a port of [`FORMAT_PORTS_SET`]
    /// (`ports_set`) sets its parameter to the level it carries, as `SET`
    /// does with nothing else; any other keeps its effect, its shaping made
    /// operations.
    #[must_use]
    pub fn assign(&self, ports_set: bool) -> Assign {
        let bare = Assign::starting(self.input);
        match self.input {
            Some(Source::Lane { .. }) if ports_set => bare,
            _ => Assign {
                effect: self.effect,
                ops: self.shaping.ops(),
                ..bare
            },
        }
    }
}

/// Whether `bytes` are a record of a format before [`FORMAT`] that
/// [`convert`] rewrites.
#[must_use]
pub fn is_older(bytes: &[u8]) -> bool {
    matches!(bytes.first(), Some(&(FORMAT_SHAPED | FORMAT_PORTS_SET)))
}

/// Rewrites `bytes`, a record of [`FORMAT_SHAPED`] or [`FORMAT_PORTS_SET`],
/// as one of [`FORMAT`] into `out`: the slots as they are but for their
/// assignments, whose shaping becomes operations; the module's clock and
/// cells as they are, or for a record without them, format 1's, the clock as it
/// starts and no cell, as for a record of format 2 saved before them. How
/// many bytes it wrote.
///
/// # Errors
///
/// [`Malformed`] for bytes of another format, cut short, or too large for
/// `out` once rewritten.
pub fn convert(bytes: &[u8], out: &mut [u8]) -> Result<usize, Malformed> {
    let mut reader = Reader::new(bytes);
    let format = reader.take::<u8>()?;
    if format != FORMAT_SHAPED && format != FORMAT_PORTS_SET {
        return Err(Malformed);
    }
    let ports_set = format == FORMAT_PORTS_SET;
    let mut writer = Writer::new(out);
    let name: PatchName = reader.take()?;
    let focus: u8 = reader.take()?;
    writer.put(&FORMAT).map_err(|_| Malformed)?;
    writer.put(&name).map_err(|_| Malformed)?;
    writer.put(&focus).map_err(|_| Malformed)?;
    for _ in 0..MAX_INSTANCES {
        let app: NameKey = reader.take()?;
        writer.put(&app).map_err(|_| Malformed)?;
        copy_list::<OutputEntry>(&mut reader, &mut writer)?;
        copy_list::<InputEntry>(&mut reader, &mut writer)?;
        copy_list::<ParamEntry>(&mut reader, &mut writer)?;
        let shaped = reader.take_list::<ShapedEntry>()?;
        writer.put(&shaped.count()).map_err(|_| Malformed)?;
        for entry in shaped.iter() {
            let assign = AssignEntry {
                param: entry.param,
                assign: entry.assign(ports_set),
            };
            writer.put(&assign).map_err(|_| Malformed)?;
        }
        writer
            .put_bytes(reader.take_bytes()?)
            .map_err(|_| Malformed)?;
    }
    // Format 1, and format 2 before the module's clock and cells followed
    // the slots, end with them: the clock as it starts, no cell.
    if reader.is_empty() {
        record::put(&mut writer, &ClockSettings::DEFAULT).map_err(|_| Malformed)?;
        writer.put(&0_u8).map_err(|_| Malformed)?;
    } else {
        writer.put_raw(reader.rest()).map_err(|_| Malformed)?;
    }
    Ok(writer.used())
}

/// Copies the next list of `reader`, each entry read and written again.
fn copy_list<T: DeserializeOwned + Serialize>(
    reader: &mut Reader<'_>,
    writer: &mut Writer<'_>,
) -> Result<(), Malformed> {
    let list = reader.take_list::<T>()?;
    writer.put(&list.count()).map_err(|_| Malformed)?;
    for entry in list.iter() {
        writer.put(&entry).map_err(|_| Malformed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Shaping;
    use crate::modulation::ops::{Op, OpKind, Ops};

    #[test]
    fn a_shaping_becomes_the_operations_that_change_anything() {
        assert_eq!(Shaping::NONE.ops(), Ops::NONE);
        let shaping = Shaping {
            scale_percent: 50,
            shift_mv: 1_000,
            min_mv: -2_004,
            max_mv: 10_000,
        };
        assert_eq!(
            shaping.ops(),
            Ops::of(&[
                Op::new(OpKind::Mult, 50),
                Op::new(OpKind::Add, 100),
                Op::new(OpKind::Min, -200),
            ])
        );
    }
}
