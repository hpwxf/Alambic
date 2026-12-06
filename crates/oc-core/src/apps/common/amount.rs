//! An amount from 0 to 100 %, kept in thousandths: `SUPERSAW`'s `DETUNE`,
//! `MIX` and `SHAPE`, `ACIDITY`'s `SHAPE`, `CUTOFF`, `RESO`, `ENV MOD`,
//! `ACCENT` and `DRIVE`, `ENTROPIC`'s shapes and resonances. A detent moves it one percent, an input 20 % a volt,
//! its whole course over 0 to 5 V.

use core::fmt::Write as _;

use crate::apps::param::{ParamSpec, Unit};
use crate::fmt::TextBuf;
use crate::modulation::Rate;

/// The whole course, in thousandths.
pub const FULL: u16 = 1_000;

/// What one detent changes an amount by: one percent.
pub const STEP: u16 = 10;

/// How an input moves an amount: 20 % a volt from 0 % at 0 V.
pub const RATE: Rate = Rate::new((0, FULL as i32), 0, (1, 5));

/// An amount named `name`, read as percent with one decimal, that takes an
/// input.
#[must_use]
pub const fn spec(name: &'static str) -> ParamSpec {
    ParamSpec::number(name, (0, FULL as i32), STEP as i32, 1, Unit::Percent).assignable()
}

/// `amount`, in thousandths, as the screen shows it: a whole percentage,
/// `50%`. A pulse's width, in thousandths of the period, reads the same.
pub fn write_percent<const N: usize>(line: &mut TextBuf<N>, amount: i32) {
    let _ = write!(line, "{}%", (amount + 5) / 10);
}

#[cfg(test)]
mod tests {
    use super::{FULL, RATE, STEP, spec, write_percent};
    use crate::acceleration::Turn;
    use crate::fmt::TextBuf;
    use crate::modulation::Effect;

    #[test]
    fn an_input_moves_it_twenty_percent_a_volt() {
        assert_eq!(RATE.sweep(), (0, 5_000));
        assert_eq!(RATE.apply(500, 1_000, Effect::Add), 700);
        assert_eq!(RATE.apply(500, -5_000, Effect::Add), 0);
        assert_eq!(RATE.apply(900, 5_000, Effect::Add), i32::from(FULL));
        assert_eq!(RATE.apply(900, 2_500, Effect::Set), 500);
        assert_eq!(RATE.apply(400, 2_500, Effect::Mul), 200);
    }

    #[test]
    fn a_detent_is_one_percent_within_the_course() {
        let detune = spec("DETUNE");
        assert!(detune.assignable);
        assert_eq!(detune.turned(500, Turn::fine(3)), 500 + 3 * i32::from(STEP));
        assert_eq!(detune.turned(990, Turn::fine(5)), i32::from(FULL));
    }

    #[test]
    fn it_reads_as_a_whole_percentage() {
        let mut line = TextBuf::<8>::new();
        write_percent(&mut line, 505);
        assert_eq!(line.as_str(), "51%");
    }
}
