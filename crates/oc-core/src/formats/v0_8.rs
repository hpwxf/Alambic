//! The formats firmware v0.8.0 wrote, and those written in development
//! after it up to the next release, converted to the current ones: read by
//! a firmware built with the feature `formats-0.8`, off by default since
//! v0.9.0 but on in VCV Rack, the simulators and the probe, through
//! [`crate::formats`]
//! (journal/D-077).
//!
//! The settings of format 5 become [`Settings`], the encoders' chord at its
//! default, through format 6, written in development after v0.8.0 and held
//! by modules built from `master` then: the screensaver's delay `OFF`. A
//! patch of format 1 or 2 is rewritten in memory as a record of
//! [`FORMAT`] ([`convert_patch`]), which alone is ever restored, and
//! `MIGRATE` on the patch page stores it so (journal/D-060). Both patch
//! formats hold the same slots as the current one but for their
//! assignments, whose signal went through a [`Shaping`] instead of
//! operations; format 1 ends with the slots, and a port in it always set its
//! parameter to the level it carried.

use serde::{Deserialize, Serialize};

use crate::apps::MAX_INSTANCES;
use crate::apps::snapshot::{AssignEntry, InputEntry, OutputEntry, ParamEntry};
use crate::calibration::Calibration;
use crate::modulation::ops::{Op, OpKind, Ops};
use crate::modulation::{Assign, Effect, Source};
use crate::patch::record;
use crate::patch::{FORMAT, Malformed, NameKey, PatchName, Reader, Writer};
use crate::platform::{ENCODERS, MilliVolts};
use crate::settings::{ChordPage, DisplaySettings, ScreensaverDelay, Settings};
use crate::shared::clock::ClockSettings;

/// The settings' format v0.8.0 wrote, before the encoders' chord.
pub const SETTINGS_FORMAT_V5: u8 = 5;

/// The settings' format written in development after v0.8.0, before the
/// screensaver's delay: never released, but modules built from `master`
/// hold it, their calibration in it (journal/D-077).
pub const SETTINGS_FORMAT_V6: u8 = 6;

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

/// [`Settings`] as format 6 wrote them, before the screensaver's delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SettingsV6 {
    pub(crate) calibration: Calibration,
    pub(crate) display: DisplaySettings,
    pub(crate) encoder_reversed: [bool; ENCODERS],
    pub(crate) trigger_delay_micros: u16,
    pub(crate) encoder_acceleration: u8,
    pub(crate) encoder_chord: ChordPage,
}

impl From<SettingsV5> for SettingsV6 {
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

impl From<SettingsV6> for Settings {
    /// Every field as stored, no screensaver but by hand, as before.
    fn from(old: SettingsV6) -> Self {
        Self {
            calibration: old.calibration,
            display: old.display,
            encoder_reversed: old.encoder_reversed,
            trigger_delay_micros: old.trigger_delay_micros,
            encoder_acceleration: old.encoder_acceleration,
            encoder_chord: old.encoder_chord,
            screensaver_delay: ScreensaverDelay::Off,
        }
    }
}

/// The settings `body` of `format`, 5 or 6, holds, brought over; `None` for
/// another format or bytes that do not read.
#[must_use]
pub(crate) fn convert_settings(format: u8, body: &[u8]) -> Option<Settings> {
    match format {
        SETTINGS_FORMAT_V5 => postcard::from_bytes::<SettingsV5>(body)
            .ok()
            .map(|old| Settings::from(SettingsV6::from(old))),
        SETTINGS_FORMAT_V6 => postcard::from_bytes::<SettingsV6>(body)
            .ok()
            .map(Settings::from),
        _ => None,
    }
}

/// The patch format this module's records are converted into: format 3,
/// laid out by today's `snapshot` types, the shared tail copied as it is.
/// When the patch format changes, the assertion below stops the build:
/// update this conversion, or chain it into the next release's
/// (journal/D-077).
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
    writer.put(&PATCH_TARGET)?;
    writer.put(&name)?;
    writer.put(&focus)?;
    for _ in 0..MAX_INSTANCES {
        let app: NameKey = reader.take()?;
        writer.put(&app)?;
        // The ports, the inputs and the values as they are: checked as read,
        // copied as bytes.
        let lists = reader.rest();
        reader.take_list::<OutputEntry>()?;
        reader.take_list::<InputEntry>()?;
        reader.take_list::<ParamEntry>()?;
        writer.put_raw(&lists[..lists.len() - reader.rest().len()])?;
        let shaped = reader.take_list::<ShapedEntry>()?;
        writer.put(&shaped.count())?;
        for entry in shaped.iter() {
            let assign = AssignEntry {
                param: entry.param,
                assign: entry.assign(ports_set),
            };
            writer.put(&assign)?;
        }
        writer.put_bytes(reader.take_bytes()?)?;
    }
    // Format 1, and format 2 before the module's clock and cells followed
    // the slots, end with them: the clock as it starts, no cell.
    if reader.is_empty() {
        record::put(&mut writer, &ClockSettings::DEFAULT)?;
        writer.put(&0_u8)?;
    } else {
        writer.put_raw(reader.rest())?;
    }
    Ok(writer.used())
}

#[cfg(test)]
mod tests {
    use super::Shaping;
    use crate::modulation::ops::{Op, OpKind, Ops};
    use crate::modulation::{Assign, Source};
    use crate::platform::CvChannel;

    /// What it did to `signal` before there were operations.
    fn shaped_before(shaping: Shaping, signal: i32) -> i32 {
        let scaled = signal * shaping.scale_percent / 100 + shaping.shift_mv;
        scaled.clamp(shaping.min_mv, shaping.max_mv)
    }

    #[test]
    fn it_becomes_the_operations_that_do_the_same() {
        for scale_percent in [-200, -35, 0, 50, 100, 200] {
            for shift_mv in [-10_000, -150, 0, 1_200] {
                for (min_mv, max_mv) in [(-10_000, 10_000), (-2_000, 3_000), (0, 10_000)] {
                    let shaping = Shaping {
                        scale_percent,
                        shift_mv,
                        min_mv,
                        max_mv,
                    };
                    let now = Assign {
                        ops: shaping.ops(),
                        ..Assign::starting(Some(Source::Jack(CvChannel::One)))
                    };
                    assert_eq!(now.check(), Ok(now));
                    for signal in (-10_000..=10_000).step_by(37) {
                        assert_eq!(
                            now.shape(signal),
                            shaped_before(shaping, signal),
                            "{shaping:?} on {signal}"
                        );
                    }
                }
            }
        }
        assert_eq!(
            Shaping::NONE.ops(),
            Ops::NONE,
            "nothing for what did nothing"
        );
    }

    #[test]
    fn one_no_firmware_wrote_is_refused_and_stops_nothing() {
        for wild in [i32::MIN, i32::MAX] {
            let shaping = Shaping {
                scale_percent: wild,
                shift_mv: wild,
                min_mv: wild,
                max_mv: wild,
            };
            let read = Assign {
                ops: shaping.ops(),
                ..Assign::starting(Some(Source::Jack(CvChannel::One)))
            };
            assert!(read.check().is_err(), "{shaping:?}");
        }
    }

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
