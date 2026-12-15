//! Builds the browser simulator into `dist/web/sim/`, beside the probe
//! (journal/D-064).
//!
//! `oc-websim` is compiled for `wasm32-unknown-unknown` and copied as is,
//! with no glue: the page's audio worklet instantiates it with an empty
//! import object, so a module that imports anything would fail there, in the
//! browser, at power-on. The build checks it here instead. The debugging
//! sections the release profile keeps (`debug = 2`, for the firmware) are
//! dropped on the way: they are most of the file and the browser does not
//! read them.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::demos::{self, DEMOS_DIR};
use crate::guides::{self, GUIDES_DIR};
use crate::web::{Stamp, WEB_DIR, WEB_TARGET, copy_static, stamp_files};
use crate::{cargo, paths};

/// Cargo package name of the simulator's module.
const SIM_PACKAGE: &str = "oc-websim";

/// The page's directory, under `web/` and under `dist/web/`.
const SIM_DIR: &str = "sim";

/// The module's name next to the page.
const SIM_WASM: &str = "oc_websim.wasm";

/// Files whose contents make the fingerprint: everything the page loads.
const FINGERPRINTED: [&str; 5] = ["index.html", "sim.js", "worklet.js", "sim.css", SIM_WASM];

/// What the page loads, stamped with the build.
const STAMPED: [Stamp; 4] = [
    Stamp {
        file: "index.html",
        from: r#"src="sim.js""#,
        to: r#"src="sim.js?v={}""#,
    },
    Stamp {
        file: "index.html",
        from: r#"href="sim.css""#,
        to: r#"href="sim.css?v={}""#,
    },
    Stamp {
        file: "sim.js",
        from: r#""./worklet.js""#,
        to: r#""./worklet.js?v={}""#,
    },
    Stamp {
        file: "sim.js",
        from: r#""./oc_websim.wasm""#,
        to: r#""./oc_websim.wasm?v={}""#,
    },
];

/// Builds the simulator's page into `web_out`'s `sim/`.
pub(crate) fn build(web_out: &Path) -> Result<()> {
    let root = paths::workspace_root();
    let mut command = Command::new(cargo::cargo_binary());
    command.current_dir(root).args([
        "build",
        "--package",
        SIM_PACKAGE,
        "--target",
        WEB_TARGET,
        "--release",
    ]);
    cargo::run(command)?;

    let wasm_path = paths::target_dir()
        .join(WEB_TARGET)
        .join("release")
        .join(format!("{}.wasm", SIM_PACKAGE.replace('-', "_")));
    let wasm =
        fs::read(&wasm_path).with_context(|| format!("cannot read {}", wasm_path.display()))?;
    let imports = imports(&wasm)?;
    if !imports.is_empty() {
        bail!(
            "{} imports {}: the worklet instantiates it with no import (journal/D-064)",
            wasm_path.display(),
            imports.join(", ")
        );
    }
    let wasm = without_debug_sections(&wasm)?;

    let out = web_out.join(SIM_DIR);
    fs::create_dir_all(&out).with_context(|| format!("cannot create {}", out.display()))?;
    copy_static(&root.join(WEB_DIR).join(SIM_DIR), &out)?;
    let demos = demos::build(
        &root.join(WEB_DIR).join(SIM_DIR).join(DEMOS_DIR),
        &out.join(DEMOS_DIR),
    )?;
    let guides = guides::build(root, &out.join(GUIDES_DIR))?;
    let target = out.join(SIM_WASM);
    fs::write(&target, &wasm).with_context(|| format!("cannot write {}", target.display()))?;
    stamp_files(&out, &FINGERPRINTED, &STAMPED)?;
    println!(
        "simulator: {} ({} KiB module, {demos} demo(s), {guides} guide(s))",
        out.display(),
        wasm.len().div_ceil(1024)
    );
    Ok(())
}

/// One section of a WebAssembly module: its identifier and where its
/// contents lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Section {
    id: u8,
    /// The whole section, header included.
    start: usize,
    /// Where its contents start, after the header.
    contents: usize,
    end: usize,
}

/// The magic number and version every module starts with.
const PREAMBLE: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

/// The custom section's identifier, the import section's.
const CUSTOM: u8 = 0;
const IMPORT: u8 = 2;

/// An unsigned LEB128 number at `*at`, moved past it.
fn leb128(bytes: &[u8], at: &mut usize) -> Result<usize> {
    let mut value = 0_usize;
    for shift in (0..35).step_by(7) {
        let Some(&byte) = bytes.get(*at) else {
            bail!("truncated module: a number runs past its end");
        };
        *at += 1;
        value |= usize::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    bail!("malformed module: a number longer than 32 bits")
}

/// A name (length and UTF-8 bytes) at `*at`, moved past it.
fn name<'a>(bytes: &'a [u8], at: &mut usize) -> Result<&'a str> {
    let len = leb128(bytes, at)?;
    let Some(text) = bytes.get(*at..*at + len) else {
        bail!("truncated module: a name runs past its end");
    };
    *at += len;
    std::str::from_utf8(text).context("malformed module: a name is not UTF-8")
}

/// The sections of `module`, in order.
fn sections(module: &[u8]) -> Result<Vec<Section>> {
    if module.get(..PREAMBLE.len()) != Some(&PREAMBLE[..]) {
        bail!("not a WebAssembly module");
    }
    let mut sections = Vec::new();
    let mut at = PREAMBLE.len();
    while at < module.len() {
        let start = at;
        let id = module[at];
        at += 1;
        let len = leb128(module, &mut at)?;
        let contents = at;
        let end = contents + len;
        if end > module.len() {
            bail!("truncated module: section {id} runs past its end");
        }
        sections.push(Section {
            id,
            start,
            contents,
            end,
        });
        at = end;
    }
    Ok(sections)
}

/// What `module` imports, as `module.name`.
fn imports(module: &[u8]) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for section in sections(module)? {
        if section.id != IMPORT {
            continue;
        }
        let body = &module[..section.end];
        let mut at = section.contents;
        for _ in 0..leb128(body, &mut at)? {
            let from = name(body, &mut at)?;
            let field = name(body, &mut at)?;
            found.push(format!("{from}.{field}"));
            skip_import_description(body, &mut at)?;
        }
    }
    Ok(found)
}

/// Moves `*at` past an import's description.
fn skip_import_description(bytes: &[u8], at: &mut usize) -> Result<()> {
    let Some(&kind) = bytes.get(*at) else {
        bail!("truncated module: an import has no description");
    };
    *at += 1;
    let limits = |at: &mut usize| -> Result<()> {
        let flags = leb128(bytes, at)?;
        leb128(bytes, at)?;
        if flags & 1 != 0 {
            leb128(bytes, at)?;
        }
        Ok(())
    };
    match kind {
        // A function: its type's index.
        0 => {
            leb128(bytes, at)?;
        }
        // A table: its element type, then its limits.
        1 => {
            *at += 1;
            limits(at)?;
        }
        // A memory: its limits.
        2 => limits(at)?,
        // A global: its type and mutability.
        3 => *at += 2,
        _ => bail!("malformed module: an import of kind {kind}"),
    }
    Ok(())
}

/// `module` without its `.debug_*` custom sections.
fn without_debug_sections(module: &[u8]) -> Result<Vec<u8>> {
    let mut kept = PREAMBLE.to_vec();
    for section in sections(module)? {
        if section.id == CUSTOM {
            let mut at = section.contents;
            if name(&module[..section.end], &mut at)?.starts_with(".debug") {
                continue;
            }
        }
        kept.extend_from_slice(&module[section.start..section.end]);
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section with identifier `id` and `contents`.
    fn section(id: u8, contents: &[u8]) -> Vec<u8> {
        let mut bytes = vec![id, u8::try_from(contents.len()).unwrap()];
        bytes.extend_from_slice(contents);
        bytes
    }

    /// A custom section named `name`.
    fn custom(name: &str, payload: &[u8]) -> Vec<u8> {
        let mut contents = vec![u8::try_from(name.len()).unwrap()];
        contents.extend_from_slice(name.as_bytes());
        contents.extend_from_slice(payload);
        section(CUSTOM, &contents)
    }

    fn module(sections: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = PREAMBLE.to_vec();
        for section in sections {
            bytes.extend_from_slice(section);
        }
        bytes
    }

    /// An import section of one function `env.f`.
    fn one_import() -> Vec<u8> {
        section(IMPORT, &[1, 3, b'e', b'n', b'v', 1, b'f', 0, 0])
    }

    #[test]
    fn a_module_without_an_import_section_imports_nothing() {
        let type_section = section(1, &[0]);
        assert_eq!(
            imports(&module(&[type_section])).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_import_is_named() {
        assert_eq!(imports(&module(&[one_import()])).unwrap(), ["env.f"]);
    }

    #[test]
    fn only_the_debugging_sections_are_dropped() {
        let original = module(&[
            section(1, &[0]),
            custom(".debug_info", &[1, 2, 3]),
            custom("name", &[4]),
            custom(".debug_str", &[5]),
        ]);
        let stripped = without_debug_sections(&original).unwrap();
        assert_eq!(stripped, module(&[section(1, &[0]), custom("name", &[4])]));
    }

    #[test]
    fn a_truncated_module_is_refused() {
        let mut bytes = module(&[section(1, &[0, 0, 0])]);
        bytes.pop();
        assert!(sections(&bytes).is_err());
        assert!(sections(b"not wasm").is_err());
    }

    #[test]
    fn the_real_page_holds_every_url_once() {
        use std::collections::BTreeSet;

        let root = paths::workspace_root().join(WEB_DIR).join(SIM_DIR);
        let files: BTreeSet<&str> = STAMPED.iter().map(|stamp| stamp.file).collect();
        for file in files {
            let text = fs::read_to_string(root.join(file)).unwrap();
            for stamp in STAMPED.iter().filter(|stamp| stamp.file == file) {
                assert_eq!(
                    text.matches(stamp.from).count(),
                    1,
                    "{file}: {}",
                    stamp.from
                );
            }
        }
    }
}
