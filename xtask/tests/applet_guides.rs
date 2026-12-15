//! Enforces the applet layout rule (journal/D-063).
//!
//! Every applet is a directory, `crates/oc-core/src/apps/<name>/`, holding
//! its `mod.rs` and its user guide, `README.md`. The guides used to be
//! written when someone thought of it, and seven applets had none; a test
//! turns the rule, without exception, into a build failure, like the pin rule (journal/D-007).
//!
//! The applets are those the image can run: every [`AppId`] of
//! [`AppId::ALL`]. Each one's type is the one [`Instance::new`] builds for
//! it, named by the instance's `Debug` text (`Gfx(GfxDemoApp { .. })`);
//! its module is the directory under `apps/` whose code defines that type,
//! read by the lexer of `tests/common/mod.rs`. Looking for `impl App for`
//! lines instead missed `impl super::App for` and `impl<'a> App for`
//! (issue #95). Two applets may not share a directory: each has its own
//! guide.
//!
//! `AppId::ALL` is written by hand, so a variant could be left out of it,
//! and out of the test with it. The variants are therefore also read from
//! the list the compiler writes: `AppId`'s derived `Deserialize` hands
//! every variant's name to `Deserializer::deserialize_enum`, which a
//! deserializer of the test's own records; the names and `ALL` must match.
//! A `serde` attribute on `AppId` (`skip`, `rename`, `alias`) would make
//! that list differ from the variants, so it is refused.

mod common;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use oc_core::apps::{AppId, Instance};
use serde::Deserialize;
use serde::de::{self, Deserializer, Visitor};

/// The variants a derived `Deserialize` lists, carried out as the error of
/// a deserialization that never produces a value.
#[derive(Debug)]
struct Variants(&'static [&'static str]);

impl fmt::Display for Variants {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "variants {:?}", self.0)
    }
}

impl std::error::Error for Variants {}

impl de::Error for Variants {
    fn custom<T: fmt::Display>(_: T) -> Self {
        Self(&[])
    }
}

/// A deserializer that holds no data and only records the variants an
/// enum's `Deserialize` asks for.
struct VariantLister;

impl<'de> Deserializer<'de> for VariantLister {
    type Error = Variants;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Variants> {
        Err(Variants(&[]))
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        variants: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Variants> {
        Err(Variants(variants))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }
}

/// The names of `AppId`'s variants, as its derived `Deserialize` lists them.
fn variant_names() -> &'static [&'static str] {
    match AppId::deserialize(VariantLister) {
        Err(Variants(names)) => names,
        Ok(id) => panic!("a deserializer without data produced `{id:?}`"),
    }
}

/// Whether the definition of `AppId` in `text`, its attributes and its
/// body, carries a `serde(…)` attribute.
fn app_id_has_serde_attribute(text: &str) -> bool {
    let tokens = common::names(text);
    let at = tokens
        .windows(2)
        .position(|pair| pair[0].is_ident("enum") && pair[1].is_ident("AppId"))
        .expect("`enum AppId` is defined in `apps/mod.rs`");
    // Its attributes, back to the end of the item before it.
    let start = tokens[..at]
        .iter()
        .rposition(|token| token.is_punct(';') || token.is_punct('}'))
        .map_or(0, |end| end + 1);
    // Its body, to the brace that closes it.
    let mut depth = 0_usize;
    let mut end = tokens.len();
    for (index, token) in tokens.iter().enumerate().skip(at) {
        if token.is_punct('{') {
            depth += 1;
        } else if token.is_punct('}') {
            depth -= 1;
            if depth == 0 {
                end = index;
                break;
            }
        }
    }
    tokens[start..end]
        .windows(2)
        .any(|pair| pair[0].is_ident("serde") && pair[1].is_punct('('))
}

#[test]
fn the_serde_attribute_check_reads_app_id_only() {
    let plain = "struct X; #[derive(Deserialize)] pub enum AppId { A, B } \
                 #[serde(rename = \"y\")] struct Y;";
    assert!(!app_id_has_serde_attribute(plain));
    assert!(app_id_has_serde_attribute(
        "#[derive(Deserialize)] #[serde(rename_all = \"lowercase\")] enum AppId { A }"
    ));
    assert!(app_id_has_serde_attribute(
        "enum AppId { A, #[serde(skip)] B }"
    ));
}

#[test]
fn every_variant_of_app_id_is_in_all() {
    let source = fs::read_to_string(apps_dir().join("mod.rs")).expect("apps/mod.rs is readable");
    assert!(
        !app_id_has_serde_attribute(&source),
        "`AppId` carries a `serde` attribute: the names its `Deserialize` lists may no longer be \
         its variants, which this test reads through them"
    );
    let names = variant_names();
    assert!(!names.is_empty(), "`AppId`'s variants not read");
    let listed: Vec<String> = AppId::ALL.iter().map(|id| format!("{id:?}")).collect();
    let missing: Vec<&str> = names
        .iter()
        .copied()
        .filter(|name| !listed.iter().any(|id| id == name))
        .collect();
    assert!(
        missing.is_empty(),
        "`AppId::ALL` leaves out {missing:?}: the menu and the guides' test would miss them"
    );
    let unknown: Vec<&String> = listed
        .iter()
        .filter(|id| !names.contains(&id.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "`AppId`'s `Deserialize` does not list {unknown:?}, which `AppId::ALL` holds"
    );
}

/// The applets' parent directory, from the workspace's root.
const APPS: &str = "crates/oc-core/src/apps";

/// A source file of `oc_core::apps` and where it sits under it.
#[derive(Debug)]
struct Source {
    /// The file's path, relative to [`APPS`].
    relative: PathBuf,
    /// Its text.
    text: String,
}

fn apps_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(APPS)
}

fn sources() -> Vec<Source> {
    let root = apps_dir();
    let mut sources = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()));
        for entry in entries {
            let path = entry.expect("readable directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
                common::assert_lexes(&path, &text);
                let relative = path
                    .strip_prefix(&root)
                    .expect("a source under the applets' directory")
                    .to_path_buf();
                sources.push(Source { relative, text });
            }
        }
    }
    sources.sort_by(|a, b| a.relative.cmp(&b.relative));
    sources
}

/// The name of the type `id`'s instance holds: the identifier its `Debug`
/// text opens its variant with, `GfxDemoApp` in `Gfx(GfxDemoApp { .. })`.
fn type_of(id: AppId) -> String {
    let instance = Instance::new(id);
    assert_eq!(
        instance.app().id(),
        id,
        "`Instance::new({id:?})` built another applet"
    );
    let text = format!("{instance:?}");
    let (_, inner) = text
        .split_once('(')
        .unwrap_or_else(|| panic!("`{text}` is not a variant holding an applet"));
    inner
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| panic!("no type name in `{text}`"))
        .to_owned()
}

/// Whether the code of `text` defines the type `name`, as a struct, an
/// enum or a union.
fn defines(text: &str, name: &str) -> bool {
    common::names(text).windows(2).any(|pair| {
        (pair[0].is_ident("struct") || pair[0].is_ident("enum") || pair[0].is_ident("union"))
            && pair[1].is_ident(name)
    })
}

/// An applet: its id, and the files under [`APPS`] that define its type.
#[derive(Debug)]
struct Applet {
    /// What the menu and the probe know it by.
    id: AppId,
    /// Its type's name.
    name: String,
    /// The files that define its type, relative to [`APPS`]: one, unless
    /// the layout is broken.
    files: Vec<PathBuf>,
}

fn applets() -> Vec<Applet> {
    let sources = sources();
    AppId::ALL
        .into_iter()
        .map(|id| {
            let name = type_of(id);
            let files = sources
                .iter()
                .filter(|source| defines(&source.text, &name))
                .map(|source| source.relative.clone())
                .collect();
            Applet { id, name, files }
        })
        .collect()
}

#[test]
fn the_type_and_its_definition_are_read_from_code() {
    assert_eq!(type_of(AppId::Gfx), "GfxDemoApp");
    assert_eq!(type_of(AppId::Nothing), "NothingApp");
    assert!(defines("pub struct ToneApp {}", "ToneApp"));
    assert!(defines("pub(crate) struct X<'a> { a: &'a u8 }", "X"));
    assert!(defines("#[derive(Debug)]\nstruct X;", "X"));
    assert!(defines("pub struct r#ToneApp {}", "ToneApp"));
    assert!(!defines("pub struct ToneAppState {}", "ToneApp"));
    assert!(!defines("// struct ToneApp {}", "ToneApp"));
    assert!(!defines("let s = \"struct ToneApp\";", "ToneApp"));
    assert!(!defines("impl App for ToneApp {}", "ToneApp"));
}

/// What breaks the layout rule among `applets`, whose directories are
/// under `root`.
fn layout_faults(applets: Vec<Applet>, root: &Path) -> Vec<String> {
    let mut faults = Vec::new();
    let mut owners: Vec<(String, AppId)> = Vec::new();
    for Applet { id, name, files } in applets {
        let [file] = files.as_slice() else {
            faults.push(format!(
                "`{name}`, the type of `AppId::{id:?}`, is defined in {} files under {APPS}, \
                 not one: {files:?}",
                files.len()
            ));
            continue;
        };
        let module = file
            .components()
            .next()
            .expect("a file has a first component")
            .as_os_str()
            .to_string_lossy()
            .into_owned();
        if file.components().count() == 1 {
            let module = module.strip_suffix(".rs").unwrap_or(&module);
            faults.push(format!(
                "`{}` is a single file: move it to `{module}/mod.rs`",
                file.display()
            ));
            continue;
        }
        if let Some((_, other)) = owners.iter().find(|(owner, _)| *owner == module) {
            faults.push(format!(
                "`AppId::{id:?}` and `AppId::{other:?}` share `{module}/`: give each its directory"
            ));
            continue;
        }
        owners.push((module.clone(), id));
        let dir = root.join(&module);
        if !dir.join("mod.rs").is_file() {
            faults.push(format!("`{module}/` has no `mod.rs`"));
        }
        if !dir.join("README.md").is_file() {
            faults.push(format!(
                "`{module}/` has no `README.md`: write its user guide (journal/D-063)"
            ));
        }
    }
    faults
}

#[test]
fn two_applets_may_not_share_a_directory() {
    let applet = |id, name: &str, file: &str| Applet {
        id,
        name: name.to_owned(),
        files: vec![PathBuf::from(file)],
    };
    let faults = layout_faults(
        vec![
            applet(AppId::Melody, "MelodyApp", "melody/mod.rs"),
            applet(AppId::Rhythm, "RhythmApp", "melody/rhythm.rs"),
        ],
        &apps_dir(),
    );
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("share `melody/`"), "{faults:?}");
}

#[test]
fn every_applet_is_a_directory_with_its_guide() {
    let faults = layout_faults(applets(), &apps_dir());
    assert!(
        faults.is_empty(),
        "applet layout rule broken:\n{}",
        faults.join("\n")
    );
}
