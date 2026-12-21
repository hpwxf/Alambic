//! The commands of the definition of done (journal/D-001, D-017): one list, run in order by `cargo xtask ci`, copied
//! by `AGENTS.md` and replayed by `.github/workflows/ci.yml`. `tests/ci_steps.rs` fails when either copy differs, so
//! the local check and CI cannot drift apart again (journal/D-017, R6).

/// Each command as a contributor would type it, cheapest first: `cargo xtask ci` stops at the first failure.
pub const STEPS: &[&str] = &[
    "cargo fmt --all -- --check",
    "cargo xtask deps",
    "cargo xtask adr check",
    "cargo clippy --all-targets --all-features -- -D warnings",
    "cargo clippy --package oc-firmware --package oc-board --package oc-realtime --target thumbv7em-none-eabihf -- -D warnings",
    "cargo clippy --package oc-websim --target wasm32-unknown-unknown -- -D warnings",
    "cargo test --all-features",
    // The core alone, without the formats of the releases before: only the
    // current ones read (journal/D-new-format-support).
    "cargo test --package oc-core --no-default-features",
    "cargo clippy --package oc-core --all-targets --no-default-features -- -D warnings",
    "cargo xtask build",
    "cargo xtask size",
    "cargo xtask hex",
    "cargo xtask flash --dry-run",
    "cargo bench --no-run",
];

/// The arguments of `step` after `cargo`, split on whitespace: no step quotes an argument.
///
/// # Panics
/// If `step` does not start with `cargo`, which `STEPS` never does (checked by a test).
#[must_use]
pub fn cargo_args(step: &str) -> Vec<&str> {
    let mut words = step.split_whitespace();
    assert_eq!(
        words.next(),
        Some("cargo"),
        "a step is a cargo command: {step}"
    );
    words.collect()
}

#[cfg(test)]
mod tests {
    use super::{STEPS, cargo_args};

    #[test]
    fn every_step_is_a_cargo_command() {
        for step in STEPS {
            assert!(!cargo_args(step).is_empty(), "{step}");
        }
    }

    #[test]
    fn no_step_sets_rustflags() {
        // `RUSTFLAGS` replaces the target's flags and drops `-Tt4link.x` (journal/D-004).
        assert!(STEPS.iter().all(|step| !step.contains("RUSTFLAGS")));
    }
}
