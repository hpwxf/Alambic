//! How a file of a layout before shaped an input (journal/D-050): a scale, a
//! shift and two bounds, which became operations in an order of their own. The
//! module no longer knows it (journal/D-060); the file is read here.

use oc_core::modulation::ops::{Op, OpKind, Ops};
use oc_core::platform::MilliVolts;

/// The shaping a signal had before it went through [`Ops`]:
/// `clamp(signal × scale + shift, min, max)`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shaping {
    /// The gain, in percent; negative inverts.
    pub(crate) scale_percent: i32,
    /// Added after the gain.
    pub(crate) shift_mv: MilliVolts,
    /// The lower bound; −10 V bounded nothing.
    pub(crate) min_mv: MilliVolts,
    /// The upper bound; 10 V bounded nothing.
    pub(crate) max_mv: MilliVolts,
}

impl Shaping {
    /// The signal as it comes.
    pub(crate) const NONE: Self = Self {
        scale_percent: 100,
        shift_mv: 0,
        min_mv: -10_000,
        max_mv: 10_000,
    };

    /// The operations that do the same: only those that change anything, to
    /// the hundredth of a volt the page counts in.
    #[must_use]
    pub(crate) fn ops(self) -> Ops {
        // Saturating: what a file holds is checked after.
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

#[cfg(test)]
mod tests {
    use oc_core::modulation::ops::Ops;
    use oc_core::modulation::{Assign, Source};
    use oc_core::platform::CvChannel;

    use super::Shaping;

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
}
