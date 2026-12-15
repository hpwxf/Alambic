//! Builds the browser probe and flasher into `dist/web/` (journal/D-031).
//!
//! The page needs no JavaScript tooling: `oc-web` is compiled for
//! `wasm32-unknown-unknown`, the `wasm-bindgen` command line generates the
//! JavaScript glue next to it, and the static files of `web/` are copied
//! alongside. The glue only works with the exact `wasm-bindgen` version the
//! crate was built against, so that version is checked against `Cargo.lock`
//! before anything runs, rather than left to fail inside the browser.
//!
//! Every build stamps the page's own URLs with a fingerprint of what it
//! built (`app.js?v=…`, and the glue and the `.wasm` the script loads): a
//! browser reloading the page revalidates the page itself but may keep its
//! scripts from its cache, and an old script under a new page leaves the new
//! buttons without a handler.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::{cargo, paths, websim};
use oc_image::validate::{hex_encode, sha256_digest};

/// Cargo package name of the WebAssembly core.
const WEB_PACKAGE: &str = "oc-web";

/// Target the core is compiled for (`rust-toolchain.toml` provisions it).
pub(crate) const WEB_TARGET: &str = "wasm32-unknown-unknown";

/// Static files of the page, relative to the workspace root.
pub(crate) const WEB_DIR: &str = "web";

/// Builds the page into `dist/web/`.
pub(crate) fn build() -> Result<()> {
    let root = paths::workspace_root();
    let lock = fs::read_to_string(root.join("Cargo.lock")).context("cannot read Cargo.lock")?;
    let wanted = locked_version(&lock, "wasm-bindgen")
        .context("Cargo.lock has no wasm-bindgen package: is oc-web in the workspace?")?;
    check_bindgen_cli(&wanted)?;

    let mut command = Command::new(cargo::cargo_binary());
    command.current_dir(root).args([
        "build",
        "--package",
        WEB_PACKAGE,
        "--target",
        WEB_TARGET,
        "--release",
    ]);
    cargo::run(command)?;

    let wasm = paths::target_dir()
        .join(WEB_TARGET)
        .join("release")
        .join(format!("{}.wasm", WEB_PACKAGE.replace('-', "_")));
    let out = paths::dist_dir().join("web");
    if out.exists() {
        fs::remove_dir_all(&out).with_context(|| format!("cannot clear {}", out.display()))?;
    }
    fs::create_dir_all(&out).with_context(|| format!("cannot create {}", out.display()))?;

    let mut bindgen = Command::new("wasm-bindgen");
    bindgen
        .arg("--target")
        .arg("web")
        .arg("--no-typescript")
        .arg("--out-dir")
        .arg(&out)
        .arg(&wasm);
    cargo::run(bindgen)?;

    copy_static(&root.join(WEB_DIR), &out)?;
    stamp_files(&out, &FINGERPRINTED, &STAMPED)?;
    println!("page: {}", out.display());
    websim::build(&out)?;
    println!(
        "serve it from a secure context, e.g. `python3 -m http.server -d {} 8000`, \
         then open http://localhost:8000 in Chrome or Edge",
        out.display()
    );
    Ok(())
}

/// Fails with an install hint unless `wasm-bindgen --version` is `wanted`.
fn check_bindgen_cli(wanted: &str) -> Result<()> {
    let hint = format!("install it with `cargo install wasm-bindgen-cli --version {wanted}`");
    let output = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .with_context(|| format!("`wasm-bindgen` not found on PATH; {hint}"))?;
    let reported = String::from_utf8_lossy(&output.stdout);
    match cli_version(&reported) {
        Some(found) if found == wanted => Ok(()),
        Some(found) => bail!("`wasm-bindgen` is {found}, oc-web is built against {wanted}; {hint}"),
        None => bail!("cannot read the version of `wasm-bindgen` from {reported:?}; {hint}"),
    }
}

/// Files whose contents make the fingerprint: everything the page loads.
const FINGERPRINTED: [&str; 5] = [
    "index.html",
    "app.js",
    "style.css",
    "oc_web.js",
    "oc_web_bg.wasm",
];

/// A URL a page loads, and what it becomes once stamped with the build's
/// fingerprint.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stamp {
    /// The file that holds the URL.
    pub(crate) file: &'static str,
    /// The text as written in the source, exactly once.
    pub(crate) from: &'static str,
    /// The text once stamped, `{}` standing for the fingerprint.
    pub(crate) to: &'static str,
}

/// What the probe's page loads; a source that no longer holds one of them
/// fails the build rather than shipping an unstamped URL.
const STAMPED: [Stamp; 4] = [
    Stamp {
        file: "index.html",
        from: r#"src="app.js""#,
        to: r#"src="app.js?v={}""#,
    },
    Stamp {
        file: "index.html",
        from: r#"href="style.css""#,
        to: r#"href="style.css?v={}""#,
    },
    Stamp {
        file: "app.js",
        from: r#"from "./oc_web.js";"#,
        to: r#"from "./oc_web.js?v={}";"#,
    },
    Stamp {
        file: "app.js",
        from: "await init();",
        to: r#"await init({ module_or_path: new URL("./oc_web_bg.wasm?v={}", import.meta.url) });"#,
    },
];

/// Rewrites the files of `out` that `stamps` name with the fingerprint of
/// the `fingerprinted` files.
pub(crate) fn stamp_files(out: &Path, fingerprinted: &[&str], stamps: &[Stamp]) -> Result<()> {
    let mut contents = Vec::new();
    for name in fingerprinted {
        let path = out.join(name);
        contents
            .extend(fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?);
    }
    let token = fingerprint(&contents);
    let mut texts = BTreeMap::new();
    for stamp in stamps {
        if !texts.contains_key(stamp.file) {
            let path = out.join(stamp.file);
            let text = fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            texts.insert(stamp.file, text);
        }
    }
    stamped(&mut texts, stamps, &token)?;
    for (file, text) in texts {
        let path = out.join(file);
        fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(())
}

/// The first twelve hex digits of the SHA-256 of `contents`.
pub(crate) fn fingerprint(contents: &[u8]) -> String {
    let mut hex = hex_encode(&sha256_digest(contents));
    hex.truncate(12);
    hex
}

/// Stamps `texts`, by file name, with `token`.
fn stamped(texts: &mut BTreeMap<&str, String>, stamps: &[Stamp], token: &str) -> Result<()> {
    for stamp in stamps {
        let Some(text) = texts.get_mut(stamp.file) else {
            bail!("no {} to stamp", stamp.file);
        };
        if text.matches(stamp.from).count() != 1 {
            bail!(
                "{} should hold `{}` once, to stamp it with the build",
                stamp.file,
                stamp.from
            );
        }
        *text = text.replacen(stamp.from, &stamp.to.replace("{}", token), 1);
    }
    Ok(())
}

/// Copies every file of `from` (not its subdirectories) into `to`.
pub(crate) fn copy_static(from: &Path, to: &Path) -> Result<()> {
    let entries = fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))?;
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            let target = to.join(entry.file_name());
            fs::copy(entry.path(), &target)
                .with_context(|| format!("cannot copy to {}", target.display()))?;
        }
    }
    Ok(())
}

/// The version `Cargo.lock` records for `package`, from the line following
/// its `name = "…"` line.
fn locked_version(lock: &str, package: &str) -> Option<String> {
    let name = format!("name = \"{package}\"");
    let mut lines = lock.lines();
    lines.find(|line| line.trim() == name)?;
    let version = lines.next()?.trim().strip_prefix("version = \"")?;
    Some(version.strip_suffix('"')?.to_owned())
}

/// The version in `wasm-bindgen --version`'s output (`wasm-bindgen 0.2.x`).
fn cli_version(output: &str) -> Option<&str> {
    let mut words = output.split_whitespace();
    (words.next()? == "wasm-bindgen").then_some(())?;
    words.next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_locked_version_is_the_line_after_the_name() {
        let lock = "[[package]]\nname = \"wasm-bindgen-shared\"\nversion = \"9.9.9\"\n\n\
                    [[package]]\nname = \"wasm-bindgen\"\nversion = \"0.2.129\"\n";
        assert_eq!(
            locked_version(lock, "wasm-bindgen").as_deref(),
            Some("0.2.129")
        );
        assert_eq!(locked_version(lock, "serde"), None);
    }

    /// The probe's page and script as named texts.
    fn texts(html: &str, script: &str) -> BTreeMap<&'static str, String> {
        BTreeMap::from([
            ("index.html", html.to_owned()),
            ("app.js", script.to_owned()),
        ])
    }

    #[test]
    fn every_url_the_page_loads_is_stamped() {
        let html = r#"<link rel="stylesheet" href="style.css"><script type="module" src="app.js"></script>"#;
        let script = "import init, * as oc from \"./oc_web.js\";\nasync function main() {\n  await init();\n}";
        let mut texts = texts(html, script);
        stamped(&mut texts, &STAMPED, "abc").unwrap();
        let (html, script) = (&texts["index.html"], &texts["app.js"]);
        assert!(html.contains(r#"href="style.css?v=abc""#), "{html}");
        assert!(html.contains(r#"src="app.js?v=abc""#), "{html}");
        assert!(script.contains(r#"from "./oc_web.js?v=abc";"#), "{script}");
        assert!(
            script.contains(r#"new URL("./oc_web_bg.wasm?v=abc", import.meta.url)"#),
            "{script}"
        );
    }

    #[test]
    fn a_source_without_a_url_to_stamp_fails_the_build() {
        assert!(
            stamped(
                &mut texts("<html></html>", "await init();"),
                &STAMPED,
                "abc"
            )
            .is_err()
        );
    }

    #[test]
    fn the_real_sources_hold_every_url_once() {
        let root = paths::workspace_root().join(WEB_DIR);
        let html = fs::read_to_string(root.join("index.html")).unwrap();
        let script = fs::read_to_string(root.join("app.js")).unwrap();
        assert!(stamped(&mut texts(&html, &script), &STAMPED, "0").is_ok());
    }

    #[test]
    fn the_fingerprint_follows_the_contents() {
        assert_eq!(fingerprint(b"a").len(), 12);
        assert_ne!(fingerprint(b"a"), fingerprint(b"b"));
    }

    #[test]
    fn the_cli_version_is_read_from_its_banner() {
        assert_eq!(cli_version("wasm-bindgen 0.2.129\n"), Some("0.2.129"));
        assert_eq!(cli_version("something else 1.0"), None);
        assert_eq!(cli_version(""), None);
    }
}
