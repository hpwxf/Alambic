//! Provisional ADR identifiers, and the numbers `cargo xtask adr land` gives them (journal/D-001, journal/D-017).
//!
//! A line names a new entry `journal/D-new-<slug>.md`, and a new revision of an entry already on `master`
//! `R-new-<word>` (its anchor `r-new-<word>`). Numbers are given once the line is rebased on `master`, just
//! before it lands: two lines never take the same one, and an abandoned line leaves no gap. A new entry lands with
//! its text in force alone: the revisions it took on its line stay in the line's commits. Each token is unique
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

/// The anchor of a new entry's first own revision: what follows it, written while the line lived, is dropped on
/// landing (journal/D-001, R-new-fold).
const FIRST_OWN_REVISION: &str = "<a id=\"r1\"></a>";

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
    /// Each new entry whose own revisions are dropped, by its number, with the last of them.
    dropped: Vec<(String, u32)>,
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
/// D-001 with neither gap nor repeat; every link to a revision's anchor landing on one its entry defines; every
/// provisional token naming an entry or an anchor defined once; and, when the change is bound for `master`, no
/// provisional identifier at all.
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

    breaches.extend(dangling_anchors(files));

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

/// Each link to a revision's anchor that its entry does not define: a revision dropped or renumbered by hand
/// leaves one.
fn dangling_anchors(files: &[File]) -> Vec<String> {
    let mut found = Vec::new();
    for file in files.iter().filter(|file| file.path != GRAMMAR_FILE) {
        for target in revision_links(&file.text) {
            let Some((path, fragment)) = target.split_once('#') else {
                continue;
            };
            let linked = if path.is_empty() {
                Some(file.path.clone())
            } else {
                resolve(&file.path, path)
            };
            let Some(linked) = linked.and_then(|linked| {
                files
                    .iter()
                    .find(|other| other.path == linked && entry(&other.path).is_some())
            }) else {
                continue;
            };
            if !linked
                .text
                .contains(&format!("{ANCHOR_DEFINITION}{fragment}\""))
            {
                found.push(format!(
                    "{} links to {target}, an anchor {} does not define",
                    file.path, linked.path
                ));
            }
        }
    }
    found
}

/// The targets of `text`'s Markdown links to a revision's anchor (`](#r2)`, `](D-007-x.md#r-new-word)`), as
/// written; a link to another site is not one.
fn revision_links(text: &str) -> Vec<&str> {
    text.match_indices("](")
        .filter_map(|(start, opening)| {
            let rest = &text[start + opening.len()..];
            let target = &rest[..rest.find([')', ' ', '\n'])?];
            let (_, fragment) = target.split_once('#')?;
            let name = fragment.strip_prefix('r')?;
            let revision = (!name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()))
                || name.strip_prefix("-new-").is_some_and(is_name);
            (revision && !target.contains("://")).then_some(target)
        })
        .collect()
}

/// The path `target`, relative to the file `from`, names from the root; `None` above the root.
fn resolve(from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The dropped revisions of the new entries landing, by slug: the last of each, `R1` to it dropped.
type Dropping<'a> = BTreeMap<&'a str, u32>;

/// Whether `target` links to a dropped revision (`#r2`, `…/D-new-x.md#r2`): one of `own`'s, the entry whose text it
/// is, or of a new entry in `dropping`, numbered 1 or more.
fn dropped_link(target: &str, own: bool, dropping: &Dropping<'_>) -> bool {
    let Some((path, fragment)) = target.split_once('#') else {
        return false;
    };
    let Some(number) = fragment
        .strip_prefix('r')
        .and_then(|number| number.parse::<u32>().ok())
    else {
        return false;
    };
    let ours = if path.is_empty() {
        own
    } else {
        path.rsplit('/')
            .next()
            .and_then(|name| name.strip_prefix(ENTRY))
            .and_then(|name| name.strip_suffix(".md"))
            .is_some_and(|slug| dropping.contains_key(slug))
    };
    ours && number >= 1
}

/// What a sentence citing a dropped revision that `land` cannot rewrite alone says.
fn left_to_rewrite(citation: &str) -> String {
    format!(
        "cites {citation}, a revision of a new entry that landing drops: rewrite the sentence without it"
    )
}

/// The digits `text` starts with, and the number they make when they stand alone (no letter or digit after).
fn number_at(text: &str) -> Option<(usize, u32)> {
    let digits = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    if digits == 0 || text[digits..].starts_with(char::is_alphanumeric) {
        return None;
    }
    Some((digits, text[..digits].parse().ok()?))
}

/// `text` without its links to the dropped revisions, `[R2](#r2)` and `[R2](…/D-new-x.md#r2)`, a run of them
/// joined by `, ` as one, wherever the sentence reads without them.
fn drop_links(text: &str, own: bool, dropping: &Dropping<'_>) -> Result<String, String> {
    let mut links: Vec<Range<usize>> = Vec::new();
    for (start, _) in text.match_indices("[R") {
        if links.last().is_some_and(|run| start < run.end) {
            continue;
        }
        let rest = &text[start + 2..];
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let Some(target) = rest[digits..].strip_prefix("](") else {
            continue;
        };
        let Some(close) = target.find([')', ' ', '\n']) else {
            continue;
        };
        if digits == 0
            || !target[close..].starts_with(')')
            || !dropped_link(&target[..close], own, dropping)
        {
            continue;
        }
        let end = start + 2 + digits + 2 + close + 1;
        match links.last_mut() {
            Some(run) if &text[run.end..start] == ", " => run.end = end,
            _ => links.push(start..end),
        }
    }
    let mut text = text.to_owned();
    for run in links.into_iter().rev() {
        let (before, after) = (&text[..run.start], &text[run.end..]);
        let cut = if after.starts_with(')') {
            if let Some(open) = before
                .strip_suffix('(')
                .or_else(|| before.strip_suffix("(last revision, "))
            {
                open.trim_end().len()..run.end + 1
            } else if before.ends_with("; ") || before.ends_with(", ") {
                run.start - 2..run.end
            } else {
                return Err(left_to_rewrite(&text[run]));
            }
        } else if after.starts_with(": ") && before.ends_with("; ") {
            // A header's cell of commits: the revisions' own segment, up to the next one or the cell's end.
            let end = ["; ", " |", "\n"]
                .into_iter()
                .filter_map(|stop| after.find(stop))
                .min()
                .unwrap_or(after.len());
            run.start - 2..run.end + end
        } else {
            return Err(left_to_rewrite(&text[run]));
        };
        text.replace_range(cut, "");
    }
    Ok(text)
}

/// What follows a new entry's name, `rest`, when it mentions one of its dropped revisions (1 to `last`): the bytes to
/// drop and what to keep in their place; `Err` for a mention of several, which reads wrong without them.
fn mention(rest: &str, last: u32) -> Result<Option<(usize, &'static str)>, ()> {
    if let Some(fragment) = rest.strip_prefix(".md#r") {
        return Ok(number_at(fragment)
            .filter(|&(_, number)| (1..=last).contains(&number))
            .map(|(digits, _)| (".md#r".len() + digits, ".md")));
    }
    for (prefix, closing) in [(", R", ""), ("'s R", ""), (" (R", ")")] {
        let Some(number) = rest.strip_prefix(prefix) else {
            continue;
        };
        let Some((digits, cited)) = number_at(number) else {
            return Ok(None);
        };
        if !(1..=last).contains(&cited) {
            return Ok(None);
        }
        let more = number[digits..].strip_prefix(closing).ok_or(())?;
        if [", R", " and R", " to R"]
            .into_iter()
            .any(|then| more.starts_with(then))
        {
            return Err(());
        }
        return Ok(Some((prefix.len() + digits + closing.len(), "")));
    }
    Ok(None)
}

/// `text` without its plain mentions of the dropped revisions: `D-new-x, R2`, `D-new-x's R2`, `D-new-x (R2)`,
/// `D-new-x.md#r2`.
fn drop_mentions(text: &str, dropping: &Dropping<'_>) -> Result<String, String> {
    let mut text = text.to_owned();
    for (slug, &last) in dropping {
        let name = format!("{ENTRY}{slug}");
        let mut kept = String::with_capacity(text.len());
        let mut copied = 0;
        for (start, _) in text.match_indices(&name) {
            let end = start + name.len();
            let rest = &text[end..];
            if rest.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                continue;
            }
            let (skip, keep) = match mention(rest, last) {
                Ok(Some(found)) => found,
                Ok(None) => continue,
                Err(()) => {
                    let line = rest.lines().next().unwrap_or_default();
                    let shown: String = line.chars().take(16).collect();
                    return Err(left_to_rewrite(&format!("{name}{shown}")));
                }
            };
            kept.push_str(&text[copied..end]);
            kept.push_str(keep);
            copied = end + skip;
        }
        kept.push_str(&text[copied..]);
        text = kept;
    }
    Ok(text)
}

/// A dropped revision `text`, a new entry's, still names as a bare `R2` (1 to `last`), not as another entry's (`D-028,
/// R2`, `D-028's R2`, `D-028 (R2)`, a link to another entry's anchor).
fn stray_revision(text: &str, last: u32) -> Option<String> {
    text.match_indices('R').find_map(|(start, _)| {
        let glued = text[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '-');
        let (digits, number) = number_at(&text[start + 1..])?;
        if glued || !(1..=last).contains(&number) {
            return None;
        }
        let after = &text[start + 1 + digits..];
        let before = &text[..start];
        let linked_elsewhere = before.ends_with('[')
            && after
                .strip_prefix("](")
                .is_some_and(|target| !target.starts_with('#'));
        let of_another = [", ", "'s ", " ("]
            .into_iter()
            .filter_map(|joint| before.strip_suffix(joint))
            .any(|named| {
                named
                    .rsplit(|c: char| !(c.is_alphanumeric() || c == '-'))
                    .next()
                    .is_some_and(|word| word.starts_with("D-"))
            });
        (!linked_elsewhere && !of_another).then(|| text[start..start + 1 + digits].to_owned())
    })
}

/// `line` without `revised` at the end of its status cell (`adopted, revised |`, `adopted (retrospective), revised |`).
fn unrevised(line: &str) -> String {
    line.strip_suffix(", revised |")
        .map_or_else(|| line.to_owned(), |status| format!("{status} |"))
}

/// Each new entry with revisions of its own, by slug, with the last of them.
fn own_revisions(files: &[File]) -> Dropping<'_> {
    files
        .iter()
        .filter_map(|file| match entry(&file.path) {
            Some(Entry::Provisional(slug)) => {
                Some((slug, last_revision(&file.text).filter(|&last| last >= 1)?))
            }
            _ => None,
        })
        .collect()
}

/// `file`'s text once the own revisions of the new entries in `dropping` are gone, and every citation of them; the
/// index's rows of those entries lose `revised` as the entries do. `Err` with what is left to rewrite by hand.
fn without_dropped(file: &File, dropping: &Dropping<'_>) -> Result<String, String> {
    match entry(&file.path) {
        Some(Entry::Provisional(slug)) if dropping.contains_key(slug) => {
            drop_own_revisions(&file.text, dropping[slug], dropping)
        }
        _ if dropping.is_empty() => Ok(file.text.clone()),
        _ if file.path == INDEX => {
            let text = drop_mentions(&drop_links(&file.text, false, dropping)?, dropping)?;
            let rows: Vec<String> = dropping
                .keys()
                .map(|slug| format!("({ENTRY}{slug}.md)"))
                .collect();
            Ok(text
                .split_inclusive('\n')
                .map(|line| {
                    let row = line.trim_end_matches('\n');
                    if rows.iter().any(|link| row.contains(link.as_str())) {
                        unrevised(row) + &line[row.len()..]
                    } else {
                        line.to_owned()
                    }
                })
                .collect())
        }
        _ => drop_mentions(&drop_links(&file.text, false, dropping)?, dropping),
    }
}

/// A new entry's text without its own revisions, `R1` to `last`: what follows its first, its citations, and the
/// status `revised`; the text in force above is the last already. `Err` with what is left to rewrite by hand.
fn drop_own_revisions(text: &str, last: u32, dropping: &Dropping<'_>) -> Result<String, String> {
    let Some(first) = text.find(FIRST_OWN_REVISION) else {
        return Err(format!("defines R{last} but not {FIRST_OWN_REVISION}"));
    };
    if text[first..].contains("\n## ") {
        return Err(
            "holds a section after its revisions, which landing would drop with them".to_owned(),
        );
    }
    let kept: String = text[..first]
        .trim_end()
        .lines()
        .map(|line| {
            if line.starts_with("| **Status** |") {
                unrevised(line)
            } else {
                line.to_owned()
            }
        })
        .map(|line| line + "\n")
        .collect();
    let kept = drop_mentions(&drop_links(&kept, true, dropping)?, dropping)?;
    match stray_revision(&kept, last) {
        Some(revision) => Err(left_to_rewrite(&revision)),
        None => Ok(kept),
    }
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
/// numbered one. A new entry revised on its line lands with its text in force alone: its own revisions are
/// dropped, and every citation of them ([`without_dropped`]). A tree without provisional identifiers gives an
/// empty landing.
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

    let dropping = own_revisions(files);
    let dropped: Vec<(String, u32)> = dropping
        .iter()
        .map(|(slug, last)| (format!("D-{:03}", entries[slug]), *last))
        .collect();
    let mut left = Vec::new();
    let mut rewrites = Vec::new();
    for file in files.iter().filter(|file| file.path != GRAMMAR_FILE) {
        let path = match entry(&file.path) {
            Some(Entry::Provisional(slug)) => format!("{JOURNAL}D-{:03}-{slug}.md", entries[slug]),
            _ => file.path.clone(),
        };
        let source = match without_dropped(file, &dropping) {
            Ok(source) => source,
            Err(problem) => {
                left.push(format!("{} {problem}", file.path));
                continue;
            }
        };
        let found = tokens(&source);
        if found.is_empty() && path == file.path && source == file.text {
            continue;
        }
        let mut text = String::with_capacity(source.len());
        let mut copied = 0;
        for (range, token) in found {
            text.push_str(&source[copied..range.start]);
            let number = match token {
                Token::Entry { slug, file: true } => format!("D-{:03}-{slug}.md", entries[slug]),
                Token::Entry { slug, file: false } => format!("D-{:03}", entries[slug]),
                Token::Revision { word, anchor: true } => format!("r{}", revisions[word]),
                Token::Revision {
                    word,
                    anchor: false,
                } => format!("R{}", revisions[word]),
                // Refused by `breaches` above; kept as written.
                Token::Malformed => source[range.clone()].to_owned(),
            };
            text.push_str(&number);
            copied = range.end;
        }
        text.push_str(&source[copied..]);
        rewrites.push((file.path.clone(), File { path, text }));
    }
    if !left.is_empty() {
        return Err(left);
    }
    Ok(Landing {
        rewrites,
        numbers,
        dropped,
    })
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

/// `cargo xtask adr land`: gives every provisional identifier its number, drops the new entries' own
/// revisions, renames and rewrites the files, then checks that nothing provisional is left. Run on the line once
/// rebased on `master`, as its last change before landing; running it again changes nothing.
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
    for (entry, last) in &landing.dropped {
        println!("{entry}: its own revisions R1 to R{last} dropped, its text in force kept");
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
    /// entry and one of the other, citations of each in the journal and elsewhere.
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
                "# D-new-zeta — Zeta\nRelations: journal/D-new-alpha (D-001, R-new-one)\n[R0](#r0)\n<a id=\"r0\"></a>\n",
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
            "# D-003 — Zeta\nRelations: journal/D-004 (D-001, R2)\n[R0](#r0)\n<a id=\"r0\"></a>\n"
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

    /// A new entry revised on its line, cited from another new entry and from a working document.
    fn revised_line() -> Vec<File> {
        vec![
            file(
                "journal/README.md",
                "| [D-001](D-001-a.md) | a | adopted, revised |\n| [D-new-x](D-new-x.md) | x | adopted (retrospective), revised |\n| [D-new-y](D-new-y.md) | y | adopted |\n",
            ),
            file(
                "journal/D-001-a.md",
                "<a id=\"r0\"></a>\n<a id=\"r1\"></a>\n",
            ),
            file(
                "journal/D-new-x.md",
                "# D-new-x — X\n\n\
                 | **Date** | 2026-12-21 (last revision, [R2](#r2)) |\n\
                 | **Status** | adopted (retrospective), revised |\n\
                 | **Commits** | branch `b`: the entry; [R1](#r1), [R2](#r2): branch `b` |\n\
                 | **Relations** | D-001, R1; D-001's R1; D-001 (R1); [R1](D-001-a.md#r1) |\n\n\
                 * the name ([R1](#r1));\n\
                 * the table (D-001; [R1](#r1), [R2](#r2));\n\
                 * the click does nothing else\n  ([R2](#r2)).\n\n\
                 ## Revisions\n\n<a id=\"r0\"></a>\n\n### R0 — 2026-12-21: initial decision\n\n* The text above.\n\n\
                 <a id=\"r1\"></a>\n\n### R1 — 2026-12-21: a change\n\n* Changed.\n\n\
                 <a id=\"r2\"></a>\n\n### R2 — 2026-12-21: another\n\n* Changed again.\n",
            ),
            file(
                "journal/D-new-y.md",
                "# D-new-y — Y\nshown by D-new-x, R2; D-new-x's R1 says so (D-new-x (R1)); [x](D-new-x.md#r2)\n\
                 kept: D-new-x, R0; [s](D-new-x.md#r0) [t](D-new-x.md#revisions)\n<a id=\"r0\"></a>\n",
            ),
            file(
                "docs/plan/p.md",
                "Décisions : D-new-x\n([R1](../../journal/D-new-x.md#r1)), D-001\n",
            ),
        ]
    }

    /// A new entry lands with its text in force alone: its own revisions, written while the line lived, stay in
    /// the line's commits, and every citation of them goes (journal/D-001).
    #[test]
    fn landing_drops_a_new_entrys_own_revisions_and_their_citations() {
        let landed = landing(&revised_line()).unwrap();
        let text = |path: &str| {
            landed
                .rewrites
                .iter()
                .find(|(_, after)| after.path == path)
                .map_or_else(
                    || panic!("{path} not rewritten"),
                    |(_, after)| after.text.as_str(),
                )
        };
        assert_eq!(
            text("journal/D-002-x.md"),
            "# D-002 — X\n\n\
             | **Date** | 2026-12-21 |\n\
             | **Status** | adopted (retrospective) |\n\
             | **Commits** | branch `b`: the entry |\n\
             | **Relations** | D-001, R1; D-001's R1; D-001 (R1); [R1](D-001-a.md#r1) |\n\n\
             * the name;\n\
             * the table (D-001);\n\
             * the click does nothing else.\n\n\
             ## Revisions\n\n<a id=\"r0\"></a>\n\n### R0 — 2026-12-21: initial decision\n\n* The text above.\n"
        );
        assert_eq!(
            text("journal/D-003-y.md"),
            "# D-003 — Y\nshown by D-002; D-002 says so (D-002); [x](D-002-x.md)\n\
             kept: D-002, R0; [s](D-002-x.md#r0) [t](D-002-x.md#revisions)\n<a id=\"r0\"></a>\n"
        );
        assert_eq!(
            text("journal/README.md"),
            "| [D-001](D-001-a.md) | a | adopted, revised |\n| [D-002](D-002-x.md) | x | adopted (retrospective) |\n\
             | [D-003](D-003-y.md) | y | adopted |\n",
            "the index's row loses `revised` as its entry does"
        );
        assert_eq!(text("docs/plan/p.md"), "Décisions : D-002, D-001\n");
        assert_eq!(landed.dropped, [("D-002".to_owned(), 2)]);

        let mut files = revised_line();
        for (before, after) in landed.rewrites {
            files.retain(|file| file.path != before);
            files.push(after);
        }
        assert_eq!(breaches(&files, true), Vec::<String>::new());
        assert_eq!(landing(&files).unwrap(), Landing::default(), "landed once");
    }

    /// A citation of a dropped revision in a sentence `land` cannot rewrite alone is left to the line, named.
    #[test]
    fn landing_refuses_a_citation_of_an_own_revision_it_cannot_drop() {
        for (path, text, named) in [
            (
                "PLAN.md",
                "see [R1](journal/D-new-x.md#r1) for why\n",
                "[R1]",
            ),
            ("PLAN.md", "D-new-x (R1, R2)\n", "D-new-x (R1"),
            ("PLAN.md", "D-new-x, R1 and R2\n", "D-new-x, R1"),
            ("PLAN.md", "D-new-x, R1 to R2\n", "D-new-x, R1"),
        ] {
            let mut files = revised_line();
            files.push(file(path, text));
            let found = landing(&files).unwrap_err();
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with(path), "{found:?}");
            assert!(found[0].contains(named), "{found:?}");
        }
        for (own, named) in [
            ("* as R2 says.\n", "cites R2"),
            ("## Annex\n", "a section after its revisions"),
        ] {
            let mut files = revised_line();
            let x = files
                .iter_mut()
                .find(|file| file.path == "journal/D-new-x.md")
                .unwrap();
            if own.starts_with("##") {
                x.text.push_str(own);
            } else {
                x.text = x
                    .text
                    .replacen("\n## Revisions", &format!("{own}\n## Revisions"), 1);
            }
            let found = landing(&files).unwrap_err();
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("journal/D-new-x.md"), "{found:?}");
            assert!(found[0].contains(named), "{found:?}");
        }
    }

    /// Text that only looks like a link to a dropped revision is no reason to panic.
    #[test]
    fn landing_reads_a_link_inside_another() {
        let mut files = revised_line();
        files.push(file("PLAN.md", "[R1](x[R2](/journal/D-new-x.md#r1)\n"));
        let _ = landing(&files);
    }

    /// A link to a revision's anchor that its entry does not define is a breach, in an entry or elsewhere.
    #[test]
    fn a_link_to_an_anchor_its_entry_does_not_define_is_a_breach() {
        let files = [
            file(
                "journal/D-001-a.md",
                "<a id=\"r0\"></a>\n[R0](#r0), [R1](#r1)\n",
            ),
            file(
                "docs/x.md",
                "[a](../journal/D-001-a.md#r0) [b](../journal/D-001-a.md#r2) [c](https://example.org/#r3)\n",
            ),
        ];
        let found = breaches(&files, false);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].contains("#r1"), "{found:?}");
        assert!(found[1].contains("D-001-a.md#r2"), "{found:?}");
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
