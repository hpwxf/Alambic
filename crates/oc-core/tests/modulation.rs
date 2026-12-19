//! Modulating a parameter by a CV input (journal/D-035, D-036): the shaped
//! signal and the submenu's panel, apart from any applet.

use oc_core::apps::InputSnapshot;
use oc_core::buttons::ButtonReader;
use oc_core::modulation::editor::AssignEditor;
use oc_core::modulation::{Assign, AssignLine, Effect, Source, WINDOW_MICROS};
use oc_core::platform::{ControlEvents, CvChannel};
use oc_core::shared::cell::CellId;

/// Drives an editor tick by tick, its buttons debounced.
struct Panel {
    editor: AssignEditor,
    assign: Assign,
    reader: ButtonReader,
    open: bool,
}

impl Panel {
    fn new() -> Self {
        Self {
            editor: AssignEditor::new(),
            assign: Assign::NONE,
            reader: ButtonReader::new(),
            open: true,
        }
    }

    /// One tick: buttons `down` (left switch, right switch, `up`, `down`),
    /// the encoders turned, `CV1` at `cv`. Once closed, the editor is left
    /// alone, as an applet drops it.
    fn step(&mut self, down: [bool; 4], turns: [i8; 2], cv: i32) {
        if !self.open {
            return;
        }
        let controls = ControlEvents {
            encoder_delta: turns,
            button_down: down,
        };
        let input = InputSnapshot {
            cv: [cv, 0, 0, 0],
            triggers: [false; 4],
            buttons: self.reader.update(&controls),
            controls,
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        self.open = self.editor.follow(&mut self.assign, &input, false);
        if let Some(reading) = self.assign.raw(&input) {
            self.editor.observe(reading, 1_000);
        }
    }

    fn press(&mut self, index: usize) {
        for held in [true, true, true, true, false, false, false, false] {
            let mut down = [false; 4];
            down[index] = held;
            self.step(down, [0, 0], 0);
        }
    }

    /// Picks `line` with the left encoder, then turns it by `turns`.
    fn turn_line(&mut self, line: AssignLine, turns: i8) {
        while self.editor.line() != line {
            self.step([false; 4], [1, 0], 0);
        }
        self.step([false; 4], [0, turns], 0);
    }
}

#[test]
fn the_signal_is_scaled_shifted_then_bounded() {
    let mut assign = Assign {
        input: Some(Source::Jack(CvChannel::One)),
        scale_percent: 50,
        shift_mv: 500,
        max_mv: 2_000,
        ..Assign::NONE
    };
    assert_eq!(assign.shape(1_000), 1_000);
    assert_eq!(assign.shape(6_000), 2_000, "bounded after the shift");
    assign.scale_percent = -100;
    assert_eq!(assign.shape(1_000), -500, "a negative scale inverts");
    assert_eq!(assign.reading(1_000), Some((-500, Effect::Add)));
    assert_eq!(Assign::NONE.reading(1_000), None);
}

#[test]
fn the_editor_turns_each_field_within_its_bounds() {
    let mut panel = Panel::new();
    assert_eq!(panel.editor.line(), AssignLine::Input);
    panel.turn_line(AssignLine::Input, 9);
    assert_eq!(
        panel.assign.input,
        Some(Source::Global(CellId::ALL[0])),
        "stops at the first free cell"
    );
    panel.turn_line(AssignLine::Input, -1);
    assert_eq!(
        panel.assign.input,
        Some(Source::Jack(CvChannel::Four)),
        "CV4 before it: no instance"
    );
    panel.turn_line(AssignLine::Scale, 100);
    assert_eq!(panel.assign.scale_percent, 200);
    panel.turn_line(AssignLine::Shift, -3);
    assert_eq!(panel.assign.shift_mv, -150);
    panel.turn_line(AssignLine::Max, -120);
    panel.turn_line(AssignLine::Min, 127);
    assert_eq!(panel.assign.min_mv, panel.assign.max_mv, "MIN stops at MAX");
    panel.turn_line(AssignLine::Effect, 1);
    assert_eq!(panel.assign.effect, Effect::Mul);
    // The left encoder wraps round, from the last field to the first.
    panel.step([false; 4], [1, 0], 0);
    assert_eq!(panel.editor.line(), AssignLine::Input);
    assert!(panel.open);
}

#[test]
fn the_left_click_closes_the_editor_and_no_other_switch_does() {
    let mut panel = Panel::new();
    panel.turn_line(AssignLine::Input, 1);
    let before = panel.assign;
    panel.press(1);
    assert!(panel.open, "a right click closes nothing");
    panel.press(3);
    assert!(panel.open, "down is the panel's (journal/D-046)");
    panel.press(0);
    assert!(!panel.open, "a left click closes");
    assert_eq!(panel.assign, before, "and changes nothing");
}

#[test]
fn the_range_seen_forgets_what_is_older_than_two_windows() {
    let mut panel = Panel::new();
    panel.turn_line(AssignLine::Input, 1);
    panel.step([false; 4], [0, 0], 5_000);
    assert_eq!(panel.editor.range(), Some((0, 5_000)));
    let ticks = 2 * WINDOW_MICROS / 1_000 + 1;
    for _ in 0..ticks {
        panel.step([false; 4], [0, 0], 1_000);
    }
    assert_eq!(panel.editor.range(), Some((1_000, 1_000)));
    // A new input starts the range again.
    panel.turn_line(AssignLine::Input, 1);
    assert_eq!(panel.editor.range(), Some((0, 0)));
}

/// An assignment on the first port of slot 1, every field away from its
/// default.
const SHAPED_PORT: Assign = Assign {
    input: Some(Source::Lane { slot: 0, port: 0 }),
    effect: Effect::Mul,
    scale_percent: 50,
    shift_mv: 1_000,
    min_mv: 0,
    max_mv: 2_000,
};

#[test]
fn a_port_is_shaped_as_a_jack_is() {
    let jack = Assign {
        input: Some(Source::Jack(CvChannel::One)),
        ..SHAPED_PORT
    };
    for effect in [Effect::Set, Effect::Add, Effect::Mul] {
        for reading in [-4_250, 0, 1_500, 4_250] {
            let port = Assign {
                effect,
                ..SHAPED_PORT
            };
            let jack = Assign { effect, ..jack };
            assert_eq!(port.reading(reading), jack.reading(reading), "{effect:?}");
            assert_eq!(port.sets(), jack.sets(), "{effect:?}");
        }
    }
    assert_eq!(
        SHAPED_PORT.reading(1_500),
        Some((1_750, Effect::Mul)),
        "half of it, 1 V up"
    );
    assert_eq!(SHAPED_PORT.reading(4_250), Some((2_000, Effect::Mul)));
}

#[test]
fn the_submenu_shapes_a_port() {
    let mut panel = Panel::new();
    panel.assign = SHAPED_PORT;
    panel.turn_line(AssignLine::Scale, 2);
    assert_eq!(panel.assign.scale_percent, 60);
    panel.turn_line(AssignLine::Effect, -1);
    assert_eq!(panel.assign.effect, Effect::Add);
    assert_eq!(panel.assign.input, SHAPED_PORT.input);
}

#[test]
fn plugging_a_port_sets_and_unplugging_it_adds_unless_shaped() {
    let port = Source::lane(0, 3);
    let jack = Some(Source::Jack(CvChannel::Two));
    let set = Assign::NONE.plugged(port);
    assert_eq!((set.input, set.effect), (port, Effect::Set));
    assert_eq!(set.plugged(Source::lane(1, 0)).effect, Effect::Set);
    assert_eq!(
        set.plugged(jack),
        Assign {
            input: jack,
            ..Assign::NONE
        },
        "a jack adds, as it does at start"
    );
    assert_eq!(set.plugged(None), Assign::NONE, "nothing left to keep");
    // Shaped by hand, it stays as it was set, whatever it is plugged into.
    for input in [port, jack, None] {
        assert_eq!(
            SHAPED_PORT.plugged(input),
            Assign {
                input,
                ..SHAPED_PORT
            }
        );
    }
    let added = Assign {
        effect: Effect::Add,
        ..SHAPED_PORT
    };
    assert_eq!(added.plugged(jack).plugged(port).effect, Effect::Add);
}

#[test]
fn a_port_is_named_whole_where_it_sets_and_short_beside_a_value() {
    use oc_core::fmt::TextBuf;

    let written = |effect, name| {
        let mut out = TextBuf::<8>::new();
        Assign {
            effect,
            ..SHAPED_PORT
        }
        .write(&mut out, name);
        out.as_str().to_owned()
    };
    // The panel's value gives its room to the name of what replaces it.
    assert_eq!(written(Effect::Set, Some("NOTE")), "=1:NOTE");
    assert_eq!(
        written(Effect::Set, None),
        "=1:--",
        "a port that is no more"
    );
    // Beside the value there is room for two characters; a digit at the end
    // tells `OUT1` from `OUT2`.
    assert_eq!(written(Effect::Add, Some("NOTE")), "+1:NO");
    assert_eq!(written(Effect::Mul, Some("OUT2")), "*1:O2");
    assert_eq!(written(Effect::Add, Some("A")), "+1:A");
    assert_eq!(written(Effect::Add, None), "+1:--");
}
