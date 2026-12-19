//! The module's clock and its cells in the browser
//! (journal/D-new-shared-sources): the page hands each message of a
//! `ListShared` answer to a [`SharedView`], then draws a row for each, with
//! the settings it shows and what each takes, and asks it for the request
//! that sets one. The text both ways is `oc-probe`'s, the command line's.

use oc_core::shared::cell::{CellId, CellKind};
use oc_core::shared::clock::Ratio;
use oc_probe::apps::{PortNames, input_source_text};
use oc_probe::client::{CellEntry, ClockEntry};
use oc_probe::shared::{
    Field, Takes, cell_fields, cell_now, clock_fields, clock_now, set_cell_fields, set_clock_fields,
};
use oc_protocol::{InputSource, Request};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::applets::{Applet, Instances};
use crate::{Message, MessageKind, frame};

/// The module's clock and its cells: a row each, the clock's first.
#[wasm_bindgen]
#[derive(Debug, Clone, Default)]
pub struct SharedView {
    clock: Option<ClockEntry>,
    cells: Vec<CellEntry>,
    /// The instances' port names, by which a setting names one (`1:BURST`).
    ports: PortNames,
    /// The ports that carry a level, as the settings name them.
    lanes: Vec<String>,
}

#[wasm_bindgen]
impl SharedView {
    /// Nothing listed yet; `instances` gives the ports they may read.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(instances: &Instances) -> Self {
        let codes = instances.lane_codes().into_iter();
        Self {
            ports: instances.ports(),
            lanes: codes.map(|code| instances.source_label(code)).collect(),
            ..Self::default()
        }
    }

    /// The request that lists them, answered by the messages
    /// [`Self::absorb`] takes.
    #[must_use]
    pub fn list_request() -> Vec<u8> {
        frame(&Request::ListShared)
    }

    /// Takes one message of the answer, or the one answer to a set; true once
    /// the list is complete.
    pub fn absorb(&mut self, message: &Message) -> bool {
        match &message.applet {
            Some(Applet::Clock(clock)) => self.clock = Some(*clock),
            Some(Applet::Cell(cell)) => {
                match self.cells.iter_mut().find(|held| held.index == cell.index) {
                    Some(held) => *held = *cell,
                    None => self.cells.push(*cell),
                }
            }
            _ => {}
        }
        message.kind == MessageKind::Done
    }

    /// Whether the clock and every cell came, each in its place: the page
    /// names a cell by its rank.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        let ranks = self.cells.iter().map(|cell| usize::from(cell.index));
        self.clock.is_some() && ranks.eq(0..CellId::ALL.len())
    }

    /// How many rows: the clock, then the cells.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn len(&self) -> usize {
        usize::from(self.clock.is_some()) + self.cells.len()
    }

    /// Whether nothing was listed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Row `row`'s name: `CLK`, `G1`.
    #[must_use]
    pub fn name(&self, row: usize) -> String {
        match self.cell(row) {
            Some(cell) => cell_name(cell).to_owned(),
            None => "CLK".to_owned(),
        }
    }

    /// What row `row` gives now: the tempo, a number, a level; empty for a
    /// free cell.
    #[must_use]
    pub fn now(&self, row: usize) -> String {
        match (self.cell(row), &self.clock) {
            (Some(cell), _) => cell_now(cell).unwrap_or_default(),
            (None, Some(clock)) => clock_now(clock),
            (None, None) => String::new(),
        }
    }

    /// The settings row `row` shows, by name, in the order of its page.
    #[must_use]
    pub fn fields(&self, row: usize) -> Vec<String> {
        let fields = self.row_fields(row).into_iter();
        fields.map(|field| field.name.to_owned()).collect()
    }

    /// The value of setting `field` of row `row`, which reads back unchanged.
    #[must_use]
    pub fn field_text(&self, row: usize, field: &str) -> String {
        self.field(row, field)
            .map_or_else(String::new, |field| field.text)
    }

    /// The values setting `field` of row `row` takes when it is a list, empty
    /// when it is typed; the one it has always among them.
    #[must_use]
    pub fn field_choices(&self, row: usize, field: &str) -> Vec<String> {
        let Some(field) = self.field(row, field) else {
            return Vec::new();
        };
        let mut choices = match field.takes {
            Takes::Text => return Vec::new(),
            Takes::OneOf(names) => return names,
            Takes::Level => self.sources(false, false),
            Takes::Trigger { clock } => self.sources(true, clock),
        };
        // The clock's own source is `INT` when it follows none.
        if self.cell(row).is_none() && field.name == "SOURCE" {
            "INT".clone_into(&mut choices[0]);
        }
        // A port whose applet is gone is still the one it names.
        if !choices.contains(&field.text) {
            choices.push(field.text);
        }
        choices
    }

    /// The request that sets `field` of row `row` to what `text` says, its
    /// other settings as this view listed them: one to make of a view just
    /// read, or it puts back what the panel changed meanwhile.
    ///
    /// # Errors
    ///
    /// What the text should have looked like.
    pub fn set_request(&self, row: usize, field: &str, text: &str) -> Result<Vec<u8>, String> {
        if let Some(cell) = self.cell(row) {
            let settings = set_cell_fields(cell.settings, [(field, text)], &self.ports)?;
            return Ok(frame(&Request::SetCell {
                cell: cell.index,
                settings,
            }));
        }
        let clock = self.clock.ok_or("list the clock first")?;
        let settings = set_clock_fields(clock.settings, [(field, text)], &self.ports)?;
        Ok(frame(&Request::SetClock(settings)))
    }

    /// `source` as a list shows it: a cell with what it is, `G1 (NUM 16)`,
    /// anything else as it is named.
    #[must_use]
    pub fn label(&self, source: &str) -> String {
        let named = |cell: &&CellEntry| cell_name(cell) == source;
        let Some(cell) = self.cells.iter().find(named) else {
            return source.to_owned();
        };
        let kind = cell.settings.kind.name();
        match cell_now(cell) {
            None => format!("{source} (free)"),
            Some(now) if holds_a_value(cell.settings.kind) => format!("{source} ({kind} {now})"),
            Some(_) => format!("{source} ({kind})"),
        }
    }
}

impl SharedView {
    /// The cells, as listed.
    pub(crate) fn cells(&self) -> &[CellEntry] {
        &self.cells
    }

    /// The cell of row `row`, `None` for the clock's.
    fn cell(&self, row: usize) -> Option<&CellEntry> {
        self.cells.get(row.checked_sub(1)?)
    }

    /// The settings of row `row`.
    fn row_fields(&self, row: usize) -> Vec<Field> {
        match (self.cell(row), &self.clock) {
            (Some(cell), _) => cell_fields(&cell.settings, &self.ports),
            (None, Some(clock)) if row == 0 => clock_fields(&clock.settings, &self.ports),
            _ => Vec::new(),
        }
    }

    /// Setting `name` of row `row`.
    fn field(&self, row: usize, name: &str) -> Option<Field> {
        let mut fields = self.row_fields(row).into_iter();
        fields.find(|field| field.name == name)
    }

    /// What a setting can read, `OFF` first: the jacks, the clock at each
    /// ratio and its reset if `clock`, the cells, the ports.
    fn sources(&self, trigger: bool, clock: bool) -> Vec<String> {
        let jacks = (0..4).map(InputSource::Jack);
        let cells = CellId::ALL.into_iter().map(InputSource::Global);
        let clocks = Ratio::ALL.into_iter().map(InputSource::Clock);
        let clocks = clocks.chain([InputSource::ClockReset]);
        [InputSource::Off]
            .into_iter()
            .chain(jacks)
            .chain(clocks.filter(|_| clock))
            .chain(cells)
            .map(|source| input_source_text(source, trigger, &self.ports))
            .chain(self.lanes.iter().cloned())
            .collect()
    }
}

/// Whether a cell of `kind` gives what it is set to, and nothing that moves.
const fn holds_a_value(kind: CellKind) -> bool {
    matches!(kind, CellKind::Number | CellKind::Volts)
}

/// The name of `cell`, `G1`.
fn cell_name(cell: &CellEntry) -> &'static str {
    CellId::new(usize::from(cell.index)).map_or("?", CellId::name)
}

#[cfg(test)]
mod tests {
    use oc_core::apps::AppId;
    use oc_core::modulation::{Assign, Effect};
    use oc_core::shared::cell::CellId;

    use super::SharedView;
    use crate::applets::{AppView, Instances};
    use crate::testing::Module;
    use crate::{Message, MessageKind};

    /// What the page lists of `module`.
    fn listed(module: &mut Module) -> SharedView {
        let mut instances = Instances::new();
        for message in module.send(&Instances::list_request()) {
            instances.absorb(&message);
        }
        let mut view = SharedView::new(&instances);
        let messages = module.send(&SharedView::list_request());
        let done = messages.iter().map(|message| view.absorb(message)).last();
        assert_eq!(done, Some(true));
        assert!(view.is_whole());
        view
    }

    /// Sets `field` of `row` as the page does, the answer absorbed.
    fn set(module: &mut Module, view: &mut SharedView, row: usize, field: &str, text: &str) {
        let request = view.set_request(row, field, text).unwrap();
        let answer: Vec<Message> = module.send(&request);
        assert_eq!(answer.len(), 1);
        assert_eq!(
            answer[0].kind(),
            MessageKind::Applet,
            "{}",
            answer[0].text()
        );
        view.absorb(&answer[0]);
    }

    #[test]
    fn the_clock_and_the_cells_show_and_set_as_their_pages_do() {
        let mut module = Module::running(AppId::Ratchet);
        let mut view = listed(&mut module);
        assert_eq!(view.len(), 9);
        assert_eq!((view.name(0), view.name(8)), ("CLK".into(), "G8".into()));
        assert_eq!(view.now(0), "120 BPM");
        assert_eq!(view.fields(0), ["SOURCE", "BPM", "PPB", "RUN", "RESET"]);
        assert_eq!(view.fields(1), ["KIND"], "a free cell has no other");
        assert_eq!(view.field_text(0, "SOURCE"), "INT");

        set(&mut module, &mut view, 0, "BPM", "97");
        set(&mut module, &mut view, 1, "KIND", "NUM");
        set(&mut module, &mut view, 1, "VALUE", "16");
        assert_eq!(view.now(0), "97 BPM");
        assert_eq!((view.now(1).as_str(), view.now(2).as_str()), ("16", ""));
        let labels = ["G1", "G2", "CV1"].map(|name| view.label(name));
        assert_eq!(labels, ["G1 (NUM 16)", "G2 (free)", "CV1"]);

        // Every value a list offers is one the module takes.
        set(&mut module, &mut view, 2, "KIND", "VCA");
        set(&mut module, &mut view, 3, "KIND", "LFO");
        for row in 0..4 {
            for field in view.fields(row) {
                if field == "KIND" {
                    continue;
                }
                let was = view.field_text(row, &field);
                for choice in view.field_choices(row, &field) {
                    set(&mut module, &mut view, row, &field, &choice);
                    assert_eq!(view.field_text(row, &field), choice, "{field}");
                }
                set(&mut module, &mut view, row, &field, &was);
            }
        }
        let triggers = view.field_choices(2, "IN");
        assert_eq!(triggers[..3], ["OFF", "TR1", "TR2"]);
        let offered = |list: &[String], name: &str| list.iter().any(|choice| choice == name);
        assert!(offered(&triggers, "CLKx4") && offered(&triggers, "1:BURST"));
        let levels = view.field_choices(2, "SOURCE");
        assert!(offered(&levels, "CV1") && !offered(&levels, "CLKx4"));
        assert!(view.set_request(1, "VALUE", "many").is_err());
        assert!(view.set_request(1, "HOLD", "80").is_err());
    }

    #[test]
    fn an_input_read_from_a_number_sets_its_parameter_at_first() {
        let mut module = Module::running(AppId::Ratchet);
        let mut view = listed(&mut module);
        set(&mut module, &mut view, 1, "KIND", "NUM");
        let mut app = AppView::of_instance(0, u8::try_from(AppId::Ratchet.index()).unwrap());
        app.take_cells(&view);
        for message in module.send(&app.describe_request()) {
            app.absorb(&message);
        }
        let at = (0..app.param_count())
            .find(|&at| app.param_assignable(at))
            .unwrap();
        for (input, effect) in [("G1", Effect::Set), ("G2", Effect::Add)] {
            module.send(&app.assign_request(at, "input", "--").unwrap());
            module.send(&app.assign_request(at, "input", input).unwrap());
            let cell = CellId::ALL[usize::from(input == "G2")];
            let held: Assign = module.engine.apps().assign(0, at).unwrap();
            assert_eq!(held.input, Some(oc_core::modulation::Source::Global(cell)));
            assert_eq!(held.effect, effect, "{input}");
        }
    }
}
