//! An applet's output ports (journal/D-046), their names bounded.
//!
//! In a module of its own so that an applet, which could reach the private
//! fields of `apps`, builds one through its constructors only.

use super::MAX_OUTPUT_PORTS;
use crate::gfx::pictogram::Pictogram;
use crate::platform::MilliVolts;

/// What an output port carries (journal/D-048).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortSignal {
    /// A level: a pitch, a gate, a modulation. An assignment or an input
    /// port can read it, as it is at the tick. Its jack holds it from one
    /// tick to the next, or carries it smoother, rendered at the audio rate
    /// (`ACIDITY`'s `ENV`, [`App::level`](super::App::level)).
    Cv,
    /// A sound, rendered at the audio rate: nothing for a control to read.
    Audio,
}

impl PortSignal {
    /// The pictogram the routing page shows beside an output carrying it,
    /// on the module and in the browser page alike.
    #[must_use]
    pub const fn pictogram(self) -> Pictogram {
        match self {
            Self::Cv => Pictogram::CV,
            Self::Audio => Pictogram::AUDIO,
        }
    }
}

/// One output an applet writes, which its route sends to a jack or nowhere
/// (journal/D-046): a lane of its sound, or a level of its own when it has
/// more of them than lanes ([`App::output_ports`](super::App::output_ports)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port {
    name: &'static str,
    signal: PortSignal,
    routed: bool,
}

impl Port {
    /// The most letters a port's name has, so that no screen has to cut it
    /// (`=1:NOTE`, journal/D-048); beside a setting's value there is only
    /// room for two characters (`+1:NO`).
    ///
    /// A longer one does not compile, in a constant as every applet's are:
    ///
    /// ```
    /// # use oc_core::apps::Port;
    /// const PORT: Port = Port::cv("RAND");
    /// ```
    ///
    /// ```compile_fail
    /// # use oc_core::apps::Port;
    /// const PORT: Port = Port::cv("RANDOM");
    /// ```
    pub const NAME_LETTERS: usize = 4;

    /// A port named `name` that carries a level.
    #[must_use]
    pub const fn cv(name: &'static str) -> Self {
        Self::new(name, PortSignal::Cv)
    }

    /// A port named `name` that carries a sound.
    #[must_use]
    pub const fn audio(name: &'static str) -> Self {
        Self::new(name, PortSignal::Audio)
    }

    /// The same, which starts routed nowhere and leaves the free jacks to
    /// the others, of its applet and of the next: `CATALYST`'s `LOOP`,
    /// and every lane but the first.
    #[must_use]
    pub const fn unrouted(self) -> Self {
        Self {
            routed: false,
            ..self
        }
    }

    /// Whether it takes a free jack, if one is left, when its applet starts
    /// ([`Self::unrouted`]).
    #[must_use]
    pub const fn starts_routed(&self) -> bool {
        self.routed
    }

    /// The name its routing page shows, of [`Self::NAME_LETTERS`] at most.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// What it carries.
    #[must_use]
    pub const fn signal(&self) -> PortSignal {
        self.signal
    }

    /// A port, its name within the bound.
    const fn new(name: &'static str, signal: PortSignal) -> Self {
        assert!(
            name.len() <= Self::NAME_LETTERS,
            "an output's name has four letters at most"
        );
        Self {
            name,
            signal,
            routed: true,
        }
    }
}

/// The level each output port of an instance carries, by its rank: 0 V for
/// one that carries sound, and past its last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortLevels([MilliVolts; MAX_OUTPUT_PORTS]);

impl PortLevels {
    /// Every port at 0 V.
    pub const REST: Self = Self([0; MAX_OUTPUT_PORTS]);

    /// The level `of` gives for each port, by its rank.
    pub fn of(of: impl FnMut(usize) -> MilliVolts) -> Self {
        Self(core::array::from_fn(of))
    }

    /// Port `port`'s level, 0 V past the last: a longer port list must not
    /// stop the module.
    #[must_use]
    pub fn get(&self, port: usize) -> MilliVolts {
        self.0.get(port).copied().unwrap_or(0)
    }

    /// Every level, in the order of the ports.
    #[must_use]
    pub const fn to_array(self) -> [MilliVolts; MAX_OUTPUT_PORTS] {
        self.0
    }
}
