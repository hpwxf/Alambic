//! The picture under `ENTROPIC`'s settings (journal/D-061): the noise as it
//! sounds, its spectrum on the left, the distribution of its
//! levels on the right.
//!
//! The spectrum is a bar per band, half an octave apart from 25 Hz to
//! 18 kHz, its height in decibels against a fixed reference, so that the
//! level, the colour and the filter all show: a white noise rises to the
//! right, a pink one lies flat, a band-pass stands as a hill, a resonance as
//! a peak, a cluster or a ring as a few spikes. The distribution is a
//! histogram on its side, the levels from minus full scale at the bottom to
//! plus full scale at the top, each bar the share of the time spent there
//! against the most frequent: flat for a white noise, two bars at the ends
//! for a square, one in the middle for the grit, a bell for a filtered
//! noise.

use super::dsp::Analysis;
use super::dsp::analysis::BANDS;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::{self, Ink};

/// The picture's top: under the title and three rows of settings, half a
/// row apart from them.
pub const TOP: i32 = 4 * ROW_HEIGHT + ROW_HEIGHT / 2;

/// Bins of the histogram: one a row of pixels of the picture.
// Twenty-eight: even, so that 0 V falls between the two middle bins.
#[allow(clippy::cast_sign_loss)]
pub const BINS: usize = (HEIGHT_I32 - TOP) as usize;

/// The left of the spectrum's first bar.
const SPECTRUM_LEFT: i32 = 1;

/// A bar's width, and the pixels from one bar to the next.
const BAR_WIDTH: i32 = 3;
const BAR_PITCH: i32 = 4;

/// The tallest bar, a pixel under the settings.
const BAR_HEIGHT: i32 = HEIGHT_I32 - TOP - 1;

/// The level of a full bar, in decibels: a band holding a full-scale sine's
/// half of its power reads about -3, a white noise's highest band about -11.
const TOP_DB: f32 = -6.0;

/// Decibels a pixel of a bar: 40.5 dB over the 27 pixels of a bar.
const DB_PER_PIXEL: f32 = 1.5;

/// The histogram's axis, right of the spectrum.
// Twenty bars of four pixels, then a gap.
#[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
const AXIS: i32 = SPECTRUM_LEFT + BANDS as i32 * BAR_PITCH + 3;

/// The longest bar of the histogram, right of its axis.
const BIN_LENGTH: i32 = WIDTH_I32 - AXIS - 1;

/// The spectrum and the distribution of a lane, as measured.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    analysis: &'a Analysis<BINS>,
}

impl<'a> View<'a> {
    /// The picture of what `analysis` measured.
    #[must_use]
    pub const fn new(analysis: &'a Analysis<BINS>) -> Self {
        Self { analysis }
    }

    /// The height of each band's bar, in pixels, from 1 (silence: the bars
    /// then draw the axis) to [`BAR_HEIGHT`].
    #[must_use]
    pub fn heights(&self) -> [i32; BANDS] {
        core::array::from_fn(|band| {
            let above = (self.analysis.level_db(band) - TOP_DB) / DB_PER_PIXEL;
            #[allow(clippy::cast_possible_truncation)]
            // Saturating, and held right after.
            let pixels = BAR_HEIGHT + above as i32;
            pixels.clamp(1, BAR_HEIGHT)
        })
    }

    /// The length of each bin's bar, in pixels, from the lowest level up:
    /// the most frequent at full length, a bin that came at all at least a
    /// pixel.
    #[must_use]
    pub fn lengths(&self) -> [i32; BINS] {
        let bins = self.analysis.bins();
        let most = bins.iter().copied().fold(0.0, f32::max);
        core::array::from_fn(|bin| {
            let share = if most > 0.0 { bins[bin] / most } else { 0.0 };
            #[allow(clippy::cast_precision_loss)]
            // Some forty pixels.
            let length = share * BIN_LENGTH as f32 + 0.5;
            #[allow(clippy::cast_possible_truncation)]
            // From zero to the longest.
            let length = length as i32;
            if bins[bin] > most / 1_000.0 && most > 0.0 {
                length.max(1)
            } else {
                0
            }
        })
    }

    /// Draws the spectrum's bars and the histogram on its axis.
    pub fn draw(&self, frame: &mut FrameBuffer) {
        let bottom = HEIGHT_I32 - 1;
        for (index, height) in (0..).zip(self.heights()) {
            let left = SPECTRUM_LEFT + index * BAR_PITCH;
            gfx::fill_rect(
                frame,
                left,
                bottom - height + 1,
                BAR_WIDTH,
                height,
                Ink::Lit,
            );
        }
        gfx::vline(frame, AXIS - 1, TOP, HEIGHT_I32 - TOP, Ink::Lit);
        for (row, length) in (0..).zip(self.lengths()) {
            // The highest level at the top.
            let y = bottom - row;
            gfx::hline(frame, AXIS, y, length, Ink::Lit);
        }
    }
}
