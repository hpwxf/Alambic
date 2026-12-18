//! What several applets share, defined once: settings that mean the same in
//! each (their range, their detent, how an input moves them, how the screen
//! writes them) and the helpers around them. No applet lives here, so
//! `cargo xtask size` counts this directory as shared code, whatever is
//! added to it.
//!
//! * [`note`]: `NOTE`, C1 to C8, its pitch at one volt per octave
//!   (`TONE`, `SUPERSAW`, `ACIDITY`; note names for `MELODY` too);
//! * [`level`]: `LEVEL`, a peak of 0 to 3 V (`TONE`, `SUPERSAW`, `ACIDITY`,
//!   `ENTROPIC`);
//! * [`amount`]: an amount from 0 to 100 %, 20 % a volt (`SUPERSAW`'s
//!   `DETUNE` and `MIX`, `ACIDITY`'s filter and accent, `ENTROPIC`'s shapes
//!   and resonances);
//! * [`shape`]: `SHAPE` and `WIDTH`, a sawtooth blended into a pulse, and
//!   the waveform drawn beside `SHAPE` (`SUPERSAW`, `ACIDITY`);
//! * [`marks`]: seven bars beside a value, where the setting puts values
//!   drawn evenly (`WEAVE`'s `FLOW`, `VARIATION`; the window of `NOTES`
//!   and `MELODY`);
//! * [`steps`]: the playhead, a pulse on a port and the screen's signed
//!   values (`NOTES`, `WEAVE`);
//! * [`row`]: a row of a list of settings, its label, value and input
//!   (`CONTOUR`, `ENTROPIC`, `ACIDITY`, `SUPERSAW`, `MORTAR`, `WEAVE`,
//!   `CATALYST`, `RATCHET`, `RECORDER`);
//! * [`title`]: the title bar's step reached and tempo (`NOTES`, `MELODY`,
//!   `WEAVE`, `CATALYST`, `RATCHET`).

pub mod amount;
pub mod level;
pub mod marks;
pub mod note;
pub mod row;
pub mod shape;
pub mod steps;
pub mod title;
