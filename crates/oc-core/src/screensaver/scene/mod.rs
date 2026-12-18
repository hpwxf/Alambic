//! The screensaver's picture (journal/D-070): a close-up of the
//! bottom of the still's gourd, the liquid boiling in it, the fire licking
//! the glass from under it. The module above keeps its state and paces it;
//! here it is drawn, a band at a time, at the size profile like the rest of
//! `oc-core`: split over enough ticks, it needs no more speed.
//!
//! A frame is a pure function of its rank in a loop of 24 seconds at 20
//! frames a second, drawn in integers into a screen's bytes, laid out as
//! the panel's (eight rows a byte, a page of 128 bytes after another).
//! What one step hands on to the next (the flames' paths, the fire's field
//! of the band under way) is kept in a [`Memo`], in the engine's render
//! cache, rebuilt by each frame's preparation: nothing an earlier frame left
//! is read.
//!
//! No pixel stays lit (`tests/screensaver.rs` measures it over the loop):
//! the fire's dither moves every frame and stops short of its four highest
//! thresholds, the flames' feet drift, the glass's wall is two rows of
//! dashes running opposite ways, and the gourd sways over the fire.

mod boil;
mod fire;
mod fixed;

use crate::framebuffer::{HEIGHT_I32, LEN, WIDTH, WIDTH_I32};
use fixed::{Angle, LOOP_FRAMES, PX, SineTable};

/// Frames in a loop of the animation, which then starts again.
pub(super) const FRAMES: u32 = LOOP_FRAMES;

/// The radius of the gourd's bottom, in pixels: only its lowest part shows.
const RADIUS: i32 = 100;

/// Rows of a band, drawn in one tick, the fire's field computed for one
/// at a time: two pages.
const BAND_ROWS: usize = 4;
const BAND_ROWS_I32: i32 = 4;
const _: () = assert!(BAND_ROWS_I32 as usize == BAND_ROWS);

/// The rows of a band that share a page of the screen's bytes.
const PART_ROWS: usize = if BAND_ROWS < 8 { BAND_ROWS } else { 8 };
const _: () = assert!(8_usize.is_multiple_of(PART_ROWS) && BAND_ROWS.is_multiple_of(PART_ROWS));

/// Bands in a frame, drawn from the bottom up, each over [`STAMPS`] ticks
/// of the engine that stamp its fire and one more that draws it.
pub(super) const BANDS: u8 = 16;

/// What a frame's steps hand on to the next, kept between two ticks in
/// the engine's render cache (`oc_core::render_cache`): how far each
/// flame's path was followed and where the tips are, so that a frame
/// follows each path once rather than once a band, and the fire's field
/// of the band under way, stamped over [`STAMPS`] ticks before the one
/// that draws it. Rebuilt by every frame's preparation ([`prepare`]):
/// nothing an earlier frame left is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memo {
    /// Each tongue of flame's path.
    flames: [fire::Flame; fire::TONGUES],
    /// The fire's field of the band [`stamp`] readied last, for the
    /// [`shade`] that follows it.
    field: Option<fire::Field>,
}

impl Memo {
    /// Nothing followed.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            flames: [fire::Flame::FRESH; fire::TONGUES],
            field: None,
        }
    }
}

impl Default for Memo {
    fn default() -> Self {
        Self::new()
    }
}

/// Squared distances from the glass's centre, in Q8 (Q4 coordinates): the
/// liquid within `R - 1.5`, ...
const LIQUID: i32 = square(1_576);
/// ... the wall's inner row of dashes from `R - 0.5` ...
const INNER_WALL: i32 = square(1_592);
/// ... its outer row from `R + 0.5` ...
const OUTER_WALL: i32 = square(1_608);
/// ... a dark halo from `R + 1.5` ...
const WALL: i32 = square(1_624);
/// ... and the fire from `R + 3`.
const HALO: i32 = square(1_648);
/// Sparks show from `R + 3.5`.
const SPARK: i32 = square(1_656);

/// `value` squared.
const fn square(value: i32) -> i32 {
    value * value
}

/// The ordered dither, its sixteen values over a 4 × 4 cell.
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// The glass at one moment: where the centre of the gourd's bottom is.
#[derive(Debug, Clone, Copy)]
struct Glass {
    /// The centre, in Q8.
    x: i32,
    /// The centre, in Q8, above the screen.
    y: i32,
}

impl Glass {
    /// Squared distance from the centre to pixel `(x, y)`, in Q8.
    const fn distance2(self, x: i32, y: i32) -> i32 {
        let dx = x * 16 - (self.x >> 4);
        let dy = y * 16 - (self.y >> 4);
        dx * dx + dy * dy
    }

    /// Whether pixel `(x, y)` is in the liquid.
    const fn liquid(self, x: i32, y: i32) -> bool {
        self.distance2(x, y) <= LIQUID
    }

    /// Whether any pixel of rows `top..=bottom` is outside the halo, where
    /// the fire burns: the farthest is in a bottom corner.
    fn fire_reaches(self, top: i32, bottom: i32) -> bool {
        let row = bottom.max(top);
        self.distance2(0, row).max(self.distance2(127, row)) > HALO
    }

    /// The columns of row `y` within `limit` of the centre, a squared
    /// distance as [`Glass::distance2`] gives it: exactly those for which
    /// it is at most `limit`, found with a square root rather than pixel by
    /// pixel.
    fn span(self, y: i32, limit: i32) -> Span {
        let dy = y * 16 - (self.y >> 4);
        let Some(room) = limit.checked_sub(dy * dy).filter(|room| *room >= 0) else {
            return Span::EMPTY;
        };
        // |16 x - cx| at most the root, the root rounded down.
        let half = i32::try_from(room.unsigned_abs().isqrt()).unwrap_or(0);
        let centre = self.x >> 4;
        Span {
            first: -(half - centre).div_euclid(16),
            last: (centre + half).div_euclid(16),
        }
    }

    /// The distance along the wall to pixel `(x, y)`'s angle, in Q8: `R ×
    /// atan2(dx, dy)`, the angle from straight down, within half a pixel.
    fn along(self, x: i32, y: i32) -> i32 {
        let dx = x * PX - self.x;
        let dy = y * PX - self.y;
        let theta = if dx.abs() <= dy {
            atan(dx * fixed::ONE / dy.max(1))
        } else {
            let quarter = if dx > 0 { 25_736 } else { -25_736 };
            quarter - atan(dy * fixed::ONE / dx)
        };
        -(theta * RADIUS) >> 6
    }
}

/// A run of columns of one row, `first..=last`, empty when `first > last`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    /// Its first column.
    first: i32,
    /// Its last column.
    last: i32,
}

impl Span {
    /// No column.
    const EMPTY: Self = Self { first: 1, last: 0 };

    /// Whether column `x` is in it.
    const fn contains(self, x: i32) -> bool {
        self.first <= x && x <= self.last
    }

    /// Whether it holds no column.
    const fn is_empty(self) -> bool {
        self.first > self.last
    }
}

/// The zones of one row: the columns within each of the glass's edges.
#[derive(Debug, Clone, Copy)]
struct Zones {
    /// Within the halo: the fire burns outside it.
    halo: Span,
    /// Within the wall's outer edge.
    wall: Span,
    /// Within the outer row of dashes.
    outer: Span,
    /// Within the inner row of dashes.
    inner: Span,
    /// The liquid.
    liquid: Span,
}

impl Zones {
    /// Row `y`'s, under `glass`.
    fn of(glass: Glass, y: i32) -> Self {
        Self {
            halo: glass.span(y, HALO),
            wall: glass.span(y, WALL),
            outer: glass.span(y, OUTER_WALL),
            inner: glass.span(y, INNER_WALL),
            liquid: glass.span(y, LIQUID),
        }
    }
}

/// `atan(z)` for `z` in `[-1, 1]`, both in Q14:
/// `π/4 z + 0.273 z (1 - |z|)`, within 0.004 radian.
const fn atan(z: i32) -> i32 {
    ((z * 12_868) >> 14) + ((((z * (fixed::ONE - z.abs())) >> 14) * 4_473) >> 14)
}

/// One moment of the scene: what every layer of a frame shares.
#[derive(Debug, Clone, Copy)]
struct Scene {
    /// The frame's rank in the loop.
    frame: u32,
    /// The glass, swaying over the fire.
    glass: Glass,
    /// Where the fire's dither stands: it steps through its sixteen places
    /// over sixteen frames.
    dither: (usize, usize),
}

impl Scene {
    /// The scene at frame `frame` of the loop.
    fn at(frame: u32) -> Self {
        let frame = frame % FRAMES;
        // The gourd sways by ±4 pixels across and ±3 up and down.
        let across = Angle::cycle(2, frame).sin();
        let down = Angle::cycle(3, frame)
            .plus(Angle::radians_milli(1_000))
            .sin();
        let place = (frame * 7) % 16;
        let mut dither = (0, 0);
        for (row, values) in (0..).zip(BAYER) {
            for (column, value) in (0..).zip(values) {
                if u32::from(value) == place {
                    dither = (column, row);
                }
            }
        }
        Self {
            frame,
            glass: Glass {
                x: 64 * PX + ((4 * PX * across) >> 14),
                y: -60 * PX + ((3 * PX * down) >> 14),
            },
            dither,
        }
    }

    /// The fire's dither value at pixel `(x, y)`.
    const fn fire_dither(&self, x: usize, y: usize) -> usize {
        let column = (x + 4 - self.dither.0) & 3;
        let row = (y + 4 - self.dither.1) & 3;
        BAYER[row][column] as usize
    }
}

/// Readies `memo` for frame `frame`'s bands: a tick of its own, before the
/// first band, which then follows no path further than its rows. Not
/// inlined, for the same reason as [`draw_band`].
#[inline(never)]
pub(super) fn prepare(frame: u32, memo: &mut Memo) {
    fire::prepare(&Scene::at(frame), &mut memo.flames);
    memo.field = None;
}

/// Draws band `band` of frame `frame` into `target`, every pixel of its
/// rows and none outside them: [`stamp`] then [`shade`], in one go.
pub(super) fn draw_band(frame: u32, band: u8, target: &mut [u8; LEN], memo: &mut Memo) {
    for part in 0..STAMPS {
        stamp(frame, band, part, memo);
    }
    shade(frame, band, target, memo);
}

/// The rows of band `band`.
fn rows_of(band: u8) -> core::ops::Range<i32> {
    let first = i32::from(band) * BAND_ROWS_I32;
    first..first + BAND_ROWS_I32
}

/// Calls of [`stamp`] a band's fire takes, each stamping one tongue in
/// that many: the stamping is most of a band's cost.
pub(super) const STAMPS: u8 = 2;

/// Stamps part `part` (of [`STAMPS`]) of the fire of band `band` of frame
/// `frame` into a field kept in `memo` for the [`shade`] of that band, the
/// part of its drawing that grows with the fire's discs. Part 0 starts the
/// field.
///
/// A frame's bands are drawn after its [`prepare`], from the bottom one,
/// [`BANDS`]` - 1`, up to the top one, `memo` carried from one to the next.
/// Not inlined, for the same reason as [`shade`].
#[inline(never)]
pub(super) fn stamp(frame: u32, band: u8, part: u8, memo: &mut Memo) {
    let scene = Scene::at(frame);
    let rows = rows_of(band);
    // The next band up's field ends where this band starts.
    let next = (band > 0).then_some(rows.start * PX);
    let field = match memo.field.as_mut() {
        Some(field) if part > 0 && field.covers(rows.start) => field,
        _ => memo.field.insert(fire::Field::empty(&scene, rows.start)),
    };
    let (part, parts) = (u32::from(part), u32::from(STAMPS));
    field.add_tongues(&scene, &mut memo.flames, next, |index| {
        index % parts == part
    });
}

/// Draws band `band` of frame `frame` into `target`, every pixel of its
/// rows and none outside them: the glass, the fire from the field its
/// [`stamp`] left in `memo` (stamped here if it left none), and the
/// liquid, then the sparks and the bubbles over them.
///
/// Not inlined: its intermediate values (some 4 KiB) would sit on the
/// frame of the firmware's loop for every tick, on the deepest path of
/// the stack (journal/D-038).
#[inline(never)]
pub(super) fn shade(frame: u32, band: u8, target: &mut [u8; LEN], memo: &mut Memo) {
    let scene = Scene::at(frame);
    let rows = rows_of(band);
    let first = usize::from(band) * BAND_ROWS;
    let thresholds = fire::thresholds();
    // Read where it lies: a copy would put its 836 bytes on the stack.
    let field: &mut fire::Field = match &mut memo.field {
        Some(field) if field.covers(rows.start) => field,
        slot => {
            let next = (band > 0).then_some(rows.start * PX);
            slot.insert(fire::Field::new(&scene, rows.start, &mut memo.flames, next))
        }
    };
    field.expand();
    let field: &fire::Field = field;
    // The wall's dashes run 9 pixels a second outside, 7 inside the
    // other way, in Q8.
    let outer_run = i32::try_from(scene.frame * 1_152 / 10).unwrap_or(0);
    let inner_run = i32::try_from(scene.frame * 896 / 10).unwrap_or(0);
    let zones: [Zones; BAND_ROWS] = core::array::from_fn(|offset| {
        Zones::of(scene.glass, rows.start + i32::try_from(offset).unwrap_or(0))
    });
    let terms: [Option<boil::Row>; BAND_ROWS] = core::array::from_fn(|offset| {
        let y = rows.start + i32::try_from(offset).unwrap_or(0);
        zones
            .get(offset)
            .filter(|zones| !zones.liquid.is_empty())
            .map(|_| boil::Row::new(&scene, y))
    });
    // The liquid's terms across the screen, built only for a band the
    // liquid reaches.
    let mut liquid: Option<boil::Convection> = None;
    let mut sines: Option<SineTable> = None;
    for (part, (zones, terms)) in zones
        .as_chunks::<PART_ROWS>()
        .0
        .iter()
        .zip(terms.as_chunks::<PART_ROWS>().0)
        .enumerate()
    {
        let page = (first + part * PART_ROWS) / 8;
        // The bits of the page's bytes these rows are.
        let shift = (first + part * PART_ROWS) % 8;
        let mine = u8::try_from((1_u16 << PART_ROWS) - 1).unwrap_or(u8::MAX) << shift;
        let Some(bytes) = target
            .get_mut(page * WIDTH..)
            .and_then(|rest| rest.get_mut(..WIDTH))
        else {
            continue;
        };
        for (x, cell) in bytes.iter_mut().enumerate() {
            let column = i32::try_from(x).unwrap_or(0);
            let mut byte = 0_u8;
            for (bit, (zones, terms)) in zones.iter().zip(terms).enumerate() {
                let offset = part * PART_ROWS + bit;
                let row_index = first + offset;
                let y = rows.start + i32::try_from(offset).unwrap_or(0);
                let lit = if !zones.halo.contains(column) {
                    let dither = scene.fire_dither(x, row_index);
                    field.lit(offset, x, dither, thresholds[dither])
                } else if !zones.wall.contains(column) {
                    false
                } else if !zones.outer.contains(column) {
                    (scene.glass.along(column, y) + outer_run).rem_euclid(1_536) < 1_152
                } else if !zones.inner.contains(column) {
                    (scene.glass.along(column, y) - inner_run).rem_euclid(1_792) < 1_331
                } else if let (true, Some(row)) = (zones.liquid.contains(column), terms) {
                    let convection = liquid.get_or_insert_with(|| boil::Convection::new(&scene));
                    let sines = sines.get_or_insert_with(SineTable::new);
                    let value = usize::from(BAYER[row_index & 3][x & 3]);
                    boil::lit(convection, sines, *row, x, value)
                } else {
                    false
                };
                if lit {
                    byte |= 1 << (shift + bit);
                }
            }
            *cell = (*cell & !mine) | byte;
        }
    }
    let mut band = Band {
        frame: target,
        rows,
    };
    fire::sparks(&scene, &mut band);
    boil::bubbles(&scene, &mut band);
}

/// The rows of the frame a band may write, for the layers drawn pixel by
/// pixel over it: a pixel of another band is left alone, its band draws it.
#[derive(Debug)]
struct Band<'a> {
    frame: &'a mut [u8; LEN],
    rows: core::ops::Range<i32>,
}

impl Band<'_> {
    /// Sets pixel `(x, y)` if it is in the band.
    fn set(&mut self, x: i32, y: i32, on: bool) {
        if !self.rows.contains(&y) || !(0..WIDTH_I32).contains(&x) {
            return;
        }
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return;
        };
        let mask = 1_u8 << (y % 8);
        if let Some(byte) = self.frame.get_mut(y / 8 * WIDTH + x) {
            if on {
                *byte |= mask;
            } else {
                *byte &= !mask;
            }
        }
    }

    /// The band's rows.
    fn rows(&self) -> core::ops::Range<i32> {
        self.rows.clone()
    }
}
