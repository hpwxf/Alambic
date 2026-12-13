//! Provisional ADR identifiers, and the numbers `cargo xtask adr land` gives them (journal/D-001, journal/D-017).
//!
//! A line names a new entry `journal/D-new-<slug>.md`, and a new revision of an entry already on `master`
//! `R-new-<word>` (its anchor `r-new-<word>`). Numbers are given once the line is rebased on `master`, just
//! before it lands: two lines never take the same one, and an abandoned line leaves no gap. Each token is unique
//! in the whole tree, so that numbering is a plain substitution wherever the token is cited.
//!
//! Every check is a pure function on the text of the files, tested below. This file writes example tokens that
//! cite nothing, and is left out of the scan and of the rewriting.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::Range;
use std::path::Path;

use anyhow::{Context as _, Result, anyhow};

use crate::repo::{self, File};

/// This file: its tests write provisional tokens that name no entry.
const GRAMMAR_FILE: &str = "xtask/src/adr.rs";

/// The journal's directory, and its index, whose order of rows gives the order of new numbers.
const JOURNAL: &str = "journal/";
const INDEX: &str = "journal/README.md";

/// The prefixes of a provisional entry, a provisional revision, and that revision's anchor.
const ENTRY: &str = "D-new-";
const REVISION: &str = "R-new-";
const ANCHOR: &str = "r-new-";

/// What precedes an anchor's name where the anchor is defined (`<a id="r2"></a>`), not cited.
const ANCHOR_DEFINITION: &str = "<a id=\"";

/// A provisional identifier, as a file writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    /// `D-new-<slug>`; with `file`, `D-new-<slug>.md`, a link to the entry's file.
    Entry { slug: &'a str, file: bool },
    /// `R-new-<word>`; with `anchor`, `r-new-<word>`, a link's fragment or the anchor itself.
    Revision { word: &'a str, anchor: bool },
    /// A prefix followed by a name outside the grammar (`D-new-Foo`, `R-new-été`): neither rewritten nor ignored.
    Malformed,
}

/// An entry of the journal, from its file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry<'a> {
    /// `journal/D-007-<slug>.md`.
    Numbered(u32),
    /// `journal/D-new-<slug>.md`.
    Provisional(&'a str),
}

/// The provisional identifiers a tree defines.
#[derive(Debug, Default)]
struct Defined<'a> {
    /// Each `journal/D-new-<slug>.md`, by slug.
    entries: BTreeSet<&'a str>,
    /// Each anchor `<a id="r-new-<word>">` in an entry, by word, with the files defining it (one, unless broken).
    revisions: BTreeMap<&'a str, Vec<&'a str>>,
}

/// What `cargo xtask adr land` writes.
#[derive(Debug, Default, PartialEq, Eq)]
struct Landing {
    /// Each file that changes: its path before, its path after (a new entry gets its number), its new text.
    rewrites: Vec<(String, File)>,
    /// Each provisional identifier with its number, as `("D-new-<slug>", "D-008")`, in the order given.
    numbers: Vec<(String, String)>,
}

/// Each provisional token of `text`, with its byte range, in order. A name is lowercase ASCII letters, digits and
/// `-`. A prefix glued to a word or a `-` (`for-new-x`) is not a token, nor a prefix followed by no name
/// (`D-new-<slug>`, as the rules write the form); `_` glues nothing, so Markdown's `_R-new-x_` is one. A name
/// running into another letter (`D-new-Foo`, `D-new-3D`) is malformed.
fn tokens(text: &str) -> Vec<(Range<usize>, Token<'_>)> {
    let mut found = Vec::new();
    for prefix in [ENTRY, REVISION, ANCHOR] {
        for (start, _) in text.match_indices(prefix) {
            let glued = text[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '-');
            if glued {
                continue;
            }
            let rest = &text[start + prefix.len()..];
            let length = rest
                .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
                .unwrap_or(rest.len());
            if rest[length..].starts_with(char::is_alphanumeric) {
                let word = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
                    .unwrap_or(rest.len());
                found.push((start..start + prefix.len() + word, Token::Malformed));
                continue;
            }
            let name = rest[..length].trim_end_matches('-');
            if name.is_empty() {
                continue;
            }
            let mut end = start + prefix.len() + name.len();
            let token = if prefix == ENTRY {
                let file = text[end..].starts_with(".md");
                if file {
                    end += ".md".len();
                }
                Token::Entry { slug: name, file }
            } else {
                Token::Revision {
                    word: name,
                    anchor: prefix == ANCHOR,
                }
            };
            found.push((start..end, token));
        }
    }
    found.sort_by_key(|(range, _)| range.start);
    found
}

/// The entry `path` holds, if it is one: a Markdown file directly under `journal/`, named `D-NNN-…` or
/// `D-new-…`.
fn entry(path: &str) -> Option<Entry<'_>> {
    let name = path.strip_prefix(JOURNAL)?.strip_suffix(".md")?;
    if name.contains('/') {
        return None;
    }
    if let Some(slug) = name.strip_prefix(ENTRY) {
        return Some(Entry::Provisional(slug));
    }
    let (digits, _) = name.strip_prefix("D-")?.split_once('-')?;
    if digits.len() >= 3 && digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().ok().map(Entry::Numbered)
    } else {
        None
    }
}

/// The provisional identifiers `files` define: the new entries, and the anchors of new revisions in entries.
fn defined(files: &[File]) -> Defined<'_> {
    let mut defined = Defined::default();
    for file in files {
        let Some(found) = entry(&file.path) else {
            continue;
        };
        if let Entry::Provisional(slug) = found {
            defined.entries.insert(slug);
        }
        for word in revision_definitions(&file.text) {
            defined.revisions.entry(word).or_default().push(&file.path);
        }
    }
    defined
}

/// The words of the provisional anchors `text` defines, in order.
fn revision_definitions(text: &str) -> impl Iterator<Item = &str> {
    tokens(text)
        .into_iter()
        .filter_map(|(range, token)| match token {
            Token::Revision { word, anchor: true }
                if text[..range.start].ends_with(ANCHOR_DEFINITION) =>
            {
                Some(word)
            }
            _ => None,
        })
}

/// Whether `name` is a provisional entry's slug or revision's word: lowercase ASCII letters, digits and inner `-`.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The numbered revisions `text` defines (`<a id="r5">`), in order.
fn numbered_revisions(text: &str) -> Vec<u32> {
    let prefix = format!("{ANCHOR_DEFINITION}r");
    text.match_indices(&prefix)
        .filter_map(|(start, _)| {
            let rest = &text[start + prefix.len()..];
            let digits = rest.find(|c: char| !c.is_ascii_digit())?;
            if digits > 0 && rest[digits..].starts_with('"') {
                rest[..digits].parse().ok()
            } else {
                None
            }
        })
        .collect()
}

/// The highest numbered revision `text` defines, if any.
fn last_revision(text: &str) -> Option<u32> {
    numbered_revisions(text).into_iter().max()
}

/// The breaches of the journal's numbering in `files`, every text file git would commit: numbered entries from
/// D-001 with neither gap nor repeat; every provisional token naming an entry or an anchor defined once; and, when
/// the change is bound for `master`, no provisional identifier at all.
fn breaches(files: &[File], bound_for_master: bool) -> Vec<String> {
    let mut breaches = Vec::new();

    let mut numbered: BTreeMap<u32, Vec<&str>> = BTreeMap::new();
    for file in files {
        if let Some(Entry::Numbered(number)) = entry(&file.path) {
            numbered.entry(number).or_default().push(&file.path);
        }
    }
    if let Some((expected, number)) = (1..)
        .zip(numbered.keys())
        .find(|(expected, number)| expected != *number)
    {
        breaches.push(format!(
            "journal: D-{expected:03} is missing, before D-{number:03}: entries are numbered without gap"
        ));
    }
    for (number, paths) in &numbered {
        if paths.len() > 1 {
            breaches.push(format!(
                "journal: D-{number:03} is taken by {}: drop the line's numbering change, rebase, and run `cargo xtask adr land` again",
                paths.join(", ")
            ));
        }
    }

    for file in files {
        match entry(&file.path) {
            None => {}
            Some(Entry::Provisional(slug)) if !is_name(slug) => breaches.push(format!(
                "{}: a provisional entry's slug is lowercase ASCII letters, digits and `-`",
                file.path
            )),
            Some(_) => {
                let mut revisions = numbered_revisions(&file.text);
                revisions.sort_unstable();
                if revisions.is_empty() {
                    breaches.push(format!(
                        "{}: no revision; an entry starts with `<a id=\"r0\"></a>` under `## Revisions`",
                        file.path
                    ));
                } else if (0..)
                    .zip(&revisions)
                    .any(|(expected, found)| expected != *found)
                {
                    breaches.push(format!(
                        "{}: revisions are anchored r0, r1… with neither gap nor repeat; found {revisions:?} \
                         (if `master` took a number, drop the line's numbering change, rebase, and run \
                         `cargo xtask adr land` again)",
                        file.path
                    ));
                }
            }
        }
    }

    let defined = defined(files);
    for (word, paths) in &defined.revisions {
        if paths.len() > 1 {
            breaches.push(format!(
                "{REVISION}{word} is defined in {}: a provisional revision's word is unique in the tree",
                paths.join(", ")
            ));
        }
    }
    let mut cited = false;
    for file in files.iter().filter(|file| file.path != GRAMMAR_FILE) {
        for (_, token) in tokens(&file.text) {
            cited = true;
            match token {
                Token::Entry { slug, .. } if !defined.entries.contains(slug) => {
                    breaches.push(format!(
                        "{} cites {ENTRY}{slug}, but no {JOURNAL}{ENTRY}{slug}.md exists",
                        file.path
                    ));
                }
                Token::Revision { word, .. } if !defined.revisions.contains_key(word) => {
                    breaches.push(format!(
                        "{} cites {REVISION}{word}, but no entry defines the anchor {ANCHOR}{word}",
                        file.path
                    ));
                }
                Token::Malformed => breaches.push(format!(
                    "{} writes a provisional identifier outside the grammar: a name is lowercase ASCII letters, digits and `-`",
                    file.path
                )),
                Token::Entry { .. } | Token::Revision { .. } => {}
            }
        }
    }

    if bound_for_master && (cited || !defined.entries.is_empty()) {
        breaches.push(
            "provisional ADR identifiers bound for master: run `cargo xtask adr land` on the rebased line"
                .to_owned(),
        );
    }
    breaches
}

/// The provisional identifiers a commit message cites. A message is not rewritten on landing, so it names a new
/// entry or revision in words.
fn cited_in(message: &str) -> Vec<&str> {
    tokens(message)
        .into_iter()
        .map(|(range, _)| &message[range])
        .collect()
}

/// The numbers for every provisional identifier of `files`, and the files rewritten with them; `Err` with the
/// breaches when the tree is not ready (a gap, a dead citation). New entries follow the order of their first
/// citation in the journal's index, then their slug's; new revisions follow each entry's order, after its last
/// numbered one. A tree without provisional identifiers gives an empty landing.
fn landing(files: &[File]) -> Result<Landing, Vec<String>> {
    let breaches = breaches(files, false);
    if !breaches.is_empty() {
        return Err(breaches);
    }
    let defined = defined(files);

    let index = files
        .iter()
        .find(|file| file.path == INDEX)
        .map_or("", |file| file.text.as_str());
    let mut order: Vec<&str> = Vec::new();
    let cited_first = tokens(index)
        .into_iter()
        .filter_map(|(_, token)| match token {
            Token::Entry { slug, .. } => Some(slug),
            Token::Revision { .. } | Token::Malformed => None,
        });
    for slug in cited_first.chain(defined.entries.iter().copied()) {
        if defined.entries.contains(slug) && !order.contains(&slug) {
            order.push(slug);
        }
    }
    let next = files
        .iter()
        .filter_map(|file| match entry(&file.path) {
            Some(Entry::Numbered(number)) => Some(number),
            _ => None,
        })
        .max()
        .unwrap_or(0)
        + 1;
    let entries: BTreeMap<&str, u32> = order.iter().copied().zip(next..).collect();

    let mut numbers: Vec<(String, String)> = order
        .iter()
        .map(|slug| (format!("{ENTRY}{slug}"), format!("D-{:03}", entries[slug])))
        .collect();
    let mut revisions: BTreeMap<&str, u32> = BTreeMap::new();
    for file in files.iter().filter(|file| entry(&file.path).is_some()) {
        let after = last_revision(&file.text).unwrap_or(0);
        for (word, number) in revision_definitions(&file.text).zip(after + 1..) {
            revisions.insert(word, number);
            numbers.push((
                format!("{REVISION}{word} ({})", file.path),
                format!("R{number}"),
            ));
        }
    }

    let mut rewrites = Vec::new();
    for file in files.iter().filter(|file| file.path != GRAMMAR_FILE) {
        let path = match entry(&file.path) {
            Some(Entry::Provisional(slug)) => format!("{JOURNAL}D-{:03}-{slug}.md", entries[slug]),
            _ => file.path.clone(),
        };
        let found = tokens(&file.text);
        if found.is_empty() && path == file.path {
            continue;
        }
        let mut text = String::with_capacity(file.text.len());
        let mut copied = 0;
        for (range, token) in found {
            text.push_str(&file.text[copied..range.start]);
            let number = match token {
                Token::Entry { slug, file: true } => format!("D-{:03}-{slug}.md", entries[slug]),
                Token::Entry { slug, file: false } => format!("D-{:03}", entries[slug]),
                Token::Revision { word, anchor: true } => format!("r{}", revisions[word]),
                Token::Revision {
                    word,
                    anchor: false,
                } => format!("R{}", revisions[word]),
                // Refused by `breaches` above; kept as written.
                Token::Malformed => file.text[range.clone()].to_owned(),
            };
            text.push_str(&number);
            copied = range.end;
        }
        text.push_str(&file.text[copied..]);
        rewrites.push((file.path.clone(), File { path, text }));
    }
    Ok(Landing { rewrites, numbers })
}

/// `cargo xtask adr check`: the journal's rules, on the files git would commit and the messages not yet pushed.
/// Bound for `master` (`repo::bound_for_master`), no provisional identifier passes.
pub(crate) fn check(root: &Path) -> Result<()> {
    let bound_for_master = repo::bound_for_master(root);
    eprintln!(
        "==> adr check: the journal's numbers{}",
        if bound_for_master {
            ", bound for master"
        } else {
            ""
        }
    );
    let mut found = breaches(&repo::text_files(root)?, bound_for_master);
    for (commit, message) in repo::unpushed_messages(root)? {
        for cited in cited_in(&message) {
            found.push(format!(
                "commit {commit}'s message cites {cited}: a message is not renumbered on landing, name the entry in words"
            ));
        }
    }
    report(&found, "of the journal's rules")
}

/// `cargo xtask adr land`: gives every provisional identifier its number, renames and rewrites the files, then
/// checks that nothing provisional is left. Run on the line once rebased on `master`, as its last change before
/// landing; running it again changes nothing.
pub(crate) fn land(root: &Path) -> Result<()> {
    let files = repo::text_files(root)?;
    let landing = match landing(&files) {
        Ok(landing) => landing,
        Err(found) => return report(&found, "to fix before numbering"),
    };
    for (before, after) in &landing.rewrites {
        fs::write(root.join(&after.path), &after.text)
            .with_context(|| format!("cannot write {}", after.path))?;
        if *before != after.path {
            fs::remove_file(root.join(before))
                .with_context(|| format!("cannot remove {before}"))?;
        }
    }
    if landing.numbers.is_empty() {
        eprintln!("==> adr land: no provisional identifier");
    }
    for (provisional, number) in &landing.numbers {
        println!("{provisional} -> {number}");
    }
    report(
        &breaches(&repo::text_files(root)?, true),
        "left after numbering",
    )
}

/// Prints each breach, then fails if there is any; `what` ends the summary ("3 breach(es) <what>").
fn report(breaches: &[String], what: &str) -> Result<()> {
    if breaches.is_empty() {
        return Ok(());
    }
    for breach in breaches {
        eprintln!("    {breach}");
    }
    Err(anyhow!("{} breach(es) {what}", breaches.len()))
}

#[cfg(test)]
mod tests {
    use super::{Entry, GRAMMAR_FILE, Landing, Token, breaches, cited_in, entry, landing, tokens};
    use crate::paths::workspace_root;
    use crate::repo::{self, File};

    /// The hermetic part of `cargo xtask adr check`, on the tree itself, so that `cargo test` alone sees a breach.
    /// Where the change is bound and its unpushed messages depend on the environment, and stay in the command.
    #[test]
    fn the_journal_in_the_tree_holds() {
        let root = workspace_root();
        if !repo::in_git_work_tree(root) {
            return;
        }
        let files = repo::text_files(root).unwrap();
        assert_eq!(breaches(&files, false), Vec::<String>::new());
    }

    fn file(path: &str, text: &str) -> File {
        File {
            path: path.to_owned(),
            text: text.to_owned(),
        }
    }

    fn journal(numbered: u32) -> Vec<File> {
        (1..=numbered)
            .map(|n| file(&format!("journal/D-{n:03}-entry.md"), "<a id=\"r0\"></a>\n"))
            .collect()
    }

    /// Two numbered entries, two new ones listed in the index out of alphabetical order, two new revisions of one
    /// entry and one of the other, citations of each in the journal and elsewhere, and a new entry's own
    /// revisions.
    fn line() -> Vec<File> {
        vec![
            file(
                "journal/README.md",
                "| [D-001](D-001-a.md) | a |\n| [D-new-zeta](D-new-zeta.md) | z |\n| [D-new-alpha](D-new-alpha.md) | a |\n",
            ),
            file(
                "journal/D-001-a.md",
                "| **Date** | ([R-new-two](#r-new-two)) |\n## Revisions\n<a id=\"r0\"></a>\n### R0\n<a id=\"r1\"></a>\n### R1\n<a id=\"r-new-one\"></a>\n### R-new-one — d\n<a id=\"r-new-two\"></a>\n### R-new-two — d\n",
            ),
            file(
                "journal/D-002-b.md",
                "<a id=\"r0\"></a>\n<a id=\"r-new-three\"></a>\n### R-new-three — d\n",
            ),
            file(
                "journal/D-new-zeta.md",
                "# D-new-zeta — Zeta\nRelations: journal/D-new-alpha (D-001, R-new-one)\n[R1](#r1)\n<a id=\"r0\"></a>\n<a id=\"r1\"></a>\n### R1\n",
            ),
            file(
                "journal/D-new-alpha.md",
                "# D-new-alpha — Alpha\n<a id=\"r0\"></a>\n",
            ),
            file(
                "AGENTS.md",
                "see journal/D-new-zeta and D-002, R-new-three; [z](journal/D-new-zeta.md)\n",
            ),
            file("crates/x/src/lib.rs", "// nothing provisional here\n"),
        ]
    }

    #[test]
    fn tokens_take_each_form_and_skip_the_rules_own_placeholders() {
        let text = "[D-new-a-b](D-new-a-b.md), R-new-x (#r-new-x); D-new-<slug>, R-new-<word>, for-new-x, D-new-c-.";
        let found: Vec<_> = tokens(text).into_iter().map(|(_, token)| token).collect();
        assert_eq!(
            found,
            [
                Token::Entry {
                    slug: "a-b",
                    file: false
                },
                Token::Entry {
                    slug: "a-b",
                    file: true
                },
                Token::Revision {
                    word: "x",
                    anchor: false
                },
                Token::Revision {
                    word: "x",
                    anchor: true
                },
                Token::Entry {
                    slug: "c",
                    file: false
                },
            ]
        );
    }

    #[test]
    fn a_name_outside_the_grammar_is_malformed_not_skipped() {
        for text in ["D-new-Foo", "R-new-été", "see D-new-3D-view."] {
            let found: Vec<_> = tokens(text).into_iter().map(|(_, token)| token).collect();
            assert_eq!(found, [Token::Malformed], "{text}");
        }
    }

    #[test]
    fn tokens_are_found_in_markdown_emphasis_at_line_starts_and_before_crlf() {
        let text = "_R-new-a_\r\nD-new-b\r\n**r-new-c**";
        let found: Vec<_> = tokens(text)
            .into_iter()
            .map(|(range, _)| &text[range])
            .collect();
        assert_eq!(found, ["R-new-a", "D-new-b", "r-new-c"]);
    }

    #[test]
    fn a_token_in_a_url_is_checked_like_any_citation() {
        let mut files = journal(1);
        files.push(file("PLAN.md", "<https://example.org/R-new-elsewhere>\n"));
        assert_eq!(breaches(&files, false).len(), 1);
    }

    #[test]
    fn a_provisional_file_outside_the_grammar_is_a_breach() {
        let mut files = journal(1);
        files.push(file("journal/D-new-Foo.md", "<a id=\"r0\"></a>\n"));
        let found = breaches(&files, false);
        assert!(
            found.len() == 1 && found[0].contains("D-new-Foo.md"),
            "{found:?}"
        );
    }

    #[test]
    fn an_entry_without_revisions_is_a_breach() {
        let mut files = journal(1);
        files.push(file("journal/D-002-bare.md", "# D-002\n"));
        let found = breaches(&files, false);
        assert_eq!(found.len(), 1);
        assert!(
            found[0].contains("no revision") && !found[0].contains("rebase"),
            "{found:?}"
        );
    }

    #[test]
    fn revisions_run_from_r0_without_gap_or_repeat() {
        let mut files = journal(2);
        files[0].text.push_str("<a id=\"r2\"></a>\n");
        files[1]
            .text
            .push_str("<a id=\"r1\"></a>\n<a id=\"r1\"></a>\n");
        assert_eq!(breaches(&files, false).len(), 2);
    }

    #[test]
    fn entries_are_read_from_their_file_names() {
        assert_eq!(
            entry("journal/D-007-plan-geometry.md"),
            Some(Entry::Numbered(7))
        );
        assert_eq!(
            entry("journal/D-new-3d-view.md"),
            Some(Entry::Provisional("3d-view"))
        );
        assert_eq!(entry("journal/D-1000-far.md"), Some(Entry::Numbered(1000)));
        assert_eq!(entry("journal/README.md"), None);
        assert_eq!(entry("docs/D-001-x.md"), None);
    }

    #[test]
    fn a_clean_journal_has_no_breach_even_bound_for_master() {
        assert_eq!(breaches(&journal(3), true), Vec::<String>::new());
    }

    #[test]
    fn a_gap_and_a_repeat_are_breaches() {
        let mut files = journal(3);
        files.remove(1);
        assert_eq!(
            breaches(&files, false).len(),
            1,
            "{:?}",
            breaches(&files, false)
        );
        let mut files = journal(2);
        files.push(file("journal/D-002-other.md", "<a id=\"r0\"></a>\n"));
        let found = breaches(&files, false);
        assert!(
            found.len() == 1 && found[0].contains("D-002 is taken"),
            "{found:?}"
        );
    }

    #[test]
    fn a_dead_citation_is_a_breach() {
        let mut files = journal(1);
        files.push(file("PLAN.md", "see D-new-gone and D-001, R-new-gone\n"));
        assert_eq!(breaches(&files, false).len(), 2);
    }

    #[test]
    fn a_revision_word_defined_twice_is_a_breach() {
        let mut files = journal(2);
        for entry in &mut files {
            entry.text.push_str("<a id=\"r-new-same\"></a>\n");
        }
        let found = breaches(&files, false);
        assert!(
            found.len() == 1 && found[0].contains("R-new-same"),
            "{found:?}"
        );
    }

    #[test]
    fn provisional_identifiers_are_refused_bound_for_master_only() {
        assert_eq!(breaches(&line(), false), Vec::<String>::new());
        assert_eq!(breaches(&line(), true).len(), 1);
    }

    #[test]
    fn this_file_is_not_scanned() {
        let mut files = journal(1);
        files.push(file(GRAMMAR_FILE, "D-new-example, R-new-example"));
        assert_eq!(breaches(&files, true), Vec::<String>::new());
    }

    #[test]
    fn a_commit_message_names_its_provisional_citations() {
        assert_eq!(
            cited_in("Add D-new-3d-view, revise D-001 (R-new-lines)"),
            ["D-new-3d-view", "R-new-lines"]
        );
        assert_eq!(
            cited_in("Number provisional entries (D-new-<slug>)"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn landing_numbers_every_provisional_identifier_and_rewrites_every_citation() {
        let landing = landing(&line()).unwrap();
        let text = |path: &str| {
            landing
                .rewrites
                .iter()
                .find(|(_, after)| after.path == path)
                .map_or_else(
                    || panic!("{path} not rewritten"),
                    |(_, after)| after.text.as_str(),
                )
        };
        assert_eq!(
            text("journal/README.md"),
            "| [D-001](D-001-a.md) | a |\n| [D-003](D-003-zeta.md) | z |\n| [D-004](D-004-alpha.md) | a |\n"
        );
        assert_eq!(
            text("journal/D-001-a.md"),
            "| **Date** | ([R3](#r3)) |\n## Revisions\n<a id=\"r0\"></a>\n### R0\n<a id=\"r1\"></a>\n### R1\n<a id=\"r2\"></a>\n### R2 — d\n<a id=\"r3\"></a>\n### R3 — d\n"
        );
        assert_eq!(
            text("journal/D-002-b.md"),
            "<a id=\"r0\"></a>\n<a id=\"r1\"></a>\n### R1 — d\n"
        );
        assert_eq!(
            text("journal/D-003-zeta.md"),
            "# D-003 — Zeta\nRelations: journal/D-004 (D-001, R2)\n[R1](#r1)\n<a id=\"r0\"></a>\n<a id=\"r1\"></a>\n### R1\n"
        );
        assert_eq!(
            text("journal/D-004-alpha.md"),
            "# D-004 — Alpha\n<a id=\"r0\"></a>\n"
        );
        assert_eq!(
            text("AGENTS.md"),
            "see journal/D-003 and D-002, R1; [z](journal/D-003-zeta.md)\n"
        );
        assert!(
            landing
                .rewrites
                .iter()
                .all(|(before, _)| before != "crates/x/src/lib.rs")
        );
        let numbers: Vec<(&str, &str)> = landing
            .numbers
            .iter()
            .map(|(provisional, number)| (provisional.as_str(), number.as_str()))
            .collect();
        assert_eq!(
            numbers,
            [
                ("D-new-zeta", "D-003"),
                ("D-new-alpha", "D-004"),
                ("R-new-one (journal/D-001-a.md)", "R2"),
                ("R-new-two (journal/D-001-a.md)", "R3"),
                ("R-new-three (journal/D-002-b.md)", "R1"),
            ]
        );
    }

    #[test]
    fn landing_twice_changes_nothing() {
        let mut files = line();
        for (before, after) in landing(&files).unwrap().rewrites {
            files.retain(|file| file.path != before);
            files.push(after);
        }
        assert_eq!(breaches(&files, true), Vec::<String>::new());
        assert_eq!(landing(&files).unwrap(), Landing::default());
    }

    #[test]
    fn landing_refuses_a_tree_with_breaches() {
        let mut files = line();
        files.push(file("PLAN.md", "D-new-gone\n"));
        assert!(landing(&files).is_err());
    }
}
