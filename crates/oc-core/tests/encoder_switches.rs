//! One role per encoder switch (journal/D-075): the right
//! one enters what the left encoder picked, or does it; the left one leaves
//! to where the page was opened from. Every page of the engine keeps it, and
//! the submenu every applet shares.
//!
//! Each test drives the engine as the backends do: a tick per millisecond,
//! a switch released some ticks after its press.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::contour::ContourApp;
use oc_core::apps::diagnostic::DiagnosticApp;
use oc_core::apps::melody::MelodyApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::{AppId, InputSource};
use oc_core::buttons::LONG_PRESS_TICKS;
use oc_core::framebuffer::{FrameBuffer, ROW_HEIGHT, ROWS, WIDTH_I32};
use oc_core::gfx::controls::LIST_LEFT;
use oc_core::gfx::pictogram::Pictogram;
use oc_core::global::GlobalLine;
use oc_core::menu::MenuEntry;
use oc_core::modulation::{Assign, AssignLine, Source};
use oc_core::patch::{PatchBuffers, PatchName, PatchRequest, PatchSlot, PatchStore, serve};
use oc_core::patches::NameFocus;
use oc_core::platform::Button;
use oc_core::routing::RouteRow;
use oc_core::shared::SharedId;
use oc_core::shared::cell::{CellId, CellKind, CellSettings};
use oc_core::shared::clock::Ratio;
use oc_core::system::Line;
use oc_core::testing::{MockEngine, PatchMemoryFlash, mock_engine, mock_engine_at_boot};
use oc_core::wizard::{AVERAGE_TICKS, SETTLE_TICKS, Step};

/// Ticks a switch stays down, and then up: past the debounce, short of a
/// long press.
const CLICK_TICKS: u32 = 5;

/// Ticks enough for a frame to be drawn.
const FRAME_TICKS: u32 = 40;

/// Presses `button` for `down` ticks, then releases it: the highest level A
/// carried meanwhile.
fn press(engine: &mut MockEngine, button: Button, down: u32) -> i32 {
    let mut highest = i32::MIN;
    for (held, ticks) in [(true, down), (false, CLICK_TICKS)] {
        engine.parts_mut().3.hold(button, held);
        highest = highest.max(run(engine, ticks));
    }
    highest
}

/// Runs `ticks` ticks: the highest level A carried.
fn run(engine: &mut MockEngine, ticks: u32) -> i32 {
    let mut highest = i32::MIN;
    for _ in 0..ticks {
        engine.clock().advance(1_000);
        highest = highest.max(engine.tick().cv_out[0]);
    }
    highest
}

fn right(engine: &mut MockEngine) {
    press(engine, Button::RightEncoder, CLICK_TICKS);
}

fn left(engine: &mut MockEngine) {
    press(engine, Button::LeftEncoder, CLICK_TICKS);
}

fn turn(engine: &mut MockEngine, encoder: usize, detents: i8) {
    engine.parts_mut().3.turn(encoder, detents);
    run(engine, 1);
}

fn running(id: AppId) -> MockEngine {
    let mut engine = mock_engine(0);
    engine.select_app(id);
    run(&mut engine, 1);
    engine
}

/// Opens the menu by its chord.
fn open_menu(engine: &mut MockEngine) {
    for down in [true, false] {
        engine.parts_mut().3.hold(Button::Up, down);
        engine.parts_mut().3.hold(Button::Down, down);
        run(engine, CLICK_TICKS);
    }
    assert!(engine.menu_is_open());
}

/// Opens the routing page by a long `up`.
fn open_routing(engine: &mut MockEngine) {
    press(engine, Button::Up, LONG_PRESS_TICKS + 5);
    assert!(engine.routing_is_open());
}

/// Opens the global page by a long `down`, its line `line` picked.
fn open_global(engine: &mut MockEngine, line: GlobalLine) {
    press(engine, Button::Down, LONG_PRESS_TICKS + 5);
    assert!(engine.global_is_open());
    while engine.global_page().line() != line {
        turn(engine, 0, 1);
    }
}

/// Whether the applet with the focus has the screen.
fn on_the_applet(engine: &MockEngine) -> bool {
    !(engine.menu_is_open()
        || engine.replace_is_open()
        || engine.routing_is_open()
        || engine.global_is_open()
        || engine.version_is_open()
        || engine.notice_is_open()
        || engine.clock_cells_is_open()
        || engine.patches_is_open()
        || engine.system_is_open()
        || engine.calibration_is_open())
}

#[test]
fn the_left_switch_leaves_the_menu_the_routing_page_and_the_global_page() {
    type Open = fn(&mut MockEngine);
    let pages: [(&str, Open); 3] = [
        ("menu", open_menu),
        ("routing", open_routing),
        ("global", |engine| open_global(engine, GlobalLine::Setup)),
    ];
    for (name, open) in pages {
        let mut engine = running(AppId::Ratchet);
        open(&mut engine);
        left(&mut engine);
        assert!(on_the_applet(&engine), "{name}");
        assert_eq!(engine.current_app(), AppId::Ratchet, "{name}");
    }
}

#[test]
fn the_right_switch_opens_each_page_of_the_global_page_and_the_left_one_comes_back() {
    type IsOpen = fn(&MockEngine) -> bool;
    let pages: [(GlobalLine, IsOpen); 5] = [
        (GlobalLine::ClockCells, |engine| {
            engine.clock_cells_is_open()
        }),
        (GlobalLine::Patches, |engine| engine.patches_is_open()),
        (GlobalLine::Setup, |engine| engine.system_is_open()),
        (GlobalLine::Calibrate, |engine| engine.calibration_is_open()),
        (GlobalLine::Version, |engine| engine.version_is_open()),
    ];
    for (line, is_open) in pages {
        let mut engine = running(AppId::Ratchet);
        open_global(&mut engine, line);
        right(&mut engine);
        assert!(is_open(&engine), "{line:?}");
        left(&mut engine);
        assert!(!is_open(&engine) && engine.global_is_open(), "{line:?}");
        assert_eq!(engine.global_page().line(), line, "on the line it left");
        left(&mut engine);
        assert!(on_the_applet(&engine), "{line:?}");
    }
}

#[test]
fn no_page_ends_on_a_line_that_only_leaves() {
    // The left switch leaves: a detent back from the first line is the last
    // thing the page does, not an `EXIT`.
    let open = |line| {
        let mut engine = running(AppId::Ratchet);
        open_global(&mut engine, line);
        right(&mut engine);
        turn(&mut engine, 0, -1);
        right(&mut engine);
        engine
    };
    let mut engine = running(AppId::Ratchet);
    open_global(&mut engine, GlobalLine::ClockCells);
    turn(&mut engine, 0, -1);
    right(&mut engine);
    assert!(engine.version_is_open(), "GLOBAL: VERSION");

    let engine = open(GlobalLine::ClockCells);
    let last = SharedId::Cell(CellId::ALL[CellId::ALL.len() - 1]);
    assert_eq!(engine.clock_cells_page().shown(), Some(last), "G12");

    let mut engine = open(GlobalLine::Patches);
    let last = PatchSlot::ALL[PatchSlot::ALL.len() - 1];
    assert_eq!(
        engine.take_patch_request(),
        Some(PatchRequest::Save(last, PatchName::default_for(last))),
        "the last slot, empty"
    );

    let mut engine = open(GlobalLine::Setup);
    assert!(engine.take_save_request(), "SETUP: SAVE");
}

/// How many lines of `frame` are in inverse video, under the title: their
/// band starts left of their text.
fn picked_lines(frame: &FrameBuffer) -> usize {
    (1..ROWS).filter(|row| is_picked(frame, *row)).count()
}

/// Whether line `row` of `frame` is in inverse video.
fn is_picked(frame: &FrameBuffer, row: i32) -> bool {
    (0..ROW_HEIGHT).all(|y| frame.pixel(LIST_LEFT, row * ROW_HEIGHT + y))
}

#[test]
fn every_line_of_a_list_is_on_screen_when_picked_and_left_by_the_left_switch() {
    type IsOpen = fn(&MockEngine) -> bool;
    let pages: [(Option<GlobalLine>, usize, IsOpen); 4] = [
        (None, GlobalLine::ALL.len(), |engine| {
            engine.global_is_open()
        }),
        (Some(GlobalLine::ClockCells), SharedId::COUNT, |engine| {
            engine.clock_cells_is_open()
        }),
        (Some(GlobalLine::Patches), PatchSlot::ALL.len(), |engine| {
            engine.patches_is_open()
        }),
        (Some(GlobalLine::Setup), Line::ALL.len(), |engine| {
            engine.system_is_open()
        }),
    ];
    for (line, count, is_open) in pages {
        for index in 0..count {
            let mut engine = running(AppId::Ratchet);
            open_global(&mut engine, line.unwrap_or(GlobalLine::ALL[0]));
            if line.is_some() {
                right(&mut engine);
            }
            for _ in 0..index {
                turn(&mut engine, 0, 1);
            }
            run(&mut engine, FRAME_TICKS);
            assert!(is_open(&engine), "{line:?}, line {index}");
            assert_eq!(picked_lines(engine.frame()), 1, "{line:?}, line {index}");
            left(&mut engine);
            assert!(!is_open(&engine), "{line:?}, line {index}");
            assert_eq!(engine.global_is_open(), line.is_some());
        }
    }
}

#[test]
fn a_source_is_entered_from_the_list_and_left_back_to_it() {
    let mut engine = running(AppId::Ratchet);
    open_global(&mut engine, GlobalLine::ClockCells);
    right(&mut engine);
    turn(&mut engine, 0, 2);
    right(&mut engine);
    let shown = engine.clock_cells_page().shown();
    assert!(matches!(shown, Some(SharedId::Cell(_))), "{shown:?}");
    left(&mut engine);
    assert!(engine.clock_cells_is_open());
    assert_eq!(engine.clock_cells_page().shown(), None);
    assert_eq!(engine.clock_cells_page().line(), shown.unwrap());
}

/// `RATCHET` with its `CLOCK` on `input`, its routing page on that row.
fn on_the_clock_row(input: InputSource) -> MockEngine {
    let mut engine = running(AppId::Ratchet);
    engine.apps_mut().set_input(0, 0, input).unwrap();
    open_routing(&mut engine);
    while engine.routing_page().selected(engine.apps()) != RouteRow::Input(0) {
        turn(&mut engine, 0, 1);
    }
    engine
}

/// What the routing page of `engine` has picked.
fn picked(engine: &MockEngine) -> RouteRow {
    engine.routing_page().selected(engine.apps())
}

/// The screen line drawn in inverse video, the only one.
fn band(engine: &mut MockEngine) -> i32 {
    run(engine, FRAME_TICKS);
    let frame = engine.frame();
    assert_eq!(picked_lines(frame), 1);
    (1..ROWS)
        .find(|row| is_picked(frame, *row))
        .expect("a line picked")
}

#[test]
fn the_ratio_of_a_clock_row_is_the_line_under_it() {
    let read = |engine: &MockEngine| {
        let spec = engine.apps().focused().input_ports()[0];
        engine
            .apps()
            .inputs_at(0)
            .unwrap()
            .source(spec.kind, spec.lane)
    };
    let times = |pulses| InputSource::Clock(Ratio::times(pulses).unwrap());

    // RATCHET's two outputs, then its CLOCK.
    let mut engine = on_the_clock_row(times(1));
    assert_eq!(band(&mut engine), 3);
    // A detent on: the next line, its ratio, which the right encoder turns.
    turn(&mut engine, 0, 1);
    assert_eq!(picked(&engine), RouteRow::Ratio(0));
    assert_eq!(band(&mut engine), 4);
    turn(&mut engine, 1, 3);
    assert_eq!(read(&engine), Some(times(4)));
    assert_eq!(picked(&engine), RouteRow::Ratio(0));
    // Then the first line, round; and back up through the same ones.
    turn(&mut engine, 0, 1);
    assert_eq!(picked(&engine), RouteRow::Output(0));
    assert_eq!(band(&mut engine), 1);
    turn(&mut engine, 0, -1);
    assert_eq!(picked(&engine), RouteRow::Ratio(0));
    turn(&mut engine, 0, -1);
    assert_eq!(picked(&engine), RouteRow::Input(0));
    turn(&mut engine, 1, 1);
    assert_eq!(read(&engine), Some(InputSource::ClockReset), "the source");

    // A row that reads anything else has no such line.
    for source in [InputSource::Jack(0), InputSource::ClockReset] {
        let mut engine = on_the_clock_row(source);
        turn(&mut engine, 0, 1);
        assert_eq!(picked(&engine), RouteRow::Output(0));
    }

    // Come back to from the line under it, a row that reads a jack is turned
    // to the clock, then past it, its ratio passed over.
    let mut engine = on_the_clock_row(InputSource::Jack(3));
    turn(&mut engine, 0, 1);
    turn(&mut engine, 0, -1);
    assert_eq!(picked(&engine), RouteRow::Input(0));
    turn(&mut engine, 1, 1);
    assert_eq!(read(&engine), Some(times(1)));
    assert_eq!(picked(&engine), RouteRow::Input(0));
    turn(&mut engine, 1, 1);
    assert_eq!(read(&engine), Some(InputSource::ClockReset));

    // Nor does a ratio left under the encoder outlive the clock it was of: a
    // host gives the row a jack meanwhile.
    let mut engine = on_the_clock_row(times(1));
    turn(&mut engine, 0, 1);
    engine
        .apps_mut()
        .set_input(0, 0, InputSource::Jack(3))
        .unwrap();
    assert_eq!(picked(&engine), RouteRow::Input(0));
    assert_eq!(band(&mut engine), 3);
    turn(&mut engine, 1, 1);
    turn(&mut engine, 1, 1);
    assert_eq!(read(&engine), Some(InputSource::ClockReset));
}

/// Both inputs on the clock: eight lines for `MELODY`, one more than the page
/// shows at once, sixteen for `WEAVE`, whose outputs alone overrun it.
#[test]
fn every_line_of_the_routing_page_comes_on_screen_ratios_included() {
    for (app, outputs) in [(AppId::Melody, 4), (AppId::Weave, 12)] {
        walk_the_routing_page(app, outputs);
    }
}

/// Goes down the routing page of `app`, its two inputs on the clock, line by
/// line, and round.
fn walk_the_routing_page(app: AppId, outputs: usize) {
    let mut engine = running(app);
    for port in [0, 1] {
        engine
            .apps_mut()
            .set_input(0, port, InputSource::Clock(Ratio::ONE))
            .unwrap();
    }
    open_routing(&mut engine);
    let lines: Vec<RouteRow> = (0..outputs)
        .map(RouteRow::Output)
        .chain((0..2).flat_map(|port| [RouteRow::Input(port), RouteRow::Ratio(port)]))
        .collect();
    for (index, line) in lines.iter().enumerate() {
        assert_eq!(picked(&engine), *line);
        let shown = i32::try_from(index).unwrap() + 1;
        // The last line of the screen is left to the ratio of the row picked.
        let last = match line {
            RouteRow::Input(_) => ROWS - 2,
            RouteRow::Output(_) | RouteRow::Ratio(_) => ROWS - 1,
        };
        assert_eq!(band(&mut engine), shown.min(last), "{app:?}: {line:?}");
        turn(&mut engine, 0, 1);
    }
    assert_eq!(picked(&engine), lines[0], "round");
    // A quick turn counts the same lines.
    turn(&mut engine, 0, 7);
    assert_eq!(picked(&engine), lines[7]);
}

/// `ENTROPIC`, every name of its ports shorter than `RATIO`.
#[test]
fn the_columns_stay_put_as_an_input_is_turned_onto_the_clock() {
    let outputs = |source| {
        let mut engine = running(AppId::Entropic);
        engine.apps_mut().set_input(0, 0, source).unwrap();
        open_routing(&mut engine);
        let rows = i32::try_from(engine.apps().focused().output_ports().len()).unwrap();
        turn(&mut engine, 0, i8::try_from(rows).unwrap());
        assert_eq!(picked(&engine), RouteRow::Input(0));
        assert_eq!(band(&mut engine), rows + 1);
        // Right of the mark of the slot, the rows of the outputs.
        let frame = engine.frame();
        let line = |y| {
            let dot = |x| if frame.pixel(x, y) { '#' } else { '.' };
            (LIST_LEFT..WIDTH_I32).map(dot).collect::<String>()
        };
        let lines = (ROW_HEIGHT..(rows + 1) * ROW_HEIGHT).map(line);
        lines.collect::<Vec<String>>()
    };
    let on_a_jack = outputs(InputSource::Jack(3));
    assert!(on_a_jack.iter().any(|line| line.contains('#')));
    assert_eq!(on_a_jack, outputs(InputSource::Clock(Ratio::ONE)));
}

/// `WEAVE`, `RESET` on the last line of the screen, under `CLOCK` and its
/// ratio.
#[test]
fn a_ratio_comes_on_screen_with_the_row_turned_onto_the_clock() {
    let mut engine = running(AppId::Weave);
    for (port, source) in [InputSource::Clock(Ratio::ONE), InputSource::Jack(3)]
        .into_iter()
        .enumerate()
    {
        engine.apps_mut().set_input(0, port, source).unwrap();
    }
    open_routing(&mut engine);
    turn(&mut engine, 0, -1);
    assert_eq!(picked(&engine), RouteRow::Input(1));
    assert_eq!(band(&mut engine), ROWS - 1);
    turn(&mut engine, 1, 1);
    assert_eq!(picked(&engine), RouteRow::Input(1));
    assert_eq!(band(&mut engine), ROWS - 2, "room for its ratio");
    turn(&mut engine, 0, 1);
    assert_eq!(picked(&engine), RouteRow::Ratio(1));
    assert_eq!(band(&mut engine), ROWS - 1, "which was there");
}

/// The fourth line of the page `name` of `engine` is the one tied to the
/// line over it, whichever line is picked.
fn assert_fourth_line_tied(engine: &mut MockEngine, name: &str) {
    for _ in 0..ROWS {
        let picked = band(engine);
        let frame = engine.frame();
        let tied = |row: i32| {
            (0..).zip(Pictogram::UNDER.rows()).all(|(y, bits)| {
                (0..Pictogram::WIDTH).all(|x| {
                    let lit = frame.pixel(LIST_LEFT + 2 + x, row * ROW_HEIGHT + y);
                    (lit != (row == picked)) == (bits & (0x80 >> x) != 0)
                })
            })
        };
        let rows: Vec<i32> = (1..ROWS).filter(|&row| tied(row)).collect();
        assert_eq!(rows, [4], "{name}, line {picked} picked");
        turn(engine, 0, 1);
    }
}

/// On both pages the fourth line is the ratio of the third, which reads the
/// clock.
#[test]
fn a_ratio_is_tied_to_the_line_over_it() {
    let clock = InputSource::Clock(Ratio::times(4).unwrap());
    assert_fourth_line_tied(&mut on_the_clock_row(clock), "routing");

    let cell = CellId::ALL[0];
    let envelope = CellSettings {
        kind: CellKind::Env,
        input: clock,
        ..CellSettings::DEFAULT
    };
    let mut engine = on_the_clock_row(InputSource::Jack(0));
    engine.apps_mut().set_cell(cell, envelope).unwrap();
    let read = InputSource::Cell(cell);
    engine.apps_mut().set_input(0, 0, read).unwrap();
    right(&mut engine);
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(cell))
    );
    assert_fourth_line_tied(&mut engine, "cell");
}

#[test]
fn the_right_switch_opens_the_clock_from_a_row_and_from_its_ratio() {
    for (detents, line) in [(0, RouteRow::Input(0)), (1, RouteRow::Ratio(0))] {
        let mut engine = on_the_clock_row(InputSource::Clock(Ratio::ONE));
        turn(&mut engine, 0, detents);
        right(&mut engine);
        assert!(engine.clock_cells_is_open());
        assert_eq!(engine.clock_cells_page().shown(), Some(SharedId::Clock));
        left(&mut engine);
        assert!(engine.routing_is_open());
        assert_eq!(picked(&engine), line);
    }
    // Nothing to enter on a jack.
    let mut engine = on_the_clock_row(InputSource::Jack(0));
    right(&mut engine);
    assert!(engine.routing_is_open());
}

#[test]
fn the_submenu_is_entered_by_the_right_switch_and_left_by_the_left_one() {
    let mut engine = running(AppId::Ratchet);
    let line = |engine: &MockEngine| engine.app::<RatchetApp>().assigning();
    right(&mut engine);
    assert_eq!(line(&engine), Some(AssignLine::Input));
    // A jack has no page to enter, and the submenu stays.
    right(&mut engine);
    assert_eq!(line(&engine), Some(AssignLine::Input));
    left(&mut engine);
    assert_eq!(line(&engine), None);
    assert!(on_the_applet(&engine));
    // Entered again, its last line adds an operation: no line is an action.
    right(&mut engine);
    turn(&mut engine, 0, -1);
    assert_eq!(line(&engine), Some(AssignLine::Op(0)));
    left(&mut engine);
    assert_eq!(line(&engine), None);
}

#[test]
fn every_applet_enters_by_the_right_switch_and_leaves_by_the_left_one() {
    // Every input reads a cell, whose page the right switch opens from the
    // submenu: how deep a click went shows on any applet alike.
    let cell = CellId::ALL[0];
    let lfo = CellSettings {
        kind: CellKind::Lfo,
        ..CellSettings::DEFAULT
    };
    for id in AppId::ALL {
        let mut engine = running(id);
        engine.apps_mut().set_cell(cell, lfo).unwrap();
        let read = Assign::starting(Some(Source::Cell(cell)));
        let count = engine.apps().focused().param_specs().len();
        let inputs = (0..count)
            .filter(|&index| engine.apps_mut().set_assign(0, index, read).is_ok())
            .count();
        let mut found = 0;
        for line in 0..count {
            right(&mut engine);
            assert!(!engine.clock_cells_is_open(), "{id:?} {line}");
            right(&mut engine);
            if engine.clock_cells_is_open() {
                found += 1;
                left(&mut engine);
                right(&mut engine);
                assert!(
                    engine.clock_cells_is_open(),
                    "{id:?} {line}: the submenu again"
                );
                left(&mut engine);
                left(&mut engine);
                right(&mut engine);
                assert!(
                    !engine.clock_cells_is_open(),
                    "{id:?} {line}: it was closed"
                );
                left(&mut engine);
            }
            assert!(on_the_applet(&engine), "{id:?} {line}");
            turn(&mut engine, 0, 1);
        }
        assert_eq!(found > 0, inputs > 0, "{id:?}: {found} of {inputs}");
    }
}

#[test]
fn the_click_that_leaves_reaches_no_applet() {
    // Held a while, as a hand does, short of a long press.
    const HELD: u32 = 300;
    type Open = fn(&mut MockEngine);
    let pages: [(&str, Open); 5] = [
        ("menu", open_menu),
        ("routing", open_routing),
        ("global", |engine| open_global(engine, GlobalLine::Setup)),
        ("version", |engine| {
            open_global(engine, GlobalLine::Version);
            right(engine);
        }),
        ("submenu", right),
    ];
    for (name, open) in pages {
        // A burst by hand.
        let mut engine = running(AppId::Ratchet);
        open(&mut engine);
        press(&mut engine, Button::LeftEncoder, HELD);
        let ratchet = engine.app::<RatchetApp>();
        assert_eq!(ratchet.assigning(), None, "{name}");
        assert_eq!(ratchet.repeats_sent(), None, "{name}: a burst");
        // A gate held by hand.
        let mut engine = running(AppId::Contour);
        // From `MODEL`, which has no submenu, to `ATTACK`.
        turn(&mut engine, 0, 1);
        let rest = run(&mut engine, 1);
        open(&mut engine);
        let highest = press(&mut engine, Button::LeftEncoder, HELD);
        assert_eq!(engine.app::<ContourApp>().assigning(), None, "{name}");
        assert_eq!(highest, rest, "{name}: a gate");
        // The step editor.
        let mut engine = running(AppId::Melody);
        open(&mut engine);
        press(&mut engine, Button::LeftEncoder, HELD);
        assert!(!engine.app::<MelodyApp>().assigning(), "{name}");
        assert_eq!(engine.app::<MelodyApp>().editing(), None, "{name}");
    }
    // And it does reach it once the page is gone.
    let mut engine = running(AppId::Contour);
    let rest = run(&mut engine, 1);
    assert!(press(&mut engine, Button::LeftEncoder, HELD) > rest);
    let mut engine = running(AppId::Diagnostic);
    let mode = engine.app::<DiagnosticApp>().mode();
    left(&mut engine);
    assert_ne!(engine.app::<DiagnosticApp>().mode(), mode);
}

#[test]
fn the_page_replace_is_left_as_cancel_does() {
    let mut engine = running(AppId::Ratchet);
    // Read by its neighbour: a link that a replacement would cut.
    assert!(engine.select_app_at(1, AppId::Ratchet));
    let read = InputSource::Lane { slot: 0, port: 0 };
    engine.apps_mut().set_input(1, 0, read).unwrap();
    assert_eq!(engine.apps().focus(), 0);
    open_menu(&mut engine);
    turn(&mut engine, 1, 1);
    right(&mut engine);
    assert!(engine.replace_is_open());
    // `KEEP`, which the right switch would do.
    turn(&mut engine, 1, -2);
    left(&mut engine);
    assert!(on_the_applet(&engine));
    assert_eq!(engine.current_app(), AppId::Ratchet, "nothing replaced");
}

#[test]
fn a_name_is_written_by_the_right_switch_and_left_by_the_left_one() {
    let mut store = PatchStore::new(PatchMemoryFlash::erased(), Box::<PatchBuffers>::default());
    let mut engine = running(AppId::Ratchet);
    let (slot, name) = (PatchSlot::ALL[0], PatchName::from_text("AB"));
    engine.request_patch(PatchRequest::Save(slot, name));
    serve(&mut engine, Some(&mut store));
    let edit = |engine: &mut MockEngine| {
        open_global(engine, GlobalLine::Patches);
        right(engine);
        // `RENAME`, the last of its actions.
        turn(engine, 1, 5);
        right(engine);
        assert!(engine.patch_page().editor().is_some());
    };
    edit(&mut engine);
    // The letter shown is written, then left with the editor.
    turn(&mut engine, 1, 1);
    right(&mut engine);
    let editor = engine.patch_page().editor().unwrap();
    assert_eq!(editor.name(), PatchName::from_text("BB"));
    assert_eq!(editor.focus(), NameFocus::Letter(1));
    left(&mut engine);
    assert!(engine.patch_page().editor().is_none());
    assert!(engine.patches_is_open(), "back to the slots");
    assert_eq!(
        serve(&mut engine, Some(&mut store)),
        None,
        "nothing renamed"
    );
    left(&mut engine);
    left(&mut engine);
    assert!(on_the_applet(&engine));
    // `DEL`, the last action, then `RENAME`, the first after the letters.
    edit(&mut engine);
    turn(&mut engine, 0, -1);
    right(&mut engine);
    let editor = engine.patch_page().editor().unwrap();
    assert_eq!(editor.name(), PatchName::from_text("A"));
    turn(&mut engine, 0, -2);
    right(&mut engine);
    assert!(engine.patch_page().editor().is_none());
    assert!(serve(&mut engine, Some(&mut store)).is_some(), "renamed");
}

#[test]
fn a_patch_is_acted_on_by_the_right_switch_alone() {
    let mut engine = running(AppId::Ratchet);
    open_global(&mut engine, GlobalLine::Patches);
    right(&mut engine);
    left(&mut engine);
    assert_eq!(engine.take_patch_request(), None, "nothing saved");
    assert!(engine.global_is_open());
    right(&mut engine);
    right(&mut engine);
    assert!(
        matches!(engine.take_patch_request(), Some(PatchRequest::Save(..))),
        "SAVE, all an empty slot offers"
    );
    assert!(engine.patches_is_open());
}

#[test]
fn setup_is_saved_by_the_right_switch_and_left_as_it_was_by_the_left_one() {
    let mut engine = running(AppId::Ratchet);
    let contrast = engine.settings().display.contrast;
    let change = |engine: &mut MockEngine| {
        open_global(engine, GlobalLine::Setup);
        right(engine);
        assert_eq!(engine.system().line(), Line::Contrast);
        turn(engine, 1, -2);
        assert_ne!(engine.settings().display.contrast, contrast);
        while engine.system().line() != Line::Save {
            turn(engine, 0, 1);
        }
    };
    change(&mut engine);
    left(&mut engine);
    assert!(engine.global_is_open());
    assert_eq!(engine.settings().display.contrast, contrast);
    assert!(!engine.take_save_request());
    left(&mut engine);
    change(&mut engine);
    right(&mut engine);
    assert!(on_the_applet(&engine), "a save goes back to the applet");
    assert_ne!(engine.settings().display.contrast, contrast);
    assert!(engine.take_save_request());
}

/// The wizard, opened from the global page.
fn wizard() -> MockEngine {
    let mut engine = running(AppId::Ratchet);
    open_global(&mut engine, GlobalLine::Calibrate);
    right(&mut engine);
    assert!(engine.calibration_is_open());
    engine
}

#[test]
fn the_wizard_asks_before_it_drops_what_was_measured() {
    // Nothing measured: left at once, whatever the step.
    let mut engine = wizard();
    press(&mut engine, Button::Down, CLICK_TICKS);
    assert_eq!(engine.wizard().step(), Step::DacLow(0));
    left(&mut engine);
    assert!(engine.global_is_open());

    let mut engine = wizard();
    let before = *engine.settings();
    press(&mut engine, Button::Down, CLICK_TICKS);
    turn(&mut engine, 1, 3);
    let adjusted = *engine.settings();
    assert_ne!(adjusted, before);
    left(&mut engine);
    assert!(engine.calibration_is_open(), "asked first");
    assert_eq!(*engine.settings(), adjusted, "and nothing lost");
    // Anything else thinks better of it.
    for think in [
        |engine: &mut MockEngine| turn(engine, 1, 1),
        |engine: &mut MockEngine| turn(engine, 0, 1),
        right,
        |engine: &mut MockEngine| {
            press(engine, Button::Down, CLICK_TICKS);
        },
        |engine: &mut MockEngine| {
            press(engine, Button::Up, CLICK_TICKS);
        },
    ] {
        think(&mut engine);
        left(&mut engine);
        assert!(engine.calibration_is_open(), "asked again");
    }
    left(&mut engine);
    assert!(engine.global_is_open());
    assert_eq!(*engine.settings(), before, "what was in force");
    assert!(!engine.take_save_request());

    // A first reading of the gain sets nothing yet, and took a cable.
    let mut engine = wizard();
    while engine.wizard().step() != Step::AdcLow {
        press(&mut engine, Button::Down, CLICK_TICKS);
    }
    run(&mut engine, SETTLE_TICKS + AVERAGE_TICKS);
    right(&mut engine);
    assert_eq!(*engine.settings(), before);
    left(&mut engine);
    assert!(engine.calibration_is_open(), "asked for a reading too");
    left(&mut engine);
    assert!(engine.global_is_open());
}

#[test]
fn a_page_opened_at_power_up_is_left_for_the_applet() {
    let gestures = [&[Button::LeftEncoder][..], &[Button::Up, Button::Down]];
    for (buttons, used) in gestures
        .into_iter()
        .flat_map(|it| [(it, false), (it, true)])
    {
        let mut engine = mock_engine_at_boot(0);
        if used {
            // Reset by its host after a page opened from the global one.
            engine = running(AppId::Ratchet);
            open_global(&mut engine, GlobalLine::Setup);
            right(&mut engine);
            engine.reset();
        }
        for &button in buttons {
            engine.parts_mut().3.hold(button, true);
        }
        while !(engine.calibration_is_open() || engine.system_is_open()) {
            run(&mut engine, 100);
        }
        for &button in buttons {
            engine.parts_mut().3.hold(button, false);
        }
        run(&mut engine, CLICK_TICKS);
        assert!(
            !on_the_applet(&engine),
            "{buttons:?}: the gesture's release"
        );
        left(&mut engine);
        assert!(on_the_applet(&engine), "{buttons:?}, reset: {used}");
    }
}

/// Holds `up` and `down` together, then lets them go: the menu's chord.
fn chord(engine: &mut MockEngine) {
    for down in [true, false] {
        engine.parts_mut().3.hold(Button::Up, down);
        engine.parts_mut().3.hold(Button::Down, down);
        run(engine, CLICK_TICKS);
    }
}

/// Opens the page of the global page's line `line`.
fn through_global(engine: &mut MockEngine, line: GlobalLine) {
    open_global(engine, line);
    right(engine);
}

#[test]
fn no_gesture_but_the_left_switch_closes_a_page() {
    // The buttons open pages from the applet's screen; on a page, the left
    // switch alone leaves it: neither the menu's chord nor a long `up` or
    // `down`, whatever page it is.
    type Open = fn(&mut MockEngine);
    type IsOpen = fn(&MockEngine) -> bool;
    type Gesture = fn(&mut MockEngine);
    type Opened = fn() -> MockEngine;
    let pages: [(&str, Open, IsOpen); 8] = [
        ("menu", open_menu, |engine| engine.menu_is_open()),
        ("routing", open_routing, |engine| engine.routing_is_open()),
        (
            "global",
            |engine| open_global(engine, GlobalLine::Setup),
            |engine| engine.global_is_open(),
        ),
        (
            "shared",
            |engine| through_global(engine, GlobalLine::ClockCells),
            |engine| engine.clock_cells_is_open(),
        ),
        (
            "patches",
            |engine| through_global(engine, GlobalLine::Patches),
            |engine| engine.patches_is_open(),
        ),
        (
            "setup",
            |engine| through_global(engine, GlobalLine::Setup),
            |engine| engine.system_is_open(),
        ),
        (
            "calibrate",
            |engine| through_global(engine, GlobalLine::Calibrate),
            |engine| engine.calibration_is_open(),
        ),
        (
            "version",
            |engine| through_global(engine, GlobalLine::Version),
            |engine| engine.version_is_open(),
        ),
    ];
    let gestures: [(&str, Gesture); 3] = [
        ("chord", chord),
        ("long up", |engine| {
            press(engine, Button::Up, LONG_PRESS_TICKS + 5);
        }),
        ("long down", |engine| {
            press(engine, Button::Down, LONG_PRESS_TICKS + 5);
        }),
    ];
    for (page, open, is_open) in pages {
        for (gesture, make) in gestures {
            let mut engine = running(AppId::Ratchet);
            open(&mut engine);
            assert!(is_open(&engine), "{page}");
            make(&mut engine);
            assert!(is_open(&engine), "{page}: closed by a {gesture}");
        }
    }
    // Two pages that need more than the applet's screen to open: `REPLACE`,
    // for a slot another reads, and the notice of older formats at boot.
    let built: [(&str, Opened, IsOpen); 2] = [
        ("replace", replacing, |engine| engine.replace_is_open()),
        ("notice", noticing, |engine| engine.notice_is_open()),
    ];
    for (page, opened, is_open) in built {
        for (gesture, make) in gestures {
            let mut engine = opened();
            assert!(is_open(&engine), "{page}");
            make(&mut engine);
            assert!(is_open(&engine), "{page}: closed by a {gesture}");
        }
    }
}

/// `RATCHET` in slot 1 read by `MELODY` in slot 2, the menu picking `TONE`
/// for slot 1: the page `REPLACE` asks first.
fn replacing() -> MockEngine {
    let mut engine = running(AppId::Ratchet);
    assert!(engine.select_app_at(1, AppId::Melody));
    let lane = InputSource::Lane { slot: 0, port: 1 };
    engine.apps_mut().set_input(1, 0, lane).unwrap();
    assert!(engine.apps_mut().set_focus(0));
    run(&mut engine, 1);
    open_menu(&mut engine);
    for _ in 0..AppId::ALL.len() {
        if engine.menu_selection() == MenuEntry::App(AppId::Tone) {
            break;
        }
        press(&mut engine, Button::Down, CLICK_TICKS);
    }
    right(&mut engine);
    engine
}

/// A module whose settings are of a format before, past its splash: the
/// notice of older formats.
fn noticing() -> MockEngine {
    let mut engine = mock_engine_at_boot(0);
    engine.set_stored_settings_format(Some(oc_core::settings::FORMAT - 1));
    run(&mut engine, oc_core::splash::DURATION_MICROS / 1_000 + 10);
    engine
}

#[test]
fn the_right_switch_opens_the_cell_read_from_its_line_alone() {
    let mut engine = running(AppId::Ratchet);
    let lfo = CellSettings {
        kind: CellKind::Lfo,
        ..CellSettings::DEFAULT
    };
    let cell = CellId::ALL[0];
    engine.apps_mut().set_cell(cell, lfo).unwrap();
    let read = Assign::starting(Some(Source::Cell(cell)));
    engine.apps_mut().set_assign(0, 0, read).unwrap();
    right(&mut engine);
    let line = |engine: &MockEngine| engine.app::<RatchetApp>().assigning();
    right(&mut engine);
    assert_eq!(
        engine.clock_cells_page().shown(),
        Some(SharedId::Cell(cell))
    );
    left(&mut engine);
    assert_eq!(line(&engine), Some(AssignLine::Input), "back to the input");
    // The other lines have no page: the cell is the input's.
    for field in [AssignLine::Mode, AssignLine::Op(0)] {
        turn(&mut engine, 0, 1);
        right(&mut engine);
        assert_eq!(engine.clock_cells_page().shown(), None, "{field:?}");
        assert_eq!(line(&engine), Some(field));
    }
    assert_eq!(engine.apps().assign(0, 0).unwrap(), read, "nothing changed");
}
