//! The simulator in a browser, heard through Web Audio (journal/D-064).
//!
//! The page's audio worklet instantiates this crate's WebAssembly module,
//! which imports nothing, and drives it through the functions of [`abi`]:
//! the gestures in, a block of samples out, the screen and the levels read
//! back. Everything else is ordinary, host-tested Rust:
//!
//! * [`sim`] — [`WebSim`](sim::WebSim), `oc-sim`'s simulator ticked by the
//!   audio clock, its outputs played at the audio rate;
//! * [`inputs`] — the generators that drive an input when no hand does;
//! * [`map`] — the patch it runs, drawn as a flowchart;
//! * [`patch_file`] — a patch file loaded into it;
//! * [`signals`] — what each source of the patch carries, for the map to
//!   light and the rhythm grid to place;
//! * [`monitor`] — the outputs mixed into two speakers, and their scopes.
//!
//! The only `unsafe` is the `no_mangle` attribute of the exports, in
//! [`abi`].

#![deny(unsafe_code)]

pub mod abi;
pub mod inputs;
pub mod map;
pub mod monitor;
pub mod patch_file;
pub mod signals;
pub mod sim;
