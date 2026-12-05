//! `ENTROPIC`'s DSP, in [`oc_dsp::entropic`]: compiled for speed in a crate
//! of its own, while the applet compiles for size (journal/D-038, D-061).
//! Re-exported here, where the applet and its generator name it.

pub use oc_dsp::entropic::*;
