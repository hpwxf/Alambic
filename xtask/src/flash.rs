//! Flash orchestration: validate, confirm, and hand off to `teensy_loader_cli`.
//!
//! Keeping the loader invocation behind this module means every path to the
//! device — interactive, `--yes`, or `--dry-run` — runs the same gate.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::paths::FirmwareArtifact;
use crate::{BuildArgs, cargo, llvm};
use oc_image::flash::elf_and_hex;
use xtask::validate::{self, ImageFacts, Rejection};

/// CLI arguments for `cargo xtask flash`.
#[derive(Debug, Clone, clap::Args)]
pub(crate) struct FlashArgs {
    #[command(flatten)]
    pub(crate) build: BuildArgs,

    /// Skip the interactive confirmation prompt.
    #[arg(long)]
    pub(crate) yes: bool,

    /// Run every check and print the planned loader invocation without flashing.
    #[arg(long)]
    pub(crate) dry_run: bool,

    /// The module's serial port to restart into its bootloader; by default
    /// the ports with its USB identifiers. Needed only where the host lists
    /// ports without them: those are never opened unless named.
    #[arg(long)]
    pub(crate) port: Option<String>,
}

/// Builds, validates and (unless `--dry-run`) flashes the firmware.
pub(crate) fn flash(args: &FlashArgs) -> Result<()> {
    let artifact = {
        cargo::build_firmware(args.build.profile, &args.build.features)?;
        FirmwareArtifact::locate(args.build.profile)?
    };

    println!("firmware: {}", artifact.elf.display());
    let hex = write_gated_hex(&artifact)?;

    let loader = teensy_loader_cli_path();
    let loader_display = loader.as_ref().map_or_else(
        || "teensy_loader_cli".to_owned(),
        |p| p.display().to_string(),
    );

    if args.dry_run {
        println!(
            "dry-run: would set {} to {} baud, its restart into the bootloader",
            args.port.as_deref().map_or_else(
                || "the module's ports".to_owned(),
                |port| format!("`{port}`")
            ),
            oc_probe::port::RESTART_BAUD
        );
        println!(
            "dry-run: would invoke `{loader_display} --mcu=TEENSY40 -w -v {}`",
            hex.display()
        );
        if loader.is_none() {
            eprintln!(
                "warning: `teensy_loader_cli` was not found on PATH; install it before a real flash \
                 (on macOS: `brew install teensy_loader_cli`)"
            );
        }
        println!("dry-run: skipping confirmation and device upload");
        return Ok(());
    }

    let loader = loader.ok_or_else(|| {
        anyhow::anyhow!(
            "`teensy_loader_cli` not found on PATH. Install it and retry \
             (on macOS: `brew install teensy_loader_cli`)"
        )
    })?;

    confirm_flash(args.yes)?;

    restart_into_loader(args.port.as_deref());
    invoke_loader(&loader, &hex)
}

/// Writes the HEX of `artifact` under `dist/` and runs the whole gate on
/// it, the same one the browser flasher runs: the ELF through
/// `validate_image`, then the ELF laid out as flash contents and the HEX
/// read back, found to hold the same bytes (`oc_image::flash::elf_and_hex`).
/// `cargo xtask hex` and `cargo xtask flash` both go through here, so the
/// HEX CI publishes and the one the loader writes passed the same checks.
/// A HEX the gate refuses is removed, so `dist/` never holds one.
pub(crate) fn write_gated_hex(artifact: &FirmwareArtifact) -> Result<PathBuf> {
    if let Err(rejection) = validate::validate_target_path(&artifact.elf) {
        print_rejections(std::slice::from_ref(&rejection));
        bail!("pre-flash validation failed");
    }

    let bytes = std::fs::read(&artifact.elf)
        .with_context(|| format!("cannot read {}", artifact.elf.display()))?;

    // The ELF alone first: its facts are printed, and a refused ELF never
    // reaches `objcopy`.
    let facts = match validate::validate_image(&bytes) {
        Ok(facts) => facts,
        Err(rejections) => {
            print_rejections(&rejections);
            bail!("pre-flash validation failed");
        }
    };

    let hex = artifact.hex_path();
    llvm::objcopy_ihex(&artifact.elf, &hex)?;
    let hex_bytes =
        std::fs::read(&hex).with_context(|| format!("cannot read {}", hex.display()))?;

    let checked = match elf_and_hex(&bytes, &hex_bytes) {
        Ok(checked) => checked,
        Err(rejections) => {
            print_rejections(&rejections);
            std::fs::remove_file(&hex)
                .with_context(|| format!("cannot remove the refused {}", hex.display()))?;
            bail!("pre-flash validation failed; {} removed", hex.display());
        }
    };

    print_facts(&artifact.elf, &facts);
    println!("hex: {}", hex.display());
    println!(
        "hex size: {} bytes\nhex sha256: {}\nflash contents: {} bytes, the same from the ELF and from the HEX",
        hex_bytes.len(),
        checked.hex.sha256_hex(),
        checked.hex.bytes().len()
    );
    Ok(hex)
}

/// Prints every rejection clearly to stderr.
fn print_rejections(rejections: &[Rejection]) {
    eprintln!(
        "pre-flash validation failed with {} problem(s):",
        rejections.len()
    );
    for (index, rejection) in rejections.iter().enumerate() {
        eprintln!("  {}. {rejection}", index + 1);
    }
}

/// Prints image facts and any soft warnings collected during validation.
fn print_facts(elf: &Path, facts: &ImageFacts) {
    for warning in &facts.warnings {
        eprintln!("warning: {warning}");
    }

    println!("image: {}", elf.display());
    println!("loadable size: {} bytes", facts.loadable_size);
    println!("entry: {:#010x}", facts.entry);
    if let Some(sp) = facts.initial_sp {
        println!("initial SP: {sp:#010x}");
    }
    if let Some(reset) = facts.reset_handler {
        println!("reset handler: {reset:#010x}");
    }
    println!("elf sha256: {}", facts.sha256_hex());
}

/// Asks a running module to restart into its bootloader, at the 134-baud
/// line rate any version of the firmware honours, whatever its probe
/// protocol; otherwise, or should it not restart, the loader waits for the
/// PROGRAM button. Without a USB/HID dependency nothing here can tell that a
/// Teensy is listening, so the operator is told what was tried, never that a
/// device was found. Only `port`, or the ports with the module's USB
/// identifiers, are opened: at that rate any Teensyduino board would restart
/// into the bootloader the loader then writes to.
fn restart_into_loader(port: Option<&str>) {
    match oc_probe::port::restart_into_loader(port) {
        Ok(set) if !set.is_empty() => eprintln!(
            "asked the module to restart into its bootloader ({} at {} baud); \
             press PROGRAM if the upload does not start",
            set.join(", "),
            oc_probe::port::RESTART_BAUD
        ),
        Ok(_) => eprintln!(
            "no module port to restart: press the PROGRAM button on the board \
             so `HalfKay` is listening before upload"
        ),
        Err(error) => eprintln!(
            "warning: no port set ({error:#}): press the PROGRAM button \
             on the board so `HalfKay` is listening before upload"
        ),
    }
}

/// Resolves `teensy_loader_cli` on `PATH`, if present.
fn teensy_loader_cli_path() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("teensy_loader_cli");
        if candidate.is_file() {
            return Some(candidate);
        }
        // Windows-style name, in case someone cross-runs the tooling.
        let candidate_exe = dir.join("teensy_loader_cli.exe");
        if candidate_exe.is_file() {
            return Some(candidate_exe);
        }
    }
    None
}

/// Interactive `[y/N]` confirmation, or a hard refuse when stdin is not a TTY.
fn confirm_flash(yes: bool) -> Result<()> {
    if yes {
        return Ok(());
    }

    if !io::stdin().is_terminal() {
        bail!(
            "refusing to flash without confirmation: stdin is not a TTY. \
             Re-run with `--yes` to skip the prompt, or `--dry-run` to validate only"
        );
    }

    print!("Flash this image to the Teensy 4.0? [y/N] ");
    io::stdout()
        .flush()
        .context("cannot flush confirmation prompt")?;

    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .context("cannot read confirmation from stdin")?;

    let answer = line.trim();
    if answer.eq_ignore_ascii_case("y") {
        Ok(())
    } else {
        bail!("flash aborted by user");
    }
}

/// Runs `teensy_loader_cli --mcu=TEENSY40 -w -v <hex>`.
fn invoke_loader(loader: &Path, hex: &Path) -> Result<()> {
    let mut command = Command::new(loader);
    command.arg("--mcu=TEENSY40").arg("-w").arg("-v").arg(hex);
    cargo::run(command)
}
