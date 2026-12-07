//! `cargo xtask build` refuses a `RUSTFLAGS` set in the environment, even
//! empty, since cargo then drops the target's `-Tt4link.x` (journal/D-004,
//! D-017 R8). Run on the real binary, so the test fails if the check is no
//! longer called, not only if it is wrong. The refusal comes before any build.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::process::Command;

fn build_with(variable: &str, value: &str) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("build")
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env(variable, value)
        .output()
        .unwrap();
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn an_empty_rustflags_stops_the_build() {
    let (success, stderr) = build_with("RUSTFLAGS", "");
    assert!(!success);
    assert!(stderr.contains("RUSTFLAGS is set"), "{stderr}");
}

#[test]
fn an_encoded_rustflags_stops_the_build() {
    let (success, stderr) = build_with("CARGO_ENCODED_RUSTFLAGS", "-Dwarnings");
    assert!(!success);
    assert!(stderr.contains("RUSTFLAGS is set"), "{stderr}");
}
