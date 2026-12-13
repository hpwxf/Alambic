//! What `xtask` asks of the repository: the files git or `jj` would commit, the messages not yet pushed, where the
//! change is bound. `git` (and `jj`, when present) are run from the workspace root.

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context as _, Result, anyhow};

/// A text file git would commit, with its path from the workspace root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct File {
    /// From the workspace root, with `/`, as `git ls-files` prints it.
    pub(crate) path: String,
    /// The whole file.
    pub(crate) text: String,
}

/// The files git or `jj` would commit: tracked, or new and not ignored (a `jj` change not yet exported to git's
/// index is still checked). NUL-separated, so that a path with accents is not quoted and lost.
pub(crate) fn tracked_files(root: &Path) -> Result<Vec<String>> {
    let list = output(
        root,
        "git",
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    Ok(list
        .split('\0')
        .filter(|file| !file.is_empty() && root.join(file).is_file())
        .map(str::to_owned)
        .collect())
}

/// Whether `root` is a git work tree (a clone, a worktree, a `jj` colocated workspace), not an archive: the tests
/// on the tree skip outside one, since only git says which files would be committed.
#[cfg(test)]
pub(crate) fn in_git_work_tree(root: &Path) -> bool {
    root.join(".git").exists()
}

/// The text files git or `jj` would commit; a file that is not UTF-8 (an asset, a picture) is left out.
pub(crate) fn text_files(root: &Path) -> Result<Vec<File>> {
    let mut texts = Vec::new();
    for path in tracked_files(root)? {
        let bytes = fs::read(root.join(&path)).with_context(|| format!("cannot read {path}"))?;
        if let Ok(text) = String::from_utf8(bytes) {
            texts.push(File { path, text });
        }
    }
    Ok(texts)
}

/// Whether the change checked is bound for `master`, where no provisional ADR identifier may land: on CI, a pull
/// request into `master` or a push to it, as GitHub's own variables say; locally, a git branch `master` checked
/// out. `jj` leaves git's `HEAD` detached, so a `jj` line relies on CI and on `cargo xtask adr land`.
pub(crate) fn bound_for_master(root: &Path) -> bool {
    let branch = output(root, "git", &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok();
    is_master(&[
        env::var("GITHUB_BASE_REF").ok(),
        env::var("GITHUB_REF_NAME").ok(),
        branch.map(|branch| branch.trim().to_owned()),
    ])
}

/// Whether any of the branches named (a pull request's base, a push's branch, the branch checked out) is
/// `master`; GitHub sets an unused variable empty.
fn is_master(branches: &[Option<String>]) -> bool {
    branches.iter().flatten().any(|branch| branch == "master")
}

/// The messages not yet pushed: git's commits that no remote branch holds, and, with `jj`, the working-copy
/// change, whose description git does not see until the next `jj new`. Pushed history is left alone: a term found
/// there could not be removed without rewriting it.
pub(crate) fn unpushed_messages(root: &Path) -> Result<Vec<(String, String)>> {
    let log = output(
        root,
        "git",
        &["log", "--format=%x1e%h%n%B", "HEAD", "--not", "--remotes"],
    )?;
    let mut messages: Vec<(String, String)> = commit_messages(&log)
        .map(|(commit, message)| (commit.to_owned(), message.to_owned()))
        .collect();
    if root.join(".jj").is_dir() {
        let description = output(
            root,
            "jj",
            &["log", "--no-graph", "-r", "@", "-T", "description"],
        )?;
        messages.push(("@ (jj working copy)".to_owned(), description));
    }
    Ok(messages)
}

/// Runs `program` from the workspace root and returns what it printed.
pub(crate) fn output(root: &Path, program: &str, args: &[&str]) -> Result<String> {
    let display = format!("{program} {}", args.join(" "));
    let output = Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .with_context(|| format!("cannot run `{display}`"))?;
    if output.status.success() {
        String::from_utf8(output.stdout).with_context(|| format!("`{display}` printed non-UTF-8"))
    } else {
        Err(anyhow!(
            "`{display}` failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Each commit of `git log --format=%x1e%h%n%B` with its message.
fn commit_messages(log: &str) -> impl Iterator<Item = (&str, &str)> {
    log.split('\x1e').filter_map(|entry| entry.split_once('\n'))
}

#[cfg(test)]
mod tests {
    use super::{commit_messages, is_master};

    #[test]
    fn a_pull_request_into_master_a_push_to_it_or_its_branch_is_bound_for_it() {
        let named = |name: &str| Some(name.to_owned());
        assert!(is_master(&[named("master"), named("1/merge"), None]));
        assert!(is_master(&[named(""), named("master"), None]));
        assert!(is_master(&[None, None, named("master")]));
        assert!(!is_master(&[None, None, named("adr-land")]));
        assert!(!is_master(&[named(""), named("step-3"), None]));
    }

    #[test]
    fn the_log_splits_into_commits() {
        let log = "\x1eabc1234\nFirst\n\nbody\n\x1edef5678\nSecond\n";
        let commits: Vec<_> = commit_messages(log).collect();
        assert_eq!(
            commits,
            [("abc1234", "First\n\nbody\n"), ("def5678", "Second\n")]
        );
    }
}
