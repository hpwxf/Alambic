//! `CATALYST`'s catalogue of patterns, `crates/oc-core/src/apps/catalyst/PATTERNS.md`
//! (journal/D-new-catalyst-applet): its tables and examples are drawn here
//! from the banks and the lanes themselves, between markers in the file, so
//! the catalogue cannot drift from the code. After an intentional change:
//! `UPDATE_PATTERNS=1 cargo test -p oc-core --test catalyst_patterns`.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::fmt::Write as _;
use std::path::PathBuf;

use oc_core::apps::catalyst::bank::{Bank, Pattern};
use oc_core::apps::catalyst::lanes::{Accent, LANES, Lanes, MODIFY_NAMES, Modify, lane};

/// A hit, an accented hit, a step without a hit, between two groups.
const HIT: char = '■';
const ACCENTED: char = '◆';
const REST: char = '·';
const GROUP: char = '│';

/// The steps in a group of the drawing: four on 16 and 8 steps, three on 12
/// (a bell pattern's beat), none on the other lengths.
fn group(length: usize) -> Option<usize> {
    match length {
        16 | 8 => Some(4),
        12 => Some(3),
        _ => None,
    }
}

/// `pattern` drawn step by step, the steps in `accented` as accents.
fn diagram(pattern: Pattern, accented: u16) -> String {
    let length = usize::from(pattern.length());
    let mut out = String::new();
    for step in 0..length {
        if step > 0 && group(length).is_some_and(|size| step % size == 0) {
            out.push(GROUP);
        }
        out.push(if !pattern.hits_at(step) {
            REST
        } else if accented >> step & 1 == 1 {
            ACCENTED
        } else {
            HIT
        });
    }
    out
}

/// The steps that hit, from 1.
fn onsets(pattern: Pattern) -> String {
    let hits: Vec<String> = (0..usize::from(pattern.length()))
        .filter(|&step| pattern.hits_at(step))
        .map(|step| (step + 1).to_string())
        .collect();
    hits.join(" ")
}

/// The steps from each hit to the next, round the loop.
fn intervals(pattern: Pattern) -> String {
    let length = usize::from(pattern.length());
    let hits: Vec<usize> = (0..length).filter(|&step| pattern.hits_at(step)).collect();
    let gaps: Vec<String> = (0..hits.len())
        .map(|index| {
            let next = hits[(index + 1) % hits.len()];
            ((next + length - hits[index] - 1) % length + 1).to_string()
        })
        .collect();
    gaps.join("-")
}

/// A bank's table: number, name, steps, drawing, hits, intervals.
fn bank_table(bank: Bank) -> String {
    let mut out = String::from(
        "| `PRIME` | Name | Steps | Pattern | Hits on | Intervals |\n|---:|---|---:|---|---|---|\n",
    );
    for index in 0..bank.size() {
        let pattern = bank.pattern(index);
        let name = bank
            .name(index)
            .map_or(String::new(), |name| format!("`{name}`"));
        writeln!(
            out,
            "| {} | {name} | {} | `{}` | {} | {} |",
            index + 1,
            pattern.length(),
            diagram(pattern, 0),
            onsets(pattern),
            intervals(pattern),
        )
        .unwrap();
    }
    out
}

/// The four lanes `modify` derives from `PRIME` at `prime` in `bank`, with
/// `factors`, in a fenced block, each lane labelled.
fn lanes_block(bank: Bank, prime: usize, modify: Modify, factors: [u8; LANES]) -> String {
    let mut out = String::from("```text\n");
    for (index, factor) in factors.iter().enumerate() {
        let pattern = lane(bank, prime, modify, index, *factor);
        writeln!(
            out,
            "lane {}  FACTOR {factor:>2}  {}",
            index + 1,
            diagram(pattern, 0)
        )
        .unwrap();
    }
    out.push_str("```\n");
    out
}

/// One example per mode on the same `PRIME`, `FACTOR` 0 to 3.
fn modes() -> String {
    let mut out = String::new();
    let (bank, prime) = (Bank::Mother, 5);
    writeln!(
        out,
        "`PRIME` is `MOTHER` {} (`{}`), `FACTOR` 0, 1, 2 and 3.\n",
        prime + 1,
        bank.name(prime).unwrap()
    )
    .unwrap();
    for modify in Modify::ALL {
        writeln!(out, "`{}`:\n", MODIFY_NAMES[modify.index()]).unwrap();
        out.push_str(&lanes_block(bank, prime, modify, [0, 1, 2, 3]));
        out.push('\n');
    }
    out.pop();
    out
}

/// A groove played for a whole pass with its accents: `MOTHER` 1, `SWAP`,
/// `FACTOR` 0 to 3, `ACCENT PREV`.
fn accents() -> String {
    let (bank, prime) = (Bank::Mother, 0);
    let patterns: [Pattern; LANES] = core::array::from_fn(|index| {
        lane(
            bank,
            prime,
            Modify::Swap,
            index,
            u8::try_from(index).unwrap(),
        )
    });
    let mut lanes = Lanes::ARMED;
    for _ in 0..16 {
        let _ = lanes.advance(&patterns, patterns[0], Accent::Prev);
    }
    let names: Vec<&str> = (0..LANES).map(|index| bank.name(index).unwrap()).collect();
    let width = names.iter().map(|name| name.chars().count()).max().unwrap();
    let mut out = String::from("```text\n");
    for (index, pattern) in patterns.iter().enumerate() {
        writeln!(
            out,
            "lane {}  {:<width$} {}",
            index + 1,
            names[index],
            diagram(*pattern, lanes.played(index))
        )
        .unwrap();
    }
    out.push_str("```\n");
    out
}

/// `PATTERNS.md`.
fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/apps/catalyst/PATTERNS.md")
}

/// `text` with every generated block written anew from the code.
fn regenerated(text: &str) -> String {
    let blocks: [(&str, String); 5] = [
        ("numeric", bank_table(Bank::Numeric)),
        ("mother", bank_table(Bank::Mother)),
        ("euclid", bank_table(Bank::Euclid)),
        ("modes", modes()),
        ("accents", accents()),
    ];
    let mut out = text.to_owned();
    for (key, body) in blocks {
        let begin = format!("<!-- BEGIN GENERATED {key} -->\n");
        let end = "<!-- END GENERATED -->";
        let start = out
            .find(&begin)
            .unwrap_or_else(|| panic!("no `{begin}` in PATTERNS.md"))
            + begin.len();
        let stop = start
            + out[start..]
                .find(end)
                .unwrap_or_else(|| panic!("no `{end}` after `{begin}` in PATTERNS.md"));
        out.replace_range(start..stop, &body);
    }
    out
}

#[test]
fn the_catalogue_shows_every_pattern_as_the_code_has_it() {
    let text = std::fs::read_to_string(path()).unwrap();
    let fresh = regenerated(&text);
    if std::env::var_os("UPDATE_PATTERNS").is_some() {
        std::fs::write(path(), &fresh).unwrap();
        return;
    }
    assert!(
        text == fresh,
        "PATTERNS.md is out of date: UPDATE_PATTERNS=1 cargo test -p oc-core --test catalyst_patterns"
    );
}
