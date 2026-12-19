//! Modulating a parameter by a CV input (journal/D-035, D-036): the shaped
//! signal and the panel of the page that edits it, apart from any applet.

use oc_core::apps::{AppHost, AppId, InputSnapshot};
use oc_core::buttons::ButtonReader;
use oc_core::modulation::editor::AssignEditor;
use oc_core::modulation::ops::{Op, OpKind, Ops, Shaping};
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

    /// Clicks the left encoder.
    fn left(&mut self) {
        self.press(0);
    }

    /// Clicks the right encoder.
    fn right(&mut self) {
        self.press(1);
    }

    /// Turns the left encoder by `turns` and gives the line it lands on.
    fn pick(&mut self, turns: i8) -> AssignLine {
        self.step([false; 4], [turns, 0], 0);
        self.editor.line()
    }

    /// Turns the right encoder by `turns`.
    fn turn(&mut self, turns: i8) {
        self.step([false; 4], [0, turns], 0);
    }

    /// Picks `line` with the left encoder, then turns it by `turns`.
    fn turn_line(&mut self, line: AssignLine, turns: i8) {
        while self.editor.line() != line {
            self.pick(1);
        }
        self.turn(turns);
    }

    /// The operations, as the page writes them.
    fn ops(&self) -> Vec<String> {
        self.assign
            .ops
            .iter()
            .map(|op| format!("{} {}", op.kind.label(), op.value(false).as_str()))
            .collect()
    }
}

/// `CV1` through `ops`.
fn through(ops: &[Op]) -> Assign {
    Assign {
        input: Some(Source::Jack(CvChannel::One)),
        ops: Ops::of(ops),
        ..Assign::NONE
    }
}

#[test]
fn the_operations_apply_in_their_order() {
    let (half, up) = (Op::new(OpKind::Mult, 50), Op::new(OpKind::Add, 100));
    assert_eq!(through(&[half, up]).shape(4_000), 3_000, "halved, then 1 V");
    assert_eq!(through(&[up, half]).shape(4_000), 2_500, "1 V, then halved");
    let invert = Op::new(OpKind::Mult, -100);
    let (floor, ceiling) = (Op::new(OpKind::Min, 0), Op::new(OpKind::Max, 200));
    assert_eq!(through(&[floor, invert]).shape(1_500), -1_500);
    assert_eq!(through(&[invert, floor]).shape(1_500), 0);
    assert_eq!(through(&[ceiling, up]).shape(5_000), 3_000);
    // The same one twice.
    let quadruple = [Op::new(OpKind::Mult, 200); 2];
    assert_eq!(through(&quadruple).shape(2_000), 8_000);
    // Whatever they give, the parameter receives a jack's range.
    assert_eq!(through(&quadruple).shape(4_000), 10_000);
    assert_eq!(
        through(&[Op::new(OpKind::Mult, -200); 3]).shape(4_000),
        -10_000
    );
    assert_eq!(through(&[]).shape(1_234), 1_234);
    assert_eq!(
        through(&[half, up]).reading(4_000),
        Some((3_000, Effect::Set))
    );
    assert_eq!(Assign::NONE.reading(1_000), None);
}

#[test]
fn a_free_line_is_offered_until_the_fourth() {
    let mut panel = Panel::new();
    assert_eq!(panel.editor.line(), AssignLine::Input);
    assert_eq!(panel.pick(1), AssignLine::Mode);
    for at in 0..4 {
        // The blank line, ready to be turned, and nothing under it.
        assert_eq!(panel.pick(1), AssignLine::Op(at));
        assert_eq!(panel.assign.ops.get(at.into()), None);
        assert_eq!(panel.pick(1), AssignLine::Input, "round");
        assert_eq!(panel.pick(-1), AssignLine::Op(at));
        panel.turn(1);
        assert_eq!(panel.assign.ops.lines(), usize::from(at + 2).min(4));
    }
    assert_eq!(panel.pick(1), AssignLine::Input, "no fifth");
    assert_eq!(panel.ops(), ["ADD +0.00V"; 4]);
}

#[test]
fn an_operation_is_picked_by_name_and_starts_changing_nothing() {
    let mut panel = Panel::new();
    panel.turn_line(AssignLine::Op(0), 0);
    for written in ["ADD +0.00V", "MULT x1.00", "MIN -10.00V", "MAX +10.00V"] {
        panel.turn(1);
        assert_eq!(panel.ops(), [written]);
        for signal in [-10_000, -1, 0, 4_321, 10_000] {
            assert_eq!(panel.assign.shape(signal), signal, "{written}");
        }
    }
    panel.turn(9);
    assert_eq!(panel.ops(), ["MAX +10.00V"], "stops at the last");
    panel.turn(-9);
    assert_eq!(panel.ops(), [""; 0], "and at none");
}

#[test]
fn the_right_switch_goes_to_the_value_and_the_left_one_back() {
    let mut panel = Panel::new();
    // Nothing to open on a blank line, nor on the mode.
    for line in [AssignLine::Mode, AssignLine::Op(0)] {
        panel.turn_line(line, 0);
        panel.right();
        assert_eq!((panel.editor.line(), panel.open), (line, true));
    }
    panel.turn(2);
    panel.right();
    assert_eq!(panel.editor.line(), AssignLine::Value(0));
    panel.turn(-10);
    assert_eq!(panel.ops(), ["MULT x0.50"]);
    panel.right();
    assert_eq!(panel.editor.line(), AssignLine::Value(0), "no further");
    panel.left();
    assert_eq!(panel.editor.line(), AssignLine::Op(0), "one step back");
    assert!(panel.open);
    // The left encoder leaves the value for the next line.
    panel.right();
    assert_eq!(panel.pick(1), AssignLine::Op(1));
    let before = panel.assign;
    panel.press(3);
    assert!(panel.open, "down is the panel's (journal/D-046)");
    panel.left();
    assert!(!panel.open, "a left click closes");
    assert_eq!(panel.assign, before, "and changes nothing");
}

#[test]
fn each_value_stops_at_its_ends() {
    for (kind, least, most) in [
        (1, "ADD -10.00V", "ADD +10.00V"),
        (2, "MULT x-2.00", "MULT x2.00"),
        (3, "MIN -10.00V", "MIN +10.00V"),
        (4, "MAX -10.00V", "MAX +10.00V"),
    ] {
        let mut panel = Panel::new();
        panel.turn_line(AssignLine::Op(0), kind);
        panel.right();
        for _ in 0..4 {
            panel.turn(-120);
        }
        assert_eq!(panel.ops(), [least]);
        for _ in 0..8 {
            panel.turn(120);
        }
        assert_eq!(panel.ops(), [most]);
        // One set from afar comes back onto a detent.
        panel.assign.ops.set(0, Some(Op::new(OpKind::Add, 33)));
        panel.turn(1);
        assert_eq!(panel.ops(), ["ADD +0.35V"]);
    }
}

#[test]
fn a_value_off_the_detents_takes_the_next_one_either_way() {
    for (from, turns, lands) in [
        (105, -1, "MIN +1.00V"),
        (105, 1, "MIN +1.10V"),
        (-105, -1, "MIN -1.10V"),
        (-105, 1, "MIN -1.00V"),
        (100, -1, "MIN +0.90V"),
        (5, -1, "MIN +0.00V"),
    ] {
        let mut panel = Panel::new();
        panel.assign = through(&[Op::new(OpKind::Min, from)]);
        panel.turn_line(AssignLine::Op(0), 0);
        panel.right();
        panel.turn(turns);
        assert_eq!(panel.ops(), [lands], "{from} by {turns}");
    }
}

#[test]
fn a_line_left_blank_is_closed_up_once_left() {
    let ops = [
        Op::new(OpKind::Add, 100),
        Op::new(OpKind::Mult, 50),
        Op::new(OpKind::Max, 300),
    ];
    for (turns, lands) in [
        // Down, to the operation that was under it, now in its place.
        (1, AssignLine::Op(1)),
        (2, AssignLine::Op(2)),
        (3, AssignLine::Input),
        (-1, AssignLine::Op(0)),
        (-2, AssignLine::Mode),
    ] {
        let mut panel = Panel::new();
        panel.assign = through(&ops);
        panel.turn_line(AssignLine::Op(1), -9);
        assert_eq!(panel.assign.ops.get(1), None, "blank under the cursor");
        assert_eq!(panel.assign.ops.get(2), Some(ops[2]), "the next stays");
        assert_eq!(panel.assign.shape(4_000), 3_000, "passed over at once");
        assert_eq!(panel.pick(turns), lands, "{turns}");
        assert_eq!(panel.assign, through(&[ops[0], ops[2]]));
    }
    // Closing the page leaves it too.
    let mut panel = Panel::new();
    panel.assign = through(&ops);
    panel.turn_line(AssignLine::Op(0), -9);
    panel.left();
    assert!(!panel.open);
    assert_eq!(panel.assign, through(&ops[1..]));
}

#[test]
fn the_cursor_follows_operations_taken_away_from_afar() {
    let mut panel = Panel::new();
    panel.assign = through(&[Op::new(OpKind::Add, 100); 3]);
    panel.turn_line(AssignLine::Op(2), 0);
    panel.right();
    assert_eq!(panel.editor.line(), AssignLine::Value(2));
    panel.assign.ops = Ops::of(&[Op::new(OpKind::Add, 100); 2]);
    panel.turn(0);
    assert_eq!(
        panel.editor.line(),
        AssignLine::Op(2),
        "its line, blank now"
    );
    panel.assign.ops = Ops::NONE;
    panel.turn(0);
    assert_eq!(panel.editor.line(), AssignLine::Input, "its line is gone");
}

#[test]
fn the_source_and_the_mode_stop_at_their_ends() {
    let mut panel = Panel::new();
    panel.turn_line(AssignLine::Input, 9);
    assert_eq!(
        panel.assign.input,
        Some(Source::Global(CellId::ALL[0])),
        "stops at the first free cell"
    );
    panel.turn(-1);
    assert_eq!(
        panel.assign.input,
        Some(Source::Jack(CvChannel::Four)),
        "CV4 before it: no instance"
    );
    let mode = |panel: &Panel| panel.assign.effect.label();
    assert_eq!(mode(&panel), "SET");
    panel.turn_line(AssignLine::Mode, 1);
    assert_eq!(mode(&panel), "ADD");
    panel.turn(9);
    assert_eq!(mode(&panel), "MULT");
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
fn shaped_port() -> Assign {
    Assign {
        input: Some(Source::Lane { slot: 0, port: 0 }),
        effect: Effect::Mul,
        ..through(&[
            Op::new(OpKind::Mult, 50),
            Op::new(OpKind::Add, 100),
            Op::new(OpKind::Max, 200),
        ])
    }
}

#[test]
fn a_port_is_shaped_as_a_jack_is() {
    for effect in [Effect::Set, Effect::Add, Effect::Mul] {
        let port = Assign {
            effect,
            ..shaped_port()
        };
        let jack = Assign {
            input: Some(Source::Jack(CvChannel::One)),
            ..port
        };
        for reading in [-4_250, 0, 1_500, 4_250] {
            assert_eq!(port.reading(reading), jack.reading(reading), "{effect:?}");
            assert_eq!(port.sets(), jack.sets(), "{effect:?}");
        }
    }
    assert_eq!(
        shaped_port().reading(1_500),
        Some((1_750, Effect::Mul)),
        "half of it, 1 V up"
    );
    assert_eq!(shaped_port().reading(4_250), Some((2_000, Effect::Mul)));
}

/// What [`Shaping`] did to `signal` before there were operations.
fn shaped_before(shaping: Shaping, signal: i32) -> i32 {
    let scaled = signal * shaping.scale_percent / 100 + shaping.shift_mv;
    scaled.clamp(shaping.min_mv, shaping.max_mv)
}

#[test]
fn the_shaping_of_before_becomes_the_operations_that_do_the_same() {
    for scale_percent in [-200, -35, 0, 50, 100, 200] {
        for shift_mv in [-10_000, -150, 0, 1_200] {
            for (min_mv, max_mv) in [(-10_000, 10_000), (-2_000, 3_000), (0, 10_000)] {
                let shaping = Shaping {
                    scale_percent,
                    shift_mv,
                    min_mv,
                    max_mv,
                };
                let now = Assign {
                    ops: shaping.ops(),
                    ..through(&[])
                };
                assert_eq!(now.check(), Ok(now));
                for signal in (-10_000..=10_000).step_by(37) {
                    assert_eq!(
                        now.shape(signal),
                        shaped_before(shaping, signal),
                        "{shaping:?} on {signal}"
                    );
                }
            }
        }
    }
    assert_eq!(
        Shaping::NONE.ops(),
        Ops::NONE,
        "nothing for what did nothing"
    );
}

#[test]
fn a_shaping_no_firmware_wrote_is_refused_and_stops_nothing() {
    for wild in [i32::MIN, i32::MAX] {
        let shaping = Shaping {
            scale_percent: wild,
            shift_mv: wild,
            min_mv: wild,
            max_mv: wild,
        };
        let read = Assign {
            ops: shaping.ops(),
            ..through(&[])
        };
        assert!(read.check().is_err(), "{shaping:?}");
    }
}

#[test]
fn every_source_sets_when_it_is_picked() {
    let sources = [
        Source::Jack(CvChannel::Two),
        Source::Lane { slot: 0, port: 3 },
        Source::Global(CellId::ALL[0]),
    ];
    for source in sources {
        let picked = Assign::NONE.plugged(Some(source));
        assert_eq!(
            picked,
            Assign {
                input: Some(source),
                effect: Effect::Set,
                ..Assign::NONE
            }
        );
        // What is set by hand stays, whatever the source is turned to.
        let added = Assign {
            effect: Effect::Add,
            ..picked
        };
        for other in sources {
            assert_eq!(added.plugged(Some(other)).effect, Effect::Add);
            assert_eq!(
                shaped_port().plugged(Some(other)),
                Assign {
                    input: Some(other),
                    ..shaped_port()
                }
            );
        }
    }
    // From the panel too, whatever is walked through.
    let mut panel = Panel::new();
    for _ in 0..5 {
        panel.turn_line(AssignLine::Input, 1);
        assert!(panel.assign.sets(), "{:?}", panel.assign.input);
    }
}

#[test]
fn an_input_taken_away_leaves_nothing_in_the_pool() {
    let mut host = AppHost::new();
    host.select_at(0, AppId::Supersaw);
    let used = |host: &AppHost| host.assigns_used();
    // Added by hand: an effect nothing reads is not kept.
    let note = Assign {
        effect: Effect::Add,
        ..Assign::starting(shaped_port().input)
    };
    host.set_assign(0, 0, note).unwrap();
    assert_eq!(used(&host), 1);
    host.set_assign(0, 0, note.plugged(None)).unwrap();
    assert_eq!((host.assign(0, 0), used(&host)), (Some(Assign::NONE), 0));
    // A shaping set by hand stays, for an input picked again.
    host.set_assign(0, 0, shaped_port().plugged(None)).unwrap();
    assert_eq!(used(&host), 1);
    let again = host.assign(0, 0).unwrap().plugged(shaped_port().input);
    assert_eq!(again, shaped_port());
}

#[test]
fn a_port_is_named_whole_where_it_sets_and_short_beside_a_value() {
    use oc_core::fmt::TextBuf;

    let written = |effect, name| {
        let mut out = TextBuf::<8>::new();
        Assign {
            effect,
            ..shaped_port()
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
