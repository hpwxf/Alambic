//! The waveform settings `SUPERSAW` and `ACIDITY` share (journal/D-037,
//! D-051): `SHAPE` blends a band-limited sawtooth into a pulse, `WIDTH` sets
//! that pulse's width, a square at 50 %. Both oscillators blend the same way
//! (`oc_dsp`'s shared sawtooth), so the two settings are defined once here:
//! their ranges and detents, how an input moves them, and the waveform drawn
//! beside `SHAPE`, between its label and its value.

pub use oc_dsp::{NARROWEST_WIDTH, SQUARE_WIDTH};

use crate::apps::common::amount::{self, FULL, STEP};
use crate::apps::param::{ParamSpec, Unit};
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT};
use crate::gfx::plots::Area;
use crate::gfx::{self, Ink, Point};
use crate::modulation::Rate;

/// `SHAPE`, an amount: a sawtooth at 0, a pulse at the top.
pub const SHAPE_SPEC: ParamSpec = amount::spec("SHAPE");

/// `WIDTH`, 5 to 50 % of the period in thousandths, a percent a detent.
pub const WIDTH_SPEC: ParamSpec = ParamSpec::number(
    "WIDTH",
    (NARROWEST_WIDTH as i32, SQUARE_WIDTH as i32),
    STEP as i32,
    1,
    Unit::Percent,
)
.assignable();

/// How an input moves `SHAPE`: as any amount, 20 % a volt.
pub const SHAPE_RATE: Rate = amount::RATE;

/// How an input moves `WIDTH`: its whole course, 5 to 50 %, over 0 to 5 V,
/// from the narrowest pulse at 0 V.
pub const WIDTH_RATE: Rate = Rate::new(
    (NARROWEST_WIDTH as i32, SQUARE_WIDTH as i32),
    NARROWEST_WIDTH as i32,
    (9, 100),
);

/// Left column of the waveform beside `SHAPE`, between its label and its
/// value, in the applets' list of settings.
pub const ICON_LEFT: i32 = 40;

/// Columns of one period of that waveform: two periods show the jumps.
pub const ICON_PERIOD: i32 = 10;

/// Columns of the whole waveform.
pub const ICON_WIDTH: i32 = 2 * ICON_PERIOD;

/// Two periods of the waveform `shape` and `width` play, in the row from
/// `top`, at [`ICON_LEFT`], without its correction, as steps. The picture is
/// the usual one, `saw(t) - s saw(t + w)`: a rising ramp, and a pulse whose
/// narrow part stands up, as the outputs play it at a full shape (the
/// oscillators' `saw(t) - s saw(t - w)`, inverted, journal/D-037).
pub fn draw(frame: &mut FrameBuffer, top: i32, shape: u16, width: u16) {
    let shape = i32::from(shape.min(FULL));
    let width = i32::from(width.clamp(NARROWEST_WIDTH, SQUARE_WIDTH));
    let full = i32::from(FULL);
    // A rising ramp at `at` thousandths of its period.
    let saw = |at: i32| at % full * 2 - full;
    let samples: [i32; ICON_WIDTH as usize] = core::array::from_fn(|index| {
        let column = i32::try_from(index).unwrap_or(0);
        // Each column at its middle: a pulse of 5 % still lights one.
        let at = (2 * column + 1) * full / (2 * ICON_PERIOD);
        saw(at) - shape * saw(at + width) / full
    });
    // Scaled on its own extremes, so every shape takes the same rows:
    // sampled, a ramp stops a step short of its peak, a square does not.
    let low = samples.iter().copied().min().unwrap_or(-full);
    let high = samples.iter().copied().max().unwrap_or(full);
    let area = Area {
        x: ICON_LEFT,
        y: top,
        width: ICON_WIDTH,
        height: ROW_HEIGHT - 1,
        range: (low, high),
    };
    // As steps: each column rises or falls from the last value to its own,
    // so a jump stands upright instead of leaning over two columns.
    let mut last = samples[0];
    let points = (area.x..).zip(samples).flat_map(|(x, value)| {
        let from = core::mem::replace(&mut last, value);
        [
            Point::new(x, area.row(from)),
            Point::new(x, area.row(value)),
        ]
    });
    gfx::polyline(frame, points, Ink::Lit);
}

#[cfg(test)]
mod tests {
    use super::{
        FULL, ICON_LEFT, ICON_WIDTH, NARROWEST_WIDTH, SHAPE_RATE, SQUARE_WIDTH, WIDTH_RATE, draw,
    };
    use crate::framebuffer::{FrameBuffer, ROW_HEIGHT};
    use crate::modulation::Effect;

    const TOP: i32 = 2 * ROW_HEIGHT;

    fn drawn(shape: u16, width: u16) -> FrameBuffer {
        let mut frame = FrameBuffer::new();
        draw(&mut frame, TOP, shape, width);
        frame
    }

    fn columns() -> core::ops::Range<i32> {
        ICON_LEFT..ICON_LEFT + ICON_WIDTH
    }

    #[test]
    fn it_stays_in_its_row_and_columns() {
        for shape in [0, 500, FULL] {
            let frame = drawn(shape, SQUARE_WIDTH);
            for y in 0..8 * ROW_HEIGHT {
                for x in 0..crate::framebuffer::WIDTH_I32 {
                    if frame.pixel(x, y) {
                        assert!(columns().contains(&x), "column {x}");
                        assert!((TOP..TOP + ROW_HEIGHT - 1).contains(&y), "row {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_sawtooth_and_the_square_differ() {
        let (saw, square) = (drawn(0, SQUARE_WIDTH), drawn(FULL, SQUARE_WIDTH));
        let changed = columns()
            .flat_map(|x| (TOP..TOP + ROW_HEIGHT).map(move |y| (x, y)))
            .filter(|&(x, y)| saw.pixel(x, y) != square.pixel(x, y))
            .count();
        assert!(changed > 0);
    }

    #[test]
    fn the_narrowest_pulse_still_shows() {
        // A pulse of 5 % is half a column of the picture: it lights one.
        let frame = drawn(FULL, NARROWEST_WIDTH);
        // On the top row, only the pulses: one or two columns each.
        let high = columns().filter(|&x| frame.pixel(x, TOP)).count();
        assert!((2..=4).contains(&high), "{high} columns at the top");
    }

    #[test]
    fn every_shape_takes_the_same_rows() {
        let rows = |shape: u16| {
            let frame = drawn(shape, SQUARE_WIDTH);
            let used: [bool; 8] = core::array::from_fn(|row| {
                let y = TOP + i32::try_from(row).unwrap_or(0);
                columns().any(|x| frame.pixel(x, y))
            });
            used
        };
        let saw = rows(0);
        for shape in [1, 250, 500, 750, 999, FULL] {
            assert_eq!(rows(shape), saw, "shape {shape}");
        }
    }

    #[test]
    fn an_input_sweeps_either_over_five_volts() {
        assert_eq!(SHAPE_RATE.sweep(), (0, 5_000));
        assert_eq!(WIDTH_RATE.sweep(), (0, 5_000));
        assert_eq!(
            SHAPE_RATE.apply(500, 1_000, Effect::Add),
            700,
            "20 % a volt"
        );
        assert_eq!(SHAPE_RATE.apply(900, 2_500, Effect::Set), 500);
        assert_eq!(SHAPE_RATE.apply(900, 5_000, Effect::Add), i32::from(FULL));
    }

    #[test]
    fn the_width_follows_adds_or_multiplies_within_its_course() {
        let square = i32::from(SQUARE_WIDTH);
        let narrowest = i32::from(NARROWEST_WIDTH);
        assert_eq!(WIDTH_RATE.apply(square, 0, Effect::Set), narrowest);
        assert_eq!(WIDTH_RATE.apply(square, 5_000, Effect::Set), square);
        assert_eq!(WIDTH_RATE.apply(100, 1_000, Effect::Add), 190, "9 % a volt");
        assert_eq!(WIDTH_RATE.apply(400, 5_000, Effect::Add), square);
        assert_eq!(WIDTH_RATE.apply(square, 2_500, Effect::Mul), 250);
        assert_eq!(WIDTH_RATE.apply(square, -1_000, Effect::Mul), narrowest);
    }
}
