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
use super::pattern::{Beat, Edit, MAX_STEPS, RANK_DRAWN_MAX, Rhythm, threshold};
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
    /// ([`voice_beat`]).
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
/// sources. Not kept: rebuilt as each slot starts, so that every applet
/// instance, as large as the largest (journal/D-038), does not hold three
/// plans.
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
        source_in(self.shift, self.plan.count(), index)
    }

    /// How many steps its slots are moved by, round the group.
    #[must_use]
    pub const fn shift(&self) -> u8 {
        self.shift
    }
}

/// The step of a group of `count`, from its first, whose ranks slot `index`
/// plays by when the slots are moved by `shift`.
#[must_use]
pub fn source_in(shift: u8, count: usize, index: usize) -> usize {
    let count = count.max(1);
    (index % count + count - usize::from(shift) % count) % count
}

/// How each derived voice reads the first voice's drawn play ranks,
/// `(multiplier, offset)`: an affine map of the 255 drawn ranks, 0 to 254,
/// onto themselves, each multiplier prime to 255 and far from the others,
/// so that the ranks under a threshold fall on other steps in each voice.
const PLAY_MAPS: [(u16, u16); DERIVED] = [(97, 37), (151, 113), (211, 181)];

/// [`PLAY_MAPS`] for the accent ranks, other multipliers, so that a voice
/// accents other steps than those it plays first.
const ACCENT_MAPS: [(u16, u16); DERIVED] = [(61, 17), (179, 71), (233, 139)];

/// `rank` through `map`, onto the drawn ranks 0 to 254.
fn mapped(map: (u16, u16), rank: u8) -> u8 {
    let (multiplier, offset) = map;
    let rank = u16::from(rank.min(RANK_DRAWN_MAX));
    u8::try_from((rank * multiplier + offset) % 255).unwrap_or(RANK_DRAWN_MAX)
}

/// The play rank derived voice `voice` (0 for the second voice) reads in
/// a step's drawn play rank `rank`.
fn play_rank(voice: usize, rank: u8) -> u8 {
    mapped(PLAY_MAPS[voice % DERIVED], rank)
}

/// The accent rank derived voice `voice` reads in a step's drawn accent
/// rank.
fn accent_rank(voice: usize, rank: u8) -> u8 {
    mapped(ACCENT_MAPS[voice % DERIVED], rank)
}

/// A step as a derived voice reads it: whether it plays and whether it is
/// accented, against `DENSITY` and `ACCENTS` (journal/D-new-weave).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceBeat {
    /// Its play rank, under `DENSITY`'s threshold to play.
    play: u8,
    /// Its accent rank, under `ACCENTS`' threshold to be accented.
    accent: u8,
    /// Its rank as it fills, under a reach falling with its factor.
    fill: u8,
}

impl VoiceBeat {
    /// Whether it plays with `rhythm`.
    #[must_use]
    pub fn plays(self, rhythm: Rhythm) -> bool {
        u16::from(self.play) < threshold(rhythm.density)
    }

    /// Whether it is accented with `rhythm`, whether it plays or not.
    #[must_use]
    pub fn accented(self, rhythm: Rhythm) -> bool {
        u16::from(self.accent) < threshold(rhythm.accents)
    }

    /// Whether, filling at `factor`, it takes a rest of the first voice:
    /// every one at 0, a sixteenth of them at [`MAX_FACTOR`].
    #[must_use]
    pub fn fills(self, factor: u8) -> bool {
        let factor = u16::from(factor.min(MAX_FACTOR));
        let reach = 256 * (u16::from(MAX_FACTOR) + 1 - factor) / (u16::from(MAX_FACTOR) + 1);
        u16::from(self.fill) < reach
    }
}

/// How far an edit of the first voice moves a derived voice's ranks on
/// that step: a quarter of them, so that it sways the voice there without
/// deciding for it (journal/D-new-weave).
pub const PERTURBATION: u8 = 64;

/// `rank` moved by [`PERTURBATION`], towards 0 when `down`, else towards
/// the highest drawn rank, never past it: an edit sways, it never rests a
/// step at every density.
fn swayed(rank: u8, down: bool) -> u8 {
    if down {
        rank.saturating_sub(PERTURBATION)
    } else {
        rank.saturating_add(PERTURBATION).min(RANK_DRAWN_MAX)
    }
}

/// A step as derived voice `voice` reads it (journal/D-new-weave): the
/// first voice's `drawn` beat, under its edit, each voice through maps of
/// its own, so that it plays as many steps as the first at any `DENSITY`,
/// raising it only adds steps, but its rests and its accents fall
/// elsewhere. The `edit` of the first voice sways that reading without
/// deciding it: a step made to play makes the voice likelier to play there,
/// a step silenced likelier to rest and, filling, to fill; an accent placed
/// or a step made plain the same for its accent.
#[must_use]
pub fn voice_beat(voice: usize, drawn: Beat, edit: Edit) -> VoiceBeat {
    let (play, accent) = (
        play_rank(voice, drawn.play),
        accent_rank(voice, drawn.accent),
    );
    let sway = |rank: u8, towards: Option<bool>| towards.map_or(rank, |down| swayed(rank, down));
    let (plays, accented) = match edit {
        Edit::Drawn => (None, None),
        Edit::Normal => (Some(true), Some(false)),
        Edit::Accent => (Some(true), Some(true)),
        Edit::Silence => (Some(false), None),
    };
    VoiceBeat {
        play: sway(play, plays),
        accent: sway(accent, accented),
        fill: sway(play, plays.map(|plays| !plays)),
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
    use super::{
        Group, MAX_FACTOR, Modify, PERTURBATION, accent_rank, derive, play_rank, voice_beat,
    };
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
        // Every drawn play rank once, every drawn accent rank once: as many
        // steps play at any density, as many are accented at any `ACCENTS`.
        for voice in 0..3 {
            for (read, ranks) in [
                (play_rank as fn(usize, u8) -> u8, 0..=254_u8),
                (accent_rank, 1..=254),
            ] {
                let mut seen = [false; 256];
                for rank in ranks {
                    let read = usize::from(read(voice, rank));
                    assert!(read <= 254 && !seen[read], "{read}");
                    seen[read] = true;
                }
            }
        }
        // At half the ranks, the voices rest on other steps than the first
        // and than one another, and accent other steps than they play:
        // about half of the steps differ.
        let half = |rank: u8| rank < 127;
        let apart = |one: &dyn Fn(u8) -> u8, other: &dyn Fn(u8) -> u8| {
            (0..=254_u8)
                .filter(|&r| half(one(r)) != half(other(r)))
                .count()
        };
        for voice in 0..3 {
            let first = apart(&|r| r, &|r| play_rank(voice, r));
            assert!((80..=175).contains(&first), "voice {voice}: {first}");
            let next = (voice + 1) % 3;
            let between = apart(&|r| play_rank(voice, r), &|r| play_rank(next, r));
            assert!(
                (80..=175).contains(&between),
                "voices {voice}, {next}: {between}"
            );
            let accents = apart(&|r| play_rank(voice, r), &|r| accent_rank(voice, r));
            assert!((80..=175).contains(&accents), "voice {voice}: {accents}");
        }
    }

    #[test]
    fn an_edit_of_the_first_voice_sways_the_others_without_deciding() {
        use crate::apps::weave::pattern::{Beat, Edit};
        let drawn = |play, accent| Beat::drawn(play, 42, 127, accent);
        for voice in 0..3 {
            for rank in 1..=254_u8 {
                let beat = drawn(rank, rank);
                let read = voice_beat(voice, beat, Edit::Drawn);
                let silenced = voice_beat(voice, beat, Edit::Silence);
                let normal = voice_beat(voice, beat, Edit::Normal);
                let accented = voice_beat(voice, beat, Edit::Accent);
                // Silenced: towards resting and filling, never past every
                // threshold: a rank of 254 still plays at 100 %.
                assert!(silenced.play >= read.play && silenced.play <= 254);
                assert!(silenced.fill <= read.fill);
                assert_eq!(silenced.accent, read.accent);
                // Made to play: towards playing; plain or accented.
                assert!(normal.play <= read.play && normal.fill >= read.fill);
                assert!(normal.accent >= read.accent && normal.accent <= 254);
                assert!(accented.play <= read.play && accented.accent <= read.accent);
                // By a quarter of the ranks, where there is room.
                if read.play <= 254 - PERTURBATION {
                    assert_eq!(silenced.play, read.play + PERTURBATION);
                }
            }
        }
    }

    fn derived(modify: Modify, factor: u8) -> super::Derived {
        let (plan, weights) = group();
        let shape = Shape {
            variation: 100,
            grid: Grid::SixtyFourth,
            flow: 0,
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
