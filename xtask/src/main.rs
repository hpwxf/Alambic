//! Build and packaging automation for the Ornament & Crime firmware.
//!
//! `xtask` is the single supported entry point for everything that a bare
//! `cargo` invocation cannot express: cross-compiling the firmware for
//! `thumbv7em-none-eabihf`, reporting its memory footprint, producing the
//! Intel HEX image consumed by the Teensy loader, and flashing it under the
//! pre-flight checks in [`xtask::validate`].
//!
//! Run it through the workspace alias: `cargo xtask <command>`.

mod adr;
mod cargo;
mod demos;
mod flash;
mod guides;
mod llvm;
mod loopback;
mod patches;
mod paths;
mod repo;
mod vcv;
mod web;
mod websim;

use anyhow::{Context as _, Result};
use clap::{Parser, Subcommand, ValueEnum};

use crate::flash::FlashArgs;
use crate::paths::FirmwareArtifact;
use crate::vcv::VcvArgs;

/// Compilation target of the firmware binary.
pub(crate) const FIRMWARE_TARGET: &str = xtask::FIRMWARE_TARGET;

/// Cargo package name of the firmware binary.
pub(crate) const FIRMWARE_PACKAGE: &str = xtask::FIRMWARE_PACKAGE;

#[derive(Debug, Parser)]
#[command(
    name = "xtask",
    about = "Build, inspect, package and flash the Ornament & Crime firmware",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Cross-compile the firmware for the Teensy 4.0.
    Build(BuildArgs),
    /// Report runtime section placement and run the layout checklist.
    Size(BuildArgs),
    /// Produce the Intel HEX image under `dist/`, through the pre-flash gate.
    Hex(BuildArgs),
    /// Validate and flash the firmware to a Teensy 4.0.
    Flash(FlashArgs),
    /// Build, install or clean the VCV Rack 2 plugin.
    Vcv {
        #[command(subcommand)]
        action: VcvAction,
    },
    /// Build the browser probe and flasher into `dist/web/`, and the
    /// browser simulator into `dist/web/sim/`.
    Web,
    /// Run the commands of the definition of done, as CI does, stopping at
    /// the first failure (journal/D-017).
    Ci,
    /// Check the dependencies' licences and sources, path dependencies and
    /// the exceptions of `deny.toml` (journal/D-065); the advisories are
    /// `cargo deny check advisories`.
    Deps {
        /// Check instead the exceptions' revisit dates against today: run
        /// beside the advisories, never in the definition of done, which
        /// must give the same result on any day.
        #[arg(long)]
        dates: bool,
    },
    /// The journal's numbers, and the provisional ADR identifiers of a
    /// parallel line (journal/D-001, D-017).
    Adr {
        #[command(subcommand)]
        action: AdrAction,
    },
    /// The patches of a patches image as patch files (journal/D-050,
    /// D-060).
    Patches {
        #[command(subcommand)]
        action: PatchesAction,
    },
}

/// What `cargo xtask patches` does.
#[derive(Debug, Subcommand)]
pub(crate) enum PatchesAction {
    /// Write the patch of every slot of a patches image (the browser
    /// simulator's *Download patches*, the simulator's `--patches` file) to
    /// a TOML file in a directory, as `cargo probe save` writes it:
    /// `NN-<name>.toml`.
    Export {
        /// The patches image.
        image: std::path::PathBuf,
        /// The directory to write the patch files into, created if need be.
        out: std::path::PathBuf,
    },
}

/// What `cargo xtask adr` does.
#[derive(Debug, Subcommand)]
pub(crate) enum AdrAction {
    /// Check the journal: numbers and revision anchors without gap or
    /// repeat, provisional identifiers (`D-new-…`, `R-new-…`) within their
    /// grammar and naming something, none bound for `master` nor cited in a
    /// commit message not yet pushed.
    Check,
    /// Number a line's provisional identifiers, once rebased on `master`:
    /// its last change before landing.
    Land,
}

#[derive(Debug, Subcommand)]
pub(crate) enum VcvAction {
    /// Build the `oc-vcv-ffi` staticlib and the plugin's native binary.
    Build(VcvArgs),
    /// Build the plugin and install it into the current user's Rack.
    Install(VcvArgs),
    /// Remove plugin build artefacts and the `oc-vcv-ffi` host artefacts.
    Clean,
}

#[derive(Debug, Clone, clap::Args)]
pub(crate) struct BuildArgs {
    /// Cargo profile to build with.
    #[arg(long, value_enum, default_value_t = Profile::Release)]
    profile: Profile,

    /// Comma-separated Cargo features to enable on `oc-firmware`
    /// (e.g. `ssd1306` or `ssd1309` for non-stock OLED controllers).
    ///
    /// Accepts repeated flags or a single comma-separated list, matching
    /// `cargo build --features`.
    #[arg(long, short = 'F', value_delimiter = ',')]
    features: Vec<String>,

    /// Drops `oc-firmware`'s default features: the firmware then reads the
    /// current formats alone, not those of the latest release (the same
    /// firmware while `formats-0.9` is empty; journal/D-077).
    /// `--features formats-0.8` reads v0.8.0's.
    #[arg(long)]
    no_default_features: bool,
}

/// Cargo profile used for firmware builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Profile {
    /// Optimised build; the only profile that should ever reach hardware.
    Release,
    /// Unoptimised build, useful with a debug probe.
    Debug,
}

impl Profile {
    /// Directory name Cargo uses for this profile inside the target directory.
    pub(crate) fn dir_name(self) -> &'static str {
        match self {
            Profile::Release => "release",
            Profile::Debug => "debug",
        }
    }

    /// Extra Cargo flag selecting this profile, if any.
    pub(crate) fn cargo_flag(self) -> Option<&'static str> {
        match self {
            Profile::Release => Some("--release"),
            Profile::Debug => None,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Build(args) => {
            let artifact = build_firmware(&args)?;
            println!("firmware: {}", artifact.elf.display());
        }
        Command::Size(args) => {
            let artifact = build_firmware(&args)?;
            llvm::report_size(&artifact.elf)?;
        }
        Command::Hex(args) => {
            let artifact = build_firmware(&args)?;
            flash::write_gated_hex(&artifact)?;
        }
        Command::Flash(args) => flash::flash(&args)?,
        Command::Vcv { action } => match action {
            VcvAction::Build(args) => vcv::build(&args)?,
            VcvAction::Install(args) => vcv::install(&args)?,
            VcvAction::Clean => vcv::clean()?,
        },
        Command::Web => web::build()?,
        Command::Ci => ci()?,
        Command::Deps { dates: false } => deps()?,
        Command::Deps { dates: true } => deps_dates()?,
        Command::Adr {
            action: AdrAction::Check,
        } => adr::check(paths::workspace_root())?,
        Command::Adr {
            action: AdrAction::Land,
        } => adr::land(paths::workspace_root())?,
        Command::Patches {
            action: PatchesAction::Export { image, out },
        } => patches::export_command(&image, &out)?,
    }

    Ok(())
}

/// Runs every step of [`xtask::ci::STEPS`] from the workspace root, echoing
/// each first, and stops at the first failure.
fn ci() -> Result<()> {
    for step in xtask::ci::STEPS {
        eprintln!("==> {step}");
        let mut command = std::process::Command::new(cargo::cargo_binary());
        command
            .current_dir(paths::workspace_root())
            .args(xtask::ci::cargo_args(step));
        cargo::run(command)?;
    }
    Ok(())
}

/// Gathers what the dependency policy reads and checks it (journal/D-065):
/// every breach is printed before the step fails; duplicates are only shown.
fn deps() -> Result<()> {
    let root = paths::workspace_root();
    let tree = cargo::output(&[
        "tree",
        "--workspace",
        "--all-features",
        "--target",
        "all",
        "--edges",
        "normal,build,dev",
        "--prefix",
        "none",
        "--format",
        "{p}\t{l}",
        "--locked",
    ])?;
    let metadata = cargo::output(&["metadata", "--no-deps", "--format-version", "1", "--locked"])?;
    let read = |name: &str| {
        std::fs::read_to_string(root.join(name)).with_context(|| format!("cannot read {name}"))
    };
    let lock = read("Cargo.lock")?;
    let deny = read("deny.toml")?;
    let report = xtask::deps::check(&xtask::deps::Inputs {
        tree: &tree,
        metadata: &metadata,
        lock: &lock,
        deny: &deny,
    })?;
    for warning in &report.warnings {
        eprintln!("    note: {warning}");
    }
    if report.breaches.is_empty() {
        eprintln!("==> deps: licences, sources, path dependencies and exceptions: ok");
        return Ok(());
    }
    for breach in &report.breaches {
        eprintln!("    {breach}");
    }
    anyhow::bail!(
        "{} breach(es) of the dependency policy (journal/D-065)",
        report.breaches.len()
    )
}

/// Checks the revisit dates of `deny.toml`'s exceptions against today
/// (journal/D-065): past, or more than a year ahead.
fn deps_dates() -> Result<()> {
    let name = "deny.toml";
    let deny = std::fs::read_to_string(paths::workspace_root().join(name))
        .with_context(|| format!("cannot read {name}"))?;
    let today = xtask::deps::Date::today()?;
    let breaches = xtask::deps::check_dates(&deny, today)?;
    if breaches.is_empty() {
        eprintln!("==> deps: revisit dates of the exceptions, on {today}: ok");
        return Ok(());
    }
    for breach in &breaches {
        eprintln!("    {breach}");
    }
    anyhow::bail!("{} exception(s) to revisit (journal/D-065)", breaches.len())
}

/// Cross-compiles the firmware and returns the resulting artifact paths.
fn build_firmware(args: &BuildArgs) -> Result<FirmwareArtifact> {
    cargo::build_firmware(args)?;
    FirmwareArtifact::locate(args.profile)
}
