//! The voices after the first (journal/D-new-weave): each reads the first
//! voice's group in its own way, by one rule for all, [`Modify`], and a
//! factor of its own, so that its steps start at other times than the
//! first voice's within the group, and every group realigns on the clock.
//!
//! A derived voice gets as many slots as the group has steps, their lengths
//! summing to the group's units, a slot of 0 absorbed; each slot plays by
//! the ranks of one of the group's steps, its source. Nothing here is drawn:
//! the same group, rule and factor always give the same voice.

use super::DERIVED;
use super::pattern::{Beat, MAX_STEPS};
use super::timing::{Plan, Shape, Ticks};

/// The highest factor.
pub const MAX_FACTOR: u8 = 15;

/// The heaviest weight a draw gives, which [`Modify::Invert`] reverses
/// round.
const HEAVIEST: i32 = 254;

/// How the voices after the first read the first voice's group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modify {
    /// Each slot takes the step `factor` steps before it, round the group:
    /// its length and its ranks, read as the voice reads them
    /// ([`voice_rank`]).
    Shift,
    /// The first voice's lengths, a step joined to the slot before it when
    /// the factor's bit for it is set: fewer, longer notes.
    Merge,
    /// The weights moved towards their reverse by the factor, then shared
    /// as the first voice's: the long steps become short.
    Invert,
    /// The weights shared with a variation the factor sets, from even to
    /// the widest.
    Contrast,
    /// The first voice's lengths, playing in its rests, every one at 0,
    /// fewer as the factor rises.
    Fill,
}

/// The rules' names, in the order of their indices.
pub const MODIFY_NAMES: [&str; 5] = ["SHIFT", "MERGE", "INVERT", "CONTRAST", "FILL"];

impl Modify {
    /// Every rule, in the order of its index.
    pub const ALL: [Self; 5] = [
        Self::Shift,
        Self::Merge,
        Self::Invert,
        Self::Contrast,
        Self::Fill,
    ];

    /// Its index in [`MODIFY_NAMES`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The rule at `index`, the last past them.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        if index < Self::ALL.len() {
            Self::ALL[index]
        } else {
            Self::Fill
        }
    }
}

/// What the first voice's group holds, as a derived voice reads it.
#[derive(Debug, Clone, Copy)]
pub struct Group<'a> {
    /// The first voice's plan of the group.
    pub plan: &'a Plan,
    /// The group's steps' weights, from its first.
    pub weights: &'a [u8],
    /// The group's steps' own durations, from its first.
    pub fixed: &'a [Option<Ticks>],
    /// How the first voice shares the group.
    pub shape: Shape,
}

/// A derived voice's group: its plan, and how its slots find their
/// sources. Kept small: every applet instance is as large as the largest
/// (journal/D-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Derived {
    /// The slots' lengths, in the group's units.
    pub plan: Plan,
    /// How many steps the slots are moved by, round the group: each slot
    /// plays by the ranks of the step this many before it.
    shift: u8,
    /// The factor it plays in the first voice's rests by, read as the
    /// group starts; `None` when it does not fill.
    pub fill: Option<u8>,
}

impl Derived {
    /// The step of the group, from its first, whose ranks slot `index`
    /// plays by.
    #[must_use]
    pub fn source(&self, index: usize) -> usize {
        let count = self.plan.count();
        (index % count + count - usize::from(self.shift) % count) % count
    }
}

/// How each derived voice reads a drawn rank, `(multiplier, offset)`: an
/// affine map of the 254 drawn ranks onto themselves, each multiplier odd
/// and not 127, so prime to 254, and far from the others, so that the ranks
/// under a threshold fall on other steps in each voice.
const RANK_MAPS: [(u16, u16); DERIVED] = [(97, 37), (151, 113), (211, 181)];

/// The rank derived voice `voice` (0 for the second voice) reads for a
/// step whose rank, of play or of accent, is `rank` (journal/D-new-weave):
/// every drawn rank, 1 to 254, once, so that as many steps play at any
/// `DENSITY` and raising it only adds steps, but on other steps than the
/// first voice's and than the other voices'. 0 and 255, which the editor
/// sets (and a drawn play rank of 0, the step that plays first), stay, so
/// that a step made to play, silenced, accented or made plain is so in
/// every voice.
#[must_use]
pub fn voice_rank(voice: usize, rank: u8) -> u8 {
    if rank == 0 || rank == u8::MAX {
        return rank;
    }
    let (multiplier, offset) = RANK_MAPS[voice % DERIVED];
    let read = ((u16::from(rank) - 1) * multiplier + offset) % 254 + 1;
    u8::try_from(read).unwrap_or(rank)
}

/// `beat` as derived voice `voice` reads it: its play and accent ranks
/// through [`voice_rank`], its durations as they are.
#[must_use]
pub fn voice_beat(voice: usize, beat: Beat) -> Beat {
    Beat {
        play: voice_rank(voice, beat.play),
        accent: voice_rank(voice, beat.accent),
        ..beat
    }
}

/// The voice `modify` and `factor` derive from `group`.
#[must_use]
pub fn derive(modify: Modify, factor: u8, group: &Group<'_>) -> Derived {
    let base = group.plan;
    let count = base.count();
    let factor = factor.min(MAX_FACTOR);
    let lengths: [u16; MAX_STEPS] = core::array::from_fn(|index| base.length(index));
    let in_place = |plan| Derived {
        plan,
        shift: 0,
        fill: None,
    };
    match modify {
        Modify::Shift => {
            let mut derived = Derived {
                plan: *base,
                shift: factor,
                fill: None,
            };
            let mut shifted = [0_u16; MAX_STEPS];
            for (index, length) in shifted.iter_mut().enumerate().take(count) {
                *length = lengths[derived.source(index)];
            }
            derived.plan = Plan::with_lengths(base.first(), base.units(), &shifted[..count]);
            derived
        }
        Modify::Merge => {
            let mut merged = lengths;
            let mut kept = 0;
            for index in 1..count {
                if factor & (1 << ((index - 1) % 4)) == 0 {
                    kept = index;
                } else {
                    merged[kept] += merged[index];
                    merged[index] = 0;
                }
            }
            in_place(Plan::with_lengths(
                base.first(),
                base.units(),
                &merged[..count],
            ))
        }
        Modify::Invert => {
            let weights: [u8; MAX_STEPS] = core::array::from_fn(|index| {
                let weight = i32::from(group.weights.get(index).copied().unwrap_or(0));
                let moved = weight + (HEAVIEST - 2 * weight) * i32::from(factor) / 15;
                u8::try_from(moved.clamp(0, HEAVIEST)).unwrap_or(0)
            });
            in_place(Plan::with_fixed(
                base.first(),
                &weights[..count],
                group.fixed,
                group.shape,
            ))
        }
        Modify::Contrast => {
            let shape = Shape {
                variation: u8::try_from((u32::from(factor) * 100 + 7) / 15).unwrap_or(100),
                ..group.shape
            };
            in_place(Plan::with_fixed(
                base.first(),
                &group.weights[..count.min(group.weights.len())],
                group.fixed,
                shape,
            ))
        }
        Modify::Fill => Derived {
            plan: *base,
            shift: 0,
            fill: Some(factor),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Group, MAX_FACTOR, Modify, derive, voice_rank};
    use crate::apps::weave::timing::{Grid, Plan, Shape};

    /// A group of four steps whose lengths, in sixteenths of a period, are
    /// 4, 8, 4, 0: a quarter, a half, a quarter of the group, and a step
    /// absorbed.
    fn group() -> (Plan, [u8; 4]) {
        let plan = Plan::with_lengths(0, 16, &[4, 8, 4, 0]);
        (plan, [127, 254, 127, 0])
    }

    fn lengths(plan: &Plan) -> [u16; 4] {
        core::array::from_fn(|index| plan.length(index))
    }

    #[test]
    fn each_voice_reads_the_drawn_ranks_its_own_way() {
        use crate::apps::weave::pattern::{PLAYING, SILENT};
        for voice in 0..3 {
            // What the editor set stays, in every voice.
            assert_eq!(voice_rank(voice, PLAYING), PLAYING);
            assert_eq!(voice_rank(voice, SILENT), SILENT);
            // Every drawn rank once: as many steps play at any density.
            let mut seen = [false; 256];
            for rank in 1..=254_u8 {
                let read = voice_rank(voice, rank);
                assert!((1..=254).contains(&read), "{read}");
                assert!(!seen[usize::from(read)], "{read} twice");
                seen[usize::from(read)] = true;
            }
        }
        // At half the ranks, each voice rests on other steps than the first
        // and than the others: about half of the steps differ.
        let half = |rank: u8| rank < 127;
        let apart =
            |read: &dyn Fn(u8) -> u8| (1..=254_u8).filter(|&r| half(r) != half(read(r))).count();
        for voice in 0..3 {
            let count = apart(&|rank| voice_rank(voice, rank));
            assert!((80..=175).contains(&count), "voice {voice}: {count}");
            let next = (voice + 1) % 3;
            let between = (1..=254_u8)
                .filter(|&r| half(voice_rank(voice, r)) != half(voice_rank(next, r)))
                .count();
            assert!(
                (80..=175).contains(&between),
                "voices {voice}, {next}: {between}"
            );
        }
    }

    fn derived(modify: Modify, factor: u8) -> super::Derived {
        let (plan, weights) = group();
        let shape = Shape {
            variation: 100,
            grid: Grid::SixtyFourth,
            skew: 0,
        };
        derive(
            modify,
            factor,
            &Group {
                plan: &plan,
                weights: &weights,
                fixed: &[],
                shape,
            },
        )
    }

    #[test]
    fn shift_moves_the_lengths_and_their_ranks_round_the_group() {
        let voice = derived(Modify::Shift, 2);
        assert_eq!(lengths(&voice.plan), [4, 0, 4, 8]);
        assert_eq!(voice.source(1), 3, "the absorbed step's ranks");
        assert_eq!(
            voice.plan.onset(3),
            8,
            "a start within the first voice's half"
        );
        assert_eq!(lengths(&derived(Modify::Shift, 0).plan), [4, 8, 4, 0]);
    }

    #[test]
    fn merge_joins_a_step_to_the_one_before_by_its_bit() {
        // Bit 1: step 3 into step 2.
        assert_eq!(lengths(&derived(Modify::Merge, 0b010).plan), [4, 12, 0, 0]);
        // Bits 0 and 1: steps 2 and 3 into step 1.
        assert_eq!(lengths(&derived(Modify::Merge, 0b011).plan), [16, 0, 0, 0]);
        assert_eq!(lengths(&derived(Modify::Merge, 0).plan), [4, 8, 4, 0]);
    }

    #[test]
    fn invert_makes_the_long_steps_short() {
        let inverted = lengths(&derived(Modify::Invert, MAX_FACTOR).plan);
        assert!(inverted[1] < inverted[0], "{inverted:?}");
        assert!(
            inverted[3] > inverted[0],
            "the lightest the longest: {inverted:?}"
        );
    }

    #[test]
    fn contrast_at_zero_makes_every_step_even() {
        assert_eq!(lengths(&derived(Modify::Contrast, 0).plan), [4, 4, 4, 4]);
        // A start at the group's half, within the first voice's second step.
        assert_eq!(derived(Modify::Contrast, 0).plan.onset(2), 8);
    }

    #[test]
    fn fill_keeps_the_lengths_and_plays_the_rests() {
        let voice = derived(Modify::Fill, 7);
        assert_eq!(voice.fill, Some(7));
        assert_eq!(lengths(&voice.plan), [4, 8, 4, 0]);
    }

    #[test]
    fn every_rule_keeps_the_group_whole() {
        for modify in Modify::ALL {
            for factor in 0..=MAX_FACTOR {
                let voice = derived(modify, factor);
                let sum: u16 = lengths(&voice.plan).iter().sum();
                assert_eq!(sum, 16, "{modify:?} {factor}");
                assert_eq!(voice.plan.count(), 4);
            }
        }
    }
}
