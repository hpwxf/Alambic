//! `CATALYST`'s patterns and their three banks (journal/D-068).
//!
//! A pattern is a set of hits on 4 to 16 steps, bit `i` for step `i + 1`.
//! The banks are constant tables: `NUMERIC` is generated from the Numeric
//! Repetitor's published criteria (a test regenerates it), `MOTHER` holds
//! traditional patterns of 4 to 16 steps, `EUCLID` every Euclidean rhythm
//! on 16, 12 and 8 steps, built at compile time.

/// The longest pattern.
pub const MAX_LENGTH: u8 = 16;

/// A looping pattern of hits: bit `i` of `hits` is step `i + 1`, on
/// `length` steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pattern {
    hits: u16,
    length: u8,
}

impl Pattern {
    /// `hits` on `length` steps (1 to [`MAX_LENGTH`]), the bits past the
    /// length dropped.
    #[must_use]
    pub const fn new(hits: u16, length: u8) -> Self {
        let length = if length == 0 {
            1
        } else if length > MAX_LENGTH {
            MAX_LENGTH
        } else {
            length
        };
        Self {
            hits: hits & mask(length),
            length,
        }
    }

    /// The hits, bit `i` for step `i + 1`.
    #[must_use]
    pub const fn hits(self) -> u16 {
        self.hits
    }

    /// Its steps.
    #[must_use]
    pub const fn length(self) -> u8 {
        self.length
    }

    /// Whether it hits on `step`, counted from 0 round its loop.
    #[must_use]
    pub const fn hits_at(self, step: usize) -> bool {
        self.hits >> (step % self.length as usize) & 1 == 1
    }

    /// The steps from `step` to the next hit, round the loop: 1 to its
    /// length, the length when it holds no other hit (or none at all).
    #[must_use]
    pub const fn gap_after(self, step: usize) -> usize {
        let length = self.length as usize;
        let mut ahead = 1;
        while ahead < length {
            if self.hits_at(step + ahead) {
                return ahead;
            }
            ahead += 1;
        }
        length
    }

    /// Its number of hits.
    #[must_use]
    pub const fn count(self) -> u32 {
        self.hits.count_ones()
    }

    /// The pattern delayed by `steps`, round its loop: what step 1 played,
    /// step `steps + 1` plays.
    #[must_use]
    pub const fn delayed(self, steps: u8) -> Self {
        let by = steps % self.length;
        if by == 0 {
            return self;
        }
        let rotated = (self.hits << by) | (self.hits >> (self.length - by));
        Self::new(rotated, self.length)
    }

    /// The pattern read as a binary number, step 1 its lowest bit,
    /// multiplied by `factor` and kept to its length: a power of two delays
    /// it without wrapping, an odd factor keeps step 1.
    #[must_use]
    pub const fn times(self, factor: u16) -> Self {
        let product = (self.hits as u32).wrapping_mul(factor as u32);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the product is kept to the pattern's length, at most 16 bits"
        )]
        let kept = product as u16;
        Self::new(kept, self.length)
    }
}

/// The bits of `length` steps.
const fn mask(length: u8) -> u16 {
    if length >= 16 {
        u16::MAX
    } else {
        (1 << length) - 1
    }
}

/// Where `PRIME` picks its pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bank {
    /// 16-step patterns meeting the Numeric Repetitor's criteria.
    Numeric,
    /// Traditional patterns.
    Mother,
    /// Euclidean rhythms.
    Euclid,
}

/// The banks' names, in the order of [`Bank::ALL`].
pub const BANK_NAMES: [&str; 3] = ["NUMERIC", "MOTHER", "EUCLID"];

/// The patterns in the largest bank.
pub const MAX_PATTERNS: usize = NUMERIC.len();

impl Bank {
    /// Every bank, in the order of their names.
    pub const ALL: [Self; 3] = [Self::Numeric, Self::Mother, Self::Euclid];

    /// Its index in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The bank at `index`, the last past them.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Numeric,
            1 => Self::Mother,
            _ => Self::Euclid,
        }
    }

    /// Its patterns, in the order `PRIME` walks them.
    #[must_use]
    pub const fn patterns(self) -> &'static [Pattern] {
        match self {
            Self::Numeric => &NUMERIC,
            Self::Mother => &MOTHER,
            Self::Euclid => &EUCLID,
        }
    }

    /// Its number of patterns, never none.
    #[must_use]
    pub const fn size(self) -> usize {
        self.patterns().len()
    }

    /// The pattern at `index`, round the bank.
    #[must_use]
    pub const fn pattern(self, index: usize) -> Pattern {
        let patterns = self.patterns();
        patterns[index % patterns.len()]
    }

    /// The name of the pattern at `index`, round the bank, for one that
    /// has a name: every pattern of `MOTHER`; in `NUMERIC` and `EUCLID`,
    /// those that are a known rhythm, possibly in another rotation than the
    /// one it is played in.
    #[must_use]
    pub const fn name(self, index: usize) -> Option<&'static str> {
        let index = index % self.size();
        match self {
            Self::Mother => Some(MOTHER_NAMES[index]),
            Self::Numeric => {
                let mut which = 0;
                while which < NUMERIC_NAMES.len() {
                    if NUMERIC_NAMES[which].0 == index {
                        return Some(NUMERIC_NAMES[which].1);
                    }
                    which += 1;
                }
                None
            }
            Self::Euclid => {
                let (hits, length) = euclid_of(index);
                let mut which = 0;
                while which < EUCLID_NAMES.len() {
                    let (k, n, name) = EUCLID_NAMES[which];
                    if k == hits && n == length {
                        return Some(name);
                    }
                    which += 1;
                }
                None
            }
        }
    }
}

/// `MOTHER`'s names, in its order.
const MOTHER_NAMES: [&str; 30] = [
    "FOUR ON FLOOR",
    "BACKBEAT",
    "OFF-BEATS",
    "ROCK KICK",
    "SHIKO",
    "SON CLAVE",
    "SOUKOUS",
    "RUMBA CLAVE",
    "BOSSA NOVA",
    "GAHU",
    "FUME-FUME",
    "BEMBE",
    "TRESILLO",
    "HABANERA",
    "CINQUILLO",
    "CUMBIA",
    "KHAFIF-E-RAMAL",
    "YORK-SAMAI",
    "RUCHENITZA",
    "BULGARIAN",
    "NAWAKHAT",
    "TUAREG BENDIR",
    "AKSAK",
    "AGSAG-SAMAI",
    "ZAPPA",
    "MUSSORGSKY",
    "VENDA CLAP",
    "MPRE",
    "SAMBA",
    "NGBAKA-MAIBO",
];

/// The patterns of `NUMERIC` that are a rotation of a named one, by index:
/// four on the floor, bossa nova, gahu, rumba, son, shiko, the tresillo
/// twice and the samba (`numeric_names_are_rotations_of_mother_s`).
const NUMERIC_NAMES: [(usize, &str); 8] = [
    (0, "FOUR ON FLOOR"),
    (23, "BOSSA NOVA"),
    (24, "GAHU"),
    (28, "RUMBA CLAVE"),
    (29, "SON CLAVE"),
    (35, "SHIKO"),
    (48, "TRESILLO"),
    (70, "SAMBA"),
];

/// The Euclidean rhythms Toussaint (2005) names on `EUCLID`'s lengths,
/// with four on the floor, `E(4,16)`, which the paper does not list:
/// `(k, n, name)`.
const EUCLID_NAMES: [(u8, u8, &str); 10] = [
    (4, 16, "FOUR ON FLOOR"),
    (5, 16, "BOSSA NOVA"),
    (7, 16, "SAMBA"),
    (9, 16, "NGBAKA-MAIBO"),
    (4, 12, "FANDANGO"),
    (5, 12, "VENDA CLAP"),
    (7, 12, "MPRE"),
    (3, 8, "TRESILLO"),
    (5, 8, "CINQUILLO"),
    (7, 8, "TUAREG BENDIR"),
];

/// The `(k, n)` of `EUCLID`'s pattern at `index`, in the order it builds
/// them.
#[expect(
    clippy::cast_possible_truncation,
    reason = "an index of `EUCLID` is below 33"
)]
const fn euclid_of(index: usize) -> (u8, u8) {
    let mut first = 0;
    let mut which = 0;
    while which < EUCLID_LENGTHS.len() {
        let length = EUCLID_LENGTHS[which];
        let count = (length - 1) as usize;
        if index < first + count {
            return ((index - first + 1) as u8, length);
        }
        first += count;
        which += 1;
    }
    (1, 16)
}

/// 16 steps each.
const fn sixteen<const N: usize>(hits: [u16; N]) -> [Pattern; N] {
    let mut patterns = [Pattern {
        hits: 0,
        length: 16,
    }; N];
    let mut index = 0;
    while index < N {
        patterns[index] = Pattern::new(hits[index], 16);
        index += 1;
    }
    patterns
}

/// Every 16-step pattern with a hit on step 1, 4 to 7 hits, no two hits in a
/// row and no gap over 6 steps round the loop, and in every rotation its two
/// halves within two hits of each other; of each set of rotations, the one
/// with the smallest value. Ordered by number of hits, then by the sum of
/// the squares of the gaps (the most even first), then by value
/// (`the_numeric_bank_is_every_pattern_meeting_its_criteria` regenerates
/// it).
const NUMERIC: [Pattern; 72] = sixteen([
    0x1111, 0x0889, 0x0891, 0x0911, 0x0849, 0x0909, //
    0x0449, 0x0489, 0x0491, 0x0845, 0x0851, 0x0885, //
    0x0445, 0x0451, 0x0511, 0x0425, 0x0429, 0x0485, //
    0x04A1, 0x0509, 0x0521, 0x0415, 0x0505, 0x1249, //
    0x1125, 0x1129, 0x1149, 0x1225, 0x1229, 0x1245, //
    0x0925, 0x0929, 0x0949, 0x0A49, 0x1115, 0x1145, //
    0x0915, 0x0945, 0x0A25, 0x0A29, 0x0A45, 0x0A89, //
    0x0525, 0x0A15, 0x0515, 0x0545, 0x2495, 0x24A5, //
    0x2525, 0x1255, 0x1295, 0x12A5, 0x12A9, 0x1495, //
    0x14A5, 0x14A9, 0x1525, 0x1529, 0x1549, 0x1155, //
    0x1455, 0x1515, 0x0955, 0x0A55, 0x0A95, 0x0AA5, //
    0x0AA9, 0x0555, 0x2555, 0x2955, 0x2A55, 0x1555, //
]);

/// A pattern from its steps, counted from 0.
const fn steps<const N: usize>(length: u8, hits: [u8; N]) -> Pattern {
    let mut bits = 0;
    let mut index = 0;
    while index < N {
        bits |= 1 << hits[index];
        index += 1;
    }
    Pattern::new(bits, length)
}

/// Traditional patterns, in the order of the guide: four Western ones, the
/// six 16-step timelines of the clave family, two 12-step bell patterns,
/// three 8-step Afro-Cuban cells, then fifteen Euclidean rhythms of world
/// music by length, each in the rotation it is played in (Toussaint, "The
/// Euclidean Algorithm Generates Traditional Musical Rhythms", 2005).
const MOTHER: [Pattern; 30] = [
    // Four on the floor, the backbeat, the off-beats, a rock kick.
    steps(16, [0, 4, 8, 12]),
    steps(16, [4, 12]),
    steps(16, [2, 6, 10, 14]),
    steps(16, [0, 8, 10]),
    // Shiko, son, soukous, rumba, bossa nova, gahu.
    steps(16, [0, 4, 6, 10, 12]),
    steps(16, [0, 3, 6, 10, 12]),
    steps(16, [0, 3, 6, 10, 11]),
    steps(16, [0, 3, 7, 10, 12]),
    steps(16, [0, 3, 6, 10, 13]),
    steps(16, [0, 3, 6, 10, 14]),
    // Fume-fume, the standard bell pattern (bembé).
    steps(12, [0, 2, 4, 7, 9]),
    steps(12, [0, 2, 4, 5, 7, 9, 11]),
    // Tresillo, habanera, cinquillo.
    steps(8, [0, 3, 6]),
    steps(8, [0, 3, 4, 6]),
    steps(8, [0, 2, 3, 5, 6]),
    // E(3,4): cumbia, calypso.
    steps(4, [0, 2, 3]),
    // E(2,5): khafif-e-ramal.
    steps(5, [0, 2]),
    // E(5,6) from its second hit: York-Samai.
    steps(6, [0, 1, 2, 3, 4]),
    // E(3,7): ruchenitza; E(4,7): a Bulgarian folk dance; E(5,7): nawakhat.
    steps(7, [0, 2, 4]),
    steps(7, [0, 2, 4, 6]),
    steps(7, [0, 2, 3, 5, 6]),
    // E(7,8): the Tuareg bendir.
    steps(8, [0, 2, 3, 4, 5, 6, 7]),
    // E(4,9): aksak; E(5,9): agsag-samai.
    steps(9, [0, 2, 4, 6]),
    steps(9, [0, 2, 4, 6, 8]),
    // E(4,11) and E(5,11): two odd meters (Zappa, Moussorgsky).
    steps(11, [0, 3, 6, 9]),
    steps(11, [0, 2, 4, 6, 8]),
    // E(5,12): Venda clapping; E(7,12): the Ashanti mpre bell.
    steps(12, [0, 3, 5, 8, 10]),
    steps(12, [0, 2, 3, 5, 7, 8, 10]),
    // E(7,16) from its last hit: samba; E(9,16) from its penultimate hit:
    // the Ngbaka-Maibo bell of the Central African Republic.
    steps(16, [0, 2, 5, 7, 9, 12, 14]),
    steps(16, [0, 2, 4, 6, 7, 9, 11, 13, 14]),
];

/// `E(k, n)`: `k` hits spread as evenly as can be over `n` steps, the
/// first step a hit (a hit wherever `i·k mod n < k`).
const fn euclid(hits: u8, length: u8) -> Pattern {
    let mut bits = 0;
    let mut step = 0;
    while step < length {
        if (step as u16 * hits as u16) % (length as u16) < hits as u16 {
            bits |= 1 << step;
        }
        step += 1;
    }
    Pattern::new(bits, length)
}

/// The Euclidean rhythms of [`EUCLID`]'s lengths.
const EUCLID_LENGTHS: [u8; 3] = [16, 12, 8];

/// Every `E(k, n)` with `0 < k < n`, for `n` = 16, 12 then 8, `k` rising.
const EUCLID: [Pattern; 33] = {
    let mut patterns = [Pattern {
        hits: 0,
        length: 16,
    }; 33];
    let mut index = 0;
    let mut which = 0;
    while which < EUCLID_LENGTHS.len() {
        let length = EUCLID_LENGTHS[which];
        let mut hits = 1;
        while hits < length {
            patterns[index] = euclid(hits, length);
            index += 1;
            hits += 1;
        }
        which += 1;
    }
    patterns
};

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::{Bank, MAX_LENGTH, Pattern};
    use crate::apps::catalyst::lanes::CYCLE;

    /// The gaps between the hits of a 16-step pattern, round the loop.
    fn gaps(hits: u16) -> Vec<u32> {
        let steps: Vec<u32> = (0..16).filter(|step| hits >> step & 1 == 1).collect();
        (0..steps.len())
            .map(|index| {
                let next = steps[(index + 1) % steps.len()];
                (next + 16 - steps[index] - 1) % 16 + 1
            })
            .collect()
    }

    /// The Numeric Repetitor's criteria, as published.
    fn meets_the_criteria(hits: u16) -> bool {
        let count = hits.count_ones();
        if hits & 1 == 0 || !(4..=7).contains(&count) {
            return false;
        }
        let gaps = gaps(hits);
        if gaps.iter().any(|&gap| !(2..=6).contains(&gap)) {
            return false;
        }
        (0..16).all(|by| {
            let rotated = hits.rotate_right(by);
            (rotated & 0xFF)
                .count_ones()
                .abs_diff((rotated >> 8).count_ones())
                <= 2
        })
    }

    #[test]
    fn the_numeric_bank_is_every_pattern_meeting_its_criteria() {
        let mut expected: Vec<u16> = (0..=u16::MAX)
            .filter(|&hits| meets_the_criteria(hits))
            .map(|hits| {
                (0..16)
                    .map(|by| hits.rotate_right(by))
                    .filter(|rotated| rotated & 1 == 1)
                    .min()
                    .unwrap()
            })
            .collect();
        expected.sort_unstable();
        expected.dedup();
        expected.sort_by_key(|&hits| {
            let evenness: u32 = gaps(hits).iter().map(|gap| gap * gap).sum();
            (hits.count_ones(), evenness, hits)
        });
        let bank: Vec<u16> = Bank::Numeric.patterns().iter().map(|p| p.hits()).collect();
        assert_eq!(bank, expected);
        assert_eq!(bank.len(), 72);
    }

    #[test]
    fn the_numeric_bank_starts_with_four_on_the_floor() {
        assert_eq!(Bank::Numeric.pattern(0), Pattern::new(0x1111, 16));
    }

    #[test]
    fn the_euclid_bank_is_every_euclidean_rhythm() {
        let bank = Bank::Euclid.patterns();
        assert_eq!(bank.len(), 15 + 11 + 7);
        let mut index = 0;
        for length in [16_u8, 12, 8] {
            for hits in 1..u32::from(length) {
                let pattern = bank[index];
                index += 1;
                assert_eq!(pattern.length(), length);
                assert_eq!(pattern.count(), hits, "E({hits}, {length})");
                assert!(pattern.hits_at(0), "E({hits}, {length}) starts on a hit");
                let at: Vec<usize> = (0..usize::from(length))
                    .filter(|&step| pattern.hits_at(step))
                    .collect();
                let spans: Vec<usize> = (0..at.len())
                    .map(|i| {
                        (at[(i + 1) % at.len()] + usize::from(length) - at[i] - 1)
                            % usize::from(length)
                            + 1
                    })
                    .collect();
                let (low, high) = (spans.iter().min().unwrap(), spans.iter().max().unwrap());
                assert!(high - low <= 1, "E({hits}, {length}) evenly: {spans:?}");
            }
        }
    }

    /// Toussaint's Euclidean rhythms of world music (2005) as the paper
    /// prints them, and the hit each is played from: `MOTHER`'s 16th to
    /// 30th patterns.
    const TOUSSAINT: [(&str, usize); 15] = [
        ("x.xx", 0),
        ("x.x..", 0),
        ("x.xxxx", 1),
        ("x.x.x..", 0),
        ("x.x.x.x", 0),
        ("x.xx.xx", 0),
        ("x.xxxxxx", 0),
        ("x.x.x.x..", 0),
        ("x.x.x.x.x", 0),
        ("x..x..x..x.", 0),
        ("x.x.x.x.x..", 0),
        ("x..x.x..x.x.", 0),
        ("x.xx.x.xx.x.", 0),
        ("x..x.x.x..x.x.x.", 6),
        ("x.xx.x.x.xx.x.x.", 7),
    ];

    #[test]
    fn the_added_mother_patterns_are_toussaint_s_in_their_rotation() {
        for (offset, (printed, onset)) in TOUSSAINT.iter().enumerate() {
            let hits: Vec<usize> = printed
                .char_indices()
                .filter(|&(_, c)| c == 'x')
                .map(|(step, _)| step)
                .collect();
            let length = printed.len();
            let from = hits[*onset];
            let played: Vec<usize> = {
                let mut steps: Vec<usize> = hits
                    .iter()
                    .map(|hit| (hit + length - from) % length)
                    .collect();
                steps.sort_unstable();
                steps
            };
            let pattern = Bank::Mother.pattern(15 + offset);
            assert_eq!(usize::from(pattern.length()), length, "{printed}");
            let ours: Vec<usize> = (0..length).filter(|&step| pattern.hits_at(step)).collect();
            assert_eq!(ours, played, "{printed} from hit {onset}");
        }
    }

    #[test]
    fn numeric_names_are_rotations_of_mother_s() {
        let rotations = |pattern: Pattern| -> Vec<u16> {
            (0..16).map(|by| pattern.hits().rotate_left(by)).collect()
        };
        for index in 0..Bank::Numeric.size() {
            let Some(name) = Bank::Numeric.name(index) else {
                continue;
            };
            let named = (0..Bank::Mother.size())
                .find(|&mother| Bank::Mother.name(mother) == Some(name))
                .unwrap();
            let mut mother = Bank::Mother.pattern(named);
            if mother.length() == 8 {
                // The tresillo, twice over sixteen steps.
                mother = Pattern::new(mother.hits() | mother.hits() << 8, 16);
            }
            assert!(
                rotations(mother).contains(&Bank::Numeric.pattern(index).hits()),
                "{name}"
            );
        }
    }

    #[test]
    fn a_name_euclid_shares_with_mother_is_a_rotation_of_it() {
        let rotations = |pattern: Pattern| -> Vec<u16> {
            let length = u32::from(pattern.length());
            let mask = if length == 16 {
                u16::MAX
            } else {
                (1 << length) - 1
            };
            (0..length)
                .map(|by| {
                    let hits = pattern.hits();
                    ((hits << by) | (hits >> ((length - by) % length))) & mask
                })
                .collect()
        };
        let mut shared = 0;
        for index in 0..Bank::Euclid.size() {
            let Some(name) = Bank::Euclid.name(index) else {
                continue;
            };
            let Some(mother) =
                (0..Bank::Mother.size()).find(|&mother| Bank::Mother.name(mother) == Some(name))
            else {
                continue;
            };
            let (ours, theirs) = (Bank::Euclid.pattern(index), Bank::Mother.pattern(mother));
            assert_eq!(ours.length(), theirs.length(), "{name}");
            assert!(rotations(theirs).contains(&ours.hits()), "{name}");
            shared += 1;
        }
        assert_eq!(shared, 9, "every name but FANDANGO");
    }

    #[test]
    fn euclid_names_its_rhythms_by_k_and_n() {
        assert_eq!(Bank::Euclid.name(4), Some("BOSSA NOVA"), "E(5,16)");
        assert_eq!(Bank::Euclid.name(15 + 6), Some("MPRE"), "E(7,12)");
        assert_eq!(Bank::Euclid.name(26 + 2), Some("TRESILLO"), "E(3,8)");
        assert_eq!(Bank::Euclid.name(0), None, "E(1,16)");
        assert_eq!(super::euclid_of(32), (7, 8));
        for index in 0..Bank::Euclid.size() {
            let (hits, length) = super::euclid_of(index);
            let pattern = Bank::Euclid.pattern(index);
            assert_eq!(
                (pattern.count(), pattern.length()),
                (u32::from(hits), length)
            );
        }
    }

    #[test]
    fn the_gap_after_a_hit_reaches_the_next_round_the_loop() {
        // The son clave: hits on 0, 3, 6, 10, 12 of 16.
        let son = Bank::Mother.pattern(5);
        let gaps: Vec<usize> = [0, 3, 6, 10, 12]
            .iter()
            .map(|&step| son.gap_after(step))
            .collect();
        assert_eq!(gaps, [3, 3, 4, 2, 4], "the son's intervals");
        assert_eq!(son.gap_after(16 + 12), 4, "round the loop");
        assert_eq!(
            Pattern::new(1, 8).gap_after(0),
            8,
            "a single hit: the whole loop"
        );
        assert_eq!(Pattern::new(0, 8).gap_after(3), 8, "no hit: the whole loop");
    }

    #[test]
    fn every_pattern_fits_its_length() {
        for bank in Bank::ALL {
            assert!(bank.size() > 0);
            for (index, pattern) in bank.patterns().iter().enumerate() {
                let length = pattern.length();
                assert!((4..=MAX_LENGTH).contains(&length), "{bank:?} {index}");
                assert_eq!(
                    CYCLE % u32::from(length),
                    0,
                    "{bank:?} {index}: the counter wraps on its loop"
                );
                assert!(pattern.count() > 0, "{bank:?} {index}: some hit");
                assert_eq!(
                    u32::from(pattern.hits()) >> length,
                    0,
                    "{bank:?} {index}: no hit past its length"
                );
            }
        }
    }
}
