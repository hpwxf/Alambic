//! How the four outputs reach two speakers, and what the page's scopes show
//! of them (journal/D-064).
//!
//! A CV output may carry a constant level (a pitch, a held voltage) that
//! would push the speakers and click on every change: each output goes
//! through a high-pass filter before the mix. The mix sends each output to
//! the left, the right, both or neither channel, applies a common gain and
//! clips softly, so that four loud outputs on one channel do not crack.

use oc_core::platform::{CV_CHANNELS, MilliVolts};

/// The level that plays at full scale before the gain: 5 V, the swing of an
/// audio-rate output.
const FULL_SCALE_MILLIVOLTS: f32 = 5_000.0;

/// The high-pass filter's corner: low enough to keep a bass, high enough
/// to settle within a fraction of a second after a step.
const BLOCK_HERTZ: f32 = 5.0;

/// Where an output plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Not heard.
    Off,
    /// The left channel.
    Left,
    /// The right channel.
    Right,
    /// Both channels, 3 dB down so that it sounds as loud as on one.
    Both,
}

impl Route {
    /// Every route, in the order of [`Self::from_index`].
    pub const ALL: [Self; 4] = [Self::Off, Self::Left, Self::Right, Self::Both];

    /// The route at `index` in [`Self::ALL`], the page's numbering.
    #[must_use]
    pub fn from_index(index: u32) -> Option<Self> {
        Self::ALL.get(usize::try_from(index).ok()?).copied()
    }

    /// The share of the output on the left and on the right channel.
    const fn shares(self) -> [f32; 2] {
        match self {
            Self::Off => [0.0, 0.0],
            Self::Left => [1.0, 0.0],
            Self::Right => [0.0, 1.0],
            Self::Both => [core::f32::consts::FRAC_1_SQRT_2; 2],
        }
    }
}

/// A one-pole, one-zero high-pass filter: what removes an output's constant
/// part.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DcBlocker {
    input: f32,
    output: f32,
}

impl DcBlocker {
    const fn new() -> Self {
        Self {
            input: 0.0,
            output: 0.0,
        }
    }

    fn filter(&mut self, input: f32, pole: f32) -> f32 {
        self.output = input - self.input + pole * self.output;
        self.input = input;
        self.output
    }
}

/// The mix of the outputs into two channels.
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    routes: [Route; CV_CHANNELS],
    gain: f32,
    pole: f32,
    blockers: [DcBlocker; CV_CHANNELS],
}

impl Monitor {
    /// A monitor at `rate_hz`: `A` on the left, `B` on the right, the
    /// others off, at half scale.
    #[must_use]
    pub fn new(rate_hz: u32) -> Self {
        Self {
            routes: [Route::Left, Route::Right, Route::Off, Route::Off],
            gain: 0.5,
            pole: pole(rate_hz),
            blockers: [DcBlocker::new(); CV_CHANNELS],
        }
    }

    /// Sends output `index` to `route`; an index outside `0..4` is ignored.
    pub fn set_route(&mut self, index: usize, route: Route) {
        if let Some(slot) = self.routes.get_mut(index) {
            *slot = route;
        }
    }

    /// The route of output `index`.
    #[must_use]
    pub fn route(&self, index: usize) -> Option<Route> {
        self.routes.get(index).copied()
    }

    /// Sets the gain, 1 for full scale at 5 V; negative values are taken
    /// as 0.
    pub const fn set_gain(&mut self, gain: f32) {
        self.gain = gain.max(0.0);
    }

    /// The two channels' samples for one sample of the outputs.
    pub fn mix(&mut self, levels: [MilliVolts; CV_CHANNELS]) -> [f32; 2] {
        let mut channels = [0.0_f32; 2];
        for ((level, blocker), route) in levels.iter().zip(&mut self.blockers).zip(self.routes) {
            #[expect(
                clippy::cast_precision_loss,
                reason = "an output's level, a few volts in millivolts, is exact in f32"
            )]
            let unit = *level as f32 / FULL_SCALE_MILLIVOLTS;
            // Filtered even when off, so that turning it on does not click.
            let sound = blocker.filter(unit, self.pole);
            for (channel, share) in channels.iter_mut().zip(route.shares()) {
                *channel += sound * share;
            }
        }
        channels.map(|channel| (channel * self.gain).tanh())
    }
}

/// The filter's pole at `rate_hz`.
#[expect(clippy::cast_precision_loss, reason = "an audio rate is exact in f32")]
fn pole(rate_hz: u32) -> f32 {
    (-core::f32::consts::TAU * BLOCK_HERTZ / rate_hz.max(1) as f32).exp()
}

/// The columns of a scope: each one the lowest and the highest level of the
/// samples it covers.
pub const SCOPE_COLUMNS: usize = 128;

/// The most samples a scope can show: a few periods of a low note at 48 kHz.
pub const SCOPE_SAMPLES: usize = 8_192;

/// The last samples of every output, for the page's scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// A ring of the last [`SCOPE_SAMPLES`] samples of each output, clamped
    /// to `i16` millivolts.
    ring: Box<[[i16; CV_CHANNELS]]>,
    /// Where the next sample goes.
    next: usize,
}

impl Scope {
    /// A scope that has seen silence.
    #[must_use]
    pub fn new() -> Self {
        Self {
            ring: vec![[0; CV_CHANNELS]; SCOPE_SAMPLES].into_boxed_slice(),
            next: 0,
        }
    }

    /// Keeps one sample of every output.
    pub fn push(&mut self, levels: [MilliVolts; CV_CHANNELS]) {
        self.ring[self.next] = levels.map(|level| {
            i16::try_from(level).unwrap_or(if level < 0 { i16::MIN } else { i16::MAX })
        });
        self.next = (self.next + 1) % SCOPE_SAMPLES;
    }

    /// The sample `back` samples before the last one of output `output`.
    fn sample(&self, output: usize, back: usize) -> i16 {
        let at = (self.next + SCOPE_SAMPLES - 1 - back % SCOPE_SAMPLES) % SCOPE_SAMPLES;
        self.ring[at][output]
    }

    /// Fills `out` with each output's [`SCOPE_COLUMNS`] columns, a low and a
    /// high level each, over the last `window` samples (at least one column's
    /// worth, at most half the ring).
    ///
    /// The window starts on a rising crossing of the output's middle level
    /// when one is found within a window before it, so that a steady tone
    /// stands still on screen.
    ///
    /// # Panics
    ///
    /// If `out` holds fewer than `4 × 2 × SCOPE_COLUMNS` values.
    pub fn snapshot(&self, window: usize, out: &mut [i16]) {
        let window = window.clamp(SCOPE_COLUMNS, SCOPE_SAMPLES / 2);
        for output in 0..CV_CHANNELS {
            let end = self.stable_end(output, window);
            let columns = &mut out[output * 2 * SCOPE_COLUMNS..(output + 1) * 2 * SCOPE_COLUMNS];
            for (column, pair) in columns.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let first = column * window / SCOPE_COLUMNS;
                let last = ((column + 1) * window / SCOPE_COLUMNS).max(first + 1);
                let (mut low, mut high) = (i16::MAX, i16::MIN);
                for index in first..last {
                    // Oldest first: the window ends `end` samples back.
                    let level = self.sample(output, end + window - 1 - index);
                    low = low.min(level);
                    high = high.max(level);
                }
                pair[0] = low;
                pair[1] = high;
            }
        }
    }

    /// How many samples back the window of `output` ends: the latest rising
    /// crossing of its middle level that leaves a full window after it,
    /// `0` when there is none.
    fn stable_end(&self, output: usize, window: usize) -> usize {
        let span = 2 * window;
        let (mut low, mut high) = (i16::MAX, i16::MIN);
        for back in 0..span {
            let level = self.sample(output, back);
            low = low.min(level);
            high = high.max(level);
        }
        if i32::from(high) - i32::from(low) < 20 {
            return 0;
        }
        let middle = i32::from(low).midpoint(i32::from(high));
        // The window's first sample sits `start` samples back; it is the
        // crossing when the sample before it is below the middle.
        for start in window - 1..span - 1 {
            let at = i32::from(self.sample(output, start));
            let before = i32::from(self.sample(output, start + 1));
            if before < middle && at >= middle {
                return start + 1 - window;
            }
        }
        0
    }
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Monitor, Route, SCOPE_COLUMNS, Scope};

    #[test]
    fn a_constant_level_fades_out_of_the_mix() {
        let mut monitor = Monitor::new(48_000);
        let first = monitor.mix([3_000, 0, 0, 0]);
        assert!(first[0] > 0.2, "a step is heard: {first:?}");
        assert!(first[1].abs() < 1e-6, "A plays on the left only");
        let mut last = first;
        for _ in 0..48_000 {
            last = monitor.mix([3_000, 0, 0, 0]);
        }
        assert!(last[0].abs() < 1e-3, "a held level is silent: {last:?}");
    }

    #[test]
    fn routes_and_gain_place_the_outputs() {
        let mut monitor = Monitor::new(48_000);
        monitor.set_route(0, Route::Off);
        monitor.set_route(2, Route::Both);
        monitor.set_gain(1.0);
        let [left, right] = monitor.mix([5_000, 0, 1_000, 0]);
        let both = (0.2 * core::f32::consts::FRAC_1_SQRT_2).tanh();
        assert!((left - both).abs() < 1e-4, "{left}");
        assert!((right - both).abs() < 1e-4, "{right}");
        assert_eq!(monitor.route(1), Some(Route::Right));
        assert_eq!(Route::from_index(3), Some(Route::Both));
        assert_eq!(Route::from_index(4), None);
    }

    #[test]
    fn the_mix_never_exceeds_full_scale() {
        let mut monitor = Monitor::new(48_000);
        monitor.set_gain(10.0);
        for route in 0..4 {
            monitor.set_route(route, Route::Left);
        }
        let [left, _] = monitor.mix([8_000; 4]);
        assert!(left <= 1.0 && left > 0.99, "{left}");
    }

    #[test]
    fn a_square_stands_still_in_the_scope() {
        let mut scope = Scope::new();
        let period = 100;
        let mut views = Vec::new();
        for shift in [0, 37] {
            for sample in 0..1_000 + shift {
                let level = if sample % period < period / 2 {
                    1_000
                } else {
                    -1_000
                };
                scope.push([level, 0, 0, 0]);
            }
            let mut out = vec![0; 4 * 2 * SCOPE_COLUMNS];
            scope.snapshot(400, &mut out);
            views.push(out[..2 * SCOPE_COLUMNS].to_vec());
        }
        assert_eq!(views[0], views[1], "the trace must not move with time");
        assert_eq!(views[0][0], 1_000, "it starts on the rising edge");
    }

    #[test]
    fn a_silent_output_reads_zero() {
        let scope = Scope::new();
        let mut out = vec![1; 4 * 2 * SCOPE_COLUMNS];
        scope.snapshot(1_000, &mut out);
        assert!(out.iter().all(|&level| level == 0));
    }
}
