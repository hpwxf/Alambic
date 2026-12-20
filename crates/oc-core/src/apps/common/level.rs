//! `LEVEL`, the peak level of a sound, 0 to 3 V around 0 V: the outputs go
//! down to −3 V. `TONE`'s, `SUPERSAW`'s, `ACIDITY`'s and `ENTROPIC`'s. A
//! detent moves it 100 mV; an input sweeps it over 0 to 5 V, and `MULT` makes
//! it a VCA under an envelope.

use core::fmt::Write as _;

use crate::apps::param::{ParamSpec, Unit};
use crate::fmt::{TextBuf, write_volts};
use crate::modulation::Rate;
use crate::platform::MilliVolts;

/// The highest peak level.
pub const MAX_LEVEL_MV: MilliVolts = 3_000;

/// What one detent changes the level by.
pub const LEVEL_STEP_MV: MilliVolts = 100;

/// `LEVEL`, in millivolts, read as volts.
pub const LEVEL_SPEC: ParamSpec =
    ParamSpec::number("LEVEL", (0, MAX_LEVEL_MV), LEVEL_STEP_MV, 3, Unit::Volts).assignable();

/// How an input moves the level: 0 to 3 V over 0 to 5 V.
pub const LEVEL_RATE: Rate = Rate::new((0, MAX_LEVEL_MV), 0, (3, 5));

/// A peak level as volts with one decimal, `1.5 V`: never negative, so
/// without a sign.
#[must_use]
pub fn level_text(level: MilliVolts) -> TextBuf<16> {
    let mut line = TextBuf::<16>::new();
    let _ = write_volts(&mut line, level, 1);
    let _ = write!(line, " V");
    let mut shown = TextBuf::<16>::new();
    let _ = write!(shown, "{}", line.as_str().trim_start_matches('+'));
    shown
}

#[cfg(test)]
mod tests {
    use super::{LEVEL_RATE, LEVEL_SPEC, MAX_LEVEL_MV, level_text};
    use crate::acceleration::Turn;
    use crate::modulation::Effect;

    #[test]
    fn an_input_sweeps_it_over_five_volts() {
        assert_eq!(LEVEL_RATE.sweep(), (0, 5_000));
        assert_eq!(LEVEL_RATE.apply(0, 5_000, Effect::Set), MAX_LEVEL_MV);
        assert_eq!(LEVEL_RATE.apply(1_000, 1_000, Effect::Add), 1_600);
        assert_eq!(LEVEL_RATE.apply(1_000, 5_000, Effect::Add), MAX_LEVEL_MV);
        assert_eq!(LEVEL_RATE.apply(1_000, 2_500, Effect::Mul), 500, "a VCA");
        assert_eq!(LEVEL_RATE.apply(1_000, -1_000, Effect::Mul), 0);
    }

    #[test]
    fn a_detent_is_a_tenth_of_a_volt() {
        assert_eq!(LEVEL_SPEC.turned(1_000, Turn::fine(2)), 1_200);
        assert_eq!(LEVEL_SPEC.turned(1_000, Turn::fine(100)), MAX_LEVEL_MV);
        assert_eq!(LEVEL_SPEC.turned(1_000, Turn::fine(-100)), 0);
    }

    #[test]
    fn it_reads_as_volts_without_a_sign() {
        assert_eq!(level_text(1_500).as_str(), "1.5 V");
        assert_eq!(level_text(0).as_str(), "0.0 V");
    }
}
