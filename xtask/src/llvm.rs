//! Access to the LLVM binary utilities shipped with the `llvm-tools` component.
//!
//! Using the toolchain-provided tools rather than a system `objcopy` keeps the
//! build reproducible and avoids the classic "wrong binutils for this target"
//! failure mode.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::{cargo, paths};
use xtask::{applet_size, dtcm_map, panic_check, size_check, stack_check, symbol_check};

/// Stable `llvm-size` flags: long option names, `SysV` table, hex radix.
///
/// Short aliases (`-A`, `-x`) exist today but have moved before; the long form
/// is what `xtask::size_check` is written against.
const LLVM_SIZE_ARGS: [&str; 2] = ["--format=sysv", "--radix=16"];

/// Prints a selective section table and runs the layout checklist on `elf`.
pub(crate) fn report_size(elf: &Path) -> Result<()> {
    let output = Command::new(tool("llvm-size")?)
        .args(LLVM_SIZE_ARGS)
        .arg(elf)
        .output()
        .with_context(|| format!("cannot run llvm-size on {}", elf.display()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("llvm-size failed with {}: {}", output.status, stderr.trim());
    }

    let stdout = String::from_utf8(output.stdout).context("llvm-size wrote non-UTF-8 output")?;
    if !output.stderr.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
    }

    println!("{}:", elf.display());
    let sections = size_check::parse_sysv(&stdout).map_err(|message| anyhow::anyhow!(message))?;
    println!("{}", size_check::format_section_table(&sections));
    println!();
    // Flash loadable size is validated by `cargo xtask flash --dry-run`; this
    // command is about section placement, not the naive llvm-size Total line.
    println!(
        "note: debug sections omitted; flash loadable size is reported by `cargo xtask flash --dry-run`"
    );
    println!();

    let flexram = flexram_split(elf)?;
    let mut report = size_check::check_layout(&sections, &flexram);
    let disassembly = objdump(elf, &["--disassemble", "--demangle", "--no-show-raw-insn"])?;
    let stack = stack_estimate(elf, &disassembly)?;
    if let Some(stack_size) = sections
        .iter()
        .find(|section| section.name == ".stack")
        .map(|section| section.size)
    {
        report
            .items
            .push(stack_check::check_stack(&stack, stack_size));
    }
    let nm = symbol_table(elf)?;
    let symbols = applet_size::parse_nm(&nm);
    report.items.push(symbol_check::check_float_formatting(
        &symbols,
        &symbol_check::formatter_references(&disassembly),
    ));
    report
        .items
        .push(symbol_check::check_debug_formatting(&symbols));
    report
        .items
        .push(panic_check::check_panic_formatting(&symbols));
    report.items.push(host_paths(elf)?);
    let map = dtcm_map::dtcm_map(&sections, &dtcm_map::parse_nm_data(&nm));
    report
        .items
        .push(dtcm_map::check_bss_order(&sections, &map));
    println!("{}", size_check::format_checklist(&report));
    println!();
    println!(
        "{}",
        stack_check::format_path("deepest stack path from main", &stack.main, 8)
    );
    if let Some(deepest) = stack.interrupts.iter().max_by_key(|path| path.bytes) {
        println!(
            "{}",
            stack_check::format_path("deepest interrupt", deepest, 4)
        );
    }
    if let Some(applet) = &stack.applet {
        println!(
            "{}",
            stack_check::format_path("deepest applet method, at every dyn App call", applet, 4)
        );
    }

    println!();
    println!("{}", dtcm_map::format_map(&map));

    println!();
    println!(
        "{}",
        applet_size::format_breakdown(&applet_breakdown(elf, &symbols)?)
    );

    if report.failed() {
        let failed = report
            .failures()
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>()
            .join(", ");
        bail!("firmware layout checklist failed ({failed})");
    }

    Ok(())
}

/// The main stack's deepest use in `elf`, from its `disassembly` and its
/// vector table (see `xtask::stack_check`).
fn stack_estimate(elf: &Path, disassembly: &str) -> Result<stack_check::StackEstimate> {
    let vectors = objdump(elf, &["--full-contents", "--section=.vector_table"])?;
    let graph = stack_check::parse_disassembly(disassembly);
    let vectors = stack_check::parse_vector_table(&vectors).map_err(anyhow::Error::msg)?;
    stack_check::estimate(&graph, &vectors).map_err(anyhow::Error::msg)
}

/// The symbols of `elf`, with their sizes, as `llvm-nm` prints them: the
/// functions the applets' shares and the float-formatting check read, the
/// statics the DTCM's map reads (`xtask::applet_size`,
/// `xtask::symbol_check`, `xtask::dtcm_map`).
fn symbol_table(elf: &Path) -> Result<String> {
    let output = Command::new(tool("llvm-nm")?)
        .args(["--print-size", "--demangle", "--defined-only", "-t", "d"])
        .arg(elf)
        .output()
        .with_context(|| format!("cannot run llvm-nm on {}", elf.display()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("llvm-nm failed with {}: {}", output.status, stderr.trim());
    }
    String::from_utf8(output.stdout).context("llvm-nm wrote non-UTF-8 output")
}

/// The `host-paths` row for `elf`: the bytes of the sections it loads,
/// searched for the build machine's directories (`xtask::panic_check`).
fn host_paths(elf: &Path) -> Result<size_check::CheckItem> {
    use object::{Object as _, ObjectSection as _, SectionFlags};

    let data = std::fs::read(elf).with_context(|| format!("cannot read {}", elf.display()))?;
    let file = object::File::parse(&*data)
        .with_context(|| format!("cannot parse {} as an object file", elf.display()))?;
    let mut sections = Vec::new();
    for section in file.sections() {
        let SectionFlags::Elf { sh_flags, .. } = section.flags() else {
            continue;
        };
        if sh_flags.0 & object::elf::SHF_ALLOC.0 == 0 {
            continue;
        }
        // A `NOBITS` section (`.bss`, `.uninit`) has no bytes to read.
        let bytes = section
            .data()
            .with_context(|| format!("cannot read a section of {}", elf.display()))?;
        sections.push(panic_check::LoadedSection {
            name: section.name().unwrap_or("?"),
            bytes,
        });
    }
    let mut prefixes = vec![
        paths::workspace_root().display().to_string(),
        sysroot()?.display().to_string(),
        // Where a prebuilt `core` says its sources were.
        "/rustc/".to_owned(),
    ];
    // The home directory holds Cargo's registry and rustup's toolchains,
    // wherever the workspace is.
    prefixes.extend(
        ["HOME", "USERPROFILE", "CARGO_HOME"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok()),
    );
    let prefixes: Vec<&str> = prefixes.iter().map(String::as_str).collect();
    Ok(panic_check::check_host_paths(&sections, &prefixes))
}

/// Each applet's share of the code in `elf`, from its `symbols` (see
/// `xtask::applet_size`).
fn applet_breakdown(elf: &Path, symbols: &[applet_size::Symbol]) -> Result<applet_size::Breakdown> {
    let mut breakdown = applet_size::attribute(symbols);
    (breakdown.states, breakdown.instance) =
        applet_size::states(&type_sizes(elf)?, &breakdown.applets);
    Ok(breakdown)
}

/// Every named, sized structure in the debug information of `elf`, with
/// the namespaces and structures around it: what the applets' states are
/// read from (`xtask::applet_size::states`). Empty for an image without
/// debug information.
fn type_sizes(elf: &Path) -> Result<Vec<applet_size::TypeSize>> {
    use object::{Object as _, ObjectSection as _};

    let data = std::fs::read(elf).with_context(|| format!("cannot read {}", elf.display()))?;
    let file = object::File::parse(&*data)
        .with_context(|| format!("cannot parse {} as an object file", elf.display()))?;
    let sections = gimli::DwarfSections::load(|id| -> Result<_, object::Error> {
        Ok(file
            .section_by_name(id.name())
            .map(|section| section.uncompressed_data())
            .transpose()?
            .unwrap_or_default())
    })
    .context("cannot load the image's debug sections")?;
    let dwarf = sections.borrow(|section| gimli::EndianSlice::new(section, gimli::LittleEndian));
    collect_types(&dwarf).context("cannot read the image's debug information")
}

/// The structures of `dwarf` (see [`type_sizes`]).
fn collect_types(
    dwarf: &gimli::Dwarf<gimli::EndianSlice<'_, gimli::LittleEndian>>,
) -> gimli::Result<Vec<applet_size::TypeSize>> {
    let mut types = Vec::new();
    let mut units = dwarf.units();
    while let Some(header) = units.next()? {
        let unit = dwarf.unit(header)?;
        // The names of the namespaces and structures the cursor is in, with
        // their depth.
        let mut scope: Vec<(isize, String)> = Vec::new();
        let mut entries = unit.entries();
        while let Some(entry) = entries.next_dfs()? {
            let depth = entry.depth();
            scope.retain(|(outer, _)| *outer < depth);
            let tag = entry.tag();
            if tag != gimli::DW_TAG_namespace && tag != gimli::DW_TAG_structure_type {
                continue;
            }
            let Some(name) = entry.attr_value(gimli::DW_AT_name) else {
                continue;
            };
            let name = dwarf
                .attr_string(&unit, name)?
                .to_string_lossy()
                .into_owned();
            let declared = entry.attr_value(gimli::DW_AT_declaration).is_some();
            if tag == gimli::DW_TAG_structure_type
                && !declared
                && let Some(size) = entry
                    .attr_value(gimli::DW_AT_byte_size)
                    .and_then(|value| value.udata_value())
            {
                types.push(applet_size::TypeSize {
                    path: scope.iter().map(|(_, name)| name.clone()).collect(),
                    name: name.clone(),
                    size,
                });
            }
            scope.push((depth, name));
        }
    }
    Ok(types)
}

/// What `llvm-objdump` prints for `elf` with `args`.
fn objdump(elf: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new(tool("llvm-objdump")?)
        .args(args)
        .arg(elf)
        .output()
        .with_context(|| format!("cannot run llvm-objdump on {}", elf.display()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "llvm-objdump failed with {}: {}",
            output.status,
            stderr.trim()
        );
    }
    String::from_utf8(output.stdout).context("llvm-objdump wrote non-UTF-8 output")
}

/// Reads the `FlexRAM` bank split the image applies at reset from its symbols.
fn flexram_split(elf: &Path) -> Result<size_check::FlexRamSplit> {
    let output = Command::new(tool("llvm-nm")?)
        .arg("--defined-only")
        .arg(elf)
        .output()
        .with_context(|| format!("cannot run llvm-nm on {}", elf.display()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("llvm-nm failed with {}: {}", output.status, stderr.trim());
    }
    let stdout = String::from_utf8(output.stdout).context("llvm-nm wrote non-UTF-8 output")?;
    let config =
        size_check::parse_flexram_config(&stdout).map_err(|message| anyhow::anyhow!(message))?;
    Ok(size_check::FlexRamSplit::from_config(config))
}

/// Converts `elf` into an Intel HEX image at `destination`.
pub(crate) fn objcopy_ihex(elf: &Path, destination: &Path) -> Result<()> {
    paths::ensure_dist_dir()?;

    let mut command = Command::new(tool("llvm-objcopy")?);
    command
        .arg("--output-target")
        .arg("ihex")
        .arg(elf)
        .arg(destination);
    cargo::run(command)
}

/// Locates an LLVM tool inside the active Rust sysroot.
fn tool(name: &str) -> Result<PathBuf> {
    let sysroot = sysroot()?;
    let bin_dirs = std::fs::read_dir(sysroot.join("lib/rustlib"))
        .context("cannot enumerate the Rust sysroot; is `llvm-tools` installed?")?;

    for entry in bin_dirs {
        let candidate = entry?.path().join("bin").join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    bail!("`{name}` not found in the Rust sysroot; run `rustup component add llvm-tools`")
}

/// Absolute path of the sysroot of the active toolchain.
fn sysroot() -> Result<PathBuf> {
    let output = Command::new("rustc")
        .arg("--print")
        .arg("sysroot")
        .output()
        .context("cannot run `rustc --print sysroot`")?;

    if !output.status.success() {
        bail!("`rustc --print sysroot` failed with {}", output.status);
    }

    let path = String::from_utf8(output.stdout)
        .context("`rustc --print sysroot` returned non-UTF-8 output")?;
    Ok(PathBuf::from(path.trim()))
}
