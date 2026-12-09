//! The dependency policy that a scan can check (journal/D-065): licences, sources, path dependencies and the dated
//! exceptions of `deny.toml`.
//!
//! Each check is a pure function over the text a tool printed or a file holds, tested below; `cargo xtask deps`
//! only gathers that text (`cargo tree`, `cargo metadata`, `Cargo.lock`, `deny.toml`) and reports every breach
//! before failing. [`check`] depends on the workspace alone, so it gives the same result on every day and every
//! commit replayed; [`check_dates`] compares the exceptions' revisit dates with today, and runs beside the
//! advisories (`cargo xtask deps --dates`), which depend on the day too. The `RustSec` advisories are not here: they need a database fetched from the network, and run in
//! their own workflow through `cargo deny check advisories`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, anyhow, bail};

/// The licences a dependency may be used under: permissive only, the project being `MIT OR Apache-2.0`
/// (journal/D-022). An identifier with an exception (`WITH`) is listed whole.
pub const ALLOWED_LICENCES: &[&str] = &[
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "MIT",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
];

/// Licences allowed for one crate only. MPL-2.0 is file-level copyleft: tolerated for host tools used unmodified,
/// never for a crate linked into the firmware.
pub const LICENCE_EXCEPTIONS: &[LicenceException] = &[
    // Build dependency of `oc-vcv-ffi`: generates the C header, links nothing.
    LicenceException {
        krate: "cbindgen",
        licence: "MPL-2.0",
    },
    // The serial port of `oc-probe`, a host tool.
    LicenceException {
        krate: "serialport",
        licence: "MPL-2.0",
    },
];

/// The one registry dependencies may come from, as `Cargo.lock` names it.
pub const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// A licence allowed for one crate, beyond [`ALLOWED_LICENCES`].
#[derive(Debug, Clone, Copy)]
pub struct LicenceException {
    /// The crate's name.
    pub krate: &'static str,
    /// The SPDX identifier allowed for it.
    pub licence: &'static str,
}

/// What `cargo xtask deps` reads, gathered by the command line.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    /// `cargo tree --prefix none --format "{p}\t{l}"` over the workspace: the packages actually built, with their
    /// licence.
    pub tree: &'a str,
    /// `cargo metadata --no-deps --format-version 1`: the workspace's crates and their declared dependencies.
    pub metadata: &'a str,
    /// The text of `Cargo.lock`.
    pub lock: &'a str,
    /// The text of `deny.toml`.
    pub deny: &'a str,
}

/// The outcome of [`check`]: breaches fail the step, warnings are only printed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Breaches of the policy, one sentence each.
    pub breaches: Vec<String>,
    /// Facts worth seeing that fail nothing (duplicates).
    pub warnings: Vec<String>,
}

/// Runs every check that depends on the workspace alone over `inputs`.
///
/// # Errors
/// When an input cannot be read as what it should be (JSON, TOML, the tree's lines): a malformed input must fail
/// rather than pass.
pub fn check(inputs: &Inputs<'_>) -> Result<Report> {
    let mut breaches = licence_breaches(inputs.tree)?;
    breaches.extend(source_breaches(
        inputs.lock,
        &workspace_members(inputs.metadata)?,
    )?);
    breaches.extend(wildcard_breaches(inputs.metadata)?);
    breaches.extend(exception_breaches(inputs.deny)?);
    Ok(Report {
        breaches,
        warnings: duplicates(inputs.tree)?,
    })
}

/// One line of the tree: a package and its licence expression, empty when it declares none.
#[derive(Debug, PartialEq, Eq)]
struct TreeEntry<'a> {
    name: &'a str,
    version: &'a str,
    licence: &'a str,
}

/// The packages of `cargo tree --prefix none --format "{p}\t{l}"`, each once. A line reads
/// `name vX.Y.Z [(annotation)…]\tlicence [(*)]`, the `(*)` marking a package already printed.
fn tree_entries(tree: &str) -> Result<BTreeSet<TreeEntry<'_>>> {
    let mut entries = BTreeSet::new();
    for line in tree.lines().filter(|line| !line.trim().is_empty()) {
        let (package, licence) = line
            .split_once('\t')
            .with_context(|| format!("a tree line without a licence column: {line:?}"))?;
        let mut words = package.split_whitespace();
        let (Some(name), Some(version)) = (words.next(), words.next()) else {
            bail!("a tree line without a name and a version: {line:?}");
        };
        let Some(version) = version.strip_prefix('v') else {
            bail!("a tree line whose version does not start with `v`: {line:?}");
        };
        let licence = licence.trim();
        let licence = licence.strip_suffix("(*)").unwrap_or(licence).trim();
        entries.insert(TreeEntry {
            name,
            version,
            licence,
        });
    }
    Ok(entries)
}

impl PartialOrd for TreeEntry<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TreeEntry<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.name, self.version, self.licence).cmp(&(other.name, other.version, other.licence))
    }
}

/// Every package of the tree whose licence expression is not satisfied by the allowed licences.
fn licence_breaches(tree: &str) -> Result<Vec<String>> {
    let mut breaches = Vec::new();
    for entry in tree_entries(tree)? {
        if entry.licence.is_empty() {
            breaches.push(format!(
                "{} {} declares no licence (journal/D-065)",
                entry.name, entry.version
            ));
            continue;
        }
        match licence_allowed(entry.name, entry.licence) {
            Ok(true) => {}
            Ok(false) => breaches.push(format!(
                "{} {} is under `{}`, which no allowed licence satisfies (journal/D-065)",
                entry.name, entry.version, entry.licence
            )),
            Err(error) => breaches.push(format!(
                "{} {}: cannot read its licence `{}`: {error}",
                entry.name, entry.version, entry.licence
            )),
        }
    }
    Ok(breaches)
}

/// Whether `expression`, an SPDX licence expression, can be satisfied by the licences allowed for `krate`.
/// `OR` and the legacy `/` offer a choice, `AND` requires both, `WITH` names an identifier with its exception.
///
/// # Errors
/// When `expression` is not a well-formed expression.
pub fn licence_allowed(krate: &str, expression: &str) -> Result<bool> {
    let allowed = |licence: &str| {
        ALLOWED_LICENCES.contains(&licence)
            || LICENCE_EXCEPTIONS
                .iter()
                .any(|exception| exception.krate == krate && exception.licence == licence)
    };
    let tokens = licence_tokens(expression);
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        allowed: &allowed,
    };
    let satisfied = parser.or()?;
    if let Some(token) = parser.peek() {
        bail!("unexpected `{token}`");
    }
    Ok(satisfied)
}

/// The words of a licence expression: parentheses and `/` stand alone.
fn licence_tokens(expression: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    for word in expression.split_whitespace() {
        let mut start = 0;
        for (index, character) in word.char_indices() {
            if matches!(character, '(' | ')' | '/') {
                if start < index {
                    tokens.push(&word[start..index]);
                }
                tokens.push(&word[index..=index]);
                start = index + 1;
            }
        }
        if start < word.len() {
            tokens.push(&word[start..]);
        }
    }
    tokens
}

/// A recursive descent over the tokens, evaluating as it reads: every operand is read, even once the result is
/// known, so a malformed tail still fails.
struct Parser<'a, F> {
    tokens: &'a [&'a str],
    at: usize,
    allowed: &'a F,
}

impl<'a, F: Fn(&str) -> bool> Parser<'a, F> {
    fn peek(&self) -> Option<&'a str> {
        self.tokens.get(self.at).copied()
    }

    fn next(&mut self) -> Option<&'a str> {
        let token = self.peek();
        self.at += 1;
        token
    }

    fn or(&mut self) -> Result<bool> {
        let mut satisfied = self.and()?;
        while matches!(self.peek(), Some("OR" | "/")) {
            self.at += 1;
            satisfied |= self.and()?;
        }
        Ok(satisfied)
    }

    fn and(&mut self) -> Result<bool> {
        let mut satisfied = self.atom()?;
        while self.peek() == Some("AND") {
            self.at += 1;
            satisfied &= self.atom()?;
        }
        Ok(satisfied)
    }

    fn atom(&mut self) -> Result<bool> {
        match self.next() {
            Some("(") => {
                let satisfied = self.or()?;
                match self.next() {
                    Some(")") => Ok(satisfied),
                    _ => Err(anyhow!("a `(` without its `)`")),
                }
            }
            Some(token @ (")" | "/" | "OR" | "AND" | "WITH")) => {
                Err(anyhow!("unexpected `{token}`"))
            }
            Some(identifier) => {
                if self.peek() == Some("WITH") {
                    self.at += 1;
                    let Some(exception) = self.next() else {
                        bail!("`WITH` without an exception");
                    };
                    Ok((self.allowed)(&format!("{identifier} WITH {exception}")))
                } else {
                    Ok((self.allowed)(identifier))
                }
            }
            None => Err(anyhow!("an expression that ends too early")),
        }
    }
}

/// Every package of `Cargo.lock` that comes from elsewhere than crates.io: another registry, git, or a path outside
/// the workspace (a package with no source that is not one of `members`).
fn source_breaches(lock: &str, members: &BTreeSet<String>) -> Result<Vec<String>> {
    let lock: toml::Table = toml::from_str(lock).context("Cargo.lock is not TOML")?;
    let Some(packages) = lock.get("package").and_then(toml::Value::as_array) else {
        bail!("Cargo.lock lists no package");
    };
    let mut breaches = Vec::new();
    for package in packages {
        let text = |key: &str| package.get(key).and_then(toml::Value::as_str);
        let name = text("name").unwrap_or("?");
        let version = text("version").unwrap_or("?");
        match text("source") {
            // A path dependency has no source, whether a workspace crate or not.
            None if members.contains(name) => {}
            None => breaches.push(format!(
                "{name} {version} has no source and is not a workspace crate: a path dependency outside the \
                 workspace (journal/D-065)"
            )),
            Some(CRATES_IO) => {}
            Some(source) => breaches.push(format!(
                "{name} {version} comes from {source}, not crates.io (journal/D-065)"
            )),
        }
    }
    Ok(breaches)
}

/// The packages of `cargo metadata --no-deps`, as JSON values.
fn metadata_packages(metadata: &str) -> Result<Vec<serde_json::Value>> {
    let mut metadata: serde_json::Value =
        serde_json::from_str(metadata).context("cargo metadata did not print JSON")?;
    let serde_json::Value::Array(packages) = metadata["packages"].take() else {
        bail!("cargo metadata lists no package");
    };
    Ok(packages)
}

/// The names of the workspace's crates, as `cargo metadata --no-deps` lists them.
fn workspace_members(metadata: &str) -> Result<BTreeSet<String>> {
    metadata_packages(metadata)?
        .iter()
        .map(|package| {
            package["name"]
                .as_str()
                .map(str::to_owned)
                .context("cargo metadata lists a package without a name")
        })
        .collect()
}

/// Every workspace crate that could be published while it depends on a path crate without a version: crates.io
/// would refuse it, and the dependency is a wildcard. Dev-dependencies are left out: `cargo publish` drops those
/// without a version.
fn wildcard_breaches(metadata: &str) -> Result<Vec<String>> {
    let packages = metadata_packages(metadata)?;
    let mut breaches = Vec::new();
    for package in &packages {
        let name = package["name"].as_str().unwrap_or("?");
        // `publish = false` reads as an empty list of registries; absent, as null.
        let unpublished = package["publish"].as_array().is_some_and(Vec::is_empty);
        if unpublished {
            continue;
        }
        let Some(dependencies) = package["dependencies"].as_array() else {
            bail!("cargo metadata gives {name} no dependency list");
        };
        for dependency in dependencies {
            let dev = dependency["kind"].as_str() == Some("dev");
            if !dev && dependency["path"].is_string() && dependency["req"].as_str() == Some("*") {
                breaches.push(format!(
                    "{name} may be published but depends on {} by path without a version: mark it \
                     `publish = false` (journal/D-065)",
                    dependency["name"].as_str().unwrap_or("?")
                ));
            }
        }
    }
    Ok(breaches)
}

/// An exception of `deny.toml`'s `[advisories] ignore`: what it names, and the date its reason ends with.
struct Exception {
    named: String,
    revisit: Option<Date>,
}

/// The exceptions of `deny.toml`, none if it has no `[advisories] ignore`.
fn exceptions(deny: &str) -> Result<Vec<Exception>> {
    let deny: toml::Table = toml::from_str(deny).context("deny.toml is not TOML")?;
    let Some(advisories) = deny.get("advisories") else {
        return Ok(Vec::new());
    };
    let Some(advisories) = advisories.as_table() else {
        bail!("deny.toml: `advisories` is not a table");
    };
    let Some(ignore) = advisories.get("ignore") else {
        return Ok(Vec::new());
    };
    let Some(ignore) = ignore.as_array() else {
        bail!("deny.toml: `[advisories] ignore` is not a list");
    };
    Ok(ignore
        .iter()
        .map(|entry| Exception {
            named: entry
                .get("id")
                .or_else(|| entry.get("crate"))
                .and_then(toml::Value::as_str)
                .or_else(|| entry.as_str())
                .unwrap_or("?")
                .to_owned(),
            revisit: entry
                .get("reason")
                .and_then(toml::Value::as_str)
                .and_then(revisit_date),
        })
        .collect())
}

/// Every exception whose reason does not end with a well-formed `[revisit YYYY-MM-DD]`, whatever the day.
fn exception_breaches(deny: &str) -> Result<Vec<String>> {
    Ok(exceptions(deny)?
        .into_iter()
        .filter(|exception| exception.revisit.is_none())
        .map(|exception| {
            format!(
                "deny.toml: the exception {} does not end its reason with `[revisit YYYY-MM-DD]` \
                 (journal/D-065)",
                exception.named
            )
        })
        .collect())
}

/// Every exception whose revisit date is past, or more than a year after `today` (a date that far would never be
/// reached in practice). Exceptions without a date are [`check`]'s.
///
/// # Errors
/// When `deny` is not TOML, or its exceptions are not a list.
pub fn check_dates(deny: &str, today: Date) -> Result<Vec<String>> {
    let horizon = Date {
        year: today.year.saturating_add(1),
        ..today
    };
    let mut breaches = Vec::new();
    for exception in exceptions(deny)? {
        let named = &exception.named;
        match exception.revisit {
            Some(date) if date < today => breaches.push(format!(
                "deny.toml: the exception {named} was to be revisited on {date}: read the advisory again, then \
                 remove the exception or give it a new date (journal/D-065)"
            )),
            Some(date) if date > horizon => breaches.push(format!(
                "deny.toml: the exception {named} is to be revisited on {date}, more than a year ahead: give it a \
                 nearer date (journal/D-065)"
            )),
            _ => {}
        }
    }
    Ok(breaches)
}

/// The date of a reason ending with `[revisit YYYY-MM-DD]`.
fn revisit_date(reason: &str) -> Option<Date> {
    let inner = reason
        .trim_end()
        .strip_suffix(']')?
        .rsplit_once("[revisit ")?
        .1;
    Date::parse(inner)
}

/// The names built in more than one version: reported, not failed (journal/D-065).
fn duplicates(tree: &str) -> Result<Vec<String>> {
    let mut versions: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for entry in tree_entries(tree)? {
        versions
            .entry(entry.name)
            .or_default()
            .insert(entry.version);
    }
    Ok(versions
        .into_iter()
        .filter(|(_, versions)| versions.len() > 1)
        .map(|(name, versions)| {
            let versions: Vec<&str> = versions.into_iter().collect();
            format!(
                "{name} is built in {} versions: {}",
                versions.len(),
                versions.join(", ")
            )
        })
        .collect())
}

/// A day of the Gregorian calendar, ordered in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    /// The year.
    pub year: u16,
    /// The month, 1 to 12.
    pub month: u8,
    /// The day of the month, 1 to 31.
    pub day: u8,
}

impl Date {
    /// Reads `YYYY-MM-DD`; `None` for anything else, an impossible month or day included.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let (Some(year), Some(month), Some(day), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return None;
        };
        let digits = |part: &str, count: usize| {
            part.len() == count && part.bytes().all(|byte| byte.is_ascii_digit())
        };
        if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
            return None;
        }
        let date = Self {
            year: year.parse().ok()?,
            month: month.parse().ok()?,
            day: day.parse().ok()?,
        };
        ((1..=12).contains(&date.month)
            && (1..=days_in_month(date.year, date.month)).contains(&date.day))
        .then_some(date)
    }

    /// The day `days` after 1970-01-01 (Howard Hinnant's `civil_from_days`); `None` past the year 65535.
    ///
    /// # Panics
    /// Never: the arithmetic always gives a month of 1 to 12 and a day of 1 to 31.
    #[must_use]
    pub fn from_unix_days(days: u32) -> Option<Self> {
        let z = i64::from(days) + 719_468;
        let era = z.div_euclid(146_097);
        let day_of_era = z.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Some(Self {
            year: u16::try_from(year).ok()?,
            month: u8::try_from(month).expect("a month is 1 to 12"),
            day: u8::try_from(day).expect("a day is 1 to 31"),
        })
    }

    /// Today, in UTC, from the system clock.
    ///
    /// # Errors
    /// When the clock reads before 1970 or after 65535.
    pub fn today() -> Result<Self> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("the system clock reads before 1970")?
            .as_secs();
        u32::try_from(seconds / 86_400)
            .ok()
            .and_then(Self::from_unix_days)
            .context("the system clock reads after the year 65535")
    }
}

impl fmt::Display for Date {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        Date::parse(text).unwrap()
    }

    #[test]
    fn permissive_licences_and_choices_among_them_pass() {
        for expression in [
            "MIT",
            "MIT OR Apache-2.0",
            "MIT/Apache-2.0",
            "Apache-2.0 / MIT",
            "MIT OR GPL-3.0-only",
            "(MIT OR Apache-2.0) AND Unicode-3.0",
            "(Apache-2.0 OR MIT) AND BSD-3-Clause",
            "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
        ] {
            assert!(licence_allowed("any", expression).unwrap(), "{expression}");
        }
    }

    #[test]
    fn copyleft_or_unknown_licences_fail() {
        for expression in [
            "GPL-3.0-only",
            "WTFPL",
            "MIT AND GPL-3.0-only",
            "MIT AND Unicode-DFS-2016",
            "GPL-2.0 WITH Classpath-exception-2.0",
            "MPL-2.0",
        ] {
            assert!(!licence_allowed("any", expression).unwrap(), "{expression}");
        }
    }

    #[test]
    fn mpl_is_allowed_for_the_listed_host_tools_only() {
        assert!(licence_allowed("cbindgen", "MPL-2.0").unwrap());
        assert!(licence_allowed("serialport", "MPL-2.0").unwrap());
        assert!(!licence_allowed("postcard", "MPL-2.0").unwrap());
    }

    #[test]
    fn a_malformed_expression_is_an_error_not_a_pass() {
        for expression in [
            "",
            "MIT OR",
            "(MIT",
            "MIT)",
            "MIT AND AND Apache-2.0",
            "MIT WITH",
        ] {
            assert!(
                licence_allowed("any", expression).is_err(),
                "{expression:?}"
            );
        }
    }

    const TREE: &str = "\
oc-core v0.8.0 (/work/crates/oc-core)\tMIT OR Apache-2.0
postcard v1.1.3\tMIT OR Apache-2.0
heapless v0.7.17\tMIT OR Apache-2.0
bon-macros v3.10.3 (proc-macro)\tMIT OR Apache-2.0

heapless v0.8.0\tMIT OR Apache-2.0
postcard v1.1.3\tMIT OR Apache-2.0 (*)
terminfo v0.9.0\tWTFPL
nameless v1.0.0\t
";

    #[test]
    fn the_tree_reports_each_package_once_with_its_licence() {
        let breaches = licence_breaches(TREE).unwrap();
        assert_eq!(breaches.len(), 2, "{breaches:#?}");
        assert!(breaches[0].starts_with("nameless 1.0.0 declares no licence"));
        assert!(breaches[1].starts_with("terminfo 0.9.0 is under `WTFPL`"));
    }

    #[test]
    fn duplicates_are_names_built_in_several_versions() {
        assert_eq!(
            duplicates(TREE).unwrap(),
            ["heapless is built in 2 versions: 0.7.17, 0.8.0"]
        );
    }

    #[test]
    fn a_tree_line_without_a_licence_column_is_an_error() {
        assert!(licence_breaches("postcard v1.1.3 MIT\n").is_err());
    }

    #[test]
    fn only_crates_io_and_the_workspace_are_allowed_sources() {
        let lock = format!(
            r#"
version = 4

[[package]]
name = "oc-core"
version = "0.8.0"

[[package]]
name = "postcard"
version = "1.1.3"
source = "{CRATES_IO}"

[[package]]
name = "forked"
version = "0.1.0"
source = "git+https://example.org/forked#abc"

[[package]]
name = "elsewhere"
version = "2.0.0"
source = "registry+https://example.org/index"

[[package]]
name = "beside"
version = "0.3.0"
"#
        );
        let members = BTreeSet::from(["oc-core".to_owned()]);
        let breaches = source_breaches(&lock, &members).unwrap();
        assert_eq!(breaches.len(), 3, "{breaches:#?}");
        assert!(breaches[0].starts_with("forked 0.1.0 comes from git+"));
        assert!(breaches[1].starts_with("elsewhere 2.0.0 comes from registry+https://example.org"));
        assert!(breaches[2].starts_with("beside 0.3.0 has no source and is not a workspace crate"));
    }

    const METADATA: &str = r#"{"packages": [
        {"name": "unpublished", "publish": [],
         "dependencies": [{"name": "oc-buildinfo", "req": "*", "path": "/work/crates/oc-buildinfo", "kind": null}]},
        {"name": "versioned", "publish": null,
         "dependencies": [{"name": "oc-core", "req": "^0.8.0", "path": "/work/crates/oc-core", "kind": null},
                          {"name": "serde", "req": "^1.0", "path": null, "kind": null},
                          {"name": "oc-sim", "req": "*", "path": "/work/crates/oc-sim", "kind": "dev"}]},
        {"name": "oc-sim", "publish": null,
         "dependencies": [{"name": "oc-buildinfo", "req": "*", "path": "/work/crates/oc-buildinfo", "kind": "build"}]}
    ]}"#;

    #[test]
    fn a_path_dependency_without_a_version_needs_publish_false_unless_dev_only() {
        let breaches = wildcard_breaches(METADATA).unwrap();
        assert_eq!(breaches.len(), 1, "{breaches:#?}");
        assert!(breaches[0].starts_with("oc-sim may be published but depends on oc-buildinfo"));
    }

    #[test]
    fn the_workspace_members_are_the_crates_metadata_lists() {
        assert_eq!(
            workspace_members(METADATA).unwrap(),
            BTreeSet::from([
                "oc-sim".to_owned(),
                "unpublished".to_owned(),
                "versioned".to_owned()
            ])
        );
    }

    const DENY: &str = r#"
[advisories]
ignore = [
    { id = "RUSTSEC-2026-0110", reason = "no replacement yet [revisit 2027-03-09]" },
    { id = "RUSTSEC-2026-0574", reason = "unused function [revisit 2026-12-01]" },
    { id = "RUSTSEC-2026-0575", reason = "no date" },
    "RUSTSEC-2026-0576",
    { crate = "pin-project-lite@0.2.17", reason = "yanked [revisit 2026-13-01]" },
    { id = "RUSTSEC-2026-0577", reason = "far ahead [revisit 2099-01-01]" },
]
"#;

    #[test]
    fn every_exception_carries_a_well_formed_revisit_date_whatever_the_day() {
        let breaches = exception_breaches(DENY).unwrap();
        assert_eq!(breaches.len(), 3, "{breaches:#?}");
        assert!(breaches[0].contains("RUSTSEC-2026-0575 does not end its reason"));
        assert!(breaches[1].contains("RUSTSEC-2026-0576 does not end its reason"));
        assert!(breaches[2].contains("pin-project-lite@0.2.17 does not end its reason"));
    }

    #[test]
    fn dates_past_or_more_than_a_year_ahead_fail_the_dated_check() {
        let breaches = check_dates(DENY, date("2026-12-09")).unwrap();
        assert_eq!(breaches.len(), 2, "{breaches:#?}");
        assert!(breaches[0].contains("RUSTSEC-2026-0574 was to be revisited on 2026-12-01"));
        assert!(breaches[1].contains("RUSTSEC-2026-0577 is to be revisited on 2099-01-01"));
    }

    #[test]
    fn an_exception_holds_from_a_year_ahead_to_its_revisit_day() {
        let deny = r#"[advisories]
ignore = [{ id = "RUSTSEC-2026-0110", reason = "x [revisit 2027-03-09]" }]"#;
        for today in ["2026-03-09", "2027-03-09"] {
            assert_eq!(
                check_dates(deny, date(today)).unwrap(),
                Vec::<String>::new(),
                "{today}"
            );
        }
        for today in ["2026-03-08", "2027-03-10"] {
            assert_eq!(check_dates(deny, date(today)).unwrap().len(), 1, "{today}");
        }
    }

    #[test]
    fn no_exception_is_no_breach() {
        assert_eq!(
            exception_breaches("[graph]\n").unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            check_dates("[advisories]\nyanked = \"deny\"\n", date("2026-12-09")).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_malformed_exception_list_is_an_error_not_a_pass() {
        for deny in [
            "[advisories]\nignore = { id = \"RUSTSEC-2026-0110\" }\n",
            "advisories = 3\n",
        ] {
            assert!(exception_breaches(deny).is_err(), "{deny}");
            assert!(check_dates(deny, date("2026-12-09")).is_err(), "{deny}");
        }
    }

    #[test]
    fn dates_read_and_compare_as_days() {
        assert_eq!(date("2027-03-09").to_string(), "2027-03-09");
        assert!(date("2026-12-31") < date("2027-01-01"));
        assert_eq!(
            Date::parse("2028-02-29"),
            Some(Date {
                year: 2028,
                month: 2,
                day: 29
            })
        );
        for wrong in [
            "2027-02-29",
            "2027-13-01",
            "2027-1-01",
            "27-01-01",
            "2027-01-01-01",
            "2027-+3-09",
            "+027-03-09",
            "today",
        ] {
            assert_eq!(Date::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn unix_days_map_to_the_calendar() {
        assert_eq!(Date::from_unix_days(0), Some(date("1970-01-01")));
        assert_eq!(Date::from_unix_days(11_016), Some(date("2000-02-29")));
        assert_eq!(Date::from_unix_days(20_796), Some(date("2026-12-09")));
        assert_eq!(Date::from_unix_days(u32::MAX), None);
    }

    #[test]
    fn check_gathers_breaches_and_warnings() {
        let report = check(&Inputs {
            tree: TREE,
            metadata: METADATA,
            lock: "version = 4\n[[package]]\nname = \"oc-sim\"\nversion = \"0.8.0\"\n",
            deny: DENY,
        })
        .unwrap();
        // Two licences, one wildcard, three exceptions; no date checked.
        assert_eq!(report.breaches.len(), 6, "{:#?}", report.breaches);
        assert_eq!(report.warnings.len(), 1);
    }
}
