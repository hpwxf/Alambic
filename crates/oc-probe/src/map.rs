//! A patch drawn as a Mermaid flowchart (journal/D-064): the applets, the
//! module's clock and cells, the jacks, and every link between them.
//!
//! The map is written from a [`Patch`], the patch file's structure, so it
//! draws a file as well as what a module or a simulator runs, read by
//! [`patch::save`](crate::patch::save). It reads the sources by their names
//! in the file, never asks the module, and so names the port of a slot by
//! the name the file gives it.
//!
//! Each edge has an identifier, `e0` in the order of the edges, which
//! Mermaid gives its drawing as `data-id`, and a comment after the edges
//! says which source it carries, as the file names it:
//! `%% source e0 1:TRG1`. A page that knows the levels of the sources can
//! light the edges with them (journal/D-064). An edge whose reader takes
//! it as a trigger is said so too, `%% trigger e0`: a cell's `IN` when it
//! is an `ENV`, or a `S&H` that samples (a `S&H` that tracks follows it), an `LFO`'s `RESET`, the clock's `SOURCE` and
//! `RESET`, and the inputs of a slot that [`mermaid_with`] is told are.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::patch::{AssignPatch, Patch};

/// The jacks an output port may go to.
const OUTPUT_JACKS: [&str; 4] = ["A", "B", "C", "D"];

/// How many of a cell's settings go on one line of its box.
const SETTINGS_PER_LINE: usize = 2;

/// The flowchart text of `patch`, for Mermaid to draw. A patch file does
/// not say which of an applet's inputs read a trigger: no slot's input is
/// said to.
#[must_use]
pub fn mermaid(patch: &Patch) -> String {
    mermaid_with(patch, |_, _| false)
}

/// The same, `trigger` saying whether input `name` of the applet in slot
/// `slot` (from 1) reads a trigger, as a module's description of the
/// applet does.
#[must_use]
pub fn mermaid_with(patch: &Patch, trigger: impl Fn(u8, &str) -> bool) -> String {
    let mut map = Map::default();
    map.clock(patch);
    for cell in &patch.cells {
        map.cell(&cell.cell, &cell.settings);
    }
    for slot in &patch.slots {
        map.slot(patch, slot, &trigger);
    }
    map.text()
}

/// What a link starts from, as the patch file names it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Origin {
    /// A CV or trigger jack: `CV1`, `TR2`.
    Jack(String),
    /// The module's clock, at a ratio (`x4`, `/4`, empty for the beat), or
    /// its reset, `RST`.
    Clock(String),
    /// A cell, `G1` to `G12`.
    Cell(String),
    /// An output port of a slot, by the slot's number and the port's name.
    Port {
        /// The slot, from 1.
        slot: u8,
        /// The port's name, as the file writes it.
        port: String,
    },
}

impl Origin {
    /// What `text` names, or `None` for a value that is no source, `OFF`
    /// included.
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let upper = text.to_ascii_uppercase();
        if let Some((slot, port)) = text.split_once(':') {
            let slot = slot.trim().parse().ok()?;
            return Some(Self::Port {
                slot,
                port: port.trim().to_owned(),
            });
        }
        if upper == "RST" {
            return Some(Self::Clock("RST".to_owned()));
        }
        if let Some(ratio) = upper.strip_prefix("CLK") {
            let ratio = ratio.to_ascii_lowercase();
            let known = ratio.is_empty() || ratio.starts_with('x') || ratio.starts_with('/');
            return known.then_some(Self::Clock(ratio));
        }
        if crate::apps::parse_cell(text).is_some() {
            return Some(Self::Cell(upper));
        }
        let jack = ["CV", "TR"].into_iter().any(|kind| {
            upper
                .strip_prefix(kind)
                .is_some_and(|number| matches!(number, "1" | "2" | "3" | "4"))
        });
        jack.then_some(Self::Jack(upper))
    }

    /// What the edge says of where it starts, before the name of what it
    /// reaches: the clock's ratio or reset, the port's name.
    fn said(&self) -> Option<&str> {
        match self {
            Self::Clock(ratio) if !ratio.is_empty() => Some(ratio),
            Self::Port { port, .. } => Some(port),
            Self::Jack(_) | Self::Clock(_) | Self::Cell(_) => None,
        }
    }
}

/// How an edge is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Link {
    /// A trigger or CV input, or what a cell reads.
    Input,
    /// A parameter's assignment.
    Assign,
    /// An output port to its jack.
    Output,
}

impl Link {
    /// Mermaid's arrow.
    const fn arrow(self) -> &'static str {
        match self {
            Self::Input => "-->",
            Self::Assign => "-.->",
            Self::Output => "==>",
        }
    }

    /// The edges' colour and width.
    const fn style(self) -> &'static str {
        match self {
            Self::Input => "stroke:#555555,stroke-width:1.5px",
            Self::Assign => "stroke:#c0392b,stroke-width:1.5px",
            Self::Output => "stroke:#2471a3,stroke-width:2.5px",
        }
    }
}

/// The map being written: nodes by their identifier, edges in order.
#[derive(Debug, Default)]
struct Map {
    /// Each node's declaration, by identifier, so that one met twice is
    /// declared once.
    nodes: BTreeMap<String, String>,
    /// The order the nodes were met in.
    order: Vec<String>,
    /// The edges, in order.
    edges: Vec<Edge>,
}

/// One edge of the map.
#[derive(Debug)]
struct Edge {
    /// The node it starts from.
    from: String,
    /// The node it reaches.
    to: String,
    /// What it says, empty for nothing.
    label: String,
    /// How it is drawn.
    link: Link,
    /// The source it carries, as the patch file names it: `1:TRG1`,
    /// `CLKx4`, `G2`, `TR1`.
    source: String,
    /// Whether what it reaches reads it as a trigger.
    trigger: bool,
}

impl Map {
    /// Declares a node once.
    fn node(&mut self, id: &str, declaration: String) {
        if !self.nodes.contains_key(id) {
            self.order.push(id.to_owned());
            self.nodes.insert(id.to_owned(), declaration);
        }
    }

    /// The node `origin` starts from, declared if new.
    fn origin(&mut self, origin: &Origin) -> String {
        match origin {
            Origin::Jack(jack) => {
                self.node(jack, format!(r#"{jack}>"{jack}"]"#));
                jack.clone()
            }
            Origin::Clock(_) => {
                self.node("CLK", r#"CLK{{"CLK"}}"#.to_owned());
                "CLK".to_owned()
            }
            Origin::Cell(cell) => {
                self.node(cell, format!(r#"{cell}(["{cell}"])"#));
                cell.clone()
            }
            Origin::Port { slot, .. } => {
                let id = slot_id(*slot);
                self.node(&id, format!(r#"{id}("@{slot}")"#));
                id
            }
        }
    }

    /// An edge from `from` to `to` carrying `source`, labelled when
    /// `label` is not empty.
    fn edge(&mut self, from: &str, to: &str, label: &str, link: Link, source: &str) {
        self.reaching(from, to, label, link, source, false);
    }

    /// The same, read as a trigger at its end when `trigger`.
    fn reaching(
        &mut self,
        from: &str,
        to: &str,
        label: &str,
        link: Link,
        source: &str,
        trigger: bool,
    ) {
        self.edges.push(Edge {
            from: from.to_owned(),
            to: to.to_owned(),
            label: label.to_owned(),
            link,
            source: source.trim().to_owned(),
            trigger,
        });
    }

    /// An edge from what `text` names to `to`, its label `name` after what
    /// the source says of itself, read as a trigger when `trigger`;
    /// nothing for a value that is no source.
    fn link(&mut self, text: &str, to: &str, name: &str, link: Link, trigger: bool) {
        let Some(origin) = Origin::parse(text) else {
            return;
        };
        let from = self.origin(&origin);
        let label = match origin.said() {
            Some(said) if name.is_empty() => said.to_owned(),
            Some(said) => format!("{said} → {name}"),
            None => name.to_owned(),
        };
        self.reaching(&from, to, &label, link, text, trigger);
    }

    /// The clock's node, with its tempo, and what drives it.
    fn clock(&mut self, patch: &Patch) {
        let mut said = vec!["CLK".to_owned()];
        if let Some(bpm) = patch.clock.get("BPM") {
            said.push(escape(&format!("{bpm} BPM")));
        }
        if patch.clock.get("RUN").is_some_and(|run| run == "OFF") {
            said.push("STOPPED".to_owned());
        }
        let label = said.join("<br/>");
        self.order.push("CLK".to_owned());
        self.nodes
            .insert("CLK".to_owned(), format!(r#"CLK{{{{"{label}"}}}}"#));
        for (name, text) in &patch.clock {
            let trigger = matches!(name.as_str(), "SOURCE" | "RESET");
            self.link(text, "CLK", name, Link::Input, trigger);
        }
    }

    /// A cell's node, its settings that name no source on it, the others
    /// edges towards it.
    fn cell(&mut self, cell: &str, settings: &BTreeMap<String, String>) {
        let mut said: Vec<String> = Vec::new();
        for (name, text) in settings {
            if name == "KIND" || text == "OFF" || Origin::parse(text).is_some() {
                continue;
            }
            said.push(format!("{name} {text}"));
        }
        let kind = settings.get("KIND").map_or("", String::as_str);
        let mut label = escape(format!("{cell} {kind}").trim());
        for line in said.chunks(SETTINGS_PER_LINE) {
            label.push_str("<br/>");
            label.push_str(&escape(&line.join(" · ")));
        }
        self.nodes
            .insert(cell.to_owned(), format!(r#"{cell}(["{label}"])"#));
        if !self.order.iter().any(|id| id == cell) {
            self.order.push(cell.to_owned());
        }
        for (name, text) in settings {
            let trigger = match name.as_str() {
                "IN" => {
                    kind == "ENV"
                        || kind == "S&H" && settings.get("MODE").is_none_or(|mode| mode == "SAMPLE")
                }
                "RESET" => kind == "LFO",
                _ => false,
            };
            let name = if name == "IN" { "" } else { name.as_str() };
            self.link(text, cell, name, Link::Input, trigger);
        }
    }

    /// A slot's node and its links.
    fn slot(
        &mut self,
        patch: &Patch,
        slot: &crate::patch::SlotPatch,
        trigger: &impl Fn(u8, &str) -> bool,
    ) {
        let id = slot_id(slot.slot);
        let focus = if slot.slot == patch.focus {
            ":::focus"
        } else {
            ""
        };
        let label = escape(&format!("@{} {}", slot.slot, slot.app));
        self.nodes
            .insert(id.clone(), format!(r#"{id}("{label}"){focus}"#));
        if !self.order.contains(&id) {
            self.order.push(id.clone());
        }
        for (name, text) in &slot.inputs {
            self.link(text, &id, name, Link::Input, trigger(slot.slot, name));
        }
        for (name, assign) in &slot.assigns {
            let label = assign_label(name, assign);
            self.link(&assign.input, &id, &label, Link::Assign, false);
        }
        for (port, jack) in &slot.outputs {
            let Some(jack) = OUTPUT_JACKS.iter().find(|known| *known == jack) else {
                continue;
            };
            let out = format!("OUT_{jack}");
            self.node(&out, format!(r#"{out}[/"{jack}"\]"#));
            let source = format!("{}:{port}", slot.slot);
            self.edge(&id, &out, port, Link::Output, &source);
        }
    }

    /// The whole flowchart: nodes, edges, then the styles of both.
    fn text(&self) -> String {
        let mut text = String::from("flowchart LR\n");
        // The clock is declared first but drawn only if an edge starts or
        // ends there.
        let clock_used = self
            .edges
            .iter()
            .any(|edge| edge.from == "CLK" || edge.to == "CLK");
        for id in &self.order {
            if id == "CLK" && !clock_used {
                continue;
            }
            let _ = writeln!(text, "  {}", self.nodes[id]);
        }
        for (index, edge) in self.edges.iter().enumerate() {
            let Edge { from, to, .. } = edge;
            let arrow = edge.link.arrow();
            let _ = if edge.label.is_empty() {
                writeln!(text, "  {from} e{index}@{arrow} {to}")
            } else {
                let label = escape(&edge.label);
                writeln!(text, r#"  {from} e{index}@{arrow}|"{label}"| {to}"#)
            };
        }
        for (index, edge) in self.edges.iter().enumerate() {
            let _ = writeln!(text, "  %% source e{index} {}", edge.source);
            if edge.trigger {
                let _ = writeln!(text, "  %% trigger e{index}");
            }
        }
        for link in [Link::Input, Link::Assign, Link::Output] {
            let numbers: Vec<String> = self
                .edges
                .iter()
                .enumerate()
                .filter(|(_, edge)| edge.link == link)
                .map(|(index, _)| index.to_string())
                .collect();
            if !numbers.is_empty() {
                let _ = writeln!(text, "  linkStyle {} {}", numbers.join(","), link.style());
            }
        }
        text.push_str(concat!(
            "  classDef default fill:#dbe9f6,stroke:#2471a3,color:#1b2631\n",
            "  classDef focus fill:#dbe9f6,stroke:#1b4f72,stroke-width:3px,color:#1b2631\n",
        ));
        for id in &self.order {
            let class = if id == "CLK" {
                "clock"
            } else if id.starts_with('G') {
                "cell"
            } else if id.starts_with("OUT_") || id.starts_with("CV") || id.starts_with("TR") {
                "jack"
            } else {
                continue;
            };
            if id == "CLK" && !clock_used {
                continue;
            }
            let _ = writeln!(text, "  class {id} {class}");
        }
        text.push_str(concat!(
            "  classDef clock fill:#e3f1df,stroke:#1e8449,color:#1b2631\n",
            "  classDef cell fill:#fdf1d6,stroke:#b9770e,color:#1b2631\n",
            "  classDef jack fill:#eeeeee,stroke:#555555,color:#1b2631\n",
        ));
        text
    }
}

/// A slot's node identifier.
fn slot_id(slot: u8) -> String {
    format!("S{slot}")
}

/// What an assignment's edge says: the parameter and the mode, or its
/// operations when it has some.
fn assign_label(name: &str, assign: &AssignPatch) -> String {
    if assign.ops.is_empty() {
        format!("{name} {}", assign.mode)
    } else {
        format!("{name} {}", assign.ops.join(", "))
    }
}

/// `text` with Mermaid's own characters as its entities, so that a name
/// never ends a label or becomes markup.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '"' => escaped.push_str("#quot;"),
            '<' => escaped.push_str("#lt;"),
            '>' => escaped.push_str("#gt;"),
            '&' => escaped.push_str("#amp;"),
            '#' => escaped.push_str("#35;"),
            _ => escaped.push(character),
        }
    }
    escaped
}
