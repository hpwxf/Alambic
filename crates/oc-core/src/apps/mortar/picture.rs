//! The hit `MORTAR` plays, drawn as it will sound
//! (journal/D-new-mortar-applet): a copy of the voice, struck on the
//! applet's own settings, rendered at [`RATE_HZ`] a slice each tick into
//! each column's lowest and highest level. The applet never sees the voice
//! a backend plays (journal/D-044); the same voice on the same parameters
//! draws what it does, sweep, click and saturation included, the same on
//! every backend and in the reference screens.
//!
//! The window is the first half of `DECAY`: the level falls by 30 dB over
//! it, the sweep shows where the decay is short. The drawing is scaled to
//! its own peak, so that `LEVEL` and the accent leave it as it is.
//!
//! A drawing under way is finished before settings that moved meanwhile
//! are taken: under an input that never rests (an LFO, a CV's noise), each
//! drawing still completes, and the next follows where it went. The
//! samples are rendered by the voice itself ([`MortarVoice::extremes`]), at
//! `oc-dsp`'s speed (journal/D-038).

use super::dsp::{Coefficients, Hit, Mortar, MortarVoice};
use crate::framebuffer::FrameBuffer;
use crate::gfx::{self, Ink};

/// The rate the copy runs at: enough to draw a kick's cycles, a quarter of
/// the audio rate's cost.
pub const RATE_HZ: u32 = 12_000;

/// Columns drawn, one pixel each.
pub const COLUMNS: usize = 120;

/// [`COLUMNS`] in pixels, as the screen counts them.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "a hundred and twenty"
)]
pub const WIDTH: i32 = COLUMNS as i32;

/// [`COLUMNS`] as the samples' arithmetic counts them.
#[expect(clippy::cast_possible_truncation, reason = "a hundred and twenty")]
const COLUMNS_U32: u32 = COLUMNS as u32;

/// The drawing's height in pixels, its middle at zero.
pub const HEIGHT: i32 = 23;

/// The most samples one update renders: the longest `DECAY` is drawn in
/// about a tenth of a second.
const SAMPLES_PER_TICK: u32 = 256;

/// A level as a column keeps it: a fraction of the peak, in hundred and
/// twenty-sevenths.
const SCALE: f32 = 127.0;

/// The hit drawn: the settings that shape it, struck once, accented, at a
/// level of a volt. What else the applet publishes (its level, the hit
/// under way) leaves the drawing alone.
const fn key(played: &Mortar) -> Mortar {
    Mortar {
        amplitude: 1_000,
        hit: Hit {
            strike: 1,
            accented: true,
        },
        ..*played
    }
}

/// The hit drawn, and how far it is.
#[derive(Debug, Clone)]
pub struct Picture {
    /// The settings drawn.
    drawn: Mortar,
    /// The copy of the voice, on [`Self::drawn`].
    voice: MortarVoice,
    /// Samples a column stands for.
    per_column: u32,
    /// Columns complete, then the samples of the one under way, and its
    /// extremes so far.
    done: usize,
    in_column: u32,
    low: f32,
    high: f32,
    /// Each column's lowest and highest level.
    columns: [[i8; 2]; COLUMNS],
}

impl Picture {
    /// Nothing drawn yet, not complete: the first update starts, the
    /// settings drawn being [`Mortar::OFF`], which no key equals (its level
    /// is none).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            drawn: Mortar::OFF,
            voice: MortarVoice::new(),
            per_column: 1,
            done: 0,
            in_column: 0,
            low: 0.0,
            high: 0.0,
            columns: [[0; 2]; COLUMNS],
        }
    }

    /// Follows `played`: once the drawing under way is complete, draws it
    /// again from the start if a setting that shapes the hit moved; renders
    /// the next slice.
    pub fn follow(&mut self, played: &Mortar) {
        let key = key(played);
        // Nothing drawn yet (`Mortar::OFF`, which no key equals) starts at
        // once.
        let free = self.complete() || self.drawn == Mortar::OFF;
        if free && key != self.drawn {
            self.start(key);
        }
        self.render(SAMPLES_PER_TICK);
    }

    /// Starts drawing `key`: a fresh voice struck once, the columns
    /// emptied.
    fn start(&mut self, key: Mortar) {
        self.drawn = key;
        self.voice = MortarVoice::new();
        self.voice.apply(&Coefficients::new(&key, RATE_HZ));
        self.per_column = Self::samples_per_column(key.decay_ms);
        self.done = 0;
        self.in_column = 0;
        self.low = 0.0;
        self.high = 0.0;
        self.columns = [[0; 2]; COLUMNS];
    }

    /// Samples a column stands for under `decay_ms`: the window's half of
    /// `DECAY`, at least one.
    const fn samples_per_column(decay_ms: u16) -> u32 {
        let window = decay_ms as u32 * RATE_HZ / 2_000;
        let per_column = window / COLUMNS_U32;
        if per_column == 0 { 1 } else { per_column }
    }

    /// Renders up to `samples` samples, a column's worth at most at a
    /// time, closing the columns they fill.
    fn render(&mut self, samples: u32) {
        let mut left = samples;
        while left > 0 && self.done < COLUMNS {
            let taken = (self.per_column - self.in_column).min(left);
            let (low, high) = self.voice.extremes(taken);
            self.low = self.low.min(low);
            self.high = self.high.max(high);
            self.in_column += taken;
            left -= taken;
            if self.in_column >= self.per_column {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a level within one either way, scaled within `i8`"
                )]
                let column = [(self.low * SCALE) as i8, (self.high * SCALE) as i8];
                self.columns[self.done] = column;
                self.done += 1;
                self.in_column = 0;
                self.low = 0.0;
                self.high = 0.0;
            }
        }
    }

    /// Whether every column is drawn.
    #[must_use]
    pub const fn complete(&self) -> bool {
        self.done >= COLUMNS
    }

    /// The columns drawn so far, each its lowest and highest level in
    /// hundred and twenty-sevenths of the peak.
    #[must_use]
    pub fn columns(&self) -> &[[i8; 2]] {
        &self.columns[..self.done.min(COLUMNS)]
    }

    /// How long the window lasts, in microseconds.
    #[must_use]
    pub const fn window_micros(&self) -> u32 {
        self.per_column * COLUMNS_U32 * (1_000_000 / RATE_HZ)
    }

    /// Draws the columns so far from `left`, `top`, scaled to their peak,
    /// and the playhead `since_micros` after the strike, solid when the hit
    /// is `accented`, left out once past the window.
    pub fn draw(
        &self,
        frame: &mut FrameBuffer,
        left: i32,
        top: i32,
        playhead: Option<(u32, bool)>,
    ) {
        let columns = self.columns();
        let peak = columns
            .iter()
            .map(|&[low, high]| i32::from(low).abs().max(i32::from(high).abs()))
            .max()
            .unwrap_or(0)
            .max(1);
        let half = (HEIGHT - 1) / 2;
        let middle = top + half;
        // Rounded on the magnitude: a level and its opposite land as far
        // either side of the middle.
        let row = |level: i8| {
            let level = i32::from(level);
            middle - level.signum() * ((level.abs() * half + peak / 2) / peak)
        };
        gfx::dotted_hline(frame, left, middle, WIDTH, 4, Ink::Lit);
        for (x, &[low, high]) in (left..).zip(columns) {
            let (upper, lower) = (row(high), row(low));
            gfx::vline(frame, x, upper, lower - upper + 1, Ink::Lit);
        }
        if let Some((since, accented)) = playhead {
            let window = u64::from(self.window_micros()).max(1);
            let column = u64::from(since) * COLUMNS as u64 / window;
            if let Ok(column) = i32::try_from(column)
                && column < WIDTH
            {
                if accented {
                    gfx::vline(frame, left + column, top, HEIGHT, Ink::Invert);
                } else {
                    gfx::dotted_vline(frame, left + column, top, HEIGHT, 2, Ink::Invert);
                }
            }
        }
    }
}

impl Default for Picture {
    fn default() -> Self {
        Self::new()
    }
}
