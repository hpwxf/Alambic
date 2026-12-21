//! The formats firmware v0.8.0 wrote, and those written in development
//! after it up to the next release, converted to the current ones: read by
//! a firmware built with the feature `formats-0.8`, a default one, through
//! [`crate::formats`]
//! (journal/D-new-format-support).
//!
//! The settings of format 5 become [`Settings`], the encoders' chord at its
//! default. A patch of format 1 or 2 is rewritten in memory as a record of
//! [`FORMAT`] ([`convert_patch`]), which alone is ever restored, and
//! `MIGRATE` on the patch page stores it so (journal/D-060). Both patch
//! formats hold the same slots as the current one but for their
//! assignments, whose signal went through a [`Shaping`] instead of
//! operations; format 1 ends with the slots, and a port in it always set its
//! parameter to the level it carried.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::apps::MAX_INSTANCES;
use crate::apps::snapshot::{AssignEntry, InputEntry, OutputEntry, ParamEntry};
use crate::calibration::Calibration;
use crate::modulation::ops::{Op, OpKind, Ops};
use crate::modulation::{Assign, Effect, Source};
use crate::patch::record;
use crate::patch::{FORMAT, Malformed, NameKey, PatchName, Reader, Writer};
use crate::platform::{ENCODERS, MilliVolts};
use crate::settings::{DisplaySettings, Settings};
use crate::shared::clock::ClockSettings;

/// The settings' format v0.8.0 wrote, before the encoders' chord.
pub const SETTINGS_FORMAT_V5: u8 = 5;

/// [`Settings`] as format 5 wrote them, before the encoders' chord: read and
/// brought over, so that a module keeps its calibration across the update
/// (journal/D-028).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SettingsV5 {
    pub(crate) calibration: Calibration,
    pub(crate) display: DisplaySettings,
    pub(crate) encoder_reversed: [bool; ENCODERS],
    pub(crate) trigger_delay_micros: u16,
    pub(crate) encoder_acceleration: u8,
}

impl From<SettingsV5> for Settings {
    /// Every field as stored, the chord at its default.
    fn from(old: SettingsV5) -> Self {
        Self {
            calibration: old.calibration,
            display: old.display,
            encoder_reversed: old.encoder_reversed,
            trigger_delay_micros: old.trigger_delay_micros,
            encoder_acceleration: old.encoder_acceleration,
            encoder_chord: Settings::DEFAULT.encoder_chord,
        }
    }
}

/// The settings `body` of format 5 holds, brought over; `None` for bytes
/// that do not read.
#[must_use]
pub(crate) fn convert_settings(body: &[u8]) -> Option<Settings> {
    postcard::from_bytes::<SettingsV5>(body)
        .ok()
        .map(Settings::from)
}

/// The patch format this module's records are converted into: format 3,
/// laid out by today's `snapshot` types, the shared tail copied as it is.
/// When the patch format changes, the assertion below stops the build:
/// update this conversion, or chain it into the next release's
/// (journal/D-new-format-support).
const PATCH_TARGET: u8 = 3;

const _: () = assert!(
    FORMAT == PATCH_TARGET,
    "the patch format changed: convert v0.8.0's patches into the new one, or chain them"
);

/// The patches' format before [`FORMAT`], the same but for its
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
pub fn convert_patch(bytes: &[u8], out: &mut [u8]) -> Result<usize, Malformed> {
    let mut reader = Reader::new(bytes);
    let format = reader.take::<u8>()?;
    if format != FORMAT_SHAPED && format != FORMAT_PORTS_SET {
        return Err(Malformed);
    }
    let ports_set = format == FORMAT_PORTS_SET;
    let mut writer = Writer::new(out);
    let name: PatchName = reader.take()?;
    let focus: u8 = reader.take()?;
    writer.put(&PATCH_TARGET).map_err(|_| Malformed)?;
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
