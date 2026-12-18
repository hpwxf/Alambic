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
    /// What the editor set on each step, over its drawn ranks.
    pub edits: Edits,
}

/// What the editor set on a step, over its drawn beat (journal/D-new-weave):
/// the first voice plays the step as the edit says, the other voices read
/// the drawn ranks under it, swayed by the edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Nothing: the step as drawn.
    Drawn,
    /// Plays plain, at any `DENSITY` but 0 % and any `ACCENTS`.
    Normal,
    /// Plays accented, at any `DENSITY` but 0 % and any `ACCENTS`.
    Accent,
    /// Rests, at any `DENSITY`.
    Silence,
}

impl Edit {
    /// Its two bits, in [`Marks`] and [`Edits`].
    const fn bits(self) -> u16 {
        match self {
            Self::Drawn => 0,
            Self::Normal => 1,
            Self::Accent => 2,
            Self::Silence => 3,
        }
    }

    /// The edit of the two low bits of `bits`.
    const fn from_bits(bits: u16) -> Self {
        match bits & 0b11 {
            0 => Self::Drawn,
            1 => Self::Normal,
            2 => Self::Accent,
            _ => Self::Silence,
        }
    }

    /// `drawn` as the first voice plays it under this edit.
    #[must_use]
    pub const fn over(self, drawn: Beat) -> Beat {
        match self {
            Self::Drawn => drawn,
            Self::Normal => Beat {
                play: PLAYING,
                accent: PLAIN,
                ..drawn
            },
            Self::Accent => Beat {
                play: PLAYING,
                accent: ACCENTED,
                ..drawn
            },
            Self::Silence => Beat {
                play: SILENT,
                ..drawn
            },
        }
    }
}

/// Every step's [`Edit`], two bits each: what a patch keeps of the editor's
/// work, beside the drawn ranks it lies over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Edits(u64);

impl Edits {
    /// No step edited.
    pub const NONE: Self = Self(0);

    /// Step `index`'s edit; [`Edit::Drawn`] past the last.
    #[must_use]
    pub fn get(self, index: usize) -> Edit {
        if index >= MAX_STEPS {
            return Edit::Drawn;
        }
        let bits = (self.0 >> (2 * index)) & 0b11;
        Edit::from_bits(u16::try_from(bits).unwrap_or(0))
    }

    /// Sets step `index`'s edit; nothing past the last.
    pub fn set(&mut self, index: usize, edit: Edit) {
        if index >= MAX_STEPS {
            return;
        }
        let shift = 2 * index;
        self.0 = (self.0 & !(0b11 << shift)) | (u64::from(edit.bits()) << shift);
    }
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
    /// The step, if it plays, is accented when this is under the accents'
    /// threshold, or is [`ACCENTED`].
    pub accent: u8,
    /// Its duration of its own and its edit, which the editor sets.
    marks: Marks,
}

/// A step's duration of its own and its edit, in two bytes, so that a
/// [`Beat`] takes six and the largest applet stays small (journal/D-038):
/// the duration in ticks plus one in the low eleven bits, 0 for a share by
/// weight, the [`Edit`] in the next two, three bits spare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Marks(u16);

impl Marks {
    /// The bits of the duration.
    const FIXED: u16 = (1 << 11) - 1;

    /// Where the edit's bits start.
    const EDIT_SHIFT: u32 = 11;

    /// No duration of its own, no edit.
    const NONE: Self = Self(0);

    /// The longest duration it keeps, in ticks: past a group of 32 periods
    /// of 48 ticks, the longest the editor gives.
    const LONGEST: u16 = Self::FIXED - 1;

    /// Its duration of its own, `None` for a share by weight.
    const fn fixed(self) -> Option<Ticks> {
        match self.0 & Self::FIXED {
            0 => None,
            kept => Some(Ticks(kept - 1)),
        }
    }

    /// With `fixed` as its duration, at most [`Self::LONGEST`].
    const fn with_fixed(self, fixed: Option<Ticks>) -> Self {
        let kept = match fixed {
            None => 0,
            Some(Ticks(ticks)) if ticks > Self::LONGEST => Self::LONGEST + 1,
            Some(Ticks(ticks)) => ticks + 1,
        };
        Self((self.0 & !Self::FIXED) | kept)
    }

    /// Its edit.
    const fn edit(self) -> Edit {
        Edit::from_bits(self.0 >> Self::EDIT_SHIFT)
    }

    /// With `edit` as its edit.
    const fn with_edit(self, edit: Edit) -> Self {
        Self((self.0 & Self::FIXED) | (edit.bits() << Self::EDIT_SHIFT))
    }
}

impl Beat {
    /// A beat that plays, ties never and lasts as long as any.
    const PLAYING: Self = Self {
        play: PLAYING,
        tie: RANK_DRAWN_MAX,
        weight: MIDDLE_WEIGHT,
        accent: PLAIN,
        marks: Marks::NONE,
    };

    /// A beat of these drawn ranks, no duration of its own, no edit.
    #[must_use]
    pub const fn drawn(play: u8, tie: u8, weight: u8, accent: u8) -> Self {
        Self {
            play,
            tie,
            weight,
            accent,
            marks: Marks::NONE,
        }
    }

    /// Its duration of its own, given in the editor, which a draw leaves:
    /// `None` for a share by weight.
    #[must_use]
    pub const fn fixed(self) -> Option<Ticks> {
        self.marks.fixed()
    }

    /// What the editor set on it, over its draw.
    #[must_use]
    pub const fn edit(self) -> Edit {
        self.marks.edit()
    }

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
        self.plays(rhythm)
            && (self.accent == ACCENTED || u16::from(self.accent) < threshold(rhythm.accents))
    }
}

/// The steps' beats, the one reached, and the generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pattern {
    /// Each step's beat as drawn, with what the editor set over it.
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
            durations: self.beats.map(|beat| {
                beat.fixed()
                    .map_or(0, |Ticks(ticks)| ticks.saturating_add(1))
            }),
            accents: self.beats.map(|beat| beat.accent),
            edits: {
                let mut edits = Edits::NONE;
                for (index, beat) in self.beats.iter().enumerate() {
                    edits.set(index, beat.edit());
                }
                edits
            },
        }
    }

    /// Takes `ranks` back and the edits over them, a rank outside the drawn
    /// ones brought within them; the step reached and the draws to come
    /// stay.
    pub fn set_ranks(&mut self, ranks: &Ranks) {
        for (index, beat) in self.beats.iter_mut().enumerate() {
            // Drawn ranks only: what the editor sets is in the edits.
            *beat = Beat {
                play: ranks.plays[index].min(RANK_DRAWN_MAX),
                tie: ranks.ties[index],
                weight: ranks.weights[index].min(RANK_DRAWN_MAX),
                accent: ranks.accents[index].clamp(1, RANK_DRAWN_MAX),
                marks: Marks::NONE
                    .with_fixed(ranks.durations[index].checked_sub(1).map(Ticks))
                    .with_edit(ranks.edits.get(index)),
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
            edits: Edits::NONE,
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

    /// Step `index`'s beat as the first voice plays it, its edit over its
    /// draw; one that plays past the last.
    #[must_use]
    pub fn beat(&self, index: usize) -> Beat {
        self.edit(index).over(self.drawn(index))
    }

    /// Step `index`'s beat as drawn, its edit taken off: what the other
    /// voices read; one that plays past the last.
    #[must_use]
    pub fn drawn(&self, index: usize) -> Beat {
        let beat = self.beats.get(index).copied().unwrap_or(Beat::PLAYING);
        Beat {
            marks: beat.marks.with_edit(Edit::Drawn),
            ..beat
        }
    }

    /// What the editor set on step `index`.
    #[must_use]
    pub fn edit(&self, index: usize) -> Edit {
        self.beats
            .get(index)
            .map_or(Edit::Drawn, |beat| beat.edit())
    }

    /// Every step's duration weight, those past the loop too.
    #[must_use]
    pub fn weights(&self) -> [u8; MAX_STEPS] {
        self.beats.map(|beat| beat.weight)
    }

    /// Sets what the editor holds over step `index`'s draw, which stays
    /// under it; nothing past the last step.
    pub fn set_edit(&mut self, index: usize, edit: Edit) {
        if let Some(beat) = self.beats.get_mut(index) {
            beat.marks = beat.marks.with_edit(edit);
        }
    }

    /// Every step's duration of its own, those past the loop too.
    #[must_use]
    pub fn fixed(&self) -> [Option<Ticks>; MAX_STEPS] {
        self.beats.map(Beat::fixed)
    }

    /// Gives step `index` a duration of its own, or `None` to share by
    /// weight; nothing past the last step.
    pub fn set_fixed(&mut self, index: usize, fixed: Option<Ticks>) {
        if let Some(beat) = self.beats.get_mut(index) {
            beat.marks = beat.marks.with_fixed(fixed);
        }
    }

    /// Sets step `index`'s weight, at most the heaviest drawn; nothing past
    /// the last step.
    pub fn set_weight(&mut self, index: usize, weight: u8) {
        if let Some(beat) = self.beats.get_mut(index) {
            beat.weight = weight.min(RANK_DRAWN_MAX);
        }
    }

    /// Gives every step back as drawn, its draw kept: no edit over it, no
    /// duration of its own, those past the loop too.
    pub fn unedit(&mut self) {
        for index in 0..MAX_STEPS {
            self.set_edit(index, Edit::Drawn);
            self.set_fixed(index, None);
        }
    }

    /// Draws every step's beat anew.
    pub fn reroll(&mut self) {
        for index in 0..MAX_STEPS {
            self.redraw(index);
        }
    }

    /// Draws step `index`'s beat anew: an even rank to play, to tie, to
    /// weigh its duration and to be accented, its edit taken off; a duration
    /// given in the editor stays.
    pub fn redraw(&mut self, index: usize) {
        if index >= MAX_STEPS {
            return;
        }
        let play = self.rank();
        let tie = self.rank();
        let weight = self.rank();
        let accent = self.accent_rank();
        let fixed = self.beats[index].fixed();
        self.beats[index] = Beat {
            play,
            tie,
            weight,
            accent,
            marks: Marks::NONE.with_fixed(fixed),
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
    use super::{Edit, Edits, MAX_STEPS, Pattern, Rhythm};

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
        pattern.set_edit(2, Edit::Silence);
        assert!(!pattern.beat(2).plays(Rhythm::DEFAULT));
        pattern.set_edit(2, Edit::Normal);
        assert!(pattern.beat(2).plays(Rhythm {
            density: 1,
            ..Rhythm::DEFAULT
        }));
    }

    #[test]
    fn an_edit_lies_over_the_drawn_beat_and_comes_off_whole() {
        let mut pattern = Pattern::new(8);
        let drawn = pattern.beat(2);
        for edit in [Edit::Normal, Edit::Accent, Edit::Silence] {
            pattern.set_edit(2, edit);
            assert_eq!(pattern.edit(2), edit);
            assert_eq!(pattern.drawn(2), drawn, "the draw under it kept");
        }
        pattern.set_edit(2, Edit::Drawn);
        assert_eq!(pattern.beat(2), drawn, "the draw back as it was");
    }

    #[test]
    fn a_beat_takes_six_bytes() {
        // Four ranks of a byte, then its duration and its edit in two.
        assert_eq!(core::mem::size_of::<super::Beat>(), 6);
    }

    #[test]
    fn the_marks_keep_a_duration_and_an_edit_apart() {
        use super::{Marks, Ticks};
        let all = [Edit::Drawn, Edit::Normal, Edit::Accent, Edit::Silence];
        let durations = [None, Some(Ticks(0)), Some(Ticks(1)), Some(Ticks(32 * 48))];
        for fixed in durations {
            for edit in all {
                let marks = Marks::NONE.with_fixed(fixed).with_edit(edit);
                assert_eq!((marks.fixed(), marks.edit()), (fixed, edit));
                for other in all {
                    assert_eq!(marks.with_edit(other).fixed(), fixed, "{other:?}");
                }
                for other in durations {
                    assert_eq!(marks.with_fixed(other).edit(), edit, "{other:?}");
                }
            }
        }
        let longest = Marks::NONE.with_fixed(Some(Ticks(u16::MAX)));
        assert_eq!(longest.fixed(), Some(Ticks(Marks::LONGEST)), "at most");
    }

    #[test]
    fn the_edits_take_two_bits_a_step() {
        assert_eq!(core::mem::size_of::<Edits>(), 8);
        let all = [Edit::Drawn, Edit::Normal, Edit::Accent, Edit::Silence];
        let mut edits = Edits::NONE;
        for step in 0..MAX_STEPS {
            edits.set(step, all[step % 4]);
        }
        for step in 0..MAX_STEPS {
            assert_eq!(edits.get(step), all[step % 4], "step {step}");
        }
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
        ranks.edits.set(4, Edit::Silence);
        pattern.set_fixed(5, Some(super::Ticks(36)));
        pattern.set_fixed(2, Some(super::Ticks(0)));
        ranks.durations = pattern.ranks().durations;
        pattern.set_fixed(2, None);
        pattern.reroll();
        pattern.set_ranks(&ranks);
        assert_eq!(pattern.fixed()[2], Some(super::Ticks(0)), "nothing given");
        assert_eq!(pattern.edit(4), Edit::Silence, "an edit kept");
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
