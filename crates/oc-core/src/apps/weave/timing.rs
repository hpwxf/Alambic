//! When `WEAVE`'s steps start: each step's duration, redistributed over a
//! group of steps that always takes as many clock periods as it has steps
//! (journal/D-058; first written for `MELODY`, journal/D-047, revision of
//! 2026-11-27, continued 2).
//!
//! A step keeps a duration *weight*, drawn once with its rhythm, as it keeps
//! a place for its pitch. At the clock edge that starts a group, a [`Plan`]
//! shares the group's units of [`Grid`] between its steps in proportion to
//! their weights, contrasted by `VARIATION`; the largest remainders method
//! keeps the sum exact, so the group ends on the clock. A step given no unit
//! is absorbed: reached, never played. `FLOW` leans the durations and
//! orders them: long with a few short ones among them, the long ones first,
//! or short with a few long ones, the long ones last. The plan then holds until the next
//! group, and a [`Schedule`] says which of its steps is due as the group's
//! phase grows, between edges predicted from the clock's period, at each
//! edge realigned.

use super::pattern::MAX_STEPS;
use crate::fixed::{ONE, exp2, log2};

/// The longest group, in steps: a whole loop.
#[expect(clippy::cast_possible_truncation, reason = "`MAX_STEPS` is 32")]
pub const MAX_GROUP: u8 = MAX_STEPS as u8;

/// A step's weight halfway between the lightest and the heaviest a draw
/// gives: what `VARIATION 0%` gives every step.
pub const MIDDLE_WEIGHT: u8 = 127;

/// The heaviest weight a draw gives.
const MAX_WEIGHT: u8 = 254;

/// The bound of `FLOW`, either way, in percent.
pub const MAX_FLOW: i8 = 100;

/// How far `FLOW` below 0 bends the weights towards the light end at its
/// bound: an exponent up to `2^FLOW_OCTAVES`, four, as `BIAS` bends the
/// places.
const FLOW_OCTAVES: i64 = 1;

/// The finest duration a step is given, in a clock period: a 48th, which
/// every grid's unit is a whole number of, `1/64`'s three and `1/64T`'s
/// two.
pub const TICKS_PER_PERIOD: u16 = 48;

/// A duration a step is given in the editor, in 48ths of a clock period
/// ([`TICKS_PER_PERIOD`]), whatever the grid; a group of 32 periods needs
/// more than a byte (journal/D-058, revision of 2026-12-05, continued).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ticks(pub u16);

/// How far `VARIATION` parts the weights at 100 %, in octaves either way
/// of the middle: the heaviest step weighs sixteen middle ones, the
/// lightest a sixteenth of one.
const CONTRAST_OCTAVES: i64 = 4;

/// The most a step's share may weigh, in 16.16: twice the heaviest
/// contrast, `2^CONTRAST_OCTAVES`, which the mirror of a `FLOW` above 0
/// never passes either; a duration given in the editor, in units, weighs
/// far less.
const MAX_SHARE: u32 = 1 << 21;

/// The most units a group has: its 32 periods of 48, which no grid's
/// exceeds.
const MAX_UNITS: u32 = MAX_GROUP as u32 * TICKS_PER_PERIOD as u32;

const _: () = assert!(
    (MAX_UNITS as u64) * (MAX_SHARE as u64) <= u32::MAX as u64,
    "a quota fits 32 bits"
);
const _: () = assert!(
    (MAX_STEPS as u64) * (MAX_SHARE as u64) <= u32::MAX as u64,
    "the shares' sum fits 32 bits"
);

/// The quantum of the durations, named for a clock of beats: a period is a
/// quarter note, as a tempo in BPM counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    /// Two clock periods.
    Half,
    /// Two thirds of two periods: three in a group of four.
    HalfTriplet,
    /// One period.
    Quarter,
    /// Two thirds of a period.
    QuarterTriplet,
    /// Half a period.
    Eighth,
    /// A third of a period.
    EighthTriplet,
    /// A quarter of a period.
    Sixteenth,
    /// A sixth of a period.
    SixteenthTriplet,
    /// An eighth of a period.
    ThirtySecond,
    /// A twelfth of a period.
    ThirtySecondTriplet,
    /// A sixteenth of a period.
    SixtyFourth,
    /// A 24th of a period.
    SixtyFourthTriplet,
}

/// [`Grid`]'s names, in the order of [`Grid::ALL`].
pub const GRID_NAMES: [&str; 12] = [
    "1/2", "1/2T", "1/4", "1/4T", "1/8", "1/8T", "1/16", "1/16T", "1/32", "1/32T", "1/64", "1/64T",
];

impl Grid {
    /// Every grid, coarsest first.
    pub const ALL: [Self; 12] = [
        Self::Half,
        Self::HalfTriplet,
        Self::Quarter,
        Self::QuarterTriplet,
        Self::Eighth,
        Self::EighthTriplet,
        Self::Sixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
        Self::ThirtySecondTriplet,
        Self::SixtyFourth,
        Self::SixtyFourthTriplet,
    ];

    /// Its rank in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The grid at `index` in [`Self::ALL`], the last past it.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        if index < Self::ALL.len() {
            Self::ALL[index]
        } else {
            Self::SixtyFourthTriplet
        }
    }

    /// Units in a clock period, as a fraction.
    const fn per_period(self) -> (u32, u32) {
        match self {
            Self::Half => (1, 2),
            Self::HalfTriplet => (3, 4),
            Self::Quarter => (1, 1),
            Self::QuarterTriplet => (3, 2),
            Self::Eighth => (2, 1),
            Self::EighthTriplet => (3, 1),
            Self::Sixteenth => (4, 1),
            Self::SixteenthTriplet => (6, 1),
            Self::ThirtySecond => (8, 1),
            Self::ThirtySecondTriplet => (12, 1),
            Self::SixtyFourth => (16, 1),
            Self::SixtyFourthTriplet => (24, 1),
        }
    }

    /// Its unit in [`Ticks`]: 48 for `1/4`, 8 for `1/16T`, 2 for `1/64T`.
    #[must_use]
    pub const fn ticks(self) -> u16 {
        let (units, per) = self.per_period();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a 48th of a period over the units of a period: whole for every grid, at most 96"
        )]
        let ticks = (TICKS_PER_PERIOD as u32 * per / units) as u16;
        ticks
    }

    /// Its name, the note its unit makes on a clock of beats, as the
    /// editor writes a duration (`3/64T`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        GRID_NAMES[self.index()]
    }

    /// Units in a group of `periods` clock periods, rounded to the nearest,
    /// at least one: the group ends on the clock whatever the grid.
    #[must_use]
    pub fn units(self, periods: u32) -> u32 {
        let (units, per) = self.per_period();
        ((periods * units + per / 2) / per).max(1)
    }
}

/// How a group's durations are shaped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// The contrast of the weights, 0 (every step alike) to 100 %.
    pub variation: u8,
    /// The quantum of the durations.
    pub grid: Grid,
    /// The durations' lean and order, −100 to +100 %: towards + most
    /// steps long with a few short among them, the long ones first;
    /// towards − most short with a few long, the long ones last; at 0 the
    /// variation alone, in the order drawn (journal/D-new-weave).
    pub flow: i8,
}

impl Shape {
    /// Every step alike, on the clock.
    pub const DEFAULT: Self = Self {
        variation: 0,
        grid: Grid::Quarter,
        flow: 0,
    };

    /// What [`Contrast::contrasted`] reads for each weight, computed once
    /// a plan: every division by the settings there, a call of some
    /// hundred cycles each in 64 bits on the module, done once rather than
    /// for every step.
    fn contrast(self) -> Contrast {
        let one = i64::from(ONE);
        let reach = CONTRAST_OCTAVES * i64::from(self.variation.min(100)) * one / 100;
        let down = -i64::from(self.flow.clamp(-MAX_FLOW, 0));
        Contrast {
            reach: i32::try_from(reach).unwrap_or(0),
            mirror: exp2(reach) + exp2(-reach),
            up: i32::from(self.flow.clamp(0, MAX_FLOW)),
            bend: (down > 0).then(|| exp2(FLOW_OCTAVES * down * one / i64::from(MAX_FLOW))),
        }
    }

    /// Puts the shared steps' `lengths` in order, each its way from where
    /// it was drawn towards its place in that order by `FLOW`'s share: the
    /// long ones first above 0, last below. A step in `kept` (a duration of
    /// its own) keeps its place.
    fn ordered(self, lengths: &mut [u16], kept: &[bool]) {
        let flow = self.flow.clamp(-MAX_FLOW, MAX_FLOW);
        if flow == 0 {
            return;
        }
        let mut slots = [0_u8; MAX_STEPS];
        let mut count = 0;
        for (index, _) in kept.iter().enumerate().filter(|&(_, &kept)| !kept) {
            slots[count] = u8::try_from(index).unwrap_or(0);
            count += 1;
        }
        let slots = &slots[..count];
        // Each sort's key, computed once, with the step's place among the
        // shared ones in its low byte, so that ties go by where it was
        // drawn and the key gives it back: a length is at most a group's
        // units (1 536), a key of places at most 100 times twice 31.
        let length = |at: usize| u32::from(lengths[usize::from(slots[at])]);
        let place = |at: usize| u32::try_from(at).unwrap_or(0);
        let mut keys = [0_u32; MAX_STEPS];
        let keys = &mut keys[..count];
        // The shared lengths in the order sought: each one's rank.
        for (at, key) in keys.iter_mut().enumerate() {
            let length = length(at).min(MAX_UNITS);
            let sought = if flow > 0 { MAX_UNITS - length } else { length };
            *key = sought << 8 | place(at);
        }
        insertion_sort(keys);
        let mut rank = [0_u32; MAX_STEPS];
        for (sorted, &key) in keys.iter().enumerate() {
            rank[(key & 0xFF) as usize] = place(sorted);
        }
        // Each one's key, from where it was drawn towards its rank by the
        // flow's share; the lengths placed in the keys' order.
        let share = u32::from(flow.unsigned_abs());
        let whole = u32::from(MAX_FLOW.unsigned_abs());
        for (at, key) in keys.iter_mut().enumerate() {
            *key = ((whole - share) * place(at) + share * rank[at]) << 8 | place(at);
        }
        insertion_sort(keys);
        let mut placed = [0_u16; MAX_STEPS];
        for (place, &key) in keys.iter().enumerate() {
            placed[place] = lengths[usize::from(slots[(key & 0xFF) as usize])];
        }
        for (place, &slot) in slots.iter().enumerate() {
            lengths[usize::from(slot)] = placed[place];
        }
    }
}

/// Sorts `keys`, by insertion: at most `n(n−1)/2` comparisons, fewer the
/// nearer they come in order, in a few instructions where `core`'s sort
/// would bring some 7 KiB of code into the image.
fn insertion_sort(keys: &mut [u32]) {
    for next in 1..keys.len() {
        let key = keys[next];
        let mut at = next;
        while at > 0 && keys[at - 1] > key {
            keys[at] = keys[at - 1];
            at -= 1;
        }
        keys[at] = key;
    }
}

/// A shape's contrast, prepared once a plan ([`Shape::contrast`]).
#[derive(Debug, Clone, Copy)]
struct Contrast {
    /// The heaviest weight's octaves above the middle, in 16.16:
    /// `CONTRAST_OCTAVES` times the variation.
    reach: i32,
    /// The heaviest's share and the lightest's, for a `FLOW` above 0.
    mirror: i64,
    /// A `FLOW` above 0, 0 to 100.
    up: i32,
    /// The power a `FLOW` below 0 bends the weights by, in 16.16.
    bend: Option<i64>,
}

impl Contrast {
    /// `weight` bent towards the light end for a `FLOW` below 0, by
    /// `x^(2^f)` over the weights' range, its ends fixed: more steps light,
    /// so short, against the few heavy ones. In 16.16 over the range, `None`
    /// when not bent.
    fn bent(self, weight: u8) -> Option<i64> {
        let exponent = self.bend?;
        let one = i64::from(ONE);
        let weight = weight.min(MAX_WEIGHT);
        if weight >= MAX_WEIGHT {
            return Some(one);
        }
        // In 32 bits, where the core divides in hardware.
        let normal = i32::from(weight) * ONE / i32::from(MAX_WEIGHT);
        let Some(log) = log2(i64::from(normal)) else {
            // The lightest weight stays the lightest.
            return Some(0);
        };
        Some(exp2(log * exponent / one).clamp(0, one))
    }

    /// `weight`'s share, in 16.16: bent by a `FLOW` below 0, contrasted
    /// round the middle by the variation on a scale of octaves (the middle
    /// weighs one, the heaviest `2^CONTRAST_OCTAVES` at full variation, the
    /// lightest as much less), and for a `FLOW` above 0 drawn towards the
    /// mirror of that contrast, under which most steps weigh nearly the
    /// heaviest and a few light ones fall away. Exponential, so that one
    /// heavy step can take nearly all its group against steps of the middle,
    /// its share tending to the whole as its weight grows (journal/D-058,
    /// revision of 2026-12-05; D-new-weave).
    fn contrasted(self, weight: u8) -> u32 {
        let one = i64::from(ONE);
        // Its octaves from the middle, `reach` times its distance from the
        // middle over the middle's: bent, `x` of the range, that distance
        // is `2x − 1` of the middle's, the range twice the middle; else
        // `weight − 127` over 127, in 32 bits.
        let octaves = if let Some(bent) = self.bent(weight) {
            i64::from(self.reach) * (2 * bent - one) / one
        } else {
            let offset = i32::from(weight.min(MAX_WEIGHT)) - i32::from(MIDDLE_WEIGHT);
            i64::from(self.reach * offset / i32::from(MIDDLE_WEIGHT))
        };
        let share = exp2(octaves).max(0);
        let share = if self.up > 0 {
            // The mirror: the heaviest's share and the lightest's, less
            // the share of the weight as far the other side of the middle.
            let mirror = self.mirror - exp2(-octaves);
            // Its way there in 32 bits, divided in hardware: a share and
            // the mirror are at most `2^CONTRAST_OCTAVES` in 16.16, half
            // `MAX_SHARE`, their difference times 100 within 2^28.
            let bound = i64::from(MAX_SHARE);
            let way = i32::try_from((mirror.max(0) - share).clamp(-bound, bound)).unwrap_or(0);
            let blended = i64::from(way * self.up / i32::from(MAX_FLOW));
            share + blended
        } else {
            share
        };
        u32::try_from(share.max(0)).unwrap_or(u32::MAX)
    }
}

/// A group's durations: its steps, its units and each step's share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// The group's first step in the loop.
    first: u8,
    /// Steps in the group, at least one.
    count: u8,
    /// Units in the group, at least one.
    units: u16,
    /// Each step's units, from the first; the sum is `units`.
    lengths: [u16; MAX_STEPS],
}

impl Plan {
    /// The steps from `first`, one per weight, sharing their periods' units
    /// as `shape` sets them.
    #[must_use]
    pub fn new(first: usize, weights: &[u8], shape: Shape) -> Self {
        Self::with_fixed(first, weights, &[], shape)
    }

    /// The same, the steps with a duration of their own in `fixed` (by
    /// rank in the group, `None` or missing for one shared by weight)
    /// taking it first (journal/D-058, revision of 2026-12-05, continued).
    ///
    /// A fixed duration is rounded to the group's units, one at least but
    /// for a duration of nothing, which absorbs its step. When
    /// they leave room and some step is shared by weight, those steps share
    /// what is left, as [`Self::new`] does; otherwise the fixed steps share
    /// the whole group in proportion to their durations, so that it still
    /// ends on the clock, and the others are absorbed.
    #[must_use]
    pub fn with_fixed(first: usize, weights: &[u8], fixed: &[Option<Ticks>], shape: Shape) -> Self {
        let count = weights.len().clamp(1, MAX_STEPS);
        let periods = u32::try_from(count).unwrap_or(1);
        let units = shape.grid.units(periods);
        let span = u64::from(periods) * u64::from(TICKS_PER_PERIOD);
        let contrast = shape.contrast();
        let mut asked = [0_u32; MAX_STEPS];
        let mut contrasted = [0_u32; MAX_STEPS];
        for index in 0..count {
            match fixed.get(index).copied().flatten() {
                Some(Ticks(0)) => {}
                Some(Ticks(ticks)) => {
                    let quota = (u64::from(ticks) * u64::from(units) + span / 2) / span;
                    asked[index] = u32::try_from(quota.max(1)).unwrap_or(units);
                }
                None => {
                    contrasted[index] =
                        contrast.contrasted(weights.get(index).copied().unwrap_or(0));
                }
            }
        }
        let given: u32 = asked[..count].iter().sum();
        let shared = contrasted[..count].iter().any(|&weight| weight > 0);
        let mut lengths = [0_u16; MAX_STEPS];
        let mut kept = [false; MAX_STEPS];
        for (index, kept) in kept[..count].iter_mut().enumerate() {
            *kept = fixed.get(index).copied().flatten().is_some();
        }
        if given == 0 && !shared {
            // Every step given nothing: the group is silent, each step
            // absorbed, rather than shared alike.
        } else if given == 0 {
            apportion(&contrasted[..count], units, &mut lengths[..count]);
            shape.ordered(&mut lengths[..count], &kept[..count]);
        } else if given < units && shared {
            apportion(&contrasted[..count], units - given, &mut lengths[..count]);
            shape.ordered(&mut lengths[..count], &kept[..count]);
            for (length, &ask) in lengths.iter_mut().zip(&asked[..count]) {
                *length += u16::try_from(ask).unwrap_or(u16::MAX);
            }
        } else {
            apportion(&asked[..count], units, &mut lengths[..count]);
        }
        Self {
            first: u8::try_from(first).unwrap_or(0),
            count: u8::try_from(count).unwrap_or(1),
            units: u16::try_from(units).unwrap_or(u16::MAX),
            lengths,
        }
    }

    /// A group of `lengths.len()` steps from `first`, each its length in
    /// units of the group's `units`: what a derived voice gets
    /// (journal/D-new-weave). The lengths are taken as they are; their sum
    /// is the caller's to keep at `units`.
    #[must_use]
    pub fn with_lengths(first: usize, units: u32, lengths: &[u16]) -> Self {
        let count = lengths.len().clamp(1, MAX_STEPS);
        let mut kept = [0_u16; MAX_STEPS];
        kept[..lengths.len().min(MAX_STEPS)]
            .copy_from_slice(&lengths[..lengths.len().min(MAX_STEPS)]);
        Self {
            first: u8::try_from(first).unwrap_or(0),
            count: u8::try_from(count).unwrap_or(1),
            units: u16::try_from(units.max(1)).unwrap_or(u16::MAX),
            lengths: kept,
        }
    }

    /// The group's first step in the loop.
    #[must_use]
    pub const fn first(&self) -> usize {
        self.first as usize
    }

    /// Units in the group.
    #[must_use]
    pub const fn units(&self) -> u32 {
        self.units as u32
    }

    /// Whether step `index` of the group is due `edges` periods and `since`
    /// microseconds into the group, a clock of `period` microseconds: on
    /// the period's prediction between edges, never past the next edge.
    #[must_use]
    pub fn reached(&self, index: usize, edges: u32, since: u32, period: Option<u32>) -> bool {
        self.reached_at(self.onset(index), edges, since, period)
    }

    /// Whether a slot starting `onset` units into the group is due, as
    /// [`Self::reached`]: for a plan of the same steps and units whose
    /// lengths are not kept, a derived voice's.
    #[must_use]
    pub fn reached_at(&self, onset: u32, edges: u32, since: u32, period: Option<u32>) -> bool {
        // The slot's start and the group's phase in periods times units,
        // compared in microseconds.
        let onset = u64::from(onset) * u64::from(self.count);
        let units = u64::from(self.units);
        match period.filter(|&period| period > 0) {
            Some(period) => {
                let period = u64::from(period);
                let since = u64::from(since).min(period - 1);
                onset * period <= units * (u64::from(edges) * period + since)
            }
            None => onset <= units * u64::from(edges),
        }
    }

    /// Steps in the group.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count as usize
    }

    /// Step `index` of the group's units: 0 for an absorbed step.
    #[must_use]
    pub fn length(&self, index: usize) -> u16 {
        self.lengths.get(index).copied().unwrap_or(0)
    }

    /// Where step `index` of the group starts, in units from its start.
    #[must_use]
    pub fn onset(&self, index: usize) -> u32 {
        self.lengths[..index.min(self.count())]
            .iter()
            .map(|&length| u32::from(length))
            .sum()
    }

    /// How long step `index` of the group lasts with a clock of `period`
    /// microseconds.
    #[must_use]
    pub fn duration_micros(&self, index: usize, period: u32) -> u32 {
        let span = u64::from(self.length(index)) * u64::from(self.count) * u64::from(period);
        u32::try_from(span / u64::from(self.units.max(1))).unwrap_or(u32::MAX)
    }

    /// The next step of the group from `index` that plays, absorbed ones
    /// skipped; `None` past the last.
    #[must_use]
    pub fn next_played(&self, index: usize) -> Option<usize> {
        (index + 1..self.count()).find(|&next| self.length(next) > 0)
    }
}

/// Where each step of a loop of `weights.len()` steps starts, in 16.16
/// clock periods from the loop's start, every group of `group` steps
/// planned as `shape` shares it: what the screen lays its columns out by.
/// The entry past the last step is the loop's end; an absorbed step starts
/// where the next one does.
#[must_use]
pub fn starts(weights: &[u8], group: usize, shape: Shape) -> [u32; MAX_STEPS + 1] {
    starts_with_fixed(weights, &[], group, shape)
}

/// [`starts`], the steps with a duration of their own in `fixed`, by rank
/// in the loop ([`Plan::with_fixed`]).
#[must_use]
pub fn starts_with_fixed(
    weights: &[u8],
    fixed: &[Option<Ticks>],
    group: usize,
    shape: Shape,
) -> [u32; MAX_STEPS + 1] {
    plan_loop(weights, fixed, group, shape, |_| {})
}

/// [`starts_with_fixed`], handing `each` every group's plan in turn: what
/// the screen draws from, so that it plans each group once.
pub fn plan_loop(
    weights: &[u8],
    fixed: &[Option<Ticks>],
    group: usize,
    shape: Shape,
    mut each: impl FnMut(&Plan),
) -> [u32; MAX_STEPS + 1] {
    let length = weights.len().min(MAX_STEPS);
    let one = u64::from(ONE.unsigned_abs());
    let periods = |steps: usize| u64::try_from(steps).unwrap_or(0) * one;
    let mut starts = [0_u32; MAX_STEPS + 1];
    let mut first = 0;
    while first < length {
        let count = group.max(1).min(length - first);
        let fixed = fixed.get(first..).unwrap_or(&[]);
        let plan = Plan::with_fixed(first, &weights[first..first + count], fixed, shape);
        let units = u64::from(plan.units.max(1));
        for index in 0..count {
            let onset = u64::from(plan.onset(index)) * periods(count) / units;
            starts[first + index] = u32::try_from(periods(first) + onset).unwrap_or(u32::MAX);
        }
        each(&plan);
        first += count;
    }
    for end in &mut starts[length..] {
        *end = u32::try_from(periods(length)).unwrap_or(u32::MAX);
    }
    starts
}

/// Shares `total` units between `weights` in proportion, by the largest
/// remainders: each takes the whole part of its quota, the units left go to
/// the largest fractions, the earliest first among equals. Every share is 0
/// to `total` and their sum is `total`; weights that sum to nothing share
/// alike.
fn apportion(weights: &[u32], total: u32, shares: &mut [u16]) {
    let count = weights.len().min(shares.len());
    if count == 0 {
        return;
    }
    // In 32 bits, where the core divides in a few cycles and 64 take a
    // call of some hundred (`__aeabi_uldivmod`): `total` is a group's
    // units, 1 536 at most, and each weight at most `MAX_SHARE`, so that a
    // quota, and the sum of 32, fit.
    let total = total.min(MAX_UNITS);
    let mut capped = [1_u32; MAX_STEPS];
    for (capped, &weight) in capped.iter_mut().zip(&weights[..count]) {
        *capped = weight.min(MAX_SHARE);
    }
    let sum: u32 = capped[..count].iter().sum();
    let (weights, sum) = if sum == 0 {
        // Weights that sum to nothing share alike.
        ([1_u32; MAX_STEPS], u32::try_from(count).unwrap_or(1))
    } else {
        (capped, sum)
    };
    let mut remainders = [0_u32; MAX_STEPS];
    let mut given = 0_u32;
    for ((share, remainder), &weight) in shares
        .iter_mut()
        .zip(&mut remainders)
        .zip(&weights[..count])
    {
        let quota = total * weight;
        let whole = quota / sum;
        *share = u16::try_from(whole).unwrap_or(u16::MAX);
        *remainder = quota - whole * sum;
        given += whole;
    }
    for _ in given..total {
        let mut best = 0;
        for index in 1..count {
            if remainders[index] > remainders[best] {
                best = index;
            }
        }
        shares[best] = shares[best].saturating_add(1);
        // Taken: never twice, as fewer units are left than steps.
        remainders[best] = 0;
    }
}

/// What a clock edge does to the group under way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edge {
    /// It falls within the group.
    Within,
    /// It starts a new group on step `first`, the steps `skipped` of the
    /// last one never started: reached, not played.
    Starts {
        /// The loop's steps the clock left behind.
        skipped: core::ops::Range<usize>,
        /// The new group's first step.
        first: usize,
    },
}

/// Where the clock is in a group, and which of its steps have started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    /// The group under way, `None` while armed.
    plan: Option<Plan>,
    /// The group's edges past its first, which starts it.
    edges: u32,
    /// The group's steps started.
    started: usize,
}

impl Schedule {
    /// Armed: no group under way.
    pub const ARMED: Self = Self {
        plan: None,
        edges: 0,
        started: 0,
    };

    /// The group under way.
    #[must_use]
    pub const fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    /// The group's edges past its first.
    #[must_use]
    pub const fn edges(&self) -> u32 {
        self.edges
    }

    /// Abandons the group under way: the next edge starts one.
    pub const fn arm(&mut self) {
        self.plan = None;
    }

    /// Counts a clock edge: whether it falls within the group under way or
    /// starts the next, which the caller then gives with [`Self::begin`].
    /// A group ends after its last period, its steps not started by then
    /// skipped, the next starting after it; or at once when the loop of
    /// `length` steps has shrunk under its end, the next starting after
    /// the last step started. Past the loop, or while armed, the next group
    /// starts on the first step.
    pub fn edge(&mut self, length: usize) -> Edge {
        let Some(plan) = &self.plan else {
            return Edge::Starts {
                skipped: 0..0,
                first: 0,
            };
        };
        let wrap = |next: usize| if next < length { next } else { 0 };
        let (first, count) = (plan.first(), plan.count());
        if first + count > length {
            return Edge::Starts {
                skipped: 0..0,
                first: wrap(first + self.started),
            };
        }
        let edges = self.edges + 1;
        if edges >= u32::from(plan.count) {
            return Edge::Starts {
                skipped: first + self.started.min(count)..first + count,
                first: wrap(first + count),
            };
        }
        self.edges = edges;
        Edge::Within
    }

    /// Starts `plan`'s group at the edge that counted it.
    pub const fn begin(&mut self, plan: Plan) {
        self.plan = Some(plan);
        self.edges = 0;
        self.started = 0;
    }

    /// The group's next step due `since` microseconds after its last edge,
    /// a clock of `period` microseconds, as its index in the group, now
    /// counted as started; `None` when none is due. Between edges a step
    /// starts on the period's prediction; never past the next edge.
    pub fn due(&mut self, since: u32, period: Option<u32>) -> Option<usize> {
        let plan = self.plan?;
        let index = self.started;
        if index >= plan.count() || !plan.reached(index, self.edges, since, period) {
            return None;
        }
        self.started += 1;
        Some(index)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use proptest::prelude::*;
    use std::{vec, vec::Vec};

    use super::{
        CONTRAST_OCTAVES, Edge, FLOW_OCTAVES, Grid, MAX_FLOW, MAX_STEPS, MAX_WEIGHT, MIDDLE_WEIGHT,
        Plan, Schedule, Shape, Ticks, apportion, starts,
    };
    use crate::fixed::{ONE, exp2, log2};

    fn lengths<const N: usize>(plan: &Plan) -> [u16; N] {
        assert_eq!(plan.count(), N);
        core::array::from_fn(|index| plan.length(index))
    }

    #[test]
    fn no_variation_gives_every_step_its_period() {
        let plan = Plan::new(0, &[200, 3, 90, 254], Shape::DEFAULT);
        assert_eq!(lengths(&plan), [1, 1, 1, 1]);
        assert_eq!(plan.onset(2), 2);
        assert_eq!(plan.duration_micros(1, 125_000), 125_000);
    }

    #[test]
    fn the_largest_remainders_keep_the_sum() {
        let full = |grid| Shape {
            variation: 100,
            grid,
            flow: 0,
        };
        let weights = [200, 40, 120, 90];
        // Weighing 4.92, 0.15, 0.86 and 0.45 middle steps, on 8 units:
        // 6.18, 0.19, 1.08, 0.56.
        let plan = Plan::new(0, &weights, full(Grid::Eighth));
        assert_eq!(lengths(&plan), [6, 0, 1, 1]);
        // 4 units: 3.09, 0.09, 0.54, 0.28: two light steps absorbed.
        let plan = Plan::new(0, &weights, full(Grid::Quarter));
        assert_eq!(lengths(&plan), [3, 0, 1, 0]);
        assert_eq!(plan.next_played(0), Some(2), "past the absorbed step");
        // Three units over four periods: eighth triplets.
        let plan = Plan::new(0, &[MIDDLE_WEIGHT; 4], full(Grid::HalfTriplet));
        assert_eq!(lengths(&plan), [1, 1, 1, 0]);
        assert_eq!(plan.duration_micros(0, 120_000), 160_000);
    }

    #[test]
    fn one_heavy_step_takes_nearly_its_whole_group() {
        let shape = Shape {
            variation: 100,
            grid: Grid::Sixteenth,
            flow: 0,
        };
        // Sixteen units: the heaviest step against three of the middle
        // weighs sixteen to three.
        let plan = Plan::new(
            0,
            &[254, MIDDLE_WEIGHT, MIDDLE_WEIGHT, MIDDLE_WEIGHT],
            shape,
        );
        assert_eq!(lengths(&plan), [13, 1, 1, 1]);
        let half = Shape {
            variation: 50,
            ..shape
        };
        let plan = Plan::new(0, &[254, MIDDLE_WEIGHT, MIDDLE_WEIGHT, MIDDLE_WEIGHT], half);
        // Two octaves: four to three, 9.14 and 2.29 units.
        assert_eq!(lengths(&plan), [9, 3, 2, 2], "two octaves: four to three");
    }

    #[test]
    fn a_fixed_step_takes_its_duration_first() {
        use super::Ticks;
        let shape = Shape {
            grid: Grid::Sixteenth,
            ..Shape::DEFAULT
        };
        let alike = [MIDDLE_WEIGHT; 4];
        // Sixteen units of 12 ticks: three periods and a half for the first
        // step, the half period left shared by three.
        let long = Plan::with_fixed(0, &alike, &[Some(Ticks(168))], shape);
        assert_eq!(lengths(&long), [14, 1, 1, 0]);
        // The smallest: a unit.
        let short = Plan::with_fixed(0, &alike, &[Some(Ticks(1))], shape);
        assert_eq!(lengths(&short), [1, 5, 5, 5]);
        // Fixed durations past the group share it in proportion.
        let over = [Some(Ticks(192)), None, Some(Ticks(96))];
        assert_eq!(
            lengths(&Plan::with_fixed(0, &alike, &over, shape)),
            [11, 0, 5, 0]
        );
        // Every step fixed, short of the group: stretched to it.
        let all = [Some(Ticks(24)); 4];
        assert_eq!(
            lengths(&Plan::with_fixed(0, &alike, &all, shape)),
            [4, 4, 4, 4]
        );
        // Nothing given: the step absorbed, the others share the group.
        let none = [None, Some(Ticks(0))];
        assert_eq!(
            lengths(&Plan::with_fixed(0, &alike, &none, shape)),
            [6, 0, 5, 5]
        );
        let some = [
            Some(Ticks(0)),
            Some(Ticks(24)),
            Some(Ticks(24)),
            Some(Ticks(24)),
        ];
        assert_eq!(
            lengths(&Plan::with_fixed(0, &alike, &some, shape)),
            [0, 6, 5, 5]
        );
        // Every step given nothing: a silent group, not one shared alike.
        let silent = [Some(Ticks(0)); 4];
        assert_eq!(
            lengths(&Plan::with_fixed(0, &alike, &silent, shape)),
            [0, 0, 0, 0]
        );
        assert_eq!(Grid::SixteenthTriplet.ticks(), 8);
        assert_eq!(Grid::Half.ticks(), 96);
        assert_eq!(Grid::ThirtySecond.ticks(), 6);
        assert_eq!(Grid::ThirtySecondTriplet.ticks(), 4);
        assert_eq!(Grid::SixtyFourth.ticks(), 3);
        assert_eq!(Grid::SixtyFourthTriplet.ticks(), 2);
    }

    #[test]
    fn a_grid_names_its_units_in_a_group() {
        assert_eq!(Grid::Half.units(4), 2);
        assert_eq!(Grid::Half.units(3), 2, "rounded: the group stays whole");
        assert_eq!(Grid::Half.units(1), 1, "at least one");
        assert_eq!(Grid::HalfTriplet.units(4), 3);
        // A half-note triplet: three in two half notes, four periods; six
        // in eight, nine in twelve; its unit 4/3 of a period.
        assert_eq!(Grid::HalfTriplet.units(8), 6);
        assert_eq!(Grid::HalfTriplet.units(12), 9);
        assert_eq!(Grid::HalfTriplet.ticks(), 64);
        assert_eq!(Grid::QuarterTriplet.units(4), 6);
        assert_eq!(Grid::EighthTriplet.units(4), 12);
        assert_eq!(Grid::Sixteenth.units(4), 16);
        assert_eq!(Grid::SixteenthTriplet.units(4), 24);
        assert_eq!(Grid::ThirtySecond.units(2), 16);
        assert_eq!(Grid::SixtyFourthTriplet.units(2), 48);
        assert_eq!(
            super::GRID_NAMES,
            [
                "1/2", "1/2T", "1/4", "1/4T", "1/8", "1/8T", "1/16", "1/16T", "1/32", "1/32T",
                "1/64", "1/64T",
            ],
            "named for a clock of beats: a period, a beat, is a quarter note"
        );
        assert_eq!(Grid::ALL.len(), super::GRID_NAMES.len());
        for (index, grid) in Grid::ALL.into_iter().enumerate() {
            assert_eq!(Grid::from_index(index), grid);
        }
    }

    /// A group of four drawn out of order, at full variation on `1/64`:
    /// sixteen units.
    fn flowed(flow: i8) -> [u16; 4] {
        let shape = Shape {
            variation: 100,
            grid: Grid::Sixteenth,
            flow,
        };
        let plan = Plan::new(0, &[170, 10, 250, 90], shape);
        core::array::from_fn(|index| plan.length(index))
    }

    /// How many steps last as long as the mean or longer.
    fn long_ones(lengths: [u16; 4]) -> usize {
        lengths.iter().filter(|&&length| length >= 4).count()
    }

    #[test]
    fn at_flow_0_the_durations_follow_the_weights_in_their_order() {
        assert_eq!(flowed(0), [2, 0, 13, 1]);
    }

    #[test]
    fn flow_up_plays_mostly_long_steps_the_long_ones_first() {
        let lengths = flowed(100);
        assert!(long_ones(lengths) > 2, "mostly long: {lengths:?}");
        assert!(
            lengths.windows(2).all(|pair| pair[0] >= pair[1]),
            "{lengths:?}"
        );
        assert!(
            lengths[3] < lengths[0],
            "a short one among them: {lengths:?}"
        );
    }

    #[test]
    fn flow_down_plays_mostly_short_steps_the_long_ones_last() {
        let lengths = flowed(-100);
        assert!(long_ones(lengths) < 2, "mostly short: {lengths:?}");
        assert!(
            lengths.windows(2).all(|pair| pair[0] <= pair[1]),
            "{lengths:?}"
        );
    }

    #[test]
    fn halfway_the_flow_moves_the_steps_halfway_to_their_order() {
        // The pairs of steps in the order asked, the shorter first or the
        // longer first, near or far.
        let ordered = |lengths: [u16; 4], down: bool| {
            (0..4)
                .flat_map(|a| (a + 1..4).map(move |b| (a, b)))
                .filter(|&(a, b)| {
                    if down {
                        lengths[a] <= lengths[b]
                    } else {
                        lengths[a] >= lengths[b]
                    }
                })
                .count()
        };
        assert!(ordered(flowed(-50), true) > ordered(flowed(0), true));
        assert!(ordered(flowed(50), false) > ordered(flowed(0), false));
    }

    #[test]
    fn a_duration_given_in_the_editor_keeps_its_place_whatever_the_flow() {
        let shape = |flow| Shape {
            variation: 100,
            grid: Grid::Sixteenth,
            flow,
        };
        let fixed = [None, Some(Ticks(48)), None, None];
        for flow in [-100, 0, 100] {
            let plan = Plan::with_fixed(0, &[170, 10, 250, 90], &fixed, shape(flow));
            assert_eq!(plan.length(1), 4, "a period, at {flow}");
        }
    }

    #[test]
    fn without_variation_the_flow_changes_nothing() {
        let still = |flow| {
            Plan::new(
                0,
                &[170, 10, 250, 90],
                Shape {
                    variation: 0,
                    grid: Grid::Sixteenth,
                    flow,
                },
            )
        };
        assert_eq!(still(100), still(0));
        assert_eq!(still(-100), still(0));
    }

    #[test]
    fn the_loop_lays_its_steps_out_group_by_group() {
        let one = 1 << 16;
        let alike = starts(&[0; 6], 4, Shape::DEFAULT);
        assert_eq!(alike[..7], [0, 1, 2, 3, 4, 5, 6].map(|period| period * one));
        let shape = Shape {
            variation: 100,
            grid: Grid::Quarter,
            flow: 0,
        };
        let moved = starts(&[200, 40, 120, 90, 10, 250], 4, shape);
        // [3, 0, 1, 0] then [0, 2] periods.
        assert_eq!(moved[..7], [0, 3, 3, 4, 4, 4, 6].map(|period| period * one));
        assert_eq!(moved[32], 6 * one, "past the loop: its end");
    }

    #[test]
    fn weights_of_nothing_share_alike() {
        let mut shares = [0; 3];
        apportion(&[0, 0, 0], 7, &mut shares);
        assert_eq!(shares, [3, 2, 2]);
    }

    #[test]
    fn the_steps_start_on_the_edges_when_alike() {
        let mut schedule = Schedule::ARMED;
        assert_eq!(
            schedule.edge(8),
            Edge::Starts {
                skipped: 0..0,
                first: 0
            },
            "armed: a group starts"
        );
        schedule.begin(Plan::new(0, &[0; 4], Shape::DEFAULT));
        assert_eq!(schedule.due(0, None), Some(0));
        assert_eq!(
            schedule.due(99_999, Some(100_000)),
            None,
            "not before the edge"
        );
        assert_eq!(schedule.edge(8), Edge::Within);
        assert_eq!(schedule.due(0, Some(100_000)), Some(1));
        assert_eq!(schedule.edge(8), Edge::Within);
        assert_eq!(schedule.edge(8), Edge::Within);
        assert_eq!(
            schedule.due(0, Some(100_000)),
            Some(2),
            "a late step at the edge"
        );
        assert_eq!(schedule.due(0, Some(100_000)), Some(3));
        let mut past = schedule;
        assert_eq!(
            schedule.edge(8),
            Edge::Starts {
                skipped: 4..4,
                first: 4
            },
            "four periods: the next group"
        );
        assert_eq!(
            past.edge(4),
            Edge::Starts {
                skipped: 4..4,
                first: 0
            },
            "past the loop: the first"
        );
    }

    #[test]
    fn a_step_between_edges_starts_on_the_prediction() {
        let shape = Shape {
            variation: 100,
            grid: Grid::Eighth,
            flow: 0,
        };
        // Weighing 1.5, 0.5, 1 and 1 middle steps: [3, 1, 2, 2] in eighths
        // of four periods, starts at 0, 1.5, 2, 3.
        let mut schedule = Schedule::ARMED;
        let _ = schedule.edge(8);
        schedule.begin(Plan::new(0, &[146, 95, 127, 127], shape));
        assert_eq!(schedule.due(0, Some(100_000)), Some(0));
        assert_eq!(schedule.edge(8), Edge::Within);
        assert_eq!(schedule.due(49_000, Some(100_000)), None);
        assert_eq!(
            schedule.due(50_000, Some(100_000)),
            Some(1),
            "half a period on"
        );
        assert_eq!(schedule.due(50_000, Some(100_000)), None);
        assert_eq!(schedule.edge(8), Edge::Within);
        assert_eq!(schedule.due(0, Some(100_000)), Some(2));
    }

    #[test]
    fn a_shrunk_loop_ends_the_group_at_the_next_edge() {
        let mut schedule = Schedule::ARMED;
        let _ = schedule.edge(8);
        schedule.begin(Plan::new(4, &[0; 4], Shape::DEFAULT));
        assert_eq!(schedule.due(0, None), Some(0));
        assert_eq!(schedule.edge(8), Edge::Within);
        assert_eq!(schedule.due(0, None), Some(1));
        assert_eq!(
            schedule.edge(7),
            Edge::Starts {
                skipped: 0..0,
                first: 6
            },
            "the loop now ends inside the group: on from the last started"
        );
        schedule.arm();
        assert!(schedule.plan().is_none());
    }

    /// `weight` bent towards the light end for a `FLOW` below 0, by
    /// `x^(2^(2·f))` over the weights' range, its ends fixed: more steps
    /// light, so short, against the few heavy ones.
    fn bent_as_first_written(shape: Shape, weight: u8) -> i64 {
        let one = i64::from(ONE);
        let top = i64::from(MAX_WEIGHT);
        let weight = i64::from(weight.min(MAX_WEIGHT));
        if shape.flow >= 0 || weight >= top {
            return weight * one;
        }
        let Some(log) = log2(weight * one / top) else {
            // The lightest weight stays the lightest.
            return 0;
        };
        let down = -i64::from(shape.flow.max(-MAX_FLOW));
        let exponent = exp2(FLOW_OCTAVES * down * one / i64::from(MAX_FLOW));
        exp2(log * exponent / one).clamp(0, one) * top
    }

    /// `weight`'s share, in 16.16: bent by a `FLOW` below 0, contrasted
    /// round the middle by the variation on a scale of octaves (the middle
    /// weighs one, the heaviest `2^CONTRAST_OCTAVES` at full variation, the
    /// lightest as much less), and for a `FLOW` above 0 drawn towards the
    /// mirror of that contrast, under which most steps weigh nearly the
    /// heaviest and a few light ones fall away. Exponential, so that one
    /// heavy step can take nearly all its group against steps of the middle,
    /// its share tending to the whole as its weight grows (journal/D-058,
    /// revision of 2026-12-05; D-new-weave).
    #[expect(clippy::similar_names, reason = "kept as first written")]
    fn contrasted_as_first_written(shape: Shape, weight: u8) -> u32 {
        let middle = i64::from(MIDDLE_WEIGHT) * i64::from(ONE);
        let variation = i64::from(shape.variation.min(100));
        let reach = CONTRAST_OCTAVES * variation * i64::from(ONE) / 100;
        let offset = bent_as_first_written(shape, weight) - middle;
        let octaves = reach * offset / (middle).max(1);
        let share = exp2(octaves).max(0);
        let up = i64::from(shape.flow.clamp(0, MAX_FLOW));
        let share = if up > 0 {
            // The mirror: the heaviest's share and the lightest's, less
            // the share of the weight as far the other side of the middle.
            let mirror = exp2(reach) + exp2(-reach) - exp2(-octaves);
            share + (mirror.max(0) - share) * up / i64::from(MAX_FLOW)
        } else {
            share
        };
        u32::try_from(share.max(0)).unwrap_or(u32::MAX)
    }

    #[test]
    fn every_share_is_the_one_computed_step_by_step() {
        // Every weight, variation and flow: some five million shares.
        for variation in 0..=100 {
            for flow in -100..=100 {
                let shape = Shape {
                    variation,
                    grid: Grid::SixtyFourthTriplet,
                    flow,
                };
                let contrast = shape.contrast();
                for weight in 0..=255 {
                    assert_eq!(
                        contrast.contrasted(weight),
                        contrasted_as_first_written(shape, weight),
                        "{weight} at {variation} % and {flow} %"
                    );
                }
            }
        }
    }

    /// `FLOW`'s order counted pair by pair, as it was first written: each
    /// shared length's rank among them, then each key's place among the
    /// keys. What [`Shape::ordered`] must give, faster.
    fn ordered_by_counting(flow: i8, lengths: &mut [u16], kept: &[bool]) {
        let flow = i64::from(flow.clamp(-100, 100));
        if flow == 0 {
            return;
        }
        let slots: Vec<usize> = (0..lengths.len()).filter(|&index| !kept[index]).collect();
        let value = |at: usize| lengths[slots[at]];
        let count = slots.len();
        let keys: Vec<(i64, usize)> = (0..count)
            .map(|at| {
                let mine = value(at);
                let rank = (0..count)
                    .filter(|&other| {
                        let theirs = value(other);
                        let before = if flow > 0 {
                            theirs > mine
                        } else {
                            theirs < mine
                        };
                        before || (theirs == mine && other < at)
                    })
                    .count();
                let (drawn, sorted) = (i64::try_from(at).unwrap(), i64::try_from(rank).unwrap());
                ((100 - flow.abs()) * drawn + flow.abs() * sorted, at)
            })
            .collect();
        let mut placed = vec![0_u16; count];
        for (at, mine) in keys.iter().enumerate() {
            placed[keys.iter().filter(|&other| other < mine).count()] = value(at);
        }
        for (place, &slot) in slots.iter().enumerate() {
            lengths[slot] = placed[place];
        }
    }

    /// [`apportion`] as it was first written, all in 64 bits: what it
    /// must give, faster.
    fn apportion_by_64_bits(weights: &[u32], total: u32, shares: &mut [u16]) {
        let count = weights.len().min(shares.len());
        if count == 0 {
            return;
        }
        let sum: u64 = weights[..count]
            .iter()
            .map(|&weight| u64::from(weight))
            .sum();
        let alike = [1_u32; MAX_STEPS];
        let (weights, sum) = if sum == 0 {
            (&alike[..count], u64::try_from(count).unwrap_or(1))
        } else {
            (&weights[..count], sum)
        };
        let mut remainders = [0_u64; MAX_STEPS];
        let mut given = 0_u32;
        for ((share, remainder), &weight) in shares.iter_mut().zip(&mut remainders).zip(weights) {
            let quota = u64::from(total) * u64::from(weight);
            let whole = u32::try_from(quota / sum).unwrap_or(total);
            *share = u16::try_from(whole).unwrap_or(u16::MAX);
            *remainder = quota % sum;
            given += whole;
        }
        for _ in given..total {
            let mut best = 0;
            for index in 1..count {
                if remainders[index] > remainders[best] {
                    best = index;
                }
            }
            shares[best] = shares[best].saturating_add(1);
            // Taken: never twice, as fewer units are left than steps.
            remainders[best] = 0;
        }
    }

    proptest! {
        #[test]
        fn every_group_ends_on_the_clock(
            weights in proptest::collection::vec(0_u8..=254, 1..=32),
            variation in 0_u8..=100,
            grid in 0..Grid::ALL.len(),
            flow in -100_i8..=100,
        ) {
            let grid = Grid::from_index(grid);
            let plan = Plan::new(0, &weights, Shape { variation, grid, flow });
            let periods = u32::try_from(weights.len()).unwrap();
            let total: u32 = (0..plan.count()).map(|index| u32::from(plan.length(index))).sum();
            prop_assert_eq!(total, grid.units(periods));
            prop_assert_eq!(plan.onset(plan.count()), total);
        }

        #[test]
        fn the_shares_are_those_of_64_bits(
            weights in proptest::collection::vec(
                prop_oneof![0_u32..=300, 0_u32..=super::MAX_SHARE],
                1..=32,
            ),
            total in 1_u32..=1_536,
        ) {
            let mut shares = vec![0_u16; weights.len()];
            let mut wide = shares.clone();
            apportion(&weights, total, &mut shares);
            apportion_by_64_bits(&weights, total, &mut wide);
            prop_assert_eq!(shares, wide);
        }

        #[test]
        fn no_share_weighs_more_than_its_bound(
            weight in 0_u8..=255,
            variation in 0_u8..=100,
            flow in -100_i8..=100,
        ) {
            let shape = Shape { variation, grid: Grid::SixtyFourthTriplet, flow };
            prop_assert!(shape.contrast().contrasted(weight) <= super::MAX_SHARE / 2 + 4_096);
        }


        #[test]
        fn the_flows_order_is_the_one_counted_pair_by_pair(
            steps in proptest::collection::vec((0_u16..=60, proptest::bool::weighted(0.2)), 1..=32),
            flow in -100_i8..=100,
        ) {
            let kept: Vec<bool> = steps.iter().map(|&(_, kept)| kept).collect();
            let mut sorted: Vec<u16> = steps.iter().map(|&(length, _)| length).collect();
            let mut counted = sorted.clone();
            Shape { variation: 100, grid: Grid::SixtyFourthTriplet, flow }.ordered(&mut sorted, &kept);
            ordered_by_counting(flow, &mut counted, &kept);
            prop_assert_eq!(sorted, counted);
        }

        #[test]
        fn a_heavier_step_never_lasts_less(
            weights in proptest::collection::vec(0_u8..=254, 2..=32),
            variation in 0_u8..=100,
            grid in 0..Grid::ALL.len(),
        ) {
            // At FLOW 0, which leaves the steps in their order.
            let plan = Plan::new(0, &weights, Shape { variation, grid: Grid::from_index(grid), flow: 0 });
            for a in 0..weights.len() {
                for b in 0..weights.len() {
                    if weights[a] > weights[b] {
                        prop_assert!(plan.length(a) + 1 >= plan.length(b), "{a} {b}");
                    }
                }
            }
        }
    }
}
