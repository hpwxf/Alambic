//! The Catalyst applet (journal/D-new-catalyst-applet): four trigger lanes
//! derived from one pattern, with accents, in the style of the Multi
//! Repetitor.
//!
//! `PRIME` picks a pattern in a bank ([`bank`]); each lane derives its own
//! from it by its `FACTOR`, and a hit is accented when the neighbouring
//! lane hits too ([`lanes`]).

pub mod bank;
pub mod lanes;
