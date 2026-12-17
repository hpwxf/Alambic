//! An estimate of each applet's share of `.text`, from the image's symbols
//! (`llvm-nm`): the sizes of the functions whose demangled name lies in the
//! applet's module, `oc_core::apps::<applet>`, or in `oc_dsp::<applet>`.
//!
//! The engine reaches every applet through `&dyn App`, from a function that
//! is never inlined (`Instance::app_mut`): an applet's methods stay
//! functions of their own, named after it, whatever the link-time
//! optimiser does. The applets are found from those names, so that a new
//! one shows without a list to keep.
//!
//! An estimate, not a measure (journal/D-038, which measures an applet's
//! cost by building the image with and without it):
//!
//! * what is inlined into a shared function counts as shared: the per-sample
//!   DSP into the audio interrupt, the applets' constructors into
//!   `Instance::restart`;
//! * a shared function inlined into an applet's counts as the applet's;
//! * a generic function counts under the type it is generic over, which may
//!   be no applet's.
//!
//! A **screensaver** is no applet (journal/D-new-screensaver), but is
//! ranked among them, marked as such: the functions of a module of
//! `oc_core` or `oc_dsp` whose name begins with `screensaver`, under that
//! module's name, so that another one shows without a list to keep. The
//! engine that starts and draws it stays shared.
//!
//! Beside its code, each applet's **state**: the size of its type as the
//! target lays it out, read from the image's debug information
//! ([`TypeSize`]). The engine keeps every applet in one enum, `Instance`, as
//! large as the largest state; building one (`Instance::new` under
//! `AppHost::select_at`) puts it on the stack, so that the largest state
//! drives the deepest stack path too (journal/D-038).
//!
//! # `llvm-nm` contract
//!
//! ```text
//! llvm-nm --print-size --demangle --defined-only -t d <elf>
//! ```
//!
//! One symbol a line: its address, its size in decimal, its type letter,
//! then its demangled name, which may hold spaces. Only code counts (`t`,
//! `T`, `w`, `W`).

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// What the name of a method of the `App` trait holds after its type: the
/// mark of an applet. A module of `oc_core::apps` is an applet's when a type
/// of it implements the trait, whose methods the host calls through `dyn
/// App`, so that they are always in the image; any other module (the app
/// model, the generators' composition, the order of the updates, the patch
/// snapshot, `common`) is shared, without a list to keep up to date.
const APP_IMPL: &str = " as oc_core::apps::App>";

/// What a screensaver's module is named after (see the module's doc).
const SCREENSAVER: &str = "screensaver";

/// One function of the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// Its size, in bytes.
    pub size: u64,
    /// Its demangled name.
    pub name: String,
}

/// The functions of `llvm-nm`'s output (see the module's contract).
#[must_use]
pub fn parse_nm(text: &str) -> Vec<Symbol> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.trim_start().splitn(4, ' ');
            let _address = fields.next()?;
            let size = fields.next()?.parse().ok()?;
            let kind = fields.next()?;
            let name = fields.next()?.trim();
            matches!(kind, "t" | "T" | "w" | "W").then(|| Symbol {
                size,
                name: name.to_owned(),
            })
        })
        .collect()
}

/// Bytes and functions of one share.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Share {
    /// Their sizes added up.
    pub bytes: u64,
    /// How many functions.
    pub functions: usize,
}

impl Share {
    fn add(&mut self, size: u64) {
        self.bytes += size;
        self.functions += 1;
    }
}

/// The image's code shared out, and the applets' states.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Breakdown {
    /// Each applet's, by its module's name.
    pub applets: BTreeMap<String, Share>,
    /// Each screensaver's, by its module's name.
    pub screensavers: BTreeMap<String, Share>,
    /// What no applet owns, by the part of the workspace or the world it
    /// comes from.
    pub shared: BTreeMap<&'static str, Share>,
    /// Each applet's state in bytes, by its module's name: none known
    /// without debug information.
    pub states: BTreeMap<String, u64>,
    /// The size of `Instance`, the enum that holds any applet.
    pub instance: Option<u64>,
}

/// One type of the image's debug information: the namespaces and types it
/// is nested in, outermost first (`["oc_core", "apps", "acidity"]`), its
/// name and its size in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeSize {
    /// The namespaces and types around it.
    pub path: Vec<String>,
    /// Its own name.
    pub name: String,
    /// Its size, in bytes, on the target.
    pub size: u64,
}

/// The applets' states among `types`: in each of `applets`' modules of
/// `oc_core::apps` (an applet's, [`attribute`] found), the type named `…App`
/// (`AcidityApp`), and the size of
/// `oc_core::apps::Instance`.
#[must_use]
pub fn states(
    types: &[TypeSize],
    applets: &BTreeMap<String, Share>,
) -> (BTreeMap<String, u64>, Option<u64>) {
    let mut states = BTreeMap::new();
    let mut instance = None;
    for ty in types {
        match ty.path.as_slice() {
            [krate, apps] if krate == "oc_core" && apps == "apps" && ty.name == "Instance" => {
                instance = Some(ty.size);
            }
            [krate, apps, module]
                if krate == "oc_core"
                    && apps == "apps"
                    && applets.contains_key(module)
                    && ty.name.ends_with("App")
                    && ty.name.chars().all(|c| c.is_ascii_alphanumeric()) =>
            {
                let size = states.entry(module.clone()).or_insert(0);
                *size = ty.size.max(*size);
            }
            _ => {}
        }
    }
    (states, instance)
}

impl Breakdown {
    /// Every function's size added up.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.applets
            .values()
            .chain(self.screensavers.values())
            .chain(self.shared.values())
            .map(|share| share.bytes)
            .sum()
    }
}

/// The applet module the name lies in, if any: the first
/// `oc_core::apps::<module>::` or `oc_dsp::<module>::` it holds whose module
/// is one of `applets`.
fn applet_of<'a>(name: &str, applets: &[&'a str]) -> Option<&'a str> {
    let mut found: Option<(usize, &'a str)> = None;
    for prefix in ["oc_core::apps::", "oc_dsp::"] {
        let mut from = 0;
        while let Some(at) = name[from..].find(prefix) {
            let start = from + at + prefix.len();
            let module = module_at(&name[start..]);
            if let Some(&applet) = applets.iter().find(|applet| **applet == module) {
                if found.is_none_or(|(earliest, _)| start < earliest) {
                    found = Some((start, applet));
                }
                break;
            }
            from = start;
        }
    }
    found.map(|(_, module)| module)
}

/// The screensaver module the name lies in, if any: the first
/// `oc_core::<module>::` or `oc_dsp::<module>::` it holds whose module is
/// named after [`SCREENSAVER`].
fn screensaver_of(name: &str) -> Option<&str> {
    ["oc_core::", "oc_dsp::"]
        .iter()
        .filter_map(|prefix| {
            let mut from = 0;
            while let Some(at) = name[from..].find(prefix) {
                let start = from + at + prefix.len();
                let module = module_at(&name[start..]);
                if module.starts_with(SCREENSAVER) {
                    return Some((start, module));
                }
                from = start;
            }
            None
        })
        .min_by_key(|(start, _)| *start)
        .map(|(_, module)| module)
}

/// The module `path` starts with: a lower-case name followed by `::`, or
/// nothing.
fn module_at(path: &str) -> &str {
    let module = path
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        .next()
        .unwrap_or("");
    if !module.is_empty() && path[module.len()..].starts_with("::") {
        module
    } else {
        ""
    }
}

/// The applet module whose type implements `App` in this method's name:
/// `<oc_core::apps::melody::MelodyApp as oc_core::apps::App>::render`
/// gives `melody`.
fn implementor(name: &str) -> Option<&str> {
    let before = &name[..name.find(APP_IMPL)?];
    let start = before.rfind("oc_core::apps::")? + "oc_core::apps::".len();
    let module = module_at(&before[start..]);
    (!module.is_empty()).then_some(module)
}

/// The shared part a function no applet owns comes from.
fn shared_of(name: &str) -> &'static str {
    let parts: [(&str, &[&str]); 4] = [
        ("oc_core, shared", &["oc_core::"]),
        ("oc_dsp, shared", &["oc_dsp::"]),
        ("probe protocol", &["oc_protocol::"]),
        (
            "firmware, board, drivers",
            &[
                "oc_firmware::",
                "oc_realtime::",
                "oc_board::",
                "oc_drivers::",
            ],
        ),
    ];
    parts
        .iter()
        .find(|(_, prefixes)| prefixes.iter().any(|prefix| name.contains(prefix)))
        .map_or("Rust core, USB, interrupts, the rest", |(label, _)| *label)
}

/// Shares `symbols` out: an applet's or a screensaver's where its name says
/// so, the rest by where it comes from. The applets are the modules of
/// `oc_core::apps` with a type that implements `App` ([`APP_IMPL`]); any
/// other module there, and a module of `oc_dsp` named after none of them,
/// is shared. The screensavers are the modules of `oc_core` and `oc_dsp`
/// named after [`SCREENSAVER`].
#[must_use]
pub fn attribute(symbols: &[Symbol]) -> Breakdown {
    let mut applets: Vec<&str> = symbols
        .iter()
        .filter_map(|symbol| implementor(&symbol.name))
        .collect();
    applets.sort_unstable();
    applets.dedup();
    let mut breakdown = Breakdown::default();
    for symbol in symbols {
        if let Some(module) = applet_of(&symbol.name, &applets) {
            breakdown
                .applets
                .entry(module.to_owned())
                .or_default()
                .add(symbol.size);
        } else if let Some(module) = screensaver_of(&symbol.name) {
            breakdown
                .screensavers
                .entry(module.to_owned())
                .or_default()
                .add(symbol.size);
        } else {
            breakdown
                .shared
                .entry(shared_of(&symbol.name))
                .or_default()
                .add(symbol.size);
        }
    }
    breakdown
}

/// The breakdown as `cargo xtask size` prints it: the applets and the
/// screensavers, largest first, each applet with its state, each
/// screensaver marked, then the shared parts, each in bytes, KiB and
/// functions, then the size of `Instance`.
#[must_use]
pub fn format_breakdown(breakdown: &Breakdown) -> String {
    let mut out = String::from(
        "estimated .text per applet and screensaver (by symbol; DSP inlined in the audio interrupt and \
         constructors in Instance::restart count as shared), and its state (the size of its \
         type, which Instance, on the stack under AppHost::select_at, is as large as the \
         largest of):\n",
    );
    // An applet's state, or nothing for a screensaver, whose state lives in
    // the engine's screen rather than in `Instance`.
    let mut ranked: Vec<_> = breakdown
        .applets
        .iter()
        .map(|(name, share)| (name, share, Some(breakdown.states.get(name).copied())))
        .chain(
            breakdown
                .screensavers
                .iter()
                .map(|(name, share)| (name, share, None)),
        )
        .collect();
    ranked.sort_by(|a, b| b.1.bytes.cmp(&a.1.bytes).then(a.0.cmp(b.0)));
    let mut shared: Vec<_> = breakdown.shared.iter().collect();
    shared.sort_by(|a, b| b.1.bytes.cmp(&a.1.bytes).then(a.0.cmp(b.0)));
    let largest = breakdown.states.values().copied().max();
    let line = |out: &mut String, name: &str, share: &Share, state: Option<u64>| {
        let _ = write!(
            out,
            "  {name:<38} {:>7} B  {:>5.1} KiB  {:>4} functions",
            share.bytes,
            kib(share.bytes),
            share.functions
        );
        if let Some(state) = state {
            let mark = if Some(state) == largest {
                "  largest"
            } else {
                ""
            };
            let _ = write!(out, "   state {state:>5} B{mark}");
        }
        out.push('\n');
    };
    for (name, share, state) in ranked {
        // As the app menu names it: `gfx_demo` is `GFX DEMO`.
        let label = name.to_ascii_uppercase().replace('_', " ");
        line(&mut out, &label, share, state.flatten());
        if state.is_none() {
            out.pop();
            out.push_str("   screensaver\n");
        }
    }
    for (name, share) in shared {
        line(&mut out, &format!("({name})"), share, None);
    }
    let _ = write!(
        out,
        "  {:<38} {:>7} B  {:>5.1} KiB",
        "total of the functions",
        breakdown.total(),
        kib(breakdown.total())
    );
    match breakdown.instance {
        Some(instance) => {
            let _ = write!(
                out,
                "\n  Instance (any applet, its tag included): {instance} B"
            );
        }
        None => out.push_str("\n  states unknown: the image has no debug information"),
    }
    out
}

/// `bytes` in KiB, for display.
#[expect(
    clippy::cast_precision_loss,
    reason = "a firmware's size fits an f64's mantissa many times over"
)]
fn kib(bytes: u64) -> f64 {
    bytes as f64 / 1024.0
}
