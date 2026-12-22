//! The patch drawn as a Mermaid flowchart (journal/D-064): every link of a
//! patch file is an edge, from what it reads to the slot or cell reading it,
//! and every output port wired to a jack an edge to that jack.

#![cfg(feature = "file")]
#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::collections::BTreeMap;

use oc_probe::map::{mermaid, mermaid_with};
use oc_probe::patch::{AssignPatch, CellPatch, Patch, SlotPatch};

/// A demo of the browser simulator's page, as its file is.
fn demo(name: &str) -> Patch {
    let path = format!(
        "{}/../../web/sim/demos/{name}.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    Patch::from_toml(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The text's lines, trimmed, for a search line by line.
fn lines(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).collect()
}

/// A line of the map without its edge's identifier, `e12@`.
fn without_id(line: &str) -> String {
    match line.split_once(" e").and_then(|(from, rest)| {
        let (number, rest) = rest.split_once('@')?;
        number
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| format!("{from} {rest}"))
    }) {
        Some(line) => line,
        None => line.to_owned(),
    }
}

/// Says which line is missing, with the whole map to read; an edge is
/// compared without its identifier.
#[track_caller]
fn has(map: &str, line: &str) {
    let found = lines(map)
        .into_iter()
        .any(|drawn| without_id(drawn) == line);
    assert!(found, "no line `{line}` in:\n{map}");
}

/// The identifier of the edge drawn as `line`, and the source the map says
/// it carries.
#[track_caller]
fn source_of(map: &str, line: &str) -> (String, String) {
    let drawn = lines(map)
        .into_iter()
        .find(|drawn| without_id(drawn) == line)
        .unwrap_or_else(|| panic!("no line `{line}` in:\n{map}"));
    let id = drawn
        .split_once(' ')
        .unwrap()
        .1
        .split_once('@')
        .unwrap()
        .0
        .to_owned();
    let comment = format!("%% source {id} ");
    let source = lines(map)
        .into_iter()
        .find_map(|line| line.strip_prefix(comment.as_str()))
        .unwrap_or_else(|| panic!("no `{comment}` in:\n{map}"))
        .to_owned();
    (id, source)
}

#[test]
fn a_demo_draws_every_link_of_its_file() {
    let map = mermaid(&demo("electro"));
    assert!(map.starts_with("flowchart LR\n"), "{map}");
    // The applets, by slot; the one shown is marked.
    has(&map, r#"S1("@1 CATALYST"):::focus"#);
    has(&map, r#"S3("@3 MORTAR")"#);
    // The clock, its tempo said.
    has(&map, r#"CLK{{"CLK<br/>120 BPM"}}"#);
    // A trigger input: the clock at a ratio, another slot's port.
    has(&map, r#"CLK -->|"x4 → CLOCK"| S1"#);
    has(&map, r#"CLK -->|"/4 → RESET"| S2"#);
    has(&map, r#"S1 -->|"TRG2 → CLOCK"| S2"#);
    // A cell: what starts it, and its settings on it.
    has(&map, r#"S1 -->|"TRG1"| G1"#);
    has(
        &map,
        r#"G1(["G1 ENV<br/>ATTACK 3MS · DECAY 260MS<br/>HOLD 70MS · MODE TRIG"])"#,
    );
    // A cell's setting that names a source is an edge, not text.
    has(&map, r#"CLK -->|"SYNC"| G4"#);
    // Assignments: the mode, or the operations when there are some.
    has(&map, r#"G2 -.->|"DECAY MULT 0.85, ADD +0.75"| S3"#);
    has(&map, r#"G5 -.->|"TRANSPOSE MULT 0.10"| S2"#);
    has(&map, r#"G1 -.->|"LEVEL MULT -0.90, ADD +5.00"| S4"#);
    // Outputs to the jacks.
    has(&map, r#"S3 ==>|"OUT"| OUT_A"#);
    has(&map, r#"OUT_A[/"A"\]"#);
    // Each edge says the source it carries, as the file names it.
    let edges = lines(&map)
        .into_iter()
        .filter(|line| line.contains("@-"))
        .count()
        + lines(&map)
            .into_iter()
            .filter(|line| line.contains("@="))
            .count();
    let sources = lines(&map)
        .into_iter()
        .filter(|line| line.starts_with("%% source e"))
        .count();
    assert_eq!(sources, edges, "{map}");
    assert_eq!(source_of(&map, r#"S1 -->|"TRG2 → CLOCK"| S2"#).1, "1:TRG2");
    assert_eq!(source_of(&map, r#"CLK -->|"x4 → CLOCK"| S1"#).1, "CLKx4");
    assert_eq!(
        source_of(&map, r#"G2 -.->|"DECAY MULT 0.85, ADD +0.75"| S3"#).1,
        "G2"
    );
    assert_eq!(source_of(&map, r#"S3 ==>|"OUT"| OUT_A"#).1, "3:OUT");
    let (id, _) = source_of(&map, r#"S3 ==>|"OUT"| OUT_A"#);
    assert!(id.starts_with('e'), "{id}");
    // A cell's IN as an ENV reads a trigger; an LFO's SYNC does not; a
    // patch file does not say which of a slot's inputs do.
    let triggers: Vec<&str> = lines(&map)
        .into_iter()
        .filter_map(|line| line.strip_prefix("%% trigger "))
        .collect();
    let (g1, _) = source_of(&map, r#"S1 -->|"TRG1"| G1"#);
    let (g4, _) = source_of(&map, r#"CLK -->|"SYNC"| G4"#);
    let (clock, _) = source_of(&map, r#"CLK -->|"x4 → CLOCK"| S1"#);
    assert!(triggers.contains(&g1.as_str()), "{map}");
    assert!(!triggers.contains(&g4.as_str()), "{map}");
    assert!(!triggers.contains(&clock.as_str()), "{map}");
    let told = mermaid_with(&demo("electro"), |slot, name| slot == 1 && name == "CLOCK");
    let (clock, _) = source_of(&told, r#"CLK -->|"x4 → CLOCK"| S1"#);
    assert!(told.contains(&format!("%% trigger {clock}\n")), "{told}");
    // Nothing reads a jack in this demo: no jack is drawn.
    assert!(!map.contains("CV1") && !map.contains("TR1"), "{map}");
}

#[test]
fn edges_are_styled_by_kind() {
    let map = mermaid(&demo("groove"));
    let styled = |prefix: &str| {
        lines(&map)
            .into_iter()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_else(|| panic!("no `{prefix}` in:\n{map}"))
            .to_owned()
    };
    // Every edge is numbered in order of appearance; each kind is styled
    // once, by the list of its edges' numbers.
    let edges: Vec<&str> = lines(&map)
        .into_iter()
        .filter(|line| line.contains("-->") || line.contains("-.->") || line.contains("==>"))
        .collect();
    let numbers = |arrow: &str| -> Vec<String> {
        edges
            .iter()
            .enumerate()
            .filter(|(_, line)| line.contains(arrow))
            .map(|(index, _)| index.to_string())
            .collect()
    };
    let outputs = numbers("==>");
    assert!(!outputs.is_empty(), "{map}");
    assert!(
        styled(&format!("linkStyle {} ", outputs.join(","))).contains("stroke:"),
        "{map}"
    );
    let assigns = numbers("-.->");
    assert!(!assigns.is_empty(), "{map}");
    assert!(styled(&format!("linkStyle {} ", assigns.join(","))).contains("stroke:"));
}

#[test]
fn jacks_and_ports_of_slots_not_in_the_patch_are_drawn() {
    let mut inputs = BTreeMap::new();
    inputs.insert("CLOCK".to_owned(), "TR2".to_owned());
    inputs.insert("RESET".to_owned(), "RST".to_owned());
    let mut assigns = BTreeMap::new();
    assigns.insert(
        "PITCH".to_owned(),
        AssignPatch {
            input: "CV3".to_owned(),
            mode: "ADD".to_owned(),
            ops: Vec::new(),
            scale: None,
            shift: None,
            min: None,
            max: None,
        },
    );
    assigns.insert(
        "LEVEL".to_owned(),
        AssignPatch {
            input: "4:ENV".to_owned(),
            mode: "SET".to_owned(),
            ..assigns["PITCH"].clone()
        },
    );
    let mut cell = BTreeMap::new();
    cell.insert("KIND".to_owned(), "S&H".to_owned());
    cell.insert("SOURCE".to_owned(), "CV1".to_owned());
    cell.insert("IN".to_owned(), "OFF".to_owned());
    let patch = Patch {
        cells: vec![CellPatch {
            cell: "G3".to_owned(),
            settings: cell,
        }],
        slots: vec![SlotPatch {
            slot: 2,
            app: "A \"QUOTED\" <APP>".to_owned(),
            outputs: BTreeMap::new(),
            inputs,
            params: BTreeMap::new(),
            assigns,
            state: None,
        }],
        ..Patch::empty()
    };
    let map = mermaid(&patch);
    has(&map, r#"TR2>"TR2"]"#);
    has(&map, r#"TR2 -->|"CLOCK"| S2"#);
    has(&map, r#"CLK -->|"RST → RESET"| S2"#);
    has(&map, r#"CV3>"CV3"]"#);
    has(&map, r#"CV3 -.->|"PITCH ADD"| S2"#);
    // A slot the patch leaves empty, read by another: drawn by its number.
    has(&map, r#"S4("@4")"#);
    has(&map, r#"S4 -.->|"ENV → LEVEL SET"| S2"#);
    // A cell reading a jack; a setting at OFF is neither text nor edge.
    has(&map, r#"CV1 -->|"SOURCE"| G3"#);
    has(&map, r#"G3(["G3 S#amp;H"])"#);
    // Mermaid's own characters in a name are written as entities.
    has(&map, r#"S2("@2 A #quot;QUOTED#quot; #lt;APP#gt;")"#);
}

#[test]
fn an_empty_patch_is_a_flowchart_still() {
    let map = mermaid(&Patch::empty());
    assert!(map.starts_with("flowchart LR\n"), "{map}");
    assert!(!map.contains("-->"), "{map}");
}

#[test]
fn a_sample_and_hold_reads_a_trigger_only_when_it_samples() {
    let cell = |name: &str, mode: &str| {
        let mut settings = BTreeMap::new();
        settings.insert("KIND".to_owned(), "S&H".to_owned());
        settings.insert("MODE".to_owned(), mode.to_owned());
        settings.insert("IN".to_owned(), "TR1".to_owned());
        CellPatch {
            cell: name.to_owned(),
            settings,
        }
    };
    let patch = Patch {
        cells: vec![cell("G1", "SAMPLE"), cell("G2", "TRACK")],
        ..Patch::empty()
    };
    let map = mermaid(&patch);
    let (sampled, _) = source_of(&map, "TR1 --> G1");
    let (tracked, _) = source_of(&map, "TR1 --> G2");
    assert!(map.contains(&format!("%% trigger {sampled}\n")), "{map}");
    assert!(!map.contains(&format!("%% trigger {tracked}\n")), "{map}");
}
