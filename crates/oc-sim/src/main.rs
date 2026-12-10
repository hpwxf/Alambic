//! Entry point of the Ornament & Crime simulator.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use oc_sim::tui::{Tui, replay_headless};

#[derive(Debug, Parser)]
#[command(
    name = "oc-sim",
    about = "Run the Ornament & Crime firmware without hardware",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Open the interactive terminal interface (the default).
    Run {
        /// Record every input and write the scenario here on exit. The
        /// scenario holds inputs only: `replay` starts without the
        /// `--settings` and `--patches` files, and so without the patch
        /// loaded at start.
        #[arg(long, value_name = "FILE")]
        record: Option<PathBuf>,
        /// Keep the module's settings (calibration, preferences) in this
        /// flash image, created on first save.
        #[arg(long, value_name = "FILE")]
        settings: Option<PathBuf>,
        /// Keep the module's patches in this flash image, created on first
        /// change; the last one loaded or saved is loaded at start.
        #[arg(long, value_name = "FILE")]
        patches: Option<PathBuf>,
    },
    /// Replay a scenario without a terminal and print the final state.
    Replay {
        /// Scenario file to replay.
        scenario: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let default = Command::Run {
        record: None,
        settings: None,
        patches: None,
    };
    match cli.command.unwrap_or(default) {
        Command::Run {
            record,
            settings,
            patches,
        } => {
            let mut tui = Tui::new();
            if let Some(path) = settings {
                tui.keep_settings_in(&path)?;
            }
            // After the settings, as the module loads its patch after them.
            if let Some(path) = patches {
                tui.keep_patches_in(&path)?;
            }
            if let Some(path) = record {
                tui.record_to(path);
            }
            tui.run()
        }
        Command::Replay { scenario } => {
            print!("{}", replay_headless(&scenario)?);
            Ok(())
        }
    }
}
