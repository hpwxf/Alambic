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

/// A command of the workflow, and whether a job- or step-level `if:` makes it
/// conditional (the macOS tests, run on demand only).
#[derive(Debug, PartialEq, Eq)]
struct Run {
    command: String,
    conditional: bool,
}

/// The commands of the workflow's `run:` keys, job by job and step by step:
/// plain (quotes and a trailing comment dropped), folded (`>`, `>-`: joined on
/// one line) or literal (`|`, `|-`: one command per line). Comments and blank
/// lines are skipped.
fn workflow_runs(yaml: &str) -> Vec<Run> {
    let lines: Vec<&str> = yaml.lines().collect();
    let jobs_at = lines
        .iter()
        .position(|line| line.trim_end() == "jobs:")
        .expect("the workflow has jobs");
    let mut runs = Vec::new();
    // Jobs: keys two spaces in; steps: items of a `steps:` list.
    let mut job_start = None;
    for index in jobs_at + 1..=lines.len() {
        let is_job = index == lines.len() || is_key_at(lines[index], 2);
        if is_job {
            if let Some(start) = job_start {
                runs.extend(job_runs(&lines[start..index]));
            }
            job_start = Some(index);
        }
    }
    runs
}

/// Whether `line` is a mapping key exactly `indent` spaces in.
fn is_key_at(line: &str, indent: usize) -> bool {
    indent_of(line) == indent && !line.trim().is_empty() && !line.trim_start().starts_with('#')
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The runs of one job, its first line being the job's key.
fn job_runs(job: &[&str]) -> Vec<Run> {
    let job_if = job
        .iter()
        .any(|line| is_key_at(line, 4) && line.trim_start().starts_with("if:"));
    let mut runs = Vec::new();
    let mut steps: Vec<Vec<&str>> = Vec::new();
    for line in job {
        if line.trim_start().starts_with("- ") {
            steps.push(vec![line]);
        } else if let Some(step) = steps.last_mut() {
            step.push(line);
        }
    }
    for step in steps {
        let key_indent = indent_of(step[0]) + 2;
        let step_if = step.iter().enumerate().any(|(index, line)| {
            let key = if index == 0 {
                line.trim_start().trim_start_matches("- ")
            } else {
                line.trim_start()
            };
            (index == 0 || indent_of(line) == key_indent) && key.starts_with("if:")
        });
        let conditional = job_if || step_if;
        for command in step_commands(&step, key_indent) {
            runs.push(Run {
                command,
                conditional,
            });
        }
    }
    runs
}

/// The commands of one step's `run:` key.
fn step_commands(step: &[&str], key_indent: usize) -> Vec<String> {
    let Some(at) = step.iter().position(|line| {
        let key = line.trim_start().trim_start_matches("- ");
        key.starts_with("run:")
    }) else {
        return Vec::new();
    };
    let value = step[at]
        .trim_start()
        .trim_start_matches("- ")
        .trim_start_matches("run:")
        .trim();
    let block: Vec<&str> = step[at + 1..]
        .iter()
        .take_while(|line| line.trim().is_empty() || indent_of(line) > key_indent)
        .map(|line| line.trim())
        .collect();
    match value {
        ">" | ">-" | ">+" => vec![normalise(&block.join(" "))],
        "|" | "|-" | "|+" => block
            .iter()
            .filter(|command| !command.is_empty() && !command.starts_with('#'))
            .map(|command| normalise(command))
            .collect(),
        plain => {
            let plain = plain.split(" #").next().unwrap_or(plain).trim();
            vec![normalise(
                plain.trim_matches(|quote| quote == '"' || quote == '\''),
            )]
        }
    }
}

/// The commands of `AGENTS.md`'s definition of done, in order: the first `sh` block after its "**Definition of done**".
fn agents_commands(agents: &str) -> Vec<String> {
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
fn every_step_runs_unconditionally_in_the_workflow() {
    let yaml = fs::read_to_string(workspace().join(".github/workflows/ci.yml")).unwrap();
    let runs = workflow_runs(&yaml);
    let unconditional: BTreeSet<String> = runs
        .iter()
        .filter(|run| !run.conditional)
        .map(|run| run.command.clone())
        .collect();
    assert_eq!(
        unconditional,
        steps(),
        "ci.yml's unconditional runs and xtask::ci::STEPS differ: change both"
    );
    for run in runs.iter().filter(|run| run.conditional) {
        assert!(
            steps().contains(&run.command),
            "a conditional job runs `{}`, which is not a step",
            run.command
        );
    }
}

#[test]
fn no_step_may_fail_quietly_or_override_the_flags() {
    let yaml = fs::read_to_string(workspace().join(".github/workflows/ci.yml")).unwrap();
    for line in yaml
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        assert!(
            !line.contains("continue-on-error"),
            "ci.yml: a step that may fail without failing CI: {line}"
        );
        assert!(
            !line.trim_start().starts_with("RUSTFLAGS:")
                && !line.trim_start().starts_with("CARGO_ENCODED_RUSTFLAGS:"),
            "ci.yml sets RUSTFLAGS, which drops the firmware's linker script (journal/D-004): {line}"
        );
    }
}

#[test]
fn agents_md_lists_exactly_the_steps_in_order() {
    let agents = fs::read_to_string(workspace().join("AGENTS.md")).unwrap();
    let expected: Vec<String> = STEPS.iter().map(|step| normalise(step)).collect();
    assert_eq!(
        agents_commands(&agents),
        expected,
        "AGENTS.md's definition of done and xtask::ci::STEPS differ: change both, in the same order"
    );
}

#[test]
fn the_parser_reads_every_form_of_run() {
    let yaml = "on: push\njobs:\n  a:\n    runs-on: x\n    steps:\n      - run: cargo fmt  # format\n      - name: x\n        run: >-\n          cargo clippy\n          --target t\n      - name: y\n        run: |\n          cargo xtask build\n          # a comment\n          cargo xtask size\n      - name: z\n        run: \"cargo hex\"\n        if: always()\n  b:\n    if: inputs.macos\n    steps:\n      - run: cargo test\n";
    let runs = workflow_runs(yaml);
    let got: Vec<(&str, bool)> = runs
        .iter()
        .map(|run| (run.command.as_str(), run.conditional))
        .collect();
    assert_eq!(
        got,
        [
            ("cargo fmt", false),
            ("cargo clippy --target t", false),
            ("cargo xtask build", false),
            ("cargo xtask size", false),
            ("cargo hex", true),
            ("cargo test", true),
        ]
    );
}
