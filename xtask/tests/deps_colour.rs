//! `cargo xtask deps` reads `cargo tree`'s output, which cargo colours even
//! into a pipe when told to: `CARGO_TERM_COLOR=always`, as CI sets it
//! (`ci.yml`), or `CLICOLOR_FORCE=1`. The `(*)` marker then carries escape
//! codes the licence parser rightly refuses (journal/D-065, R2). Run on the
//! real binary, so the test fails if the command stops asking for plain text.
//!
//! It asserts only that the output was read, not that the policy holds: a
//! breach of the policy is `cargo xtask deps`'s to report, and a tree that
//! cannot be fetched offline is not this test's concern.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::process::Command;

/// What `cargo xtask deps` printed on its error output, run with `variable`
/// set to `value` and the other colour setting removed.
fn deps_stderr(variable: &str, value: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("deps")
        .env_remove("CARGO_TERM_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .env(variable, value)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn deps_reads_the_tree_when_cargo_is_told_to_colour() {
    for (variable, value) in [("CARGO_TERM_COLOR", "always"), ("CLICOLOR_FORCE", "1")] {
        let stderr = deps_stderr(variable, value);
        assert!(
            !stderr.contains("cannot read its licence") && !stderr.contains('\u{1b}'),
            "{variable}={value}: the tree was read with escape codes:\n{stderr}"
        );
    }
}
