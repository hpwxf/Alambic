//! The liquid inside the glass: a dithered convection, and bubbles that
//! swell on the hot glass, let go and rise, small ones in their wake.

use super::fixed::{Angle, ONE, PX, between, fraction, mix};
use super::{Band, Scene};
use crate::framebuffer::{HEIGHT_I32, WIDTH, WIDTH_I32};

/// Places on the glass where bubbles are born, one every nine pixels.
const SITES: u32 = 13;

/// The part of a bubble's cycle it spends on the glass, 0.35 in Q16.
const CLINGING: u32 = 22_938;

/// The convection's two waves, as far as they depend on the column alone,
/// at one moment: built on the stack for a frame.
#[derive(Debug)]
pub(super) struct Convection {
    /// `0.21 rad × x`, the first wave's run across the screen.
    across: [Angle; WIDTH],
    /// `0.9 rad × sin(0.11 rad × x - 4 turns)`, the second wave's bend.
    bend: [Angle; WIDTH],
    /// The thresholds, by value `b` of the dither:
    /// `0.72 + 0.28 × (b + 0.5) / 16`, in Q14.
    thresholds: [i32; 16],
}

impl Convection {
    /// The waves at `scene`'s moment.
    pub(super) fn new(scene: &Scene) -> Self {
        let drift = Angle::cycle(4, scene.frame).neg();
        let mut across = [Angle(0); WIDTH];
        let mut bend = [Angle(0); WIDTH];
        for (x, (across, bend)) in (0_u32..).zip(across.iter_mut().zip(bend.iter_mut())) {
            // 0.21 and 0.11 radians, in Q8 units of 2^-16 turn.
            *across = Angle::scaled(i64::from(x), 560_737, 8);
            let wave = Angle::scaled(i64::from(x), 293_720, 8).plus(drift).sin();
            *bend = Angle::scaled(i64::from(wave), 9_387, 14);
        }
        Self {
            across,
            bend,
            thresholds: core::array::from_fn(|value| {
                let value = i32::try_from(value).unwrap_or(0);
                ONE * (72 * 32 + 28 * (2 * value + 1)) / 3_200
            }),
        }
    }
}

/// The convection's terms of one row.
#[derive(Debug, Clone, Copy)]
pub(super) struct Row {
    /// The first wave's phase on this row: `1.6 rad × sin(0.15 rad × y +
    /// 12 turns) + 3 turns`.
    first: Angle,
    /// The second wave's phase on this row: `0.27 rad × y + 30 turns`.
    second: Angle,
    /// The liquid is hotter near the bottom of the glass, in Q14.
    heat: i32,
}

impl Row {
    /// Row `y`'s terms at `scene`'s moment.
    pub(super) fn new(scene: &Scene, y: i32) -> Self {
        let row = y.unsigned_abs();
        let swirl = Angle::scaled(i64::from(row), 400_527, 8)
            .plus(Angle::cycle(12, scene.frame))
            .sin();
        Self {
            first: Angle::scaled(i64::from(swirl), 16_689, 14).plus(Angle::cycle(3, scene.frame)),
            second: Angle::scaled(i64::from(row), 720_950, 8).plus(Angle::cycle(30, scene.frame)),
            // 0.15 × (y - cy - R + 20) / 20, in Q14.
            heat: ((y * PX - scene.glass.y - 80 * PX) * 123) >> 8,
        }
    }
}

/// Whether the liquid at `(x, y)`, on `row`, is lit: the product of the
/// two waves, warmer near the glass, against the dither `value`, which
/// stays in place.
pub(super) fn lit(
    convection: &Convection,
    sines: &super::fixed::SineTable,
    row: Row,
    x: usize,
    value: usize,
) -> bool {
    let (Some(across), Some(bend), Some(threshold)) = (
        convection.across.get(x),
        convection.bend.get(x),
        convection.thresholds.get(value),
    ) else {
        return false;
    };
    let first = sines.sin(across.plus(row.first));
    let second = sines.sin(bend.plus(row.second));
    ONE / 2 + ((first * second) >> 15) + row.heat > *threshold
}

/// A bubble at one moment.
#[derive(Debug, Clone, Copy)]
struct Bubble {
    /// Its centre, in Q8.
    x: i32,
    /// Its centre, in Q8.
    y: i32,
    /// Its radius, in Q8.
    radius: i32,
    /// How far through its cycle, in Q16.
    cycle: i32,
    /// Whether it has let go of the glass.
    rising: bool,
}

/// The bubble of site `index` at `scene`'s moment, if it is on the screen.
fn bubble(scene: &Scene, index: u32) -> Option<Bubble> {
    let seed = 0xB0B0_0000 + index * 8;
    let site = (8 + 9 * i32::try_from(index).ok()?) * PX + between(seed, -2 * PX, 2 * PX);
    let phase = fraction(seed + 1);
    let period = [20, 24, 30, 40, 60][(mix(seed + 2) % 5) as usize];
    let scale = between(seed + 3, 179, 333);
    let cycle = (scene.frame % period * 65_536 / period + phase) & 0xFFFF;
    // Where the site is on the glass, and the glass's normal there.
    let off = site - scene.glass.x;
    let reach = (super::RADIUS * PX).unsigned_abs().pow(2);
    let root = i32::try_from(reach.saturating_sub(off.unsigned_abs().pow(2)).isqrt()).ok()?;
    let foot_y = scene.glass.y + root;
    let normal_x = off * ONE / (super::RADIUS * PX);
    let normal_y = root * ONE / (super::RADIUS * PX);
    let (x, y, radius) = if cycle < CLINGING {
        // Swells on the glass, from 0.8 to 4 pixels.
        let swell = i32::try_from(cycle * 65_536 / CLINGING).ok()?;
        let radius = ((4 * PX / 5 + ((16 * PX / 5 * swell) >> 16)) * scale) >> 8;
        let off = radius + 563;
        (
            site - ((normal_x * off) >> 14),
            foot_y - ((normal_y * off) >> 14),
            radius,
        )
    } else {
        // Lets go and rises, swaying, quicker as it goes.
        let rise = i32::try_from((cycle - CLINGING) * 65_536 / (65_536 - CLINGING)).ok()?;
        let radius = ((4 * PX + ((3 * PX / 2 * rise) >> 16)) * scale) >> 8;
        let off = 4 * scale + 563;
        let start_x = site - ((normal_x * off) >> 14);
        let start_y = foot_y - ((normal_y * off) >> 14);
        // sin(9 rad × rise + 6 rad × phase).
        let sway = Angle::scaled(i64::from(rise), 93_873, 16)
            .plus(Angle::scaled(i64::from(phase), 62_582, 16))
            .sin();
        let height = ((((start_y + radius + 4 * PX) * rise) >> 16)
            * (ONE / 2 + ((ONE / 2 * rise) >> 16)))
            >> 14;
        (
            start_x + ((((2 * PX * sway) >> 14) * rise) >> 16),
            start_y - height,
            radius,
        )
    };
    (y + radius >= 0).then_some(Bubble {
        x,
        y,
        radius,
        cycle: i32::try_from(cycle).ok()?,
        rising: cycle >= CLINGING,
    })
}

/// Draws the bubbles over the liquid at `scene`'s moment, site by site: a
/// ring in the liquid, empty inside, a glint on the larger ones, two small
/// ones in the wake of those that rise.
pub(super) fn bubbles(scene: &Scene, band: &mut Band<'_>) {
    let glass = &scene.glass;
    for index in 0..SITES {
        let Some(bubble) = bubble(scene, index) else {
            continue;
        };
        // Within 0.6 pixel of the radius is the ring.
        let inner = bubble.radius - 154;
        let outer = bubble.radius + 154;
        let inner2 = if inner > 0 { inner * inner } else { -1 };
        let outer2 = outer * outer;
        let rows = band.rows();
        for y in
            ((bubble.y - outer) >> 8).max(rows.start)..=((bubble.y + outer) >> 8).min(rows.end - 1)
        {
            let dy = y * PX - bubble.y;
            for x in ((bubble.x - outer) >> 8).max(0)..=((bubble.x + outer) >> 8).min(WIDTH_I32 - 1)
            {
                if !glass.liquid(x, y) {
                    continue;
                }
                let dx = x * PX - bubble.x;
                let distance2 = dx * dx + dy * dy;
                if distance2 < inner2 {
                    band.set(x, y, false);
                } else if distance2 < outer2 {
                    band.set(x, y, true);
                }
            }
        }
        if bubble.radius > 5 * PX / 2 {
            // 0.45 of the radius up and left.
            let glint = bubble.radius * 45 / 100;
            band.set(round(bubble.x - glint), round(bubble.y - glint), true);
        }
        if bubble.rising {
            for k in 1..=2 {
                // sin(20 rad × cycle + 2k rad).
                let angle = Angle::scaled(i64::from(bubble.cycle), 208_608, 16)
                    .plus(Angle::radians_milli(2_000 * k));
                let x = bubble.x + ((3 * PX / 2 * angle.sin()) >> 14);
                let y = bubble.y + bubble.radius + (3 * k + 1) * PX;
                if x < 0 || y < 0 || !glass.liquid(x >> 8, y >> 8) || (y >> 8) >= HEIGHT_I32 {
                    continue;
                }
                let (x, y) = (round(x), round(y));
                for (px, py) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    band.set(px, py, true);
                }
                band.set(x, y, false);
            }
        }
    }
}

/// The pixel nearest `q8`.
const fn round(q8: i32) -> i32 {
    (q8 + PX / 2) >> 8
}
