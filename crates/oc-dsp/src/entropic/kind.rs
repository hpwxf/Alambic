//! What each program's parameters decide, a variant per program
//! (journal/D-061): an enum, so that a lane's coefficients take the room of
//! the largest program's, not of all of them together. The voice holds a
//! copy a slot, and the real-time path builds those on the stack at start.

use super::{OSCILLATORS, Program};

/// The weights of a uniform, a Gaussian and a binary draw, which `DIST`
/// mixes: `[1, 0, 0]` for a uniform noise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dist(pub(crate) [f32; 3]);

impl Dist {
    /// Every draw uniform.
    pub(crate) const UNIFORM: Self = Self([1.0, 0.0, 0.0]);
}

/// `PRIMES`: the steps, the weights of the squares after the first (each
/// fades in over a sixth of the shape), and the gain that brings the sum
/// back to full scale. The weights are prepared here, not per sample: they
/// depend on the shape alone, and holding them within `0..=1` per sample
/// took fifteen floating-point comparisons (issue #104).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Primes {
    pub(crate) steps: [u32; OSCILLATORS],
    pub(crate) weights: [f32; OSCILLATORS - 1],
    pub(crate) gain: f32,
}

/// `FM`: the carrier's and the modulator's steps, and the index in turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fm {
    pub(crate) carrier: u32,
    pub(crate) modulator: u32,
    pub(crate) index: f32,
}

/// A program clocked at its frequency with one amount: `S&H`'s smoothing,
/// `WALK`'s spread, `DUST`'s ring (the step then the chance of an
/// impulse), `CHAOS`'s `r`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Clock {
    pub(crate) step: u32,
    pub(crate) amount: f32,
}

/// `LFSR`: its clock, its feedback and its length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Register {
    pub(crate) step: u32,
    pub(crate) taps: u16,
    pub(crate) mask: u16,
}

/// `GRIT`: the chance of an impulse per sample, as a fraction of `2^32`,
/// and the distribution of its levels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Impulses {
    pub(crate) chance: u32,
    pub(crate) dist: Dist,
}

/// `COLOR`: its sample and hold's clock, if held; its brown noise's
/// integrator; the two named slopes it lies between and how far; the
/// distribution of its draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Colour {
    pub(crate) held: Option<u32>,
    pub(crate) leak: f32,
    pub(crate) gain: f32,
    pub(crate) pair: u8,
    pub(crate) fade: f32,
    pub(crate) dist: Dist,
}

/// `BAND`: the carrier's step, the low-pass's coefficient and the gain
/// that brings it to full scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Band {
    pub(crate) step: u32,
    pub(crate) coefficient: f32,
    pub(crate) gain: f32,
}

/// `METAL`: each resonator's prewarped gain and `1 / (1 + g (g + k))`,
/// their damping `k`, and the gain that brings the sum to full scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Metal {
    pub(crate) bank: [[f32; 2]; OSCILLATORS],
    pub(crate) damping: f32,
    pub(crate) gain: f32,
}

/// `VELVET`: the grid's step and its period in samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Velvet {
    pub(crate) step: u32,
    pub(crate) period: u32,
}

/// `BYTE`: the counter's clock and the formula.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Byte {
    pub(crate) step: u32,
    pub(crate) formula: u8,
}

/// A program's own coefficients: a variant per program.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    /// Six detuned squares' steps.
    Cluster([u32; OSCILLATORS]),
    /// Six detuned sawtooths' steps.
    Saws([u32; OSCILLATORS]),
    Primes(Primes),
    /// The two squares' steps.
    Ring([u32; 2]),
    /// Each square's step while the other is high, then low: the first's,
    /// then the second's.
    CrossMod([[u32; 2]; 2]),
    Fm(Fm),
    SampleHold(Clock),
    Walk(Clock),
    Lfsr(Register),
    Dust(Clock),
    Grit(Impulses),
    Color(Colour),
    Band(Band),
    Metal(Metal),
    Chaos(Clock),
    Velvet(Velvet),
    Byte(Byte),
}

impl Kind {
    /// The program it is.
    pub(crate) const fn program(&self) -> Program {
        match self {
            Self::Cluster(_) => Program::Cluster,
            Self::Saws(_) => Program::Saws,
            Self::Primes(_) => Program::Primes,
            Self::Ring(_) => Program::Ring,
            Self::CrossMod(_) => Program::CrossMod,
            Self::Fm(_) => Program::Fm,
            Self::SampleHold(_) => Program::SampleHold,
            Self::Walk(_) => Program::Walk,
            Self::Lfsr(_) => Program::Lfsr,
            Self::Dust(_) => Program::Dust,
            Self::Grit(_) => Program::Grit,
            Self::Color(_) => Program::Color,
            Self::Band(_) => Program::Band,
            Self::Metal(_) => Program::Metal,
            Self::Chaos(_) => Program::Chaos,
            Self::Velvet(_) => Program::Velvet,
            Self::Byte(_) => Program::Byte,
        }
    }
}
