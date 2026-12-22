//! `oc-probe`: the command line over the module's probe port.

use std::fs::File;
use std::io::{self, BufWriter};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use anyhow::Context as _;
use clap::{Args, Parser, Subcommand};

use oc_core::patch::{PatchName, PatchOutcome, PatchSlot};
use oc_core::platform::{CV_CHANNELS, CvChannel};
use oc_core::toast::SaveOutcome;
use oc_probe::client::ProbeError;
use oc_probe::client::{AppDescription, AppEntry, InstanceEntry};
use oc_probe::port::{self, Session};
use oc_probe::{apps, measure, render, shared, slots};
use oc_protocol::{Sample, SlotOp, Stored, Target};

/// Talks to a running Ornament & Crime module (Alambic firmware) over the
/// second of its USB serial ports.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    /// The probe port; found by trying each candidate when left out.
    #[arg(long, global = true)]
    port: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Lists the serial ports that may be the module's.
    Ports,
    /// Says hello: firmware version and build.
    Info,
    /// Prints where the loop's time goes.
    Stats {
        /// Clears the profile first, then waits this many seconds.
        #[arg(long, value_name = "SECONDS")]
        fresh: Option<u64>,
        /// Prints it again every this many seconds, until interrupted.
        #[arg(long, value_name = "SECONDS")]
        watch: Option<u64>,
    },
    /// Prints the inputs and outputs, one line per sample.
    Stream {
        /// Ticks between two samples (1 ms each).
        #[arg(long, default_value_t = 100)]
        every: u16,
        /// Stops after this many samples; never when left out.
        #[arg(long)]
        count: Option<u64>,
    },
    /// Holds an output at a level until Enter, printing the inputs.
    Out {
        /// The output: A, B, C or D (or 1 to 4).
        channel: String,
        /// The level in millivolts.
        #[arg(allow_hyphen_values = true)]
        millivolts: i32,
    },
    /// Reads every input for a while: extremes, mean, peak to peak, codes
    /// (`TESTING.md` 9.2).
    Inputs {
        /// How long, in seconds of the module's clock.
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
    /// Counts the rising edges of every trigger, sampled on every tick
    /// (`TESTING.md` 9.3).
    Triggers {
        /// How long, in seconds of the module's clock.
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
    /// Steps an output through levels and reads an input patched to it:
    /// the error of the two paths together.
    Sweep(SweepArgs),
    /// Captures the screen.
    Screen {
        /// Writes a PNG here instead of printing text.
        #[arg(long, value_name = "FILE")]
        png: Option<String>,
        /// Pixel size in the PNG.
        #[arg(long, default_value_t = 4)]
        scale: u32,
    },
    /// Restarts the module into its bootloader, ready to be flashed.
    Reboot,
    /// Lists the applets; the running one is marked (journal/D-043).
    Apps,
    /// Describes an applet: its parameters with their values and ranges,
    /// what it can be read for, what it can be asked to do, its ports.
    App {
        /// The applet: its name (`ratchet`, `gfx-demo`) or its index, its
        /// first instance then; or `@N`, the instance in slot N, 1 to 4 left
        /// to right (journal/D-046). The same for every command below.
        app: String,
    },
    /// Reads one parameter or observable of an applet.
    Get {
        /// The applet: its name or its index.
        app: String,
        /// The parameter or observable: its name or its index.
        name: String,
    },
    /// Sets one parameter of an applet, within the bounds the panel uses,
    /// and prints what it applied.
    Set {
        /// The applet: its name or its index.
        app: String,
        /// The parameter: its name or its index.
        param: String,
        /// The value: `-1.5`, `A4`, `span`, `on`…
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Asks an applet for one of its actions (`ratchet burst`).
    Act {
        /// The applet: its name or its index.
        app: String,
        /// The action: its name or its index.
        action: String,
    },
    /// Puts a fresh applet in the slot shown, or in slot `@N`, as the app
    /// menu does; `nothing` empties it (journal/D-046).
    Select {
        /// The applet: its name or its index.
        app: String,
        /// The slot: `@1` to `@4`; the one shown when left out.
        instance: Option<String>,
    },
    /// Reads the CV input of an applet's parameter, or sets it field by
    /// field as its submenu does, and prints what it applied
    /// (journal/D-045).
    Assign(AssignArgs),
    /// Lists the applets running, left to right, with where their ports go;
    /// the one shown is marked (journal/D-046).
    Instances,
    /// Puts an applet in the first empty slot, on the free outputs.
    Add {
        /// The applet: its name or its index.
        app: String,
    },
    /// Empties a slot (`-` in it, journal/D-054), freeing its outputs.
    Remove {
        /// The instance: `@1` to `@4`.
        instance: String,
    },
    /// Shows an instance on the screen and gives it the panel.
    Focus {
        /// The instance: `@1` to `@4`.
        instance: String,
    },
    /// Prints where an instance's ports go, after routing those given, as
    /// its routing page does: `sub=off`, `brst=d`, `clock=tr2`.
    Route {
        /// The instance: `@1` to `@4`.
        instance: String,
        /// Ports to route, as `port=jack`.
        #[arg(value_name = "PORT=JACK")]
        routes: Vec<String>,
    },
    /// Prints the module's clock, after setting the fields given, as its page
    /// does: `source=tr1`, `bpm=96`, `ppb=4`, `run=off`, `reset=1:eoc`
    /// (journal/D-074).
    Clock {
        /// Fields to change, as `field=value`; the others are kept.
        #[arg(value_name = "FIELD=VALUE")]
        fields: Vec<String>,
    },
    /// Lists the module's cells, or prints one after setting the fields
    /// given, as its page does: `cells g1 kind=num value=16`, `cells g2
    /// kind=env in=clkx4 hold=80ms` (journal/D-074).
    Cells {
        /// The cell, `g1` to `g12`; all of them when left out.
        cell: Option<String>,
        /// Fields to change, as `field=value`; the others are kept.
        #[arg(allow_hyphen_values = true, value_name = "FIELD=VALUE")]
        fields: Vec<String>,
    },
    /// Saves the module's patch to a TOML file: each slot's applet, its
    /// routes, settings, CV inputs and steps, the clock and the cells; never
    /// the calibration (journal/D-050).
    Save {
        /// The file to write.
        file: std::path::PathBuf,
    },
    /// Loads a patch file onto the module, in place of everything that
    /// runs, and says what it passed over.
    Load {
        /// The file to read.
        file: std::path::PathBuf,
    },
    /// Lists the module's own patch slots, as its patch page does
    /// (journal/D-060).
    Slots,
    /// Writes or reads one of the module's own patch slots, in its flash,
    /// as its patch page does; the module rests its outputs meanwhile.
    #[command(subcommand)]
    Slot(SlotCommand),
    /// Stores the module's settings in its flash, as `SAVE` on its settings
    /// screen does (journal/D-028).
    SettingsSave,
    /// Starts the screensaver, as its line of the global page does; any
    /// button or a turn of an encoder stops it (journal/D-070).
    Screensaver,
}

/// What `slot` does; slots are numbered 1 to 8, as on the panel.
#[derive(Debug, Subcommand)]
enum SlotCommand {
    /// Saves the patch playing into a slot, over what it holds.
    Save {
        /// The slot.
        slot: String,
        /// The patch's name; `PATCH n` when left out, as on the panel.
        #[arg(long)]
        name: Option<String>,
    },
    /// Loads the patch in a slot in place of the one playing.
    Load {
        /// The slot.
        slot: String,
    },
    /// Gives the patch in a slot a new name.
    Rename {
        /// The slot.
        slot: String,
        /// The new name.
        name: String,
    },
    /// Empties a slot.
    Delete {
        /// The slot.
        slot: String,
    },
    /// Saves, lists, loads, compares, renames and deletes an empty slot,
    /// round after round, and stops at the first step that reads back
    /// something else: flash writes and the caches checked from the host
    /// (journal/D-067). The module ends with the patch it played; the
    /// patch it loads at power-up is forgotten.
    Check {
        /// The slot, which must be empty.
        #[arg(long, default_value = "8")]
        slot: String,
        /// How many rounds.
        #[arg(long, default_value_t = 10)]
        rounds: u32,
    },
}

/// What `assign` reads or changes.
#[derive(Debug, Args)]
struct AssignArgs {
    /// The applet: its name or its index.
    app: String,
    /// The parameter: its name or its index.
    param: String,
    /// Fields to change, as `field=value`: `input=cv2` (or `none`),
    /// `mode=add` (`set`, `mult`); the others are kept. Then what the signal
    /// goes through, up to four, in the order typed and in place of those it
    /// had: `mult=0.5 add=-0.25 min=0 max=5` (volts, or whole units for a
    /// cell that gives a number); `ops=none` for none.
    #[arg(allow_hyphen_values = true, value_name = "FIELD=VALUE")]
    fields: Vec<String>,
}

/// What `sweep` steps through.
#[derive(Debug, Args)]
struct SweepArgs {
    /// The output: A, B, C or D.
    #[arg(long = "out", default_value = "A")]
    output: String,
    /// The input it is patched to: 1 to 4.
    #[arg(long = "in", default_value_t = 1)]
    input: usize,
    /// First level, mV.
    #[arg(long, default_value_t = -3_000, allow_hyphen_values = true)]
    from: i32,
    /// Last level, mV.
    #[arg(long, default_value_t = 6_000, allow_hyphen_values = true)]
    to: i32,
    /// Step, mV.
    #[arg(long, default_value_t = 1_000)]
    step: i32,
    /// Milliseconds left to settle after each change.
    #[arg(long, default_value_t = 50)]
    settle_ms: u64,
    /// Milliseconds averaged at each level.
    #[arg(long, default_value_t = 200)]
    average_ms: u64,
}

/// The applets the module offers, a star on those running.
fn print_apps(session: &mut Session) -> anyhow::Result<()> {
    for app in session.apps()? {
        println!(
            "{} {} {}",
            if app.running { '*' } else { ' ' },
            app.index,
            app.name
        );
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if let Command::Ports = cli.command {
        let candidates = port::candidates()?;
        for port in &candidates.ours {
            println!("{}", port.path);
        }
        for path in &candidates.unidentified {
            eprintln!(
                "{path}: unidentified (no USB identifiers); name it with `--port` if it is the module's"
            );
        }
        return Ok(());
    }
    if let Command::Reboot = cli.command {
        return reboot(cli.port.as_deref());
    }
    let (path, mut session, info) = port::find(cli.port.as_deref())?;
    eprintln!("{path}: oc-firmware {} ({})", info.firmware, info.build);

    match cli.command {
        Command::Ports | Command::Info => Ok(()),
        Command::Stats { fresh, watch } => stats(&mut session, fresh, watch),
        Command::Stream { every, count } => stream(&mut session, every, count),
        Command::Out {
            channel,
            millivolts,
        } => hold(&mut session, &channel, millivolts),
        Command::Inputs { seconds } => inputs(&mut session, seconds),
        Command::Triggers { seconds } => triggers(&mut session, seconds),
        Command::Sweep(args) => sweep(&mut session, &args),
        Command::Screen { png, scale } => screen(&mut session, png, scale),
        Command::Reboot => unreachable!("served before the session"),
        Command::Instances => print_instances(&mut session),
        Command::Add { app } => {
            let app = found(&mut session, &app)?;
            let instance = session.add_instance(app.index)?;
            println!("{}", instance_line(&mut session, &instance)?);
            Ok(())
        }
        Command::Remove { instance } => {
            session.remove_instance(position(&instance)?)?;
            Ok(())
        }
        Command::Focus { instance } => {
            session.focus(position(&instance)?)?;
            Ok(())
        }
        Command::Route { instance, routes } => route(&mut session, &instance, &routes),
        Command::Clock { fields } => clock(&mut session, &fields),
        Command::Cells { cell, fields } => cells(&mut session, cell.as_deref(), &fields),
        Command::Save { file } => save_patch(&mut session, &file),
        Command::Load { file } => load_patch(&mut session, &file),
        Command::Slots => print_slots(&mut session),
        Command::Slot(command) => slot(&mut session, command),
        Command::SettingsSave => settings_save(&mut session),
        Command::Screensaver => Ok(session.start_screensaver()?),
        Command::Apps => print_apps(&mut session),
        Command::App { app } => {
            let (app, description) = described(&mut session, &app)?;
            let ports = apps::PortNames::of(&session.instances()?);
            print!(
                "{}",
                apps::description_text(&app.entry, &description, &ports)
            );
            Ok(())
        }
        Command::Get { app, name } => get(&mut session, &app, &name),
        Command::Set { app, param, value } => set(&mut session, &app, &param, &value),
        Command::Act { app, action } => {
            let (app, description) = described(&mut session, &app)?;
            let index = apps::find_action(&description.actions, &action).with_context(|| {
                format!(
                    "{} has no action {action}; it has: {}",
                    app.entry.name,
                    description.actions.join(", ")
                )
            })?;
            session.act(app.target, index)?;
            Ok(())
        }
        Command::Select { app, instance } => {
            let app = found(&mut session, &app)?;
            let instance = instance.as_deref().map(position).transpose()?;
            session.select_app(app.index, instance)?;
            match instance {
                Some(position) => {
                    eprintln!("{} in slot {}", app.name, apps::slot_label(position));
                }
                None => eprintln!("{} in the slot shown", app.name),
            }
            Ok(())
        }
        Command::Assign(args) => assign(&mut session, &args),
    }
}

/// Lists the slots, each with where its ports go.
fn print_instances(session: &mut Session) -> anyhow::Result<()> {
    let instances = session.instances()?;
    let ports = apps::PortNames::of(&instances);
    for instance in instances {
        let description = session.describe(Target::Instance(instance.position))?;
        println!("{}", instance_line(session, &instance)?);
        for line in apps::routing_text(&description, &instance, &ports).lines() {
            println!("    {line}");
        }
    }
    Ok(())
}

/// Does `command` on one of the module's patch slots (journal/D-060).
fn slot(session: &mut Session, command: SlotCommand) -> anyhow::Result<()> {
    let parse_slot = |text: &str| slots::parse_slot(text).map_err(anyhow::Error::msg);
    let parse_name = |text: &str| slots::parse_name(text).map_err(anyhow::Error::msg);
    let op = match command {
        SlotCommand::Save { slot, name } => {
            let slot = parse_slot(&slot)?;
            let name = match name {
                Some(name) => parse_name(&name)?,
                None => PatchName::default_for(
                    PatchSlot::new(usize::from(slot)).context("a slot parsed is a slot")?,
                ),
            };
            SlotOp::Save { slot, name }
        }
        SlotCommand::Load { slot } => SlotOp::Load {
            slot: parse_slot(&slot)?,
        },
        SlotCommand::Rename { slot, name } => SlotOp::Rename {
            slot: parse_slot(&slot)?,
            name: parse_name(&name)?,
        },
        SlotCommand::Delete { slot } => SlotOp::Delete {
            slot: parse_slot(&slot)?,
        },
        SlotCommand::Check { slot, rounds } => {
            slots::check(session, parse_slot(&slot)?, rounds, |round| {
                eprintln!("round {round}/{rounds} ok");
            })?;
            eprintln!("{rounds} round(s), every step read back what it wrote");
            return Ok(());
        }
    };
    match session.slot(op)? {
        Stored::Patch(outcome) => {
            eprintln!("patch {}", outcome.word());
            match outcome {
                PatchOutcome::Failed | PatchOutcome::Unreadable => {
                    anyhow::bail!("patch {}", outcome.word())
                }
                _ => Ok(()),
            }
        }
        other @ Stored::Settings(_) => anyhow::bail!("unexpected outcome {other:?}"),
    }
}

/// Lists the module's patch slots, from 1 (journal/D-060).
fn print_slots(session: &mut Session) -> anyhow::Result<()> {
    print!("{}", slots::listing(&session.slots()?));
    Ok(())
}

/// Stores the module's settings (journal/D-028).
fn settings_save(session: &mut Session) -> anyhow::Result<()> {
    let stored = session.save_settings()?;
    eprintln!("settings: {stored:?}");
    match stored {
        Stored::Settings(SaveOutcome::Stored) => Ok(()),
        other => anyhow::bail!("settings not stored: {other:?}"),
    }
}

/// Writes the module's patch to `file` (journal/D-050).
fn save_patch(session: &mut Session, file: &std::path::Path) -> anyhow::Result<()> {
    let saved = oc_probe::patch::save(session)?;
    let text = saved.to_toml().map_err(anyhow::Error::msg)?;
    std::fs::write(file, text).with_context(|| format!("writing {}", file.display()))?;
    eprintln!("saved {} slot(s) to {}", saved.slots.len(), file.display());
    Ok(())
}

/// Puts the patch in `file` on the module, saying what it passed over.
fn load_patch(session: &mut Session, file: &std::path::Path) -> anyhow::Result<()> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let loaded = oc_probe::patch::Patch::from_toml(&text).map_err(anyhow::Error::msg)?;
    for line in oc_probe::patch::load(session, &loaded)? {
        eprintln!("passed over: {line}");
    }
    eprintln!(
        "loaded {} slot(s) from {}",
        loaded.slots.len(),
        file.display()
    );
    Ok(())
}

/// Prints a parameter's CV input, after changing the fields given.
fn assign(session: &mut Session, args: &AssignArgs) -> anyhow::Result<()> {
    let (app, description) = described(session, &args.app)?;
    // The instances' ports, by which an input names one (`1:NOTE`).
    let ports = apps::PortNames::of(&session.instances()?);
    let spec = apps::find_spec(&description.params, &args.param)
        .with_context(|| format!("{} has no parameter {}", app.entry.name, args.param))?;
    let mut input = spec
        .input
        .with_context(|| format!("{} {} takes no CV input", app.entry.name, spec.label))?;
    if !args.fields.is_empty() {
        let assign =
            apps::parse_input_fields(input, &args.fields, &ports).map_err(anyhow::Error::msg)?;
        input = session.set_assign(app.target, spec.index, assign)?;
    }
    println!("{} CV {}", spec.label, apps::input_text(&input, &ports));
    Ok(())
}

/// The applet `query` names on the module.
fn found(session: &mut Session, query: &str) -> anyhow::Result<AppEntry> {
    let list = session.apps()?;
    apps::find_app(&list, query).cloned().with_context(|| {
        let names: Vec<_> = list.iter().map(|app| app.name.as_str()).collect();
        format!("no applet {query}; there are: {}", names.join(", "))
    })
}

/// An applet as a command names it: what it is, and how the requests reach
/// it.
struct Addressed {
    entry: AppEntry,
    target: Target,
}

/// The instance position `query` names, written `@N`.
/// Restarts the module into its bootloader: through the probe when it
/// speaks this tool's protocol, which says why a secure chip refuses; at
/// [`port::RESTART_BAUD`] otherwise, which any version of the firmware
/// honours.
fn reboot(path: Option<&str>) -> anyhow::Result<()> {
    match port::find(path) {
        Ok((path, mut session, info)) => {
            eprintln!("{path}: oc-firmware {} ({})", info.firmware, info.build);
            session.reboot_to_loader()?;
            eprintln!("restarting into the bootloader");
            Ok(())
        }
        Err(error) => {
            eprintln!("{error:#}; trying {} baud", port::RESTART_BAUD);
            let set = port::restart_into_loader(path)?;
            if set.is_empty() {
                anyhow::bail!("no port could be set: is the module plugged in and running?");
            }
            eprintln!("{}: restarting into the bootloader", set.join(", "));
            Ok(())
        }
    }
}

fn position(query: &str) -> anyhow::Result<u8> {
    apps::instance_position(query).with_context(|| format!("{query}: an instance is @1 to @4"))
}

/// The applet `query` names: `@N`, an instance, or a name or an index, the
/// first instance of that applet (a fresh one to describe while none runs).
fn addressed(session: &mut Session, query: &str) -> anyhow::Result<Addressed> {
    if query.starts_with('@') {
        // An instance, not a name: `@0` or `@5` is a slot that is not.
        position(query)?;
    }
    let Some(position) = apps::instance_position(query) else {
        let entry = found(session, query)?;
        let target = Target::App(entry.index);
        return Ok(Addressed { entry, target });
    };
    let instances = session.instances()?;
    let instance = instances
        .iter()
        .find(|instance| instance.position == position)
        .with_context(|| {
            format!(
                "no instance {}; {} run",
                apps::slot_label(position),
                instances.len()
            )
        })?;
    let entry = found(session, &instance.app.to_string())?;
    Ok(Addressed {
        entry,
        target: Target::Instance(position),
    })
}

/// The applet `query` names, and what it declares.
fn described(session: &mut Session, query: &str) -> anyhow::Result<(Addressed, AppDescription)> {
    let app = addressed(session, query)?;
    let description = session.describe(app.target)?;
    Ok((app, description))
}

/// One line for an instance: `* @2 RATCHET`, the one shown marked.
fn instance_line(session: &mut Session, instance: &InstanceEntry) -> anyhow::Result<String> {
    let entry = found(session, &instance.app.to_string())?;
    Ok(format!(
        "{} {} {}",
        if instance.focused { '*' } else { ' ' },
        apps::slot_label(instance.position),
        entry.name
    ))
}

/// Routes the ports given of an instance, then prints where they all go.
fn route(session: &mut Session, query: &str, routes: &[String]) -> anyhow::Result<()> {
    let position = position(query)?;
    let description = session.describe(Target::Instance(position))?;
    let instances = session.instances()?;
    // The instances' ports, by which an input names one (`1:BRST`).
    let ports = apps::PortNames::of(&instances);
    let mut instance = instances
        .into_iter()
        .find(|instance| instance.position == position)
        .with_context(|| format!("no instance {}", apps::slot_label(position)))?;
    for route in routes {
        let (port, jack) = route
            .split_once('=')
            .with_context(|| format!("{route}: write it port=jack"))?;
        instance =
            match apps::find_port(&description, port).with_context(|| format!("no port {port}"))? {
                apps::PortRef::Output(index) => {
                    let output = apps::parse_output(jack).map_err(anyhow::Error::msg)?;
                    session.set_route(position, index, output)?
                }
                apps::PortRef::Input(index, trigger) => {
                    let source = apps::parse_input_source(jack, trigger, &ports)
                        .map_err(anyhow::Error::msg)?;
                    session.set_input(position, index, source)?
                }
            };
    }
    print!("{}", apps::routing_text(&description, &instance, &ports));
    Ok(())
}

/// Prints the module's clock, once `fields` are set.
fn clock(session: &mut Session, fields: &[String]) -> anyhow::Result<()> {
    let ports = apps::PortNames::of(&session.instances()?);
    let mut clock = session.shared()?.clock;
    if !fields.is_empty() {
        let settings = shared::set_clock_fields(clock.settings, split_fields(fields)?, &ports)
            .map_err(anyhow::Error::msg)?;
        clock = session.set_clock(settings)?;
    }
    println!("{}", shared::clock_line(&clock, &ports));
    Ok(())
}

/// Lists the module's cells, or prints the one `query` names once `fields` are
/// set.
fn cells(session: &mut Session, query: Option<&str>, fields: &[String]) -> anyhow::Result<()> {
    let ports = apps::PortNames::of(&session.instances()?);
    let cells = session.shared()?.cells;
    let Some(query) = query else {
        for cell in &cells {
            println!("{}", shared::cell_line(cell, &ports));
        }
        return Ok(());
    };
    let named = shared::cell_named(query).map_err(anyhow::Error::msg)?;
    let mut cell = *cells
        .iter()
        .find(|cell| usize::from(cell.index) == named.index())
        .with_context(|| format!("the module has no {}", named.name()))?;
    if !fields.is_empty() {
        let settings = shared::set_cell_fields(cell.settings, split_fields(fields)?, &ports)
            .map_err(anyhow::Error::msg)?;
        cell = session.set_cell(cell.index, settings)?;
    }
    println!("{}", shared::cell_line(&cell, &ports));
    Ok(())
}

/// Each of `fields`, `field=value`, split.
fn split_fields(fields: &[String]) -> anyhow::Result<Vec<(&str, &str)>> {
    fields
        .iter()
        .map(|field| {
            field
                .split_once('=')
                .with_context(|| format!("{field}: write it field=value"))
        })
        .collect()
}

/// Prints a parameter's value, or an observable's, read now.
fn get(session: &mut Session, app: &str, name: &str) -> anyhow::Result<()> {
    let (app, description) = described(session, app)?;
    if let Some(spec) = apps::find_spec(&description.params, name) {
        let value = session.get_param(app.target, spec.index)?;
        println!("{}", apps::value_text(spec, value));
        return Ok(());
    }
    let spec = apps::find_spec(&description.observables, name)
        .with_context(|| format!("{} has no parameter or observable {name}", app.entry.name))?;
    match session.observe(app.target, spec.index)? {
        Some(value) => println!("{}", apps::value_text(spec, value)),
        None => println!("--"),
    }
    Ok(())
}

/// Sets a parameter and prints what the applet applied.
fn set(session: &mut Session, app: &str, param: &str, text: &str) -> anyhow::Result<()> {
    let (app, description) = described(session, app)?;
    let spec = apps::find_spec(&description.params, param)
        .with_context(|| format!("{} has no parameter {param}", app.entry.name))?;
    let value = apps::parse_value(spec, text).map_err(anyhow::Error::msg)?;
    let applied = session.set_param(app.target, spec.index, value)?;
    println!("{} {}", spec.label, apps::value_text(spec, applied));
    if applied != value {
        eprintln!("narrowed by another setting of {}", app.entry.name);
    }
    // A set may move other parameters, as the detent would (journal/D-043).
    let after = session.describe(app.target)?;
    for line in apps::moved(&description, &after, spec.index) {
        println!("{line}  (moved with it)");
    }
    Ok(())
}

fn stats(session: &mut Session, fresh: Option<u64>, watch: Option<u64>) -> anyhow::Result<()> {
    if let Some(seconds) = fresh {
        session.clear_profile()?;
        thread::sleep(Duration::from_secs(seconds));
    }
    loop {
        print!("{}", render::profile_table(&session.profile()?));
        let Some(seconds) = watch else {
            return Ok(());
        };
        thread::sleep(Duration::from_secs(seconds));
        println!();
    }
}

fn stream(session: &mut Session, every: u16, count: Option<u64>) -> anyhow::Result<()> {
    session.stream(every.max(1))?;
    let mut printed = 0;
    while count.is_none_or(|count| printed < count) {
        match session.next_sample() {
            Ok(sample) => println!("{}", render::sample_line(&sample)),
            // A slow stream may leave a read empty: keep waiting.
            Err(ProbeError::Timeout) => continue,
            Err(error) => return Err(error.into()),
        }
        printed += 1;
    }
    session.stream(0)?;
    Ok(())
}

fn hold(session: &mut Session, channel: &str, millivolts: i32) -> anyhow::Result<()> {
    let channel = parse_channel(channel)?;
    session.force_output(channel, Some(millivolts))?;
    session.stream(100)?;
    eprintln!("output {channel:?} held at {millivolts} mV; Enter releases it");
    let enter = enter_pressed();
    while enter.try_recv().is_err() {
        match session.next_sample() {
            Ok(sample) => println!("{}", render::sample_line(&sample)),
            Err(ProbeError::Timeout) => {}
            Err(error) => return Err(error.into()),
        }
    }
    session.stream(0)?;
    session.force_output(channel, None)?;
    Ok(())
}

fn inputs(session: &mut Session, seconds: u64) -> anyhow::Result<()> {
    session.stream(1)?;
    let samples = collect(session, seconds * 1_000_000)?;
    session.stream(0)?;
    let spread = measure::input_spread(&samples).context("no sample came")?;
    println!("{} samples", samples.len());
    println!("in       min mV   max mV  mean mV    pp mV   codes");
    for (index, input) in spread.iter().enumerate() {
        println!(
            "CV{}    {:>7}  {:>7}  {:>7}  {:>7}   {}..{}",
            index + 1,
            input.min_mv,
            input.max_mv,
            input.mean_mv,
            input.peak_to_peak_mv(),
            input.min_code,
            input.max_code
        );
    }
    Ok(())
}

fn triggers(session: &mut Session, seconds: u64) -> anyhow::Result<()> {
    session.stream(1)?;
    eprintln!("counting for {seconds} s of the module's clock");
    let samples = collect(session, seconds * 1_000_000)?;
    session.stream(0)?;
    let count = measure::count_edges(&samples);
    for (index, ((edges, intervals), high)) in count
        .rising
        .iter()
        .zip(&count.intervals)
        .zip(&count.high)
        .enumerate()
    {
        match intervals.mean() {
            Some(mean) => println!(
                "TR{}  {edges:>6} rising edges, {} to {} ms apart (mean {})",
                index + 1,
                millis(intervals.min),
                millis(intervals.max),
                millis(mean)
            ),
            None => println!("TR{}  {edges:>6} rising edges", index + 1),
        }
        if let Some(mean) = high.mean() {
            println!(
                "              high {} to {} ms (mean {}), to a tick",
                millis(high.min),
                millis(high.max),
                millis(mean)
            );
        }
    }
    if count.missed_ticks > 0 {
        println!(
            "INEXACT: {} of {} ticks had no sample (the host fell behind)",
            count.missed_ticks, count.ticks
        );
    }
    println!("{} ticks over {} ms", count.ticks, millis(count.micros));
    Ok(())
}

fn sweep(session: &mut Session, args: &SweepArgs) -> anyhow::Result<()> {
    let channel = parse_channel(&args.output)?;
    let input = args
        .input
        .checked_sub(1)
        .filter(|&index| index < CV_CHANNELS)
        .context("no input with that number: 1 to 4")?;
    session.stream(1)?;
    println!("out mV    in mV  error mV  code");
    let mut steps = || -> anyhow::Result<()> {
        for level in measure::sweep_levels(args.from, args.to, args.step) {
            session.force_output(channel, Some(level))?;
            let _ = collect(session, args.settle_ms * 1_000)?;
            let settled = collect(session, args.average_ms * 1_000)?;
            let point = measure::sweep_point(level, input, &settled).context("no sample came")?;
            println!(
                "{:>6}  {:>7}  {:>8}  {:>4}",
                point.out_mv,
                point.in_mv,
                point.error_mv(),
                point.in_code
            );
        }
        Ok(())
    };
    let result = steps();
    // Released whatever happened, so a failed sweep leaves no level held.
    session.stream(0)?;
    session.force_output(channel, None)?;
    result
}

fn screen(session: &mut Session, png: Option<String>, scale: u32) -> anyhow::Result<()> {
    let screen = session.screen()?;
    match png {
        Some(file) => {
            let out = BufWriter::new(File::create(&file).with_context(|| file.clone())?);
            render::screen_png(&screen, scale, out)?;
            eprintln!("written {file}");
        }
        None => print!("{}", render::screen_text(&screen)),
    }
    Ok(())
}

/// Microseconds as milliseconds, three decimals.
fn millis(micros: u64) -> String {
    format!("{}.{:03}", micros / 1_000, micros % 1_000)
}

/// Samples covering `micros` microseconds of the module's clock, from the
/// next one on.
fn collect(session: &mut Session, micros: u64) -> anyhow::Result<Vec<Sample>> {
    let mut samples: Vec<Sample> = Vec::new();
    loop {
        let sample = match session.next_sample() {
            Ok(sample) => sample,
            Err(ProbeError::Timeout) => continue,
            Err(error) => return Err(error.into()),
        };
        if let Some(first) = samples.first()
            && sample.micros.saturating_sub(first.micros) >= micros
        {
            return Ok(samples);
        }
        samples.push(sample);
    }
}

/// `A`..`D` or `1`..`4`.
fn parse_channel(text: &str) -> anyhow::Result<CvChannel> {
    let index = match text.to_ascii_uppercase().as_str() {
        "A" | "1" => 0,
        "B" | "2" => 1,
        "C" | "3" => 2,
        "D" | "4" => 3,
        _ => anyhow::bail!("no output {text}: A, B, C or D"),
    };
    Ok(CvChannel::ALL[index])
}

/// Signals once Enter is pressed on the terminal.
fn enter_pressed() -> mpsc::Receiver<()> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = io::stdin().read_line(&mut line);
        let _ = sender.send(());
    });
    receiver
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::{Cli, Command};

    #[test]
    fn cells_names_the_command_of_the_cells_and_global_no_longer_does() {
        // The cells are `cells` everywhere (journal/D-074, R12), and
        // `global`, their command's first name, no longer reaches it
        // (journal/D-074, R-new-no-global-name).
        let cli = Cli::try_parse_from(["cargo-probe", "cells", "g1", "kind=num", "value=16"])
            .expect("the command parses");
        let Command::Cells { cell, fields } = cli.command else {
            panic!("`cells` is not the cells' command");
        };
        assert_eq!(cell.as_deref(), Some("g1"));
        assert_eq!(fields, ["kind=num", "value=16"]);
        let refused = Cli::try_parse_from(["cargo-probe", "global", "g1"])
            .expect_err("`global` names no command");
        assert_eq!(refused.kind(), clap::error::ErrorKind::InvalidSubcommand);
    }
}
