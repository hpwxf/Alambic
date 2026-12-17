//! The screensaver (journal/D-new-screensaver): a close-up of the bottom of
//! the still's gourd, the liquid boiling in it, the fire licking the glass
//! from under it.
//!
//! Started from the global page, it takes the screen until a button is
//! pressed; the applets play on behind it. The picture is a pure function
//! of the frame's rank in a loop of 24 seconds at 20 frames a second, so
//! its state is that rank and the time waited for the next frame: nothing
//! is kept while it is off, and nothing between two frames but those. A
//! frame is drawn in integers, a band of sixteen rows at a time, the fire's
//! field of a band on the stack.
//!
//! No pixel stays lit (`tests/screensaver.rs` measures it over the loop):
//! the fire's dither moves every frame and stops short of its four highest
//! thresholds, the flames' feet drift, the glass's wall is two rows of
//! dashes running opposite ways, and the gourd sways over the fire.

mod boil;
mod fire;
mod fixed;

use crate::framebuffer::{FrameBuffer, WIDTH};
use fixed::{Angle, LOOP_FRAMES, PX, SineTable};

/// Microseconds between two frames: twenty a second, the rate the
/// animation was designed at.
pub const FRAME_MICROS: u32 = 50_000;

/// Frames in a loop of the animation, which then starts again.
pub const FRAMES: u32 = LOOP_FRAMES;

/// The radius of the gourd's bottom, in pixels: only its lowest part shows.
const RADIUS: i32 = 100;

/// Rows of a band, drawn in one tick, the fire's field computed for one
/// at a time: two pages.
const BAND_ROWS: usize = 16;

/// Bands in a frame.
pub const BANDS: u8 = 4;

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

/// The screensaver while it shows: the frame under way, the band of it
/// drawn next, and how long it has waited for the next frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screensaver {
    /// The rank in the loop of the frame under way, or of the next one.
    frame: u16,
    /// The band of that frame drawn next; zero between two frames.
    band: u8,
    /// Microseconds since the last frame was due.
    waited: u32,
}

impl Default for Screensaver {
    fn default() -> Self {
        Self::new()
    }
}

impl Screensaver {
    /// The screensaver at the start of its loop, its first frame due at
    /// once.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            frame: 0,
            band: 0,
            waited: FRAME_MICROS,
        }
    }

    /// Lets `micros` pass. Time owed is kept up to two frames: a late frame
    /// is drawn at once, any later one is dropped rather than caught up.
    pub const fn advance(&mut self, micros: u32) {
        self.waited = self.waited.saturating_add(micros);
        if self.waited > 2 * FRAME_MICROS {
            self.waited = 2 * FRAME_MICROS;
        }
    }

    /// Whether it has a band to draw on this tick: a frame is under way,
    /// or the next one is due.
    #[must_use]
    pub const fn busy(&self) -> bool {
        self.band > 0 || self.waited >= FRAME_MICROS
    }

    /// The rank in the loop of the frame under way, or of the next one.
    #[must_use]
    pub const fn frame(&self) -> u32 {
        self.frame as u32
    }

    /// Draws the next band into `target`, starting the next frame if none
    /// is under way, whether due or not; `true` when that band ends the
    /// frame, which is then whole in `target`. A frame takes [`BANDS`]
    /// calls, a tick each: none outlasts a period of the loop
    /// (journal/D-new-screensaver).
    pub fn render(&mut self, target: &mut FrameBuffer) -> bool {
        if self.band == 0 {
            self.waited = self.waited.saturating_sub(FRAME_MICROS);
        }
        draw_band(self.frame(), self.band, target);
        self.band += 1;
        if self.band < BANDS {
            return false;
        }
        self.band = 0;
        self.frame = u16::try_from((self.frame() + 1) % FRAMES).unwrap_or(0);
        true
    }
}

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

/// Draws frame `frame` of the loop into `target`, every pixel of it: its
/// bands one after the other.
pub fn draw(frame: u32, target: &mut FrameBuffer) {
    for band in 0..BANDS {
        draw_band(frame, band, target);
    }
}

/// Draws band `band` of frame `frame` into `target`, every pixel of its
/// rows and none outside them: the glass, the fire and the liquid, then
/// the sparks and the bubbles over them.
pub fn draw_band(frame: u32, band: u8, target: &mut FrameBuffer) {
    let scene = Scene::at(frame);
    let first = usize::from(band) * BAND_ROWS;
    let rows = i32::try_from(first).unwrap_or(0)..i32::try_from(first + BAND_ROWS).unwrap_or(0);
    let sines = SineTable::new();
    let convection = boil::Convection::new(&scene);
    let thresholds = fire::thresholds();
    let field = fire::Field::new(&scene, rows.start);
    // The wall's dashes run 9 pixels a second outside, 7 inside the
    // other way, in Q8.
    let outer_run = i32::try_from(scene.frame * 1_152 / 10).unwrap_or(0);
    let inner_run = i32::try_from(scene.frame * 896 / 10).unwrap_or(0);
    let terms: [boil::Row; BAND_ROWS] = core::array::from_fn(|row| {
        boil::Row::new(&scene, rows.start + i32::try_from(row).unwrap_or(0))
    });
    let bytes = target.as_mut_bytes();
    for (half, terms) in terms.as_chunks::<8>().0.iter().enumerate() {
        let page = first / 8 + half;
        for x in 0..WIDTH {
            let column = i32::try_from(x).unwrap_or(0);
            let mut byte = 0_u8;
            for (bit, row) in terms.iter().enumerate() {
                let row_index = page * 8 + bit;
                let y = i32::try_from(row_index).unwrap_or(0);
                let distance2 = scene.glass.distance2(column, y);
                let lit = if distance2 > HALO {
                    let dither = scene.fire_dither(x, row_index);
                    field.lit(column, y, dither, thresholds[dither])
                } else if distance2 > WALL {
                    false
                } else if distance2 > OUTER_WALL {
                    (scene.glass.along(column, y) + outer_run).rem_euclid(1_536) < 1_152
                } else if distance2 > INNER_WALL {
                    (scene.glass.along(column, y) - inner_run).rem_euclid(1_792) < 1_331
                } else if distance2 > LIQUID {
                    false
                } else {
                    let value = usize::from(BAYER[row_index & 3][x & 3]);
                    boil::lit(&convection, &sines, *row, x, value)
                };
                if lit {
                    byte |= 1 << bit;
                }
            }
            if let Some(cell) = bytes.get_mut(page * WIDTH + x) {
                *cell = byte;
            }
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
    frame: &'a mut FrameBuffer,
    rows: core::ops::Range<i32>,
}

impl Band<'_> {
    /// Sets pixel `(x, y)` if it is in the band.
    fn set(&mut self, x: i32, y: i32, on: bool) {
        if self.rows.contains(&y) {
            self.frame.set_pixel(x, y, on);
        }
    }

    /// The band's rows.
    fn rows(&self) -> core::ops::Range<i32> {
        self.rows.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{FRAME_MICROS, Screensaver};

    #[test]
    fn a_frame_is_due_every_fifty_milliseconds() {
        let mut saver = Screensaver::new();
        let mut frame = crate::framebuffer::FrameBuffer::new();
        let mut draw = |saver: &mut Screensaver| {
            (1..=super::BANDS).all(|band| saver.render(&mut frame) == (band == super::BANDS))
        };
        assert!(saver.busy(), "the first at once");
        assert!(draw(&mut saver), "a band a call, the last ends the frame");
        assert!(!saver.busy());
        saver.advance(FRAME_MICROS - 1);
        assert!(!saver.busy());
        saver.advance(1);
        assert!(saver.busy());
        saver.advance(10 * FRAME_MICROS);
        assert!(draw(&mut saver));
        assert!(draw(&mut saver));
        assert!(!saver.busy(), "a late frame is dropped, not caught up");
        assert_eq!(saver.frame(), 3);
    }
}
