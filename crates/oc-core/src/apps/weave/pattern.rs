//! `WEAVE`'s steps: each one's [`Beat`], where the clock is in them, and
//! how a beat is drawn (journal/D-058, from `MELODY`'s rhythm, journal/D-047,
//! revisions of 2026-11-27).
//!
//! A beat holds four ranks drawn once: to play, to tie, its duration's
//! weight and to be accented. The play, tie and accent ranks are compared to
//! `DENSITY`, `LEGATO` and `ACCENTS` as they read, so those act at once and
//! keep the same steps first; the weight is what [`super::timing`] shares a
//! group's periods by. Each step the clock reaches
//! may be drawn anew first, with a chance.
//!
//! Every draw comes from one xorshift generator seeded the same at start, so
//! a run replays exactly, on every backend.

use super::timing::{MIDDLE_WEIGHT, Ticks};

/// The most steps a pattern has.
pub const MAX_STEPS: usize = 32;

/// Every step's ranks: what a patch keeps of a pattern beside the settings
/// (journal/D-050), serialised by `postcard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ranks {
    /// Each step's play rank, compared with `DENSITY`.
    pub plays: [u8; MAX_STEPS],
    /// Each step's tie rank, compared with `LEGATO`.
    pub ties: [u8; MAX_STEPS],
    /// Each step's duration weight, shared by `GROUP` and `VARIATION`.
    pub weights: [u8; MAX_STEPS],
    /// Each step's duration of its own, in 48ths of a clock period plus
    /// one, 0 for one shared by weight: a duration of nothing is kept as 1.
    pub durations: [u16; MAX_STEPS],
    /// Each step's accent rank, compared with `ACCENTS`.
    pub accents: [u8; MAX_STEPS],
}

/// The ranks as a patch kept them before the accents (journal/D-058,
/// revision of 2026-12-16): read back with accent ranks drawn, so that
/// `ACCENTS`, absent from such a patch and so at 0 %, accents none until
/// it is raised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
pub struct EarlierRanks {
    plays: [u8; MAX_STEPS],
    ties: [u8; MAX_STEPS],
    weights: [u8; MAX_STEPS],
    durations: [u16; MAX_STEPS],
}

/// The generator's state at start: `MELODY`'s, a fixed odd number.
const SEED: u32 = 0x9E37_79B9;

/// The highest rank a draw gives: [`SILENT`], one above, never plays.
pub const RANK_DRAWN_MAX: u8 = u8::MAX - 1;

/// The rank of a step the editor silenced: never under a threshold, not even
/// at 100 %.
pub const SILENT: u8 = u8::MAX;

/// The rank of a step the editor made play: under every threshold but 0 %.
pub const PLAYING: u8 = 0;

/// The accent rank of a step the editor accented: accented whatever
/// `ACCENTS`, 0 % too, so that an accent placed by hand sounds at start.
/// A drawn accent rank is never this one.
pub const ACCENTED: u8 = 0;

/// The accent rank of a step the editor made plain: never under a
/// threshold, not even at 100 %.
pub const PLAIN: u8 = u8::MAX;

/// The threshold of `percent`, 0 to 100: a rank under it passes; 100 % lets
/// every drawn rank through, not [`SILENT`].
pub(super) fn threshold(percent: u8) -> u16 {
    u16::from(percent.min(100)) * u16::from(u8::MAX) / 100
}

/// What the rhythm is set by, as it reads now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rhythm {
    /// The share of the steps that play, in percent.
    pub density: u8,
    /// The share of the played steps that tie to the one before, in
    /// percent.
    pub legato: u8,
    /// The share of the played steps accented, in percent.
    pub accents: u8,
}

impl Rhythm {
    /// Every step plays, none ties, none is accented: a gate at every
    /// clock.
    pub const DEFAULT: Self = Self {
        density: 100,
        legato: 0,
        accents: 0,
    };
}

/// One step's rhythm: its rank to play, its rank to tie, its duration's
/// weight and its rank to be accented, drawn once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beat {
    /// The step plays when this is under the density's threshold.
    pub play: u8,
    /// A played step ties to the one before when this is under the
    /// legato's threshold.
    pub tie: u8,
    /// Its share of its group's periods, against the others', 0 to 254.
    pub weight: u8,
    /// Its duration of its own, given in the editor, which a draw leaves:
    /// `None` for a share by weight.
    pub fixed: Option<Ticks>,
    /// The step, if it plays, is accented when this is under the accents'
    /// threshold, or is [`ACCENTED`].
    pub accent: u8,
}

impl Beat {
    /// A beat that plays, ties never and lasts as long as any.
    const PLAYING: Self = Self {
        play: PLAYING,
        tie: RANK_DRAWN_MAX,
        weight: MIDDLE_WEIGHT,
        fixed: None,
        accent: PLAIN,
    };

    /// Whether the step plays with `rhythm`.
    #[must_use]
    pub fn plays(self, rhythm: Rhythm) -> bool {
        u16::from(self.play) < threshold(rhythm.density)
    }

    /// Whether the step, if it plays, ties to the step before with `rhythm`.
    #[must_use]
    pub fn ties(self, rhythm: Rhythm) -> bool {
        self.plays(rhythm) && u16::from(self.tie) < threshold(rhythm.legato)
    }

    /// Whether the step, if it plays, is accented with `rhythm`.
    #[must_use]
    pub fn accented(self, rhythm: Rhythm) -> bool {
        self.plays(rhythm) && self.accent_drawn(rhythm)
    }

    /// Whether the step's accent rank passes with `rhythm`, whether it plays
    /// or not: a derived voice that plays in a rest takes its accent
    /// (journal/D-new-weave).
    #[must_use]
    pub fn accent_drawn(self, rhythm: Rhythm) -> bool {
        self.accent == ACCENTED || u16::from(self.accent) < threshold(rhythm.accents)
    }
}

/// The steps' beats, the one reached, and the generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pattern {
    beats: [Beat; MAX_STEPS],
    length: u8,
    /// The step reached last, `None` while armed: before the first clock or
    /// after a reset, the next group starts on the first step.
    position: Option<u8>,
    seed: u32,
}

impl Pattern {
    /// One step, every beat playing, armed, nothing drawn yet: what
    /// [`Self::draw_all`] starts from. A constant, so that the applet is
    /// written in place before it draws (journal/D-057).
    pub(crate) const BLANK: Self = Self {
        beats: [Beat::PLAYING; MAX_STEPS],
        length: 1,
        position: None,
        seed: SEED,
    };

    /// `length` steps (1 to [`MAX_STEPS`]), every beat drawn, armed.
    #[must_use]
    pub fn new(length: u8) -> Self {
        let mut pattern = Self::BLANK;
        pattern.draw_all(length);
        pattern
    }

    /// Sets the length, then draws every beat from the generator's state:
    /// from [`Self::BLANK`], what [`Self::new`] gives.
    pub(crate) fn draw_all(&mut self, length: u8) {
        self.set_length(length);
        self.reroll();
    }

    /// Every step's ranks, as a patch keeps them (journal/D-050).
    #[must_use]
    pub fn ranks(&self) -> Ranks {
        Ranks {
            plays: self.beats.map(|beat| beat.play),
            ties: self.beats.map(|beat| beat.tie),
            weights: self.beats.map(|beat| beat.weight),
            durations: self
                .beats
                .map(|beat| beat.fixed.map_or(0, |Ticks(ticks)| ticks.saturating_add(1))),
            accents: self.beats.map(|beat| beat.accent),
        }
    }

    /// Takes `ranks` back, a weight above the heaviest drawn brought down to
    /// it; the step reached and the draws to come stay.
    pub fn set_ranks(&mut self, ranks: &Ranks) {
        for (index, beat) in self.beats.iter_mut().enumerate() {
            *beat = Beat {
                play: ranks.plays[index],
                tie: ranks.ties[index],
                weight: ranks.weights[index].min(RANK_DRAWN_MAX),
                fixed: ranks.durations[index].checked_sub(1).map(Ticks),
                accent: ranks.accents[index],
            };
        }
    }

    /// Takes ranks a patch kept before the accents back, drawing each
    /// step's accent rank; the step reached and the draws to come stay.
    pub fn set_earlier_ranks(&mut self, earlier: &EarlierRanks) {
        let mut ranks = Ranks {
            plays: earlier.plays,
            ties: earlier.ties,
            weights: earlier.weights,
            durations: earlier.durations,
            accents: [PLAIN; MAX_STEPS],
        };
        for accent in &mut ranks.accents {
            *accent = self.accent_rank();
        }
        self.set_ranks(&ranks);
    }

    /// Takes `edited`'s beats, keeping the step reached and the draws to
    /// come: what a freeze publishes (journal/D-049).
    pub fn adopt_beats(&mut self, edited: &Self) {
        self.beats = edited.beats;
    }

    /// Steps in the loop.
    #[must_use]
    pub const fn length(&self) -> u8 {
        self.length
    }

    /// Sets the steps in the loop, 1 to [`MAX_STEPS`]; a step past the end
    /// keeps its beat for when the loop grows again.
    pub fn set_length(&mut self, length: u8) {
        self.length = length.clamp(1, u8::try_from(MAX_STEPS).unwrap_or(u8::MAX));
    }

    /// The step reached last, `None` while armed.
    #[must_use]
    pub fn position(&self) -> Option<usize> {
        self.position.map(usize::from)
    }

    /// Arms the pattern.
    pub const fn reset(&mut self) {
        self.position = None;
    }

    /// Moves to step `index`, redrawing its beat first with
    /// `chance_percent`. Nothing past the last step.
    pub fn enter(&mut self, index: usize, chance_percent: u8) {
        let Ok(position) = u8::try_from(index) else {
            return;
        };
        if index >= MAX_STEPS {
            return;
        }
        self.position = Some(position);
        if self.roll(chance_percent) {
            self.redraw(index);
        }
    }

    /// The step after `index` in the loop, the first after the last.
    #[must_use]
    pub fn after(&self, index: usize) -> usize {
        if index + 1 < usize::from(self.length) {
            index + 1
        } else {
            0
        }
    }

    /// Step `index`'s beat; one that plays past the last.
    #[must_use]
    pub fn beat(&self, index: usize) -> Beat {
        self.beats.get(index).copied().unwrap_or(Beat::PLAYING)
    }

    /// Every step's duration weight, those past the loop too.
    #[must_use]
    pub fn weights(&self) -> [u8; MAX_STEPS] {
        self.beats.map(|beat| beat.weight)
    }

    /// Makes step `index` play (`true`) or keep silent, whatever the density
    /// but 0 %; nothing past the last step.
    pub fn set_plays(&mut self, index: usize, plays: bool) {
        if let Some(beat) = self.beats.get_mut(index) {
            beat.play = if plays { PLAYING } else { SILENT };
        }
    }

    /// Makes step `index` accented (`true`) or plain whenever it plays,
    /// whatever `ACCENTS`; nothing past the last step.
    pub fn set_accented(&mut self, index: usize, accented: bool) {
        if let Some(beat) = self.beats.get_mut(index) {
            beat.accent = if accented { ACCENTED } else { PLAIN };
        }
    }

    /// Every step's duration of its own, those past the loop too.
    #[must_use]
    pub fn fixed(&self) -> [Option<Ticks>; MAX_STEPS] {
        self.beats.map(|beat| beat.fixed)
    }

    /// Gives step `index` a duration of its own, or `None` to share by
    /// weight; nothing past the last step.
    pub fn set_fixed(&mut self, index: usize, fixed: Option<Ticks>) {
        if let Some(beat) = self.beats.get_mut(index) {
            beat.fixed = fixed;
        }
    }

    /// Sets step `index`'s weight, at most the heaviest drawn; nothing past
    /// the last step.
    pub fn set_weight(&mut self, index: usize, weight: u8) {
        if let Some(beat) = self.beats.get_mut(index) {
            beat.weight = weight.min(RANK_DRAWN_MAX);
        }
    }

    /// Draws every step's beat anew.
    pub fn reroll(&mut self) {
        for index in 0..MAX_STEPS {
            self.redraw(index);
        }
    }

    /// Draws step `index`'s beat anew: an even rank to play, to tie, to
    /// weigh its duration and to be accented; a duration given in the editor
    /// stays.
    pub fn redraw(&mut self, index: usize) {
        if index >= MAX_STEPS {
            return;
        }
        let play = self.rank();
        let tie = self.rank();
        let weight = self.rank();
        let accent = self.accent_rank();
        let fixed = self.beats[index].fixed;
        self.beats[index] = Beat {
            play,
            tie,
            weight,
            fixed,
            accent,
        };
    }

    /// An even rank, 0 to [`RANK_DRAWN_MAX`].
    fn rank(&mut self) -> u8 {
        let rank = self.random() % (u32::from(RANK_DRAWN_MAX) + 1);
        u8::try_from(rank).unwrap_or(RANK_DRAWN_MAX)
    }

    /// An even accent rank, 1 to [`RANK_DRAWN_MAX`]: never [`ACCENTED`].
    fn accent_rank(&mut self) -> u8 {
        let rank = 1 + self.random() % u32::from(RANK_DRAWN_MAX);
        u8::try_from(rank).unwrap_or(RANK_DRAWN_MAX)
    }

    /// Whether a step with `chance_percent` is redrawn.
    fn roll(&mut self, chance_percent: u8) -> bool {
        match chance_percent {
            0 => false,
            100.. => true,
            chance => self.random() % 100 < u32::from(chance),
        }
    }

    /// The next state of the xorshift generator.
    const fn random(&mut self) -> u32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        x
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_STEPS, Pattern, Rhythm};

    #[test]
    fn the_density_lets_more_steps_play_the_same_ones_first() {
        let pattern = Pattern::new(16);
        let playing = |density| {
            let rhythm = Rhythm {
                density,
                ..Rhythm::DEFAULT
            };
            core::array::from_fn::<bool, 16, _>(|index| pattern.beat(index).plays(rhythm))
        };
        let count = |steps: [bool; 16]| steps.iter().filter(|&&plays| plays).count();
        let (sparse, dense) = (playing(30), playing(70));
        assert!(count(sparse) < count(dense));
        assert!(
            sparse
                .iter()
                .zip(dense)
                .all(|(&sparse, dense)| !sparse || dense)
        );
        assert_eq!(count(playing(100)), 16);
        assert_eq!(count(playing(0)), 0);
    }

    #[test]
    fn the_accents_mark_more_played_steps_the_same_ones_first() {
        let pattern = Pattern::new(16);
        let accented = |accents, density| {
            let rhythm = Rhythm {
                density,
                accents,
                ..Rhythm::DEFAULT
            };
            core::array::from_fn::<bool, 16, _>(|index| pattern.beat(index).accented(rhythm))
        };
        let count = |steps: [bool; 16]| steps.iter().filter(|&&accented| accented).count();
        let (sparse, dense) = (accented(30, 100), accented(70, 100));
        assert!(count(sparse) < count(dense));
        assert!(
            sparse
                .iter()
                .zip(dense)
                .all(|(&sparse, dense)| !sparse || dense)
        );
        assert_eq!(count(accented(100, 100)), 16);
        assert_eq!(count(accented(0, 100)), 0);
        assert_eq!(count(accented(100, 0)), 0, "a rest is never accented");
    }

    #[test]
    fn the_editor_can_silence_a_step_even_at_full_density() {
        let mut pattern = Pattern::new(4);
        pattern.set_plays(2, false);
        assert!(!pattern.beat(2).plays(Rhythm::DEFAULT));
        pattern.set_plays(2, true);
        assert!(pattern.beat(2).plays(Rhythm {
            density: 1,
            ..Rhythm::DEFAULT
        }));
    }

    #[test]
    fn no_chance_keeps_the_beats_full_chance_changes_them() {
        let mut pattern = Pattern::new(8);
        let before = pattern.ranks();
        for step in 0..8 {
            pattern.enter(step, 0);
        }
        assert_eq!(pattern.ranks(), before);
        for step in 0..8 {
            pattern.enter(step, 100);
        }
        assert_ne!(pattern.ranks(), before);
        assert_eq!(pattern.position(), Some(7));
    }

    #[test]
    fn the_ranks_come_back_as_they_were_saved() {
        let mut pattern = Pattern::new(8);
        let mut ranks = pattern.ranks();
        ranks.weights[3] = u8::MAX;
        ranks.accents[6] = 7;
        pattern.set_fixed(5, Some(super::Ticks(36)));
        pattern.set_fixed(2, Some(super::Ticks(0)));
        ranks.durations = pattern.ranks().durations;
        pattern.set_fixed(2, None);
        pattern.reroll();
        pattern.set_ranks(&ranks);
        assert_eq!(pattern.fixed()[2], Some(super::Ticks(0)), "nothing given");
        assert_eq!(pattern.fixed()[1], None, "a share by weight");
        assert_eq!(pattern.beat(3).weight, u8::MAX - 1, "the heaviest drawn");
        assert_eq!(pattern.fixed()[5], Some(super::Ticks(36)));
        assert_eq!(pattern.ranks().plays, ranks.plays);
        assert_eq!(pattern.ranks().accents, ranks.accents);
        assert_eq!(pattern.weights().len(), MAX_STEPS);
        pattern.reroll();
        assert_eq!(
            pattern.fixed()[5],
            Some(super::Ticks(36)),
            "a draw leaves it"
        );
    }
}
