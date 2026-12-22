//! The stored formats of the releases before, read behind a feature per
//! release and converted to the current ones before anything else sees
//! them (journal/D-077).
//!
//! `formats-X.Y` reads what firmware vX.Y wrote and what was written in
//! development after it, up to the next release. The features add up: each
//! adds its formats to the functions below, the one place that knows which
//! release reads what, so that a release's module (`v0_8`) is added or
//! retired alone. The firmware takes the release before this one by default
//! (`formats-0.9`, with no module yet: v0.9.0's formats are the current
//! ones; v0.9.0 itself left v0.8.0's off), the other backends every one
//! (`all-formats`). The core itself restores
//! only the current formats ([`crate::settings::FORMAT`],
//! [`crate::patch::FORMAT`]).

use crate::patch::Malformed;
use crate::settings::Settings;

#[cfg(feature = "formats-0.8")]
pub mod v0_8;

// A format a release before reads is before the current one: "read here" is
// "older and converted", which the page `VERSION` and the stores ask alone.
const _: () = {
    let mut format = 0_u8;
    loop {
        assert!(
            !(format >= crate::settings::FORMAT && reads_settings(format)),
            "a release's settings formats are before the current one"
        );
        assert!(
            !(format >= crate::patch::FORMAT && reads_patch(format)),
            "a release's patch formats are before the current one"
        );
        if format == u8::MAX {
            break;
        }
        format += 1;
    }
};

/// Whether this build reads settings of `format`, one of a release before,
/// converted: the formats of every release's feature enabled, never the
/// current one.
#[must_use]
pub const fn reads_settings(format: u8) -> bool {
    #[cfg(feature = "formats-0.8")]
    if matches!(format, v0_8::SETTINGS_FORMAT_V5 | v0_8::SETTINGS_FORMAT_V6) {
        return true;
    }
    let _ = format;
    false
}

/// The settings `body` of `format`, one of a release before, converted:
/// `None` for a format this build does not read or bytes that do not read.
#[must_use]
pub(crate) fn convert_settings(format: u8, body: &[u8]) -> Option<Settings> {
    #[cfg(feature = "formats-0.8")]
    if matches!(format, v0_8::SETTINGS_FORMAT_V5 | v0_8::SETTINGS_FORMAT_V6) {
        return v0_8::convert_settings(format, body);
    }
    let _ = (format, body);
    None
}

/// Whether this build reads a patch of `format`, one of a release before,
/// converted; never the current one.
#[must_use]
pub const fn reads_patch(format: u8) -> bool {
    #[cfg(feature = "formats-0.8")]
    if matches!(format, v0_8::FORMAT_SHAPED | v0_8::FORMAT_PORTS_SET) {
        return true;
    }
    let _ = format;
    false
}

/// Rewrites `bytes`, a patch of a release before, as one of the current
/// format into `out`; how many bytes it wrote.
///
/// # Errors
///
/// [`Malformed`] for a format this build does not convert, bytes cut short,
/// or a record too large for `out` once rewritten.
pub fn convert_patch(bytes: &[u8], out: &mut [u8]) -> Result<usize, Malformed> {
    let format = bytes.first().copied().ok_or(Malformed)?;
    #[cfg(feature = "formats-0.8")]
    if matches!(format, v0_8::FORMAT_SHAPED | v0_8::FORMAT_PORTS_SET) {
        return v0_8::convert_patch(bytes, out);
    }
    let _ = (format, out);
    Err(Malformed)
}
