//! Keeps the definition of done in one place (journal/D-017, R6).
//!
//! `xtask::ci::STEPS` is the list; `.github/workflows/ci.yml` replays it and `AGENTS.md` copies it. Kept equal by
//! hand, they drifted twice; this test fails at the change that parts them. The workflow's jobs may run the same
//! command twice (the tests on Linux, and on macOS on demand): what counts is the set of commands.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use xtask::ci::STEPS;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The commands of the workflow's `run:` keys: plain, folded (`>`, joined on one line) or literal (`|`, one command
/// per line). Comments and blank lines are skipped.
fn workflow_commands(yaml: &str) -> BTreeSet<String> {
    let lines: Vec<&str> = yaml.lines().collect();
    let mut commands = BTreeSet::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let Some((indent, value)) = line.split_once("run:") else {
            continue;
        };
        if !indent.trim().is_empty() && indent.trim() != "-" {
            continue;
        }
        let value = value.trim();
        if value != ">" && value != "|" {
            commands.insert(normalise(value));
            continue;
        }
        let key_indent = line.len() - line.trim_start().len();
        let mut block = Vec::new();
        while i < lines.len() {
            let next = lines[i];
            let next_indent = next.len() - next.trim_start().len();
            if !next.trim().is_empty() && next_indent <= key_indent {
                break;
            }
            block.push(next.trim());
            i += 1;
        }
        if value == ">" {
            commands.insert(normalise(&block.join(" ")));
        } else {
            commands.extend(
                block
                    .iter()
                    .filter(|command| !command.is_empty() && !command.starts_with('#'))
                    .map(|command| normalise(command)),
            );
        }
    }
    commands
}

/// The commands of `AGENTS.md`'s definition of done: the first `sh` block after its "**Definition of done**".
fn agents_commands(agents: &str) -> BTreeSet<String> {
    let after = agents
        .split_once("**Definition of done**")
        .expect("AGENTS.md has a definition of done")
        .1;
    let block = after
        .split_once("```sh\n")
        .expect("the definition of done has an sh block")
        .1
        .split_once("```")
        .expect("the sh block ends")
        .0;
    block
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(normalise)
        .collect()
}

fn normalise(command: &str) -> String {
    command.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn steps() -> BTreeSet<String> {
    STEPS.iter().map(|step| normalise(step)).collect()
}

#[test]
fn the_workflow_runs_exactly_the_steps() {
    let yaml = fs::read_to_string(workspace().join(".github/workflows/ci.yml")).unwrap();
    assert_eq!(
        workflow_commands(&yaml),
        steps(),
        "ci.yml and xtask::ci::STEPS differ: change both"
    );
}

#[test]
fn agents_md_lists_exactly_the_steps() {
    let agents = fs::read_to_string(workspace().join("AGENTS.md")).unwrap();
    assert_eq!(
        agents_commands(&agents),
        steps(),
        "AGENTS.md's definition of done and xtask::ci::STEPS differ: change both"
    );
}

#[test]
fn the_parser_reads_every_form_of_run() {
    let yaml = "jobs:\n  a:\n    steps:\n      - run: cargo fmt\n      - name: x\n        run: >\n          cargo clippy\n          --target t\n      - name: y\n        run: |\n          cargo xtask build\n          # a comment\n          cargo xtask size\n      - uses: z\n";
    let expected: BTreeSet<String> = [
        "cargo fmt",
        "cargo clippy --target t",
        "cargo xtask build",
        "cargo xtask size",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(workflow_commands(yaml), expected);
}
