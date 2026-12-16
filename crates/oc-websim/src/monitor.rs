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

/// The longest span drawn from the samples kept one by one, from a rising
/// edge: the page's longest for a tone. Chosen by time, not by how many
/// samples fit, so that a span keeps its trigger at any audio rate.
pub const SCOPE_SHORT_MILLIS: u32 = 100;

/// The longest span a scope shows, in milliseconds: long enough for a slow
/// LFO or a long envelope.
pub const SCOPE_MAX_MILLIS: u32 = 10_000;

/// The trace's buckets a second: one per millisecond.
const TRACE_BUCKETS_PER_SECOND: u32 = 1_000;

/// The buckets the trace keeps: the longest span, and a little more.
const TRACE_BUCKETS: usize = 10_240;

/// The span a scope shows until the page sets another: 10 ms, a few
/// periods of a tone.
const DEFAULT_SPAN_MILLIS: u32 = 10;

/// The lowest and the highest level over some samples, in `i16` millivolts,
/// and which came first: the page draws one line through them in their
/// order, thin on a slope, where a band from the lowest to the highest
/// would be as thick as the slope is steep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Extent {
    low: i16,
    high: i16,
    /// The lowest level came before the highest.
    low_first: bool,
}

impl Extent {
    /// What silence leaves, before any sample.
    const SILENT: Self = Self::level(0);
    /// Nothing seen yet: any level widens it.
    const EMPTY: Self = Self {
        low: i16::MAX,
        high: i16::MIN,
        low_first: true,
    };

    /// This extent followed by `later`'s; an extreme both reach is kept
    /// at its first time.
    const fn then(self, later: Self) -> Self {
        let low_later = later.low < self.low;
        let high_later = later.high > self.high;
        Self {
            low: if low_later { later.low } else { self.low },
            high: if high_later { later.high } else { self.high },
            low_first: match (low_later, high_later) {
                (false, true) => true,
                (true, false) => false,
                (false, false) => self.low_first,
                (true, true) => later.low_first,
            },
        }
    }

    const fn level(level: i16) -> Self {
        Self {
            low: level,
            high: level,
            low_first: true,
        }
    }

    /// The two extremes in the order they came.
    const fn in_order(self) -> [i16; 2] {
        if self.low_first {
            [self.low, self.high]
        } else {
            [self.high, self.low]
        }
    }
}

/// The last samples of every output, for the page's scopes, and the span
/// each scope shows.
///
/// Two records: the last samples one by one, for a span up to
/// [`SCOPE_SHORT_MILLIS`] (a tone), and a trace of each millisecond's lowest
/// and highest level, for a longer one (an LFO, an envelope).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    rate_hz: u32,
    /// A ring of the last samples of each output, clamped to `i16`
    /// millivolts: twice [`SCOPE_SHORT_MILLIS`] at the scope's rate, which
    /// the trigger needs to search back a span.
    ring: Box<[[i16; CV_CHANNELS]]>,
    /// Where the next sample goes.
    next: usize,
    /// A ring of the last [`TRACE_BUCKETS`] buckets of each output.
    trace: Box<[[Extent; CV_CHANNELS]]>,
    /// Where the next bucket goes: [`Self::closed`] modulo [`TRACE_BUCKETS`].
    trace_next: usize,
    /// Buckets closed since the start.
    closed: u64,
    /// The bucket being filled.
    open: [Extent; CV_CHANNELS],
    /// Counts towards the bucket's end: [`TRACE_BUCKETS_PER_SECOND`] a
    /// sample, a bucket each `rate_hz`, so that a bucket is a millisecond at
    /// any rate, with no drift.
    owed: u32,
    /// The span each output's scope shows, in milliseconds.
    spans: [u32; CV_CHANNELS],
}

impl Scope {
    /// A scope that has seen silence, at `rate_hz` samples a second (taken
    /// as at least 1 kHz, so that a bucket closes every millisecond),
    /// showing 10 ms of each output.
    #[must_use]
    pub fn new(rate_hz: u32) -> Self {
        let rate_hz = rate_hz.max(TRACE_BUCKETS_PER_SECOND);
        let kept = rate_hz.div_ceil(TRACE_BUCKETS_PER_SECOND) * SCOPE_SHORT_MILLIS * 2;
        Self {
            rate_hz,
            ring: vec![[0; CV_CHANNELS]; kept as usize].into_boxed_slice(),
            next: 0,
            trace: vec![[Extent::SILENT; CV_CHANNELS]; TRACE_BUCKETS].into_boxed_slice(),
            trace_next: 0,
            closed: 0,
            open: [Extent::EMPTY; CV_CHANNELS],
            owed: 0,
            spans: [DEFAULT_SPAN_MILLIS; CV_CHANNELS],
        }
    }

    /// Shows the last `millis` milliseconds of output `output` (at least
    /// 1, at most [`SCOPE_MAX_MILLIS`]); an output outside `0..4` is
    /// ignored.
    pub fn set_span(&mut self, output: usize, millis: u32) {
        if let Some(span) = self.spans.get_mut(output) {
            *span = millis.clamp(1, SCOPE_MAX_MILLIS);
        }
    }

    /// The span output `output`'s scope shows, in milliseconds.
    #[must_use]
    pub fn span(&self, output: usize) -> Option<u32> {
        self.spans.get(output).copied()
    }

    /// Keeps one sample of every output.
    pub fn push(&mut self, levels: [MilliVolts; CV_CHANNELS]) {
        let levels = levels.map(|level| {
            i16::try_from(level).unwrap_or(if level < 0 { i16::MIN } else { i16::MAX })
        });
        self.ring[self.next] = levels;
        self.next = (self.next + 1) % self.ring.len();
        for (open, level) in self.open.iter_mut().zip(levels) {
            *open = open.then(Extent::level(level));
        }
        self.owed += TRACE_BUCKETS_PER_SECOND;
        if self.owed >= self.rate_hz {
            self.owed -= self.rate_hz;
            self.trace[self.trace_next] = self.open;
            self.trace_next = (self.trace_next + 1) % TRACE_BUCKETS;
            self.closed += 1;
            self.open = [Extent::EMPTY; CV_CHANNELS];
        }
    }

    /// The sample `back` samples before the last one of output `output`.
    fn sample(&self, output: usize, back: usize) -> i16 {
        let len = self.ring.len();
        let at = (self.next + len - 1 - back % len) % len;
        self.ring[at][output]
    }

    /// Output `output`'s bucket number `number` since the start; silence
    /// for one before the start or not closed yet.
    fn bucket(&self, output: usize, number: u64) -> Extent {
        if number >= self.closed || self.closed - number > TRACE_BUCKETS as u64 {
            return Extent::SILENT;
        }
        let at = usize::try_from(number % TRACE_BUCKETS as u64)
            .expect("an index below TRACE_BUCKETS fits a usize");
        self.trace[at][output]
    }

    /// Fills `out` with each output's [`SCOPE_COLUMNS`] columns, over its
    /// span: the lowest and the highest level of each, in the order they
    /// came.
    ///
    /// A span up to [`SCOPE_SHORT_MILLIS`] starts on a rising crossing of
    /// the output's middle level when one is found within a span before it,
    /// so that a steady tone stands still on screen. A longer one rolls, its
    /// newest millisecond on the right: a slow shape is followed as it
    /// comes, not a span late.
    ///
    /// `out` holds `4 × 2 × SCOPE_COLUMNS` values; an output it has no room
    /// for is left out.
    pub fn snapshot(&self, out: &mut [i16]) {
        let (outputs, _) = out.as_chunks_mut::<{ 2 * SCOPE_COLUMNS }>();
        for (output, columns) in outputs.iter_mut().take(CV_CHANNELS).enumerate() {
            let columns = columns.as_chunks_mut::<2>().0;
            let millis = self.spans[output];
            let extents = if millis <= SCOPE_SHORT_MILLIS {
                // At most 100 ms of samples: within half the ring.
                let window = (millis * self.rate_hz.div_ceil(TRACE_BUCKETS_PER_SECOND)) as usize;
                self.recent(output, window.clamp(SCOPE_COLUMNS, self.ring.len() / 2))
            } else {
                self.rolling(output, u64::from(millis))
            };
            for (pair, extent) in columns.iter_mut().zip(extents) {
                *pair = extent.in_order();
            }
        }
    }

    /// The columns of output `output` over `window` samples kept one by one,
    /// from a rising crossing when there is one.
    fn recent(&self, output: usize, window: usize) -> [Extent; SCOPE_COLUMNS] {
        let end = self.stable_end(output, window);
        core::array::from_fn(|column| {
            let first = column * window / SCOPE_COLUMNS;
            let last = ((column + 1) * window / SCOPE_COLUMNS).max(first + 1);
            // Oldest first: the window ends `end` samples back.
            (first..last).fold(Extent::EMPTY, |extent, index| {
                extent.then(Extent::level(self.sample(output, end + window - 1 - index)))
            })
        })
    }

    /// The columns of output `output` over its last `buckets` buckets.
    ///
    /// A column's edges are fixed buckets, not counted back from the
    /// newest, so that a column keeps its extent while the trace moves:
    /// counted back, its edges would shift each millisecond and the
    /// trace shimmer.
    fn rolling(&self, output: usize, buckets: u64) -> [Extent; SCOPE_COLUMNS] {
        let columns = SCOPE_COLUMNS as u64;
        // Column `n` covers buckets `edge(n)..edge(n + 1)`; the last one
        // shown is the last whose end is closed.
        let edge = |n: u64| n * buckets / columns;
        let shown = (columns * (self.closed + 1) - 1) / buckets;
        core::array::from_fn(|column| {
            let column = column as u64;
            // Columns before the first one read silence.
            let Some(n) = (shown + column).checked_sub(columns) else {
                return Extent::SILENT;
            };
            // A column narrower than a bucket shows the one it falls in,
            // never one still open.
            let first = edge(n).min(self.closed.saturating_sub(1));
            let last = edge(n + 1).max(first + 1);
            (first..last).fold(Extent::EMPTY, |extent, number| {
                extent.then(self.bucket(output, number))
            })
        })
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

#[cfg(test)]
mod tests {
    use super::{Monitor, Route, SCOPE_COLUMNS, SCOPE_MAX_MILLIS, SCOPE_SHORT_MILLIS, Scope};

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
        // 10 ms at 40 kHz: 400 samples, four periods.
        let mut scope = Scope::new(40_000);
        scope.set_span(0, 10);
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
            scope.snapshot(&mut out);
            views.push(out[..2 * SCOPE_COLUMNS].to_vec());
        }
        assert_eq!(views[0], views[1], "the trace must not move with time");
        assert_eq!(views[0][0], 1_000, "it starts on the rising edge");
    }

    #[test]
    fn a_tone_stands_still_at_any_rate() {
        for rate in [44_100, 96_000, 192_000] {
            let mut scope = Scope::new(rate);
            scope.set_span(0, SCOPE_SHORT_MILLIS);
            // A 10 ms period: ten of them in the span.
            let period = usize::try_from(rate / 100).unwrap();
            let mut views = Vec::new();
            for shift in [0, 37] {
                for sample in 0..3 * period * 10 + shift {
                    let level = if sample % period < period / 2 {
                        1_000
                    } else {
                        -1_000
                    };
                    scope.push([level, 0, 0, 0]);
                }
                let mut out = vec![0; 4 * 2 * SCOPE_COLUMNS];
                scope.snapshot(&mut out);
                views.push(out[..2 * SCOPE_COLUMNS].to_vec());
            }
            assert_eq!(views[0], views[1], "at {rate} Hz the trace moves");
            assert_eq!(
                views[0][0], 1_000,
                "at {rate} Hz it starts on the rising edge"
            );
        }
    }

    #[test]
    fn a_bucket_is_a_millisecond_at_any_rate() {
        for rate in [1, 8_000, 44_100, 48_000, 96_000] {
            let mut scope = Scope::new(rate);
            for _ in 0..rate.max(1_000) {
                scope.push([0; 4]);
            }
            assert_eq!(scope.closed, 1_000, "at {rate} Hz");
        }
    }

    #[test]
    fn a_silent_output_reads_zero() {
        let mut scope = Scope::new(48_000);
        scope.set_span(1, 5_000);
        let mut out = vec![1; 4 * 2 * SCOPE_COLUMNS];
        scope.snapshot(&mut out);
        assert!(out.iter().all(|&level| level == 0));
    }

    /// Output `output`'s columns in `out`, as (low, high) pairs.
    fn columns(out: &[i16], output: usize) -> Vec<(i16, i16)> {
        out[output * 2 * SCOPE_COLUMNS..(output + 1) * 2 * SCOPE_COLUMNS]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[low, high]| (low, high))
            .collect()
    }

    #[test]
    fn a_slow_lfo_fills_a_long_span() {
        let rate = 48_000;
        let mut scope = Scope::new(rate);
        // A of a 1 Hz square over 2 s, B held at 500 mV over 10 ms.
        scope.set_span(0, 2_000);
        scope.set_span(1, 10);
        for sample in 0..3 * rate {
            let level = if sample % rate < rate / 2 {
                2_000
            } else {
                -2_000
            };
            scope.push([level, 500, 0, 0]);
        }
        let mut out = vec![0; 4 * 2 * SCOPE_COLUMNS];
        scope.snapshot(&mut out);
        let a = columns(&out, 0);
        // Two periods over 128 columns: 32 columns a half period, but the
        // columns on a step see both levels.
        let high = a.iter().filter(|&&pair| pair == (2_000, 2_000)).count();
        let low = a.iter().filter(|&&pair| pair == (-2_000, -2_000)).count();
        assert!((60..=64).contains(&high), "{high} columns high: {a:?}");
        assert!((60..=64).contains(&low), "{low} columns low: {a:?}");
        assert_eq!(
            a[SCOPE_COLUMNS - 1],
            (-2_000, -2_000),
            "the newest half second is low"
        );
        let b = columns(&out, 1);
        assert!(
            b.iter().all(|&pair| pair == (500, 500)),
            "B keeps its own span: {b:?}"
        );
    }

    #[test]
    fn a_long_span_rolls_from_silence() {
        let rate = 48_000;
        let mut scope = Scope::new(rate);
        scope.set_span(2, 1_000);
        // 300 ms of silence, then 100 ms at 1 V: the span reaches before
        // the start, which reads silence too.
        for sample in 0..rate * 4 / 10 {
            let level = if sample < rate * 3 / 10 { 0 } else { 1_000 };
            scope.push([0, 0, level, 0]);
        }
        let mut out = vec![0; 4 * 2 * SCOPE_COLUMNS];
        scope.snapshot(&mut out);
        let c = columns(&out, 2);
        assert_eq!(c[0], (0, 0), "{c:?}");
        assert_eq!(
            c[SCOPE_COLUMNS - 1],
            (1_000, 1_000),
            "the newest on the right: {c:?}"
        );
        let raised = c.iter().filter(|&&(_, high)| high == 1_000).count();
        assert!(
            (12..=14).contains(&raised),
            "100 ms of 1 s: {raised} columns: {c:?}"
        );
    }

    #[test]
    fn a_rolling_column_keeps_its_extent() {
        let rate = 48_000;
        let mut scope = Scope::new(rate);
        scope.set_span(0, 10_000);
        let mut out = vec![0; 4 * 2 * SCOPE_COLUMNS];
        let mut previous: Option<Vec<(i16, i16)>> = None;
        // A level that changes every 3 ms: a column of 78 ms sees several.
        for millisecond in 0..12_000_u32 {
            for _ in 0..rate / 1_000 {
                let level = i32::try_from(millisecond / 3 % 7).unwrap() * 100;
                scope.push([level, 0, 0, 0]);
            }
            scope.snapshot(&mut out);
            let now = columns(&out, 0);
            if let Some(before) = &previous {
                // Either the same columns, or the same moved by one.
                assert!(
                    now == *before || now[..SCOPE_COLUMNS - 1] == before[1..],
                    "at {millisecond} ms the trace shimmered"
                );
            }
            previous = Some(now);
        }
    }

    #[test]
    fn a_column_gives_its_extremes_in_their_order() {
        let rate = 48_000;
        let mut scope = Scope::new(rate);
        // A falls, B rises, within a column of 2 s / 128 (15.6 ms), so that
        // the page draws one line through them rather than a band.
        scope.set_span(0, 2_000);
        scope.set_span(1, 2_000);
        for sample in 0..rate {
            let falling = if sample < rate - 300 { 1_000 } else { -1_000 };
            scope.push([falling, -falling, 0, 0]);
        }
        let mut out = vec![0; 4 * 2 * SCOPE_COLUMNS];
        scope.snapshot(&mut out);
        let a = columns(&out, 0);
        let b = columns(&out, 1);
        let edge = (0..SCOPE_COLUMNS)
            .find(|&column| a[column].0 != a[column].1)
            .expect("one column holds the edge");
        assert_eq!(a[edge], (1_000, -1_000), "high, then low: {a:?}");
        assert_eq!(b[edge], (-1_000, 1_000), "low, then high: {b:?}");
        // The same on a short span, from the samples kept one by one.
        let mut scope = Scope::new(rate);
        scope.set_span(0, 10);
        for sample in 0..1_000 {
            scope.push([if sample < 998 { 1_000 } else { -1_000 }, 0, 0, 0]);
        }
        scope.snapshot(&mut out);
        let a = columns(&out, 0);
        assert_eq!(a[SCOPE_COLUMNS - 1], (1_000, -1_000), "{a:?}");
    }

    #[test]
    fn a_span_stays_within_its_bounds() {
        let mut scope = Scope::new(48_000);
        scope.set_span(0, 0);
        scope.set_span(1, u32::MAX);
        scope.set_span(4, 100);
        assert_eq!(scope.span(0), Some(1));
        assert_eq!(scope.span(1), Some(SCOPE_MAX_MILLIS));
        assert_eq!(scope.span(2), Some(10));
        assert_eq!(scope.span(4), None);
        // The longest span at the highest rate a page asks for: silent until
        // its first bucket closes, a millisecond in.
        let mut scope = Scope::new(192_000);
        scope.set_span(3, SCOPE_MAX_MILLIS);
        scope.push([0, 0, 0, 1_000]);
        let mut out = vec![1; 4 * 2 * SCOPE_COLUMNS];
        scope.snapshot(&mut out);
        assert!(out[3 * 2 * SCOPE_COLUMNS..].iter().all(|&level| level == 0));
    }
}
