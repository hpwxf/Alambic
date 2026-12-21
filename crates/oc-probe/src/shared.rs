//! The module's clock and its cells as the host reads and writes them
//! (journal/D-074): their settings as text, under the names
//! their pages give them, and text back into settings. What `cargo probe
//! clock` and `cargo probe cells` print and take, the tables of a patch file
//! (journal/D-050) and the fields of the browser page.
//!
//! The page rounds what it shows; a time, a rate or a level is written whole
//! here, so that a file gives back what was saved.

use oc_core::shared::cell::{CellId, CellKind, CellLine, CellSettings, LfoShape, Taking};
use oc_core::shared::clock::{ClockSettings, PulsesPerBeat, Ratio};
use oc_core::shared::page::ClockLine;
use oc_protocol::InputSource;

use crate::apps::{PortNames, fixed, folded, input_source_text, parse_cell, parse_input_source};
use crate::client::{CellEntry, ClockEntry};

/// A setting and its value, as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The name its page gives it.
    pub name: &'static str,
    /// Its value, which reads back unchanged.
    pub text: String,
    /// What else it takes.
    pub takes: Takes,
}

/// What a setting takes, for a page to offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Takes {
    /// What one types: a number, a time, a level.
    Text,
    /// One of these.
    OneOf(Vec<String>),
    /// A source read as a trigger: a trigger jack, a port, a cell; the clock
    /// too, unless it is the clock's own.
    Trigger {
        /// Whether the clock is one of them.
        clock: bool,
    },
    /// A source read as a level: a CV jack, a port, a cell.
    Level,
}

impl Takes {
    /// One of `names`.
    fn one_of(names: &[&str]) -> Self {
        Self::OneOf(names.iter().map(|&name| name.to_owned()).collect())
    }
}

/// What a `MODE` sets: each name belongs to one kind of cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Whether an envelope is held by a gate.
    Gated(bool),
    /// How an `S&H` takes its source.
    Taking(Taking),
}

/// The names of an envelope's `MODE`.
const ENV_MODES: [(&str, Mode); 2] = [("TRIG", Mode::Gated(false)), ("GATE", Mode::Gated(true))];
/// The names of an `S&H`'s `MODE`.
const HOLD_MODES: [(&str, Mode); 2] = [
    ("SAMPLE", Mode::Taking(Taking::Sample)),
    ("TRACK", Mode::Taking(Taking::Track)),
];
/// The names of `SPAN`, and whether it goes both ways.
const SPANS: [(&str, bool); 2] = [("0-5V", false), ("+-5V", true)];
/// The names of `SYNC`, and whether it follows the clock.
const SYNCS: [(&str, bool); 2] = [("FREE", false), ("CLK", true)];
/// The names of `RUN`.
const SWITCH: [(&str, bool); 2] = [("ON", true), ("OFF", false)];

/// Every setting a kind of cell has, but `RATIO`: a source that reads the
/// clock names it (`CLKx4`).
const CELL_LINES: [CellLine; 16] = [
    CellLine::Kind,
    CellLine::Number,
    CellLine::Volts,
    CellLine::Shape,
    CellLine::Span,
    CellLine::Sync,
    CellLine::Rate,
    CellLine::Reset,
    CellLine::Mode,
    CellLine::Source,
    CellLine::In,
    CellLine::Attack,
    CellLine::Hold,
    CellLine::Decay,
    CellLine::Sustain,
    CellLine::Release,
];

/// The cell `text` names, `g1` to `g12`.
///
/// # Errors
///
/// Anything else, said in words.
pub fn cell_named(text: &str) -> Result<CellId, String> {
    let [first, .., last] = CellId::ALL;
    parse_cell(text).ok_or_else(|| format!("{text}: a cell is {first} to {last}"))
}

/// What the clock is set to, in the order of its page.
#[must_use]
pub fn clock_fields(settings: &ClockSettings, ports: &PortNames) -> Vec<Field> {
    ClockLine::ALL
        .into_iter()
        .map(|line| {
            let text = match line {
                ClockLine::Source if settings.source == InputSource::Off => "INT".to_owned(),
                ClockLine::Source => input_source_text(settings.source, true, ports),
                ClockLine::Bpm => settings.bpm.to_string(),
                ClockLine::Ppb => settings.ppb.get().to_string(),
                ClockLine::Run => if settings.run { "ON" } else { "OFF" }.to_owned(),
                ClockLine::Reset => input_source_text(settings.reset, true, ports),
            };
            let takes = match line {
                ClockLine::Source | ClockLine::Reset => Takes::Trigger { clock: false },
                ClockLine::Bpm => Takes::Text,
                ClockLine::Ppb => {
                    Takes::OneOf(PulsesPerBeat::ALL.map(|ppb| ppb.get().to_string()).to_vec())
                }
                ClockLine::Run => Takes::one_of(&SWITCH.map(|(name, _)| name)),
            };
            Field {
                name: line.label(),
                text,
                takes,
            }
        })
        .collect()
}

/// The setting `name` names among `lines`, by its label, case ignored.
fn named<L: Copy>(name: &str, lines: &[L], label: fn(L) -> &'static str) -> Option<L> {
    let mut lines = lines.iter();
    lines
        .find(|&&line| label(line).eq_ignore_ascii_case(name.trim()))
        .copied()
}

/// Where the setting of a cell or of the clock `name` names comes, the last
/// for a name neither has: in that order a cell's, those of its page, come
/// after the ones they depend on (a kind, then its mode, then what they have).
/// The clock's depend on none.
pub(crate) fn rank(name: &str) -> usize {
    let cell = CELL_LINES.map(CellLine::label).into_iter();
    cell.chain(ClockLine::ALL.map(ClockLine::label))
        .position(|label| label.eq_ignore_ascii_case(name.trim()))
        .unwrap_or(usize::MAX)
}

/// `settings` with each of `fields`, a name and a value as text, changed.
/// Whether the module takes them is the module's to say.
///
/// # Errors
///
/// No setting of that name, one given twice, or what it takes when its text
/// is not that.
pub fn set_clock_fields<'a>(
    mut settings: ClockSettings,
    fields: impl IntoIterator<Item = (&'a str, &'a str)>,
    ports: &PortNames,
) -> Result<ClockSettings, String> {
    let mut given = Vec::new();
    for (name, text) in fields {
        let line = named(name, &ClockLine::ALL, ClockLine::label).ok_or_else(|| {
            let names = ClockLine::ALL.map(ClockLine::label).join(", ");
            format!("the clock has no {name}; it has: {names}")
        })?;
        if given.contains(&line) {
            return Err(format!("{name}: given twice"));
        }
        given.push(line);
        set_clock_line(&mut settings, line, text.trim(), ports)?;
    }
    Ok(settings)
}

/// Sets `line` of the clock from `text`.
fn set_clock_line(
    settings: &mut ClockSettings,
    line: ClockLine,
    text: &str,
    ports: &PortNames,
) -> Result<(), String> {
    let source =
        || parse_input_source(text, true, ports).map_err(|why| format!("{}: {why}", line.label()));
    match line {
        ClockLine::Source if text.eq_ignore_ascii_case("int") => {
            settings.source = InputSource::Off;
        }
        ClockLine::Source => settings.source = source()?,
        ClockLine::Reset => settings.reset = source()?,
        ClockLine::Bpm => {
            settings.bpm = text
                .parse()
                .map_err(|_| format!("BPM: beats per minute, not {text}"))?;
        }
        ClockLine::Ppb => {
            let given = text.parse().ok().and_then(PulsesPerBeat::new);
            settings.ppb = given.ok_or_else(|| {
                let counts = PulsesPerBeat::ALL.map(|ppb| ppb.get().to_string());
                format!("PPB: one of {}", counts.join(", "))
            })?;
        }
        ClockLine::Run => {
            settings.run = one_of("RUN", text, &SWITCH)?;
        }
    }
    Ok(())
}

/// What a cell is set to, in the order of its page: the settings its kind has,
/// those it keeps for another left out.
#[must_use]
pub fn cell_fields(settings: &CellSettings, ports: &PortNames) -> Vec<Field> {
    settings
        .lines()
        .iter()
        .filter(|line| CELL_LINES.contains(line))
        .map(|&line| Field {
            name: line.label(),
            text: cell_text(settings, line, ports),
            takes: cell_takes(settings, line),
        })
        .collect()
}

/// What setting `line` of a cell takes, its others as they are.
fn cell_takes(settings: &CellSettings, line: CellLine) -> Takes {
    match line {
        CellLine::Kind => Takes::one_of(&CellKind::ALL.map(CellKind::name)),
        CellLine::Shape => Takes::one_of(&LfoShape::ALL.map(LfoShape::name)),
        CellLine::Span => Takes::one_of(&SPANS.map(|(name, _)| name)),
        CellLine::Sync => Takes::one_of(&SYNCS.map(|(name, _)| name)),
        CellLine::Mode if settings.kind == CellKind::Env => {
            Takes::one_of(&ENV_MODES.map(|(name, _)| name))
        }
        CellLine::Mode => Takes::one_of(&HOLD_MODES.map(|(name, _)| name)),
        CellLine::Rate if settings.synced => {
            Takes::OneOf(Ratio::ALL.map(|ratio| ratio.to_string()).to_vec())
        }
        CellLine::Source => Takes::Level,
        CellLine::In | CellLine::Reset => Takes::Trigger { clock: true },
        _ => Takes::Text,
    }
}

/// The value of setting `line` of a cell, whole.
fn cell_text(settings: &CellSettings, line: CellLine, ports: &PortNames) -> String {
    let millis = |time: u16| format!("{time}MS");
    match line {
        CellLine::Volts => format!("{}V", thousandths(settings.volts_mv.into())),
        CellLine::Rate if !settings.synced => {
            let rate = i32::try_from(settings.rate_mhz).unwrap_or(i32::MAX);
            format!("{}HZ", thousandths(rate))
        }
        CellLine::Attack => millis(settings.attack_ms),
        CellLine::Hold => millis(settings.hold_ms),
        CellLine::Decay => millis(settings.decay_ms),
        CellLine::Release => millis(settings.release_ms),
        line => {
            if let Some(source) = settings.source(line) {
                return input_source_text(source, reads_a_trigger(line), ports);
            }
            let mut text = oc_core::fmt::TextBuf::<16>::new();
            settings.write(line, &mut text);
            text.as_str().to_owned()
        }
    }
}

/// The clock on one line: its settings, as one types them, then the tempo it
/// goes at.
#[must_use]
pub fn clock_line(clock: &ClockEntry, ports: &PortNames) -> String {
    let settings = joined(clock_fields(&clock.settings, ports));
    format!("CLK {settings}: {}", clock_now(clock))
}

/// The tempo the clock goes at, or why it does not.
#[must_use]
pub fn clock_now(clock: &ClockEntry) -> String {
    match clock.bpm {
        _ if !clock.settings.run => "stopped".to_owned(),
        Some(bpm) if clock.running => format!("{bpm} BPM"),
        _ => "waiting for its source".to_owned(),
    }
}

/// A cell on one line: its settings, as one types them, then what it gives.
#[must_use]
pub fn cell_line(cell: &CellEntry, ports: &PortNames) -> String {
    let name = CellId::new(usize::from(cell.index)).map_or("?", CellId::name);
    let settings = joined(cell_fields(&cell.settings, ports));
    match cell_now(cell) {
        Some(now) => format!("{name} {settings}: {now}"),
        None => format!("{name} {settings}"),
    }
}

/// What a cell gives now, a number or a level; nothing for a free one.
#[must_use]
pub fn cell_now(cell: &CellEntry) -> Option<String> {
    match cell.settings.kind {
        CellKind::Off => None,
        CellKind::Number => Some(cell.value.to_string()),
        _ => Some(format!("{}V", thousandths(cell.value))),
    }
}

/// `fields` as a command takes them: `KIND=NUM VALUE=16`.
fn joined(fields: Vec<Field>) -> String {
    let pairs = fields.into_iter();
    let pairs: Vec<String> = pairs
        .map(|field| format!("{}={}", field.name, field.text))
        .collect();
    pairs.join(" ")
}

/// Whether `line`, which reads a source, reads a trigger rather than a level.
#[must_use]
pub const fn reads_a_trigger(line: CellLine) -> bool {
    !matches!(line, CellLine::Source)
}

/// `settings` with each of `fields`, a name and a value as text, changed.
/// Whether the module takes them is the module's to say.
///
/// # Errors
///
/// No setting of that name, one given twice, one the kind the cell is left
/// with does not have, a `RATE` that is not what `SYNC` says, or what it takes
/// when its text is not that.
pub fn set_cell_fields<'a>(
    mut settings: CellSettings,
    fields: impl IntoIterator<Item = (&'a str, &'a str)>,
    ports: &PortNames,
) -> Result<CellSettings, String> {
    let mut given = Vec::new();
    let mut mode = None;
    let mut sync = None;
    let mut rate = None;
    for (name, text) in fields {
        let line = named(name, &CELL_LINES, CellLine::label).ok_or_else(|| {
            let names = CELL_LINES.map(CellLine::label).join(", ");
            format!("a cell has no {name}; there are: {names}")
        })?;
        if given.contains(&line) {
            return Err(format!("{name}: given twice"));
        }
        given.push(line);
        set_cell_line(&mut settings, line, text.trim(), ports)?;
        match line {
            CellLine::Mode => mode = Some(text),
            CellLine::Sync => sync = Some(settings.synced),
            CellLine::Rate => rate = Some((settings.synced, text)),
            _ => {}
        }
    }
    // A rate says by itself whether it is the clock's: said both ways, which
    // is meant cannot be told.
    match (sync, rate) {
        (Some(true), Some((false, rate))) => {
            return Err(format!("RATE: {rate} is hertz, SYNC CLK takes a ratio"));
        }
        (Some(false), Some((true, rate))) => {
            return Err(format!(
                "RATE: {rate} is a ratio of the clock, SYNC FREE takes hertz"
            ));
        }
        _ => {}
    }
    // `TRACK` is no mode of an envelope, nor `GATE` one of an `S&H`; a kind
    // with no mode is told below.
    let modes = match settings.kind {
        CellKind::Env => Some(ENV_MODES),
        CellKind::Sample => Some(HOLD_MODES),
        _ => None,
    };
    if let (Some(text), Some(modes)) = (mode, modes) {
        match one_of("MODE", text, &modes)? {
            Mode::Gated(gated) => settings.gated = gated,
            Mode::Taking(taking) => settings.taking = taking,
        }
    }
    let lines = settings.lines();
    match given.iter().find(|line| !lines.contains(line)) {
        Some(line) => Err(format!(
            "{}: not a setting of {} as it is set",
            line.label(),
            settings.kind.name()
        )),
        None => Ok(settings),
    }
}

/// Sets `line` of a cell from `text`.
fn set_cell_line(
    settings: &mut CellSettings,
    line: CellLine,
    text: &str,
    ports: &PortNames,
) -> Result<(), String> {
    let label = line.label();
    let time = || {
        let lower = text.to_ascii_lowercase();
        let millis = match lower.strip_suffix("ms") {
            Some(millis) => fixed(millis.trim(), 0),
            None => match lower.strip_suffix('s') {
                Some(seconds) => fixed(seconds.trim(), 3),
                None => fixed(&lower, 0),
            },
        };
        millis
            .and_then(|millis| u16::try_from(millis).ok())
            .ok_or_else(|| format!("{label}: a time, as 80ms or 1.2s"))
    };
    match line {
        CellLine::Kind => {
            let kinds = CellKind::ALL.map(|kind| (kind.name(), kind));
            settings.kind = one_of(label, text, &kinds)?;
        }
        CellLine::Number => {
            let number = text.parse::<i16>();
            settings.number = number.map_err(|_| format!("{label}: a whole number"))?;
        }
        CellLine::Volts => {
            let volts = text.trim_end_matches(['v', 'V']).trim();
            settings.volts_mv = fixed(volts, 3)
                .and_then(|volts| i16::try_from(volts).ok())
                .ok_or_else(|| format!("{label}: volts, as -2.5"))?;
        }
        CellLine::Shape => {
            let shapes = LfoShape::ALL.map(|shape| (shape.name(), shape));
            settings.shape = one_of(label, text, &shapes)?;
        }
        CellLine::Span => {
            settings.bipolar = one_of(label, text, &SPANS)?;
        }
        CellLine::Sync => {
            settings.synced = one_of(label, text, &SYNCS)?;
        }
        // A rate in hertz is the cell's own, a ratio the clock's: the text
        // says which.
        CellLine::Rate => {
            let lower = text.to_ascii_lowercase();
            let ratio = lower.strip_prefix("clk").unwrap_or(&lower);
            if let Some(ratio) = Ratio::ALL
                .into_iter()
                .find(|known| known.to_string() == ratio)
            {
                settings.ratio = ratio;
                settings.synced = true;
            } else {
                settings.rate_mhz = fixed(lower.trim_end_matches("hz").trim(), 3)
                    .and_then(|rate| u32::try_from(rate).ok())
                    .ok_or_else(|| {
                        let ratios = Ratio::ALL.map(|ratio| ratio.to_string()).join(" ");
                        format!("{label}: hertz, as 2.5, or a ratio of the clock, {ratios}")
                    })?;
                settings.synced = false;
            }
        }
        CellLine::Attack => settings.attack_ms = time()?,
        CellLine::Hold => settings.hold_ms = time()?,
        CellLine::Decay => settings.decay_ms = time()?,
        CellLine::Release => settings.release_ms = time()?,
        CellLine::Sustain => {
            settings.sustain = text
                .trim_end_matches('%')
                .trim()
                .parse()
                .map_err(|_| format!("{label}: percent"))?;
        }
        CellLine::Source | CellLine::In | CellLine::Reset => {
            let source = parse_input_source(text, reads_a_trigger(line), ports)
                .map_err(|why| format!("{label}: {why}"))?;
            settings.plug(line, source);
        }
        // A mode is read once the kind it is one of is known.
        CellLine::Mode | CellLine::Ratio => {}
    }
    Ok(())
}

/// The value `text` names among `values`, as written, then its case and
/// punctuation ignored (`sh` for `S&H`, which a shell would split).
fn one_of<T: Copy>(label: &str, text: &str, values: &[(&str, T)]) -> Result<T, String> {
    let named = |matches: &dyn Fn(&str) -> bool| {
        values
            .iter()
            .find(|(name, _)| matches(name))
            .map(|&(_, value)| value)
    };
    named(&|name| name.eq_ignore_ascii_case(text))
        .or_else(|| named(&|name| folded(name) == folded(text)))
        .ok_or_else(|| {
            let every: Vec<_> = values.iter().map(|&(name, _)| name).collect();
            format!("{label}: one of {}", every.join(", "))
        })
}

/// `value` thousandths as a decimal number without its last zeros: `1.25`.
fn thousandths(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let (whole, part) = (value.unsigned_abs() / 1_000, value.unsigned_abs() % 1_000);
    let text = format!("{sign}{whole}.{part:03}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::{
        Takes, cell_fields, cell_line, cell_named, clock_fields, clock_line, set_cell_fields,
        set_clock_fields,
    };
    use crate::apps::PortNames;
    use crate::client::{CellEntry, ClockEntry};
    use oc_core::shared::cell::{CellId, CellKind, CellLine, CellSettings, LfoShape, Taking};
    use oc_core::shared::clock::{ClockSettings, PulsesPerBeat, Ratio};
    use oc_protocol::InputSource;

    fn ports() -> PortNames {
        PortNames::default()
    }

    /// Every setting away from its default, none on a value the page rounds.
    fn odd(kind: CellKind) -> CellSettings {
        CellSettings {
            kind,
            number: -123,
            volts_mv: -1_234,
            shape: LfoShape::Random,
            synced: false,
            rate_mhz: 1_234,
            ratio: Ratio::every(3).unwrap(),
            reset: InputSource::ClockReset,
            bipolar: true,
            gated: false,
            input: InputSource::Clock(Ratio::times(6).unwrap()),
            attack_ms: 1_234,
            hold_ms: 7,
            decay_ms: 9_999,
            sustain: 33,
            release_ms: 8_765,
            signal: InputSource::Lane { slot: 2, port: 1 },
            taking: Taking::Track,
        }
    }

    /// What a page shows of `settings`, the rest as a free cell keeps it.
    fn shown(settings: &CellSettings) -> CellSettings {
        let mut shown = CellSettings {
            kind: settings.kind,
            ..CellSettings::DEFAULT
        };
        for line in settings.lines().iter() {
            match line {
                CellLine::Kind | CellLine::Ratio => {}
                CellLine::Number => shown.number = settings.number,
                CellLine::Volts => shown.volts_mv = settings.volts_mv,
                CellLine::Shape => shown.shape = settings.shape,
                CellLine::Span => shown.bipolar = settings.bipolar,
                CellLine::Sync => shown.synced = settings.synced,
                CellLine::Rate if settings.synced => shown.ratio = settings.ratio,
                CellLine::Rate => shown.rate_mhz = settings.rate_mhz,
                CellLine::Reset => shown.reset = settings.reset,
                CellLine::Mode if settings.kind == CellKind::Env => shown.gated = settings.gated,
                CellLine::Mode => shown.taking = settings.taking,
                CellLine::Source => shown.signal = settings.signal,
                CellLine::In => shown.input = settings.input,
                CellLine::Attack => shown.attack_ms = settings.attack_ms,
                CellLine::Hold => shown.hold_ms = settings.hold_ms,
                CellLine::Decay => shown.decay_ms = settings.decay_ms,
                CellLine::Sustain => shown.sustain = settings.sustain,
                CellLine::Release => shown.release_ms = settings.release_ms,
            }
        }
        shown
    }

    #[test]
    fn a_cell_is_named_g1_to_g12_in_any_case() {
        let index = |text| cell_named(text).map(CellId::index);
        assert_eq!(index("g1"), Ok(0));
        assert_eq!(index("G10"), Ok(9));
        assert_eq!(index("g12"), Ok(11));
        for wrong in ["g13", "g0", "g", "12"] {
            let said = cell_named(wrong).unwrap_err();
            assert!(said.ends_with("a cell is G1 to G12"), "{said}");
        }
    }

    #[test]
    fn every_setting_of_a_cell_reads_back_whole() {
        for kind in CellKind::ALL {
            for (gated, synced) in [(false, false), (true, true)] {
                let settings = CellSettings {
                    gated,
                    synced,
                    ..odd(kind)
                };
                let fields = cell_fields(&settings, &ports());
                let pairs = fields.iter().map(|field| (field.name, field.text.as_str()));
                // In any order: a file sorts them by name.
                let mut sorted: Vec<_> = pairs.clone().collect();
                sorted.sort_unstable();
                for given in [pairs.collect(), sorted] {
                    let start = CellSettings::DEFAULT;
                    let read = set_cell_fields(start, given.clone(), &ports()).unwrap();
                    assert_eq!(read, shown(&settings), "{given:?}");
                }
            }
        }
    }

    #[test]
    fn a_cell_takes_what_a_person_types() {
        let set = |fields: &[(&str, &str)]| {
            set_cell_fields(CellSettings::DEFAULT, fields.iter().copied(), &ports())
        };
        let lfo = set(&[("kind", "lfo"), ("rate", "2.5"), ("span", "5v")]).unwrap();
        assert_eq!(
            (lfo.rate_mhz, lfo.synced, lfo.bipolar),
            (2_500, false, true)
        );
        let synced = set(&[("kind", "lfo"), ("rate", "/4")]).unwrap();
        assert_eq!(synced.ratio, Ratio::every(4).unwrap());
        assert!(synced.synced, "a ratio is the clock's");
        let env = set(&[("decay", "1.2s"), ("hold", "80"), ("kind", "Env")]).unwrap();
        assert_eq!((env.decay_ms, env.hold_ms), (1_200, 80));
        // The clock's ratio as an input names it, in any case.
        for rate in ["X6", "clkx6", "CLKX6"] {
            let synced = set(&[("kind", "lfo"), ("rate", rate)]).unwrap();
            assert_eq!(synced.ratio, Ratio::times(6).unwrap(), "{rate}");
            assert!(synced.synced, "{rate}");
        }
        // `S&H` without what a shell would split.
        let held = set(&[("kind", "sh"), ("mode", "track"), ("source", "cv2")]).unwrap();
        assert_eq!((held.kind, held.taking), (CellKind::Sample, Taking::Track));
        assert_eq!(held.signal, InputSource::Jack(1));

        for (fields, why) in [
            (&[("kind", "vco")][..], "KIND: one of NUM, OFF"),
            (&[("tempo", "3")], "a cell has no tempo"),
            (
                &[("kind", "num"), ("rate", "3")],
                "RATE: not a setting of NUM",
            ),
            (
                &[("kind", "env"), ("mode", "track")],
                "MODE: one of TRIG, GATE",
            ),
            (&[("kind", "lfo"), ("rate", "x5")], "RATE: hertz"),
            // Either way round, for a file sorts them by name.
            (
                &[("kind", "lfo"), ("rate", "2.5"), ("sync", "clk")],
                "RATE: 2.5 is hertz",
            ),
            (
                &[("sync", "clk"), ("rate", "2.5"), ("kind", "lfo")],
                "RATE: 2.5 is hertz",
            ),
            (
                &[("kind", "lfo"), ("rate", "x4"), ("sync", "free")],
                "RATE: x4 is a ratio of the clock",
            ),
            (
                &[("kind", "num"), ("mode", "gate")],
                "MODE: not a setting of NUM",
            ),
            (
                &[("mode", "trig"), ("kind", "lfo")],
                "MODE: not a setting of LFO",
            ),
            (
                &[("kind", "env"), ("HOLD", "80"), ("hold", "90")],
                "hold: given twice",
            ),
            (&[("kind", "env"), ("hold", "-1")], "HOLD: a time"),
            (&[("kind", "vca"), ("source", "clk")], "SOURCE: "),
            (&[("kind", "vca"), ("in", "cv1")], "IN: "),
        ] {
            let said = set(fields).unwrap_err();
            assert!(said.contains(why), "{fields:?}: {said}");
        }
    }

    #[test]
    fn the_clock_reads_back_and_says_what_it_takes() {
        let clock = ClockSettings {
            source: InputSource::Jack(0),
            bpm: 97,
            ppb: PulsesPerBeat::new(24).unwrap(),
            run: false,
            reset: InputSource::Lane { slot: 0, port: 1 },
        };
        for (clock, from) in [
            (clock, ClockSettings::DEFAULT),
            (ClockSettings::DEFAULT, clock),
        ] {
            let fields = clock_fields(&clock, &ports());
            let pairs = fields.iter().map(|field| (field.name, field.text.as_str()));
            assert_eq!(set_clock_fields(from, pairs, &ports()).unwrap(), clock);
        }
        assert_eq!(
            clock_fields(&ClockSettings::DEFAULT, &ports())[0].text,
            "INT"
        );
        for (fields, why) in [
            (&[("ppb", "3")][..], "PPB: one of"),
            (&[("bpm", "fast")], "BPM: beats"),
            (&[("swing", "50")], "the clock has no swing"),
            (&[("run", "x")], "RUN: one of"),
            (&[("source", "cv1")], "SOURCE: cv1"),
            (&[("reset", "cv1")], "RESET: cv1"),
            (&[("bpm", "90"), ("BPM", "91")], "BPM: given twice"),
        ] {
            let set = set_clock_fields(clock, fields.iter().copied(), &ports());
            let said = set.unwrap_err();
            assert!(said.contains(why), "{fields:?}: {said}");
        }
    }

    #[test]
    fn the_clock_says_the_tempo_it_goes_at_or_why_it_does_not() {
        let now = |run, bpm, running| {
            let settings = ClockSettings {
                run,
                ..ClockSettings::DEFAULT
            };
            let clock = ClockEntry {
                settings,
                bpm,
                running,
            };
            let line = clock_line(&clock, &ports());
            line.rsplit_once(": ").unwrap().1.to_owned()
        };
        assert_eq!(now(true, Some(97), true), "97 BPM");
        assert_eq!(now(false, Some(97), false), "stopped");
        assert_eq!(now(true, None, false), "waiting for its source");
        assert_eq!(now(true, Some(97), false), "waiting for its source");
    }

    #[test]
    fn a_list_offers_what_the_setting_takes() {
        for kind in CellKind::ALL {
            for synced in [false, true] {
                let settings = CellSettings {
                    synced,
                    ..odd(kind)
                };
                for field in cell_fields(&settings, &ports()) {
                    let Takes::OneOf(values) = &field.takes else {
                        continue;
                    };
                    assert!(values.contains(&field.text), "{kind:?} {}", field.name);
                    for value in values {
                        set_cell_fields(settings, [(field.name, value.as_str())], &ports())
                            .unwrap();
                    }
                }
            }
        }
        for field in clock_fields(&ClockSettings::DEFAULT, &ports()) {
            if let Takes::OneOf(values) = &field.takes {
                assert!(values.contains(&field.text), "{}", field.name);
            }
        }
    }

    #[test]
    fn a_cell_says_what_it_gives() {
        let line = |settings, value| {
            let cell = CellEntry {
                index: 2,
                settings,
                value,
            };
            cell_line(&cell, &ports())
        };
        assert_eq!(line(CellSettings::DEFAULT, 0), "G3 KIND=OFF");
        assert_eq!(
            line(odd(CellKind::Number), -123),
            "G3 KIND=NUM VALUE=-123: -123"
        );
        let vca = CellSettings {
            signal: InputSource::Jack(0),
            input: InputSource::Cell(CellId::ALL[0]),
            ..odd(CellKind::Vca)
        };
        assert_eq!(line(vca, 2_500), "G3 KIND=VCA SOURCE=CV1 IN=G1: 2.5V");
    }
}
