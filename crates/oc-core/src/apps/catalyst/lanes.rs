//! `CATALYST`'s four lanes, derived from one pattern, and their accents
//! (journal/D-new-catalyst-applet).
//!
//! Each lane loops on its own pattern's length, all from one step counter:
//! lanes of different lengths drift apart and meet again, all of them
//! within [`CYCLE`] steps. A hit of a lane is accented when its neighbour hits on
//! the same step, unless that lane's last hit was.

use super::bank::{Bank, Pattern};

/// The lanes.
pub const LANES: usize = 4;

/// The largest `FACTOR`.
pub const MAX_FACTOR: u8 = 15;

/// Steps after which every length of pattern, 1 to 16, meets step 1 again
/// (their least common multiple): the counter wraps there, so no lane ever
/// skips a step.
pub const CYCLE: u32 = 720_720;

/// What `PRODUCT` keeps of `PRIME` before multiplying, lane by lane: all of
/// it on lanes 1 and 2, steps 1–4 and 9–12 on lane 3, steps 1–2 and 13–16 on
/// lane 4, as the Numeric Repetitor's second and third products.
pub const PRODUCT_MASKS: [u16; LANES] = [0xFFFF, 0xFFFF, 0x0F0F, 0xF003];

/// How a lane's `FACTOR` derives it from `PRIME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modify {
    /// `PRIME` delayed by `FACTOR` steps, round its loop.
    Shift,
    /// `PRIME` multiplied by `FACTOR + 1`, read as a binary number.
    Mult,
    /// The pattern `FACTOR` places after `PRIME` in its bank, round it.
    Swap,
    /// `PRIME`, masked lane by lane ([`PRODUCT_MASKS`]), multiplied by
    /// `FACTOR + 1`: the Numeric Repetitor's products.
    Product,
}

/// `MODIFY`'s names, in the order of [`Modify::ALL`].
pub const MODIFY_NAMES: [&str; 4] = ["SHIFT", "MULT", "SWAP", "PRODUCT"];

impl Modify {
    /// Every mode, in the order of their names.
    pub const ALL: [Self; 4] = [Self::Shift, Self::Mult, Self::Swap, Self::Product];

    /// Its index in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The mode at `index`, the last past them.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Shift,
            1 => Self::Mult,
            2 => Self::Swap,
            _ => Self::Product,
        }
    }
}

/// Which lane a lane's accents follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accent {
    /// No accent.
    Off,
    /// The next lane, the fourth's the first.
    Next,
    /// The previous lane, the first's the fourth.
    Prev,
}

/// `ACCENT`'s names, in the order of [`Accent::ALL`].
pub const ACCENT_NAMES: [&str; 3] = ["OFF", "NEXT", "PREV"];

impl Accent {
    /// Every choice, in the order of their names.
    pub const ALL: [Self; 3] = [Self::Off, Self::Next, Self::Prev];

    /// Its index in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The choice at `index`, the last past them.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Off,
            1 => Self::Next,
            _ => Self::Prev,
        }
    }

    /// The lane `lane`'s accents follow, `None` for none.
    #[must_use]
    pub const fn neighbour(self, lane: usize) -> Option<usize> {
        match self {
            Self::Off => None,
            Self::Next => Some((lane + 1) % LANES),
            Self::Prev => Some((lane + LANES - 1) % LANES),
        }
    }
}

/// Lane `index`'s pattern: `PRIME`'s, picked at `prime` in `bank`, derived
/// by `factor` as `modify` says. `FACTOR 0` gives `PRIME` in every mode but
/// on `PRODUCT`'s masked lanes, 3 and 4.
#[must_use]
pub const fn lane(bank: Bank, prime: usize, modify: Modify, index: usize, factor: u8) -> Pattern {
    let base = bank.pattern(prime);
    match modify {
        Modify::Shift => base.delayed(factor),
        Modify::Mult => base.times(factor as u16 + 1),
        Modify::Swap => bank.pattern(prime + factor as usize),
        Modify::Product => Pattern::new(base.hits() & PRODUCT_MASKS[index % LANES], base.length())
            .times(factor as u16 + 1),
    }
}

/// What one step plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Beat {
    /// The lanes that hit.
    pub hits: [bool; LANES],
    /// The lanes whose hit is accented.
    pub accents: [bool; LANES],
    /// Whether the step is `PRIME`'s first.
    pub first: bool,
}

/// The step counter and what the accents remember.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lanes {
    /// The step reached last, `None` while armed.
    step: Option<u32>,
    /// Whether each lane's last hit was accented.
    last_accented: [bool; LANES],
    /// Each lane's accents as last played, a bit per step of its pattern.
    played: [u16; LANES],
}

impl Lanes {
    /// Armed: the next step is the first.
    pub const ARMED: Self = Self {
        step: None,
        last_accented: [false; LANES],
        played: [0; LANES],
    };

    /// Arms the lanes: the next step is the first. The accents as played
    /// stay on screen.
    pub const fn arm(&mut self) {
        self.step = None;
        self.last_accented = [false; LANES];
    }

    /// The step reached last, counted from 0, below [`CYCLE`], `None` while
    /// armed.
    #[must_use]
    pub const fn step(&self) -> Option<u32> {
        self.step
    }

    /// Lane `lane`'s accents as last played, a bit per step of its pattern.
    #[must_use]
    pub const fn played(&self, lane: usize) -> u16 {
        self.played[lane % LANES]
    }

    /// Reaches the next step of `patterns`, `prime` being `PRIME`'s, and
    /// plays it.
    pub fn advance(&mut self, patterns: &[Pattern; LANES], prime: Pattern, accent: Accent) -> Beat {
        let step = self.step.map_or(0, |step| (step + 1) % CYCLE);
        self.step = Some(step);
        let at = usize::try_from(step).unwrap_or(0);
        let hits: [bool; LANES] = core::array::from_fn(|lane| patterns[lane].hits_at(at));
        let mut accents = [false; LANES];
        for lane in 0..LANES {
            let bit = 1 << (at % usize::from(patterns[lane].length()));
            if !hits[lane] {
                self.played[lane] &= !bit;
                continue;
            }
            let accented = accent
                .neighbour(lane)
                .is_some_and(|other| hits[other] && !self.last_accented[lane]);
            self.last_accented[lane] = accented;
            accents[lane] = accented;
            if accented {
                self.played[lane] |= bit;
            } else {
                self.played[lane] &= !bit;
            }
        }
        Beat {
            hits,
            accents,
            first: at % usize::from(prime.length()) == 0,
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::{Accent, Beat, LANES, Lanes, Modify, lane};
    use crate::apps::catalyst::bank::{Bank, Pattern};

    /// The steps `pattern` hits on, from 0.
    fn hits(pattern: Pattern) -> Vec<usize> {
        (0..usize::from(pattern.length()))
            .filter(|&step| pattern.hits_at(step))
            .collect()
    }

    #[test]
    fn factor_zero_gives_the_prime_in_every_mode() {
        for bank in Bank::ALL {
            for prime in 0..bank.size() {
                for modify in Modify::ALL {
                    assert_eq!(lane(bank, prime, modify, 0, 0), bank.pattern(prime));
                }
                for index in 0..LANES {
                    for modify in Modify::ALL {
                        if modify == Modify::Product && index >= 2 {
                            // Lanes 3 and 4 are masked.
                            continue;
                        }
                        let derived = lane(bank, prime, modify, index, 0);
                        assert_eq!(derived, bank.pattern(prime), "{modify:?} {index}");
                    }
                }
            }
        }
    }

    #[test]
    fn shift_delays_round_the_loop() {
        // The son clave, 16 steps: 0, 3, 6, 10, 12.
        let son = Bank::Mother.pattern(5);
        assert_eq!(hits(son), [0, 3, 6, 10, 12]);
        assert_eq!(
            hits(lane(Bank::Mother, 5, Modify::Shift, 0, 4)),
            [0, 4, 7, 10, 14],
            "12 + 4 wraps to 0"
        );
        // The tresillo, 8 steps: 0, 3, 6, delayed by 3.
        assert_eq!(hits(lane(Bank::Mother, 12, Modify::Shift, 0, 3)), [1, 3, 6]);
    }

    #[test]
    fn mult_by_a_power_of_two_delays_and_an_odd_factor_keeps_step_one() {
        let four = Bank::Numeric.pattern(0);
        // FACTOR 1: times 2, a step later, the last hit not wrapped.
        assert_eq!(
            hits(lane(Bank::Numeric, 0, Modify::Mult, 0, 1)),
            [1, 5, 9, 13]
        );
        assert_eq!(hits(four.times(8)), [3, 7, 11, 15]);
        assert_eq!(
            hits(four.times(16)),
            [4, 8, 12],
            "the last hit past the loop"
        );
        for prime in 0..Bank::Numeric.size() {
            for factor in (0..16).step_by(2) {
                let odd = lane(Bank::Numeric, prime, Modify::Mult, 1, factor);
                assert!(odd.hits_at(0), "{prime} times {}", factor + 1);
            }
        }
    }

    #[test]
    fn swap_takes_a_pattern_further_round_the_bank() {
        assert_eq!(
            lane(Bank::Mother, 1, Modify::Swap, 2, 3),
            Bank::Mother.pattern(4)
        );
        let last = Bank::Mother.size() - 1;
        assert_eq!(
            lane(Bank::Mother, last, Modify::Swap, 3, 2),
            Bank::Mother.pattern(1),
            "round the bank"
        );
    }

    #[test]
    fn product_masks_lanes_three_and_four_then_multiplies() {
        // Every other step of NUMERIC's last pattern, x.x.x.x.x.x.x...:
        // its hits kept by each lane's mask.
        let prime = Bank::Numeric.size() - 1;
        let base = Bank::Numeric.pattern(prime);
        assert_eq!(hits(base), [0, 2, 4, 6, 8, 10, 12]);
        let product =
            |index, factor| hits(lane(Bank::Numeric, prime, Modify::Product, index, factor));
        assert_eq!(product(0, 0), [0, 2, 4, 6, 8, 10, 12], "lane 1: PRIME");
        assert_eq!(product(1, 1), [1, 3, 5, 7, 9, 11, 13], "lane 2: times 2");
        assert_eq!(product(2, 0), [0, 2, 8, 10], "lane 3: steps 1-4, 9-12");
        assert_eq!(product(3, 0), [0, 12], "lane 4: steps 1-2, 13-16");
        assert_eq!(product(3, 1), [1, 13], "then times 2");
    }

    #[test]
    fn the_counter_meets_every_length_again() {
        for length in 1..=16_u32 {
            assert_eq!(super::CYCLE % length, 0, "{length}");
        }
    }

    /// Plays `steps` steps of `patterns`, PRIME being the first.
    fn play(patterns: [Pattern; LANES], accent: Accent, steps: usize) -> Vec<Beat> {
        let mut lanes = Lanes::ARMED;
        (0..steps)
            .map(|_| lanes.advance(&patterns, patterns[0], accent))
            .collect()
    }

    #[test]
    fn an_accent_needs_the_neighbour_and_never_comes_twice_in_a_row() {
        let every = Pattern::new(0xFFFF, 16);
        let half = Pattern::new(0x5555, 16);
        let none = Pattern::new(0, 16);
        // Lane 1 hits every step; its next lane, every other step.
        let beats = play([every, half, none, none], Accent::Next, 8);
        let accents: Vec<bool> = beats.iter().map(|beat| beat.accents[0]).collect();
        assert_eq!(
            accents,
            [true, false, true, false, true, false, true, false],
            "with the neighbour's hits"
        );
        // Both every step: accented one hit in two, never twice in a row.
        let beats = play([every, every, none, none], Accent::Next, 6);
        let accents: Vec<bool> = beats.iter().map(|beat| beat.accents[0]).collect();
        assert_eq!(accents, [true, false, true, false, true, false]);
        // PREV: lane 2 follows lane 1; OFF: nothing.
        let beats = play([every, every, none, none], Accent::Prev, 2);
        assert_eq!(beats[0].accents, [false, true, false, false]);
        let beats = play([every, every, every, every], Accent::Off, 4);
        assert!(beats.iter().all(|beat| beat.accents == [false; LANES]));
        // No hit, no accent, whatever the neighbour.
        let beats = play([none, every, none, none], Accent::Next, 4);
        assert!(beats.iter().all(|beat| !beat.accents[0]));
    }

    #[test]
    fn lanes_of_different_lengths_loop_on_their_own() {
        // Tresillo (8), fume-fume (12), son (16), four on the floor (16).
        let patterns = [
            Bank::Mother.pattern(12),
            Bank::Mother.pattern(10),
            Bank::Mother.pattern(5),
            Bank::Mother.pattern(0),
        ];
        let beats = play(patterns, Accent::Off, 48 + 1);
        for (step, beat) in beats.iter().enumerate() {
            for (lane, pattern) in patterns.iter().enumerate() {
                assert_eq!(beat.hits[lane], pattern.hits_at(step), "{step} {lane}");
            }
            assert_eq!(beat.first, step % 8 == 0, "PRIME's loop, 8 steps");
        }
        assert_eq!(beats[48], beats[0], "all meet again after 48 steps");
    }

    #[test]
    fn the_accents_as_played_follow_the_last_pass() {
        let every = Pattern::new(0xFFFF, 16);
        let half = Pattern::new(0x5555, 16);
        let none = Pattern::new(0, 16);
        let mut lanes = Lanes::ARMED;
        let patterns = [every, half, none, none];
        for _ in 0..16 {
            let _ = lanes.advance(&patterns, every, Accent::Next);
        }
        assert_eq!(lanes.played(0), 0x5555);
        for _ in 0..16 {
            let _ = lanes.advance(&patterns, every, Accent::Off);
        }
        assert_eq!(lanes.played(0), 0, "cleared step by step");
    }
}
