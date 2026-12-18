//! The fire under the glass: tongues of flame that rise, sway and lick the
//! glass, embers that leave their tips, sparks that fly up.
//!
//! A tongue is a path that climbs in steps of a pixel; where it meets the
//! glass it slides along it, then straightens up. Discs are stamped along
//! the path into a field, their sum read as metaballs: a crisp outline
//! where the field crosses a threshold, dithered inside by its height. The
//! field holds one band of the screen at a time, in the engine's render
//! cache between the ticks that stamp it and the one that draws it.

use super::fixed::{Angle, ONE, PX, between, fraction, mix, unit};
use super::{BAND_ROWS, Band, Glass, Scene, Span};
use super::{HEIGHT_I32, WIDTH, WIDTH_I32};

/// Tongues of flame, one every eight pixels from just left of the screen to
/// just right of it.
pub(super) const TONGUES: usize = 19;

/// Sparks flying at once.
const SPARKS: u32 = 12;

/// A flame's disc, 0.22 of the field's full scale.
const FLAME_WEIGHT: i32 = 56;

/// An ember's disc, 0.9 of the field's full scale.
const EMBER_WEIGHT: i32 = 230;

/// Where the field is inside a flame: above 0.25 of its full scale.
const SURFACE: i32 = 63;

/// How far from the glass's centre a flame slides along it: 3.5 pixels off
/// the glass, in Q8.
const MARGIN: i32 = 26_496;

/// [`MARGIN`] squared, in Q16.
const MARGIN2: i64 = MARGIN as i64 * MARGIN as i64;

/// [`MARGIN2`] in steps of 2^14: a whole number, so that a squared distance
/// below it divided by it is the ratio in Q14, in 32 bits.
const MARGIN2_STEPS: u32 = 42_849;
const _: () = assert!(MARGIN2_STEPS as i64 * (1 << 14) == MARGIN2);

/// The field's rows: a band and a row above and below it, which an outline
/// on the band's edge reads.
const FIELD_ROWS: usize = BAND_ROWS + 2;

/// The field's columns: the screen's and one off each edge, inside a flame
/// so that no outline is drawn along the edge.
const FIELD_COLUMNS: usize = WIDTH + 2;

/// One tongue's constants, drawn from its seed.
#[derive(Debug, Clone, Copy)]
struct Tongue {
    /// Where its foot stands, in Q8.
    base: i32,
    /// Its length at rest, in Q8.
    length: i32,
    /// The radius of its discs at the foot, in Q8.
    radius: i32,
    /// Turns of the length's slow swell over the loop, and of the foot's
    /// drift, an eighth of it.
    swell: u32,
    /// Turns of the length's quick flicker over the loop.
    flicker: u32,
    /// Turns of its sway over the loop.
    sway: u32,
    /// Where each of its cycles starts.
    phase: Angle,
    /// Embers it lets go over the loop.
    embers: u32,
}

impl Tongue {
    /// The `index`-th tongue from the left.
    fn nth(index: u32) -> Self {
        let seed = 0x7046_0000 + index * 16;
        let nominal = 8 * i32::try_from(index).unwrap_or(0) - 8;
        // The tongue reaches about as far as the glass is from the floor
        // above its foot, the glass at rest.
        let off = nominal - 64;
        let root = (super::RADIUS * super::RADIUS - off * off)
            .max(0)
            .unsigned_abs()
            .isqrt();
        let gap = 124 - i32::try_from(root).unwrap_or(0);
        Self {
            base: nominal * PX + between(seed, -2 * PX, 2 * PX),
            length: gap.clamp(18, 60) * PX + between(seed + 1, 10 * PX, 26 * PX),
            radius: between(seed + 2, 4 * PX, 13 * PX / 2),
            swell: 28 + fraction(seed + 3) * 17 / 65_536,
            flicker: 55 + fraction(seed + 4) * 26 / 65_536,
            sway: 150 + fraction(seed + 5) * 61 / 65_536,
            phase: Angle::wrapping(i64::from(fraction(seed + 6))),
            embers: [12, 16, 20, 24][(mix(seed + 7) & 3) as usize],
        }
    }

    /// Its path at `scene`'s moment.
    fn path(&self, scene: &Scene) -> Path {
        let frame = scene.frame;
        let swell = Angle::cycle(self.swell, frame).plus(self.phase).sin();
        let flicker = Angle::cycle(self.flicker, frame)
            .plus(self.phase.times(2))
            .sin();
        // 0.72 + 0.2 sin + 0.1 sin, in Q14.
        let scale = 11_796 + ((3_277 * swell) >> 14) + ((1_638 * flicker) >> 14);
        let steps = ((self.length * scale) >> 14) / PX;
        let drift = Angle::cycle(self.swell / 8, frame).plus(self.phase).sin();
        Path {
            x: self.base + ((3 * PX * drift) >> 14),
            y: 64 * PX + PX / 2,
            dx: 0,
            dy: -ONE,
            step: 0,
            steps: steps.max(0),
            side: if self.base > scene.glass.x { 1 } else { -1 },
            radius: self.radius,
            wobble: self.phase.plus(Angle::cycle(self.sway, frame).neg()),
            glass: scene.glass,
        }
    }

    /// How far its ember has risen at `scene`'s moment, in Q16, if one is
    /// in the air: it leaves the tip for the first 45 % of each cycle.
    fn ember(&self, scene: &Scene) -> Option<i32> {
        let cycle = u32::from(Angle::cycle(self.embers, scene.frame).plus(self.phase).0);
        // 0.45 of a cycle, in Q16.
        (cycle < 29_491).then(|| i32::try_from(cycle * 65_536 / 29_491).unwrap_or(0))
    }

    /// Its ember, risen by `rise` (Q16) from the flame's `tip`.
    fn ember_from(&self, tip: Spot, rise: i32) -> Stamp {
        // sin(6 rad × rise + phase), 6 radians being 62 582 units.
        let wobble = Angle::scaled(i64::from(rise), 62_582, 16)
            .plus(self.phase)
            .sin();
        Stamp {
            x: tip.x + ((3 * PX / 2 * wobble) >> 14),
            y: tip.y - 2 * PX - ((8 * PX * rise) >> 16),
            radius: 2 * PX - ((2 * PX * rise) >> 16) + 2 * PX / 5,
            weight: EMBER_WEIGHT,
        }
    }
}

/// A disc stamped into the field.
#[derive(Debug, Clone, Copy)]
struct Stamp {
    /// Its centre, in Q8.
    x: i32,
    /// Its centre, in Q8.
    y: i32,
    /// Its radius, in Q8, at least half a pixel.
    radius: i32,
    /// What it adds at its centre, on the field's scale.
    weight: i32,
}

/// A tongue's path, stamp by stamp.
#[derive(Debug, Clone)]
struct Path {
    /// Where the path stands, in Q8.
    x: i32,
    /// Where the path stands, in Q8.
    y: i32,
    /// Its direction, a unit vector in Q14.
    dx: i32,
    /// Its direction, a unit vector in Q14.
    dy: i32,
    /// The next stamp's rank.
    step: i32,
    /// The last stamp's rank.
    steps: i32,
    /// Which way it slides along the glass: right of the centre, to the
    /// right.
    side: i32,
    /// The radius at the foot, in Q8.
    radius: i32,
    /// The phase of its sway at this moment.
    wobble: Angle,
    /// The glass it slides along.
    glass: Glass,
}

impl Path {
    /// One pixel on: along the glass if it would go into it, else turning
    /// upwards.
    fn advance(&mut self) {
        let mut x = self.x + (self.dx >> 6);
        let mut y = self.y + (self.dy >> 6);
        let rx = x - self.glass.x;
        let ry = y - self.glass.y;
        let distance2 = i64::from(rx) * i64::from(rx) + i64::from(ry) * i64::from(ry);
        if distance2 < MARGIN2 {
            // The path has just crossed the margin, so the distance is
            // within a pixel of it: one step of Newton's method from the
            // margin gives its inverse.
            // `(d² << 14) / MARGIN²` in 32 bits: the margin squared is
            // 2^14 times a whole number, and d² is below it here.
            let ratio = u32::try_from(distance2)
                .ok()
                .and_then(|distance2| i32::try_from(distance2 / MARGIN2_STEPS).ok())
                .unwrap_or(ONE);
            let inverse = (3 * ONE - ratio) / 2;
            let ux = ((rx * ONE / MARGIN) * inverse) >> 14;
            let uy = ((ry * ONE / MARGIN) * inverse) >> 14;
            let (mut tx, mut ty) = (-uy, ux);
            if tx * self.side < 0 {
                (tx, ty) = (-tx, -ty);
            }
            (self.dx, self.dy) = unit(tx, ty.min(ONE / 10));
            // 0.4 pixel along, in Q8.
            x = self.glass.x + ((ux * MARGIN) >> 14) + ((self.dx * 102) >> 14);
            y = self.glass.y + ((uy * MARGIN) >> 14) + ((self.dy * 102) >> 14);
        } else {
            (self.dx, self.dy) = unit(self.dx * 85 / 100, self.dy * 85 / 100 - ONE * 15 / 100);
        }
        self.x = x;
        self.y = y;
    }
}

/// Where a path stands between two steps: what it needs to go on from
/// there, the rest being drawn again from its tongue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Resume {
    /// Where it stands, in Q8.
    x: i32,
    /// Where it stands, in Q8.
    y: i32,
    /// Its direction, a unit vector in Q14.
    dx: i32,
    /// Its direction, a unit vector in Q14.
    dy: i32,
    /// The next stamp's rank.
    step: i32,
}

impl Path {
    /// Where it stands.
    const fn resume(&self) -> Resume {
        Resume {
            x: self.x,
            y: self.y,
            dx: self.dx,
            dy: self.dy,
            step: self.step,
        }
    }

    /// The same path, gone on to `at`.
    const fn from(mut self, at: Resume) -> Self {
        self.x = at.x;
        self.y = at.y;
        self.dx = at.dx;
        self.dy = at.dy;
        self.step = at.step;
        self
    }
}

/// How far a frame's bands, drawn from the bottom up, have followed a
/// tongue's path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Progress {
    /// Not at all: the frame's first band starts it from its foot.
    Fresh,
    /// To its first step whose disc may reach the band drawn next.
    At(Resume),
    /// To its end, before any step could reach the band drawn next.
    Done,
}

/// A tongue's path as far as the bands drawn so far have followed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flame {
    /// Where the band drawn next takes it up.
    progress: Progress,
    /// Its last point, once reached: where its ember leaves from.
    tip: Option<Spot>,
}

impl Flame {
    /// Not followed yet.
    pub(super) const FRESH: Self = Self {
        progress: Progress::Fresh,
        tip: None,
    };
}

/// Readies `flames` for a frame's bands at `scene`'s moment: every path
/// taken up from its foot, and the tip of each one whose ember is in the
/// air found, so that no band follows a path further than its own rows.
pub(super) fn prepare(scene: &Scene, flames: &mut [Flame; TONGUES]) {
    for (index, flame) in (0..).zip(flames.iter_mut()) {
        let tongue = Tongue::nth(index);
        *flame = Flame::FRESH;
        if tongue.ember(scene).is_some() {
            flame.tip = tongue.path(scene).last();
        }
    }
}

/// A point of a path, its disc's radius left to compute: most points are
/// walked through to reach the band, far from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spot {
    /// Where it stands, in Q8.
    x: i32,
    /// Where it stands, in Q8.
    y: i32,
    /// How far along the path, in Q16.
    along: i32,
}

impl Iterator for Path {
    type Item = Spot;

    fn next(&mut self) -> Option<Spot> {
        if self.step > self.steps {
            return None;
        }
        // How far along, in Q16.
        let along = (self.step << 16) / self.steps.max(1);
        // 1.6 pixel × along × sin(0.4 rad × step + wobble).
        let turn = Angle::scaled(i64::from(self.step), 4_172, 0).plus(self.wobble);
        let sway = (((410 * along) >> 16) * turn.sin()) >> 14;
        let spot = Spot {
            x: self.x - ((self.dy * sway) >> 14),
            y: self.y + ((self.dx * sway) >> 14),
            along,
        };
        self.advance();
        self.step += 1;
        Some(spot)
    }
}

/// The radius of a disc `along` the path (Q16) from a foot of `radius`:
/// `radius × (1 - along)^0.6 + 0.5`, the power taken as a square root
/// times `0.8 + 0.2 x`, within 0.03 of it.
fn taper(radius: i32, along: i32) -> i32 {
    let rest = ((1 << 16) - along).clamp(0, 1 << 16) >> 1;
    let root = i32::try_from((rest.unsigned_abs() << 15).isqrt()).unwrap_or(0);
    let power = (root * (26_214 + ((6_554 * rest) >> 15))) >> 15;
    ((radius * power) >> 15) + PX / 2
}

/// The fire's field over one band of the screen, a row above and below it
/// and a column off each edge included, 255 being its full scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Field {
    /// The screen row of the field's first.
    top: i32,
    /// Cell `[r][c]` is pixel `(c - 1, top + r)`.
    cells: [[u8; FIELD_COLUMNS]; FIELD_ROWS],
    /// Each row's columns within the halo, where nothing burns: never
    /// stamped, they stay at zero.
    halo: [Span; FIELD_ROWS],
}

impl Field {
    /// The field over the band from row `first`, every flame and ember of
    /// `scene` stamped into it outside the glass and its halo. Rows and
    /// columns off the screen read as inside a flame, so that no outline is
    /// drawn along the screen's edge.
    ///
    /// Where a flame's disc is four pixels or wider, one disc in three is
    /// stamped, three times as heavy; from two pixels, one in two, twice as
    /// heavy: the discs a pixel apart overlap so much that the sum barely
    /// moves, and the stamping is most of a frame's cost.
    ///
    /// The bands of a frame are drawn from the bottom up, each taking up
    /// every path where the one below left it in `flames` (`fresh` for the
    /// frame's first), and leaving it, for the band whose field ends at row
    /// `next` (Q8), at its first step whose disc may reach that field.
    pub(super) fn new(
        scene: &Scene,
        first: i32,
        flames: &mut [Flame; TONGUES],
        next: Option<i32>,
    ) -> Self {
        let mut field = Self::empty(scene, first);
        field.add_tongues(scene, flames, next, |_| true);
        field
    }

    /// The field over the band from row `first` with nothing stamped yet.
    pub(super) fn empty(scene: &Scene, first: i32) -> Self {
        let top = first - 1;
        let mut field = Self {
            top,
            cells: [[0; FIELD_COLUMNS]; FIELD_ROWS],
            halo: core::array::from_fn(|row| {
                scene
                    .glass
                    .span(top + i32::try_from(row).unwrap_or(0), super::HALO)
            }),
        };
        for (y, row) in (top..).zip(field.cells.iter_mut()) {
            if (0..HEIGHT_I32).contains(&y) {
                row[0] = u8::MAX;
                row[FIELD_COLUMNS - 1] = u8::MAX;
            } else {
                *row = [u8::MAX; FIELD_COLUMNS];
            }
        }
        field
    }

    /// Stamps the tongues whose index `which` accepts, and their embers, as
    /// [`Field::new`] does all of them. The discs add up whatever their
    /// order, so a band's tongues may be stamped over several calls.
    pub(super) fn add_tongues(
        &mut self,
        scene: &Scene,
        flames: &mut [Flame; TONGUES],
        next: Option<i32>,
        which: impl Fn(u32) -> bool,
    ) {
        if !scene.glass.fire_reaches(self.top, self.bottom()) {
            return;
        }
        let top = self.top * PX;
        let bottom = self.bottom() * PX;
        for (index, flame) in (0..).zip(flames.iter_mut()) {
            if !which(index) {
                continue;
            }
            let tongue = Tongue::nth(index);
            let ember = tongue.ember(scene);
            let start = tongue.path(scene);
            let path_radius = start.radius;
            // No disc of the path is wider than this.
            let reach = path_radius + PX / 2;
            let mut path = match flame.progress {
                Progress::Fresh => Some(start),
                Progress::At(at) => Some(start.from(at)),
                Progress::Done => None,
            };
            let mut taken = Progress::Done;
            while let Some(walk) = path.as_mut() {
                let before = walk.resume();
                let Some(spot) = walk.next() else {
                    break;
                };
                flame.tip = flame.tip.or((before.step == walk.steps).then_some(spot));
                if taken == Progress::Done && next.is_some_and(|next| spot.y - reach <= next) {
                    taken = Progress::At(before);
                }
                // An ember needs the flame's tip: its path is followed to
                // the end until it is known.
                let ended = ember.is_none() || flame.tip.is_some();
                // Far below or far above the field, its disc is not needed:
                // the tests below hold for the widest.
                if spot.y - reach > bottom {
                    continue;
                }
                if spot.y + reach < top - 8 * PX {
                    if ended {
                        break;
                    }
                    continue;
                }
                let mut stamp = Stamp {
                    x: spot.x,
                    y: spot.y,
                    radius: taper(path_radius, spot.along),
                    weight: FLAME_WEIGHT,
                };
                if stamp.y - stamp.radius > bottom {
                    continue;
                }
                // Paths climb, but for a tenth of a pixel a step along
                // the bottom of the glass: eight pixels above the field,
                // this one will not come back down to it.
                if stamp.y + stamp.radius < top - 8 * PX {
                    if ended {
                        break;
                    }
                    continue;
                }
                // One disc in `stride`, as heavy as those it stands for.
                let stride = if stamp.radius >= 4 * PX {
                    3
                } else if stamp.radius >= 2 * PX {
                    2
                } else {
                    1
                };
                if before.step % stride != 0 {
                    continue;
                }
                stamp.weight *= stride;
                self.stamp(stamp);
            }
            flame.progress = taken;
            if let (Some(rise), Some(tip)) = (ember, flame.tip) {
                self.stamp(tongue.ember_from(tip, rise));
            }
        }
    }

    /// The screen row of the field's last.
    fn bottom(&self) -> i32 {
        self.top + i32::try_from(FIELD_ROWS).unwrap_or(0) - 1
    }

    /// Adds `stamp`'s disc, `weight × (1 - d²/r²)²` within its radius, on
    /// the screen and outside the halo.
    fn stamp(&mut self, stamp: Stamp) {
        let radius2 = stamp.radius * stamp.radius;
        // 2^28 / r², the radius being at least half a pixel: at most 2^14.
        let inverse = (1 << 28) / radius2.max(1);
        let rows = ceil_px(stamp.y - stamp.radius).max(self.top.max(0))
            ..=floor_px(stamp.y + stamp.radius).min(self.bottom().min(HEIGHT_I32 - 1));
        let columns = ceil_px(stamp.x - stamp.radius).max(0)
            ..=floor_px(stamp.x + stamp.radius).min(WIDTH_I32 - 1);
        for y in rows {
            let dy = y * PX - stamp.y;
            let dy2 = dy * dy;
            let columns = columns.clone();
            let Ok(index) = usize::try_from(y - self.top) else {
                continue;
            };
            let (Some(row), Some(&halo)) = (self.cells.get_mut(index), self.halo.get(index)) else {
                continue;
            };
            // Left of the halo, then right of it.
            let left = *columns.start()..=(*columns.end()).min(halo.first - 1);
            let right = (*columns.start()).max(halo.last + 1)..=*columns.end();
            let runs = if halo.is_empty() {
                // The whole run, then none.
                let past = *columns.end() + 1;
                [columns, past..=past - 1]
            } else {
                [left, right]
            };
            for run in runs {
                let (first, last) = (*run.start(), *run.end());
                let (Ok(from), Ok(to)) = (usize::try_from(first + 1), usize::try_from(last + 1))
                else {
                    continue;
                };
                let Some(cells) = row.get_mut(from..=to) else {
                    continue;
                };
                let mut dx = first * PX - stamp.x;
                for cell in cells {
                    let distance2 = dx * dx + dy2;
                    dx += PX;
                    if distance2 >= radius2 {
                        continue;
                    }
                    // 1 - d²/r², in Q12.
                    let fall = 4_096 - ((distance2 * inverse) >> 16);
                    let add = ((((fall * fall) >> 12) * stamp.weight) + 2_048) >> 12;
                    *cell = cell.saturating_add(u8::try_from(add).unwrap_or(u8::MAX));
                }
            }
        }
    }

    /// Whether this is the field of the band from row `first`.
    pub(super) fn covers(&self, first: i32) -> bool {
        self.top == first - 1
    }

    /// Whether pixel `x` of the band's row `offset` is lit by the fire: on
    /// its outline, but for the darkest quarter of the dither, or inside it
    /// by the field's height against the dither's `threshold`. The dither
    /// moves every frame, and the field stops short of its four highest
    /// thresholds, so no pixel stays lit.
    pub(super) fn lit(&self, offset: usize, x: usize, dither: usize, threshold: i32) -> bool {
        // The band's row `offset` is the field's `offset + 1`, pixel `x`
        // its column `x + 1`.
        let (Some(above), Some(here), Some(below)) = (
            self.cells.get(offset),
            self.cells.get(offset + 1),
            self.cells.get(offset + 2),
        ) else {
            return false;
        };
        let cell = |row: &[u8; FIELD_COLUMNS], column: usize| {
            row.get(column).map_or(0, |&value| i32::from(value))
        };
        let centre = cell(here, x + 1);
        if centre <= SURFACE {
            return false;
        }
        let inside = cell(here, x) > SURFACE
            && cell(here, x + 2) > SURFACE
            && cell(above, x + 1) > SURFACE
            && cell(below, x + 1) > SURFACE;
        (!inside && dither <= 12) || centre > threshold
    }
}

/// The first whole pixel at or after `q8`.
const fn ceil_px(q8: i32) -> i32 {
    -((-q8) >> 8)
}

/// The last whole pixel at or before `q8`.
const fn floor_px(q8: i32) -> i32 {
    q8 >> 8
}

/// The field's threshold for each value of the dither, `0.3 + 0.9 × (b +
/// 0.5) / 16` of its full scale: from 12 on, above it.
pub(super) fn thresholds() -> [i32; 16] {
    core::array::from_fn(|value| {
        let value = i32::try_from(value).unwrap_or(0);
        255 * (525 + 90 * value) / 1_600
    })
}

/// Lights the sparks in the air at `scene`'s moment: each rises from just
/// under the fire, drifting away from the centre, blinking, for 80 % of its
/// cycle, then the next one starts somewhere else.
pub(super) fn sparks(scene: &Scene, band: &mut Band<'_>) {
    for index in 0..SPARKS {
        let seed = 0x5BA2_0000 + index * 8;
        let phase = fraction(seed);
        let period = [16, 20, 24, 30][(mix(seed + 1) & 3) as usize];
        let total = scene.frame * 65_536 / period + phase;
        let along = total & 0xFFFF;
        // Blinks off one frame in four.
        let blink = (scene.frame + phase * 7 / 65_536).is_multiple_of(4);
        if along >= 52_429 || blink {
            continue;
        }
        // The cycle's place in the loop, so that the loop closes.
        let draw = mix(seed + 2 + (total >> 16) % (super::fixed::LOOP_FRAMES / period) * 97);
        let start = between(draw, 4 * PX, 124 * PX);
        let rise = between(draw + 1, 10 * PX, 22 * PX);
        let off = start - scene.glass.x;
        let reach = (108 * PX * 108 * PX).unsigned_abs();
        let root = reach.saturating_sub(off.unsigned_abs().pow(2)).isqrt();
        let along = i32::try_from(along).unwrap_or(0);
        let ground = scene.glass.y + i32::try_from(root).unwrap_or(0);
        let y = ground + 6 * PX - ((along * rise) >> 16);
        // sin(7 rad × along + 9 rad × phase).
        let angle = Angle::scaled(i64::from(along), 73_013, 16).plus(Angle::scaled(
            i64::from(phase),
            93_873,
            16,
        ));
        let x = start + ((2 * PX * angle.sin()) >> 14) + ((((off * 15) / 100) * along) >> 16);
        let (x, y) = ((x + PX / 2) >> 8, (y + PX / 2) >> 8);
        if (0..WIDTH_I32).contains(&x)
            && (0..HEIGHT_I32).contains(&y)
            && scene.glass.distance2(x, y) > super::SPARK
        {
            band.set(x, y, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PX, Tongue, taper};

    #[test]
    fn a_flame_tapers_to_half_a_pixel() {
        let foot = taper(6 * PX, 0);
        assert!((foot - 6 * PX - PX / 2).abs() < 4, "{foot}");
        assert_eq!(taper(6 * PX, 1 << 16), PX / 2);
        let middle = f64::from(taper(6 * PX, 1 << 15) - PX / 2) / f64::from(6 * PX);
        assert!((middle - 0.5_f64.powf(0.6)).abs() < 0.03, "{middle}");
    }

    #[test]
    fn no_disc_is_wider_than_its_foot_and_a_half_pixel() {
        for radius in [PX / 2, 4 * PX, 13 * PX / 2] {
            for along in (0..=1 << 16).step_by(97) {
                assert!(taper(radius, along) <= radius + PX / 2, "{radius} {along}");
            }
        }
    }

    #[test]
    fn tongues_cover_the_floor() {
        let first = Tongue::nth(0);
        let last = Tongue::nth(u32::try_from(super::TONGUES).unwrap() - 1);
        assert!(first.base < 0 && last.base > 127 * PX);
        for index in 0..u32::try_from(super::TONGUES).unwrap() {
            let tongue = Tongue::nth(index);
            assert!((28 * PX..=86 * PX).contains(&tongue.length), "{index}");
            assert!((4 * PX..=13 * PX / 2).contains(&tongue.radius), "{index}");
        }
    }
}
