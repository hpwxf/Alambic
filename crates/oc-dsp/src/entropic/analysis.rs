//! What a lane plays, measured for `ENTROPIC`'s screen (journal/D-061):
//! its spectrum through a bank of band-pass filters half an octave apart,
//! and the distribution of its levels in a histogram.
//!
//! The applet runs a lane of its own, a copy of the one shown, at
//! [`PREVIEW_RATE_HZ`] whatever the backend's rate, a few dozen samples a
//! tick, and feeds them here: the same algorithm as the voice's, so the
//! picture is the sound's, and the same on every backend, so a screen is
//! the same in the simulator and on the module. Band filters a fixed table
//! of the image (`approx::tan` is `const`); each band's power is smoothed
//! over a few of its periods, so the low bands settle slower than the high
//! ones, as an analyser's do.
//!
//! The bands are constant-Q: a white noise rises three decibels an octave
//! across them, a pink one lies flat.

use crate::approx::{log2, tan};

/// The rate the applet's own lane runs at, in hertz.
pub const PREVIEW_RATE_HZ: u32 = 48_000;

/// Bands of the spectrum, half an octave apart.
pub const BANDS: usize = 20;

/// The centre of the lowest band, in hertz; the highest is nine octaves
/// and a half above, about 18 kHz.
pub const LOWEST_BAND_HZ: u16 = 25;

/// The damping of each band, `1 / Q` for a bandwidth of half an octave:
/// `2^(1/4) - 2^(-1/4)`.
const BAND_DAMPING: f32 = 0.348_311_8;

/// The shortest smoothing of a band's power, in samples.
const SHORTEST_SMOOTHING: f32 = 512.0;

/// Periods of its centre a band's power is smoothed over, at least.
const SMOOTHING_PERIODS: f32 = 8.0;

/// What a histogram loses of its counts at each [`Analysis::settle`], in
/// 256ths, rounded up so that a small count still dies out: once a tick,
/// 2 % (0.980 kept), about a tenth of a second of memory.
const HISTOGRAM_LOSS: u32 = 5;

/// What a sample adds to its bin: counts in sixteenths, so that the
/// rounding up of the loss weighs only on a bin of fewer than about three
/// samples. A bin fed every sample of a 32-sample tick settles near
/// 26 000, below `u16::MAX`.
const HISTOGRAM_UNIT: u16 = 16;

/// Decibels per octave of power: `10 log10(2)`.
const DB_PER_OCTAVE: f32 = 3.010_3;

/// One band's filter: its solution's products, as the lanes' filter's,
/// and how fast its power follows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    a: [f32; 3],
    smoothing: f32,
}

/// The bank, a table of the image.
const BANK: [Band; BANDS] = bank();

/// Computes [`BANK`] at compile time.
const fn bank() -> [Band; BANDS] {
    #[expect(clippy::cast_precision_loss, reason = "48 000: exact")]
    let rate = PREVIEW_RATE_HZ as f32;
    let mut bands = [Band {
        a: [0.0; 3],
        smoothing: 0.0,
    }; BANDS];
    let mut centre = LOWEST_BAND_HZ as f32;
    let mut index = 0;
    while index < BANDS {
        let g = tan(core::f32::consts::PI * centre / rate);
        let a1 = 1.0 / (1.0 + g * (g + BAND_DAMPING));
        let periods = SMOOTHING_PERIODS * rate / centre;
        let samples = if periods > SHORTEST_SMOOTHING {
            periods
        } else {
            SHORTEST_SMOOTHING
        };
        bands[index] = Band {
            a: [a1, g * a1, g * g * a1],
            smoothing: 1.0 / samples,
        };
        centre *= core::f32::consts::SQRT_2;
        index += 1;
    }
    bands
}

/// The centre of band `index`, in hertz.
#[must_use]
pub fn band_hz(index: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "below twenty")]
    let half_octaves = index as f32;
    f32::from(LOWEST_BAND_HZ) * crate::approx::exp2_outlined(half_octaves * 0.5)
}

/// The spectrum and the histogram of what it was fed, `BINS` bins of
/// levels from minus to plus full scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Analysis<const BINS: usize> {
    /// Each band's integrators.
    states: [[f32; 2]; BANDS],
    /// Each band's power, smoothed.
    power: [f32; BANDS],
    /// How often each level came, in sixteenths, decaying: integers, half
    /// the room of `f32` counts.
    bins: [u16; BINS],
}

impl<const BINS: usize> Analysis<BINS> {
    /// Nothing heard.
    pub const NEW: Self = Self {
        states: [[0.0; 2]; BANDS],
        power: [0.0; BANDS],
        bins: [0; BINS],
    };

    /// Feeds one sample, about `-1..=1`.
    pub fn feed(&mut self, sample: f32) {
        for ((state, power), band) in self.states.iter_mut().zip(&mut self.power).zip(&BANK) {
            let [a1, a2, a3] = band.a;
            let [ic1, ic2] = *state;
            let v3 = sample - ic2;
            let level = a1 * ic1 + a2 * v3;
            let low = ic2 + a2 * ic1 + a3 * v3;
            *state = [2.0 * level - ic1, 2.0 * low - ic2];
            let out = BAND_DAMPING * level;
            *power += band.smoothing * (out * out - *power);
        }
        #[expect(clippy::cast_precision_loss, reason = "a few dozen")]
        let bins = BINS as f32;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "saturating: below the bottom is the first bin"
        )]
        let bin = ((sample * 0.5 + 0.5) * bins) as usize;
        if let Some(count) = self.bins.get_mut(bin.min(BINS.saturating_sub(1))) {
            *count = count.saturating_add(HISTOGRAM_UNIT);
        }
    }

    /// Lets the histogram forget a little: once a tick.
    pub fn settle(&mut self) {
        for count in &mut self.bins {
            let loss = (u32::from(*count) * HISTOGRAM_LOSS).div_ceil(256);
            *count = count.saturating_sub(u16::try_from(loss).unwrap_or(u16::MAX));
        }
    }

    /// Forgets everything: another lane is shown.
    pub fn clear(&mut self) {
        *self = Self::NEW;
    }

    /// The power of band `index` against a full-scale sine's half, in
    /// decibels; very low for silence.
    #[must_use]
    pub fn level_db(&self, index: usize) -> f32 {
        self.power
            .get(index)
            .map_or(-200.0, |&power| DB_PER_OCTAVE * log2(power))
    }

    /// How often each level came, from minus full scale up.
    #[must_use]
    pub const fn bins(&self) -> &[u16; BINS] {
        &self.bins
    }
}
