//! Replayable scenario tests.
//!
//! Each `tests/scenarios/*.scn` file is a committed, hand-editable input
//! sequence. Behavioural expectations are asserted here, and the resulting
//! screen is compared against a golden `*.screen` snapshot so that an
//! unintended change in the rendering is caught.
//!
//! Regenerate the snapshots after an intentional change with:
//!
//! ```sh
//! UPDATE_SCREENS=1 cargo test -p oc-sim --test scenarios
//! ```

use std::path::{Path, PathBuf};

use oc_core::apps::AppId;
use oc_core::apps::diagnostic::DiagnosticApp;
use oc_core::apps::diagnostic::OutputMode;
use oc_core::apps::gfx_demo::GfxDemoApp;
use oc_core::apps::melody::MelodyApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::supersaw::SupersawApp;
use oc_core::apps::tone::ToneApp;
use oc_core::calibration::CV_OUT_MIN_MV;
use oc_core::modulation::Source;
use oc_core::modulation::ops::{Op, OpKind, Ops};
use oc_core::platform::{CvChannel, TriggerChannel};
use oc_core::shared::cell::{CellId, CellKind};
use oc_core::testing::adc_reading;
use oc_sim::braille;
use oc_sim::scenario::Scenario;
use oc_sim::simulator::Simulator;

/// Directory holding the scenario files and their snapshots.
fn scenario_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("scenarios")
}

/// Loads and replays a scenario, returning the simulator afterwards.
fn replay(name: &str) -> Simulator {
    let path = scenario_dir().join(format!("{name}.scn"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let scenario: Scenario = text
        .parse()
        .unwrap_or_else(|error| panic!("cannot parse {}: {error:#}", path.display()));

    let mut simulator = Simulator::new();
    // These fixtures predate the boot splash screen and exercise the
    // applet's steady-state behaviour directly, so start past it. They were
    // recorded from the diagnostic applet in the first slot, as the module
    // started before it started empty (journal/D-060, revision of
    // 2026-12-06): it is put there first.
    simulator.skip_splash();
    simulator.select_app(AppId::Diagnostic);
    simulator.replay(&scenario);
    assert_eq!(
        simulator.tick_count(),
        scenario.ticks,
        "{name} must run its declared number of ticks"
    );
    simulator
}

/// Compares the module's screen against the golden snapshot for `name`.
fn assert_screen_matches(simulator: &mut Simulator, name: &str) {
    let path = scenario_dir().join(format!("{name}.screen"));
    // Snapshots are braille whatever the `octant` feature says, so the suite
    // passes under `cargo test --all-features` too (journal/D-013).
    let rendered = format!(
        "{}\n",
        braille::render_with(simulator.frame(), braille::Glyphs::Braille).join("\n")
    );

    if std::env::var_os("UPDATE_SCREENS").is_some() {
        std::fs::write(&path, &rendered)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        return;
    }

    let expected = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "cannot read {}: {error}\n\
             run `UPDATE_SCREENS=1 cargo test -p oc-sim --test scenarios` to create it",
            path.display()
        )
    });

    assert_eq!(
        rendered, expected,
        "the screen for {name} changed; if that is intentional, regenerate the \
         snapshot with UPDATE_SCREENS=1"
    );
}

#[test]
fn cv_inputs_reach_their_matching_outputs() {
    let mut simulator = replay("cv_passthrough");

    let levels = simulator.cv_out();
    // Channel one is selected, so it emits the offset, which is still 0 V.
    assert_eq!(levels[0], 0);
    assert_eq!(levels[1], -2_500);
    // The output range reaches +6 V, so +5 V passes through untouched, while
    // -5 V is below the -3 V floor and clamps.
    assert_eq!(levels[2], 5_000);
    assert_eq!(levels[3], CV_OUT_MIN_MV, "-5 V clamps to the output floor");

    assert_screen_matches(&mut simulator, "cv_passthrough");
}

#[test]
fn a_steady_input_is_not_mistaken_for_a_signal() {
    let simulator = replay("cv_passthrough");
    for channel in CvChannel::ALL {
        assert!(
            !simulator.app::<DiagnosticApp>().is_signal_active(channel),
            "a constant level must not read as an active signal on {channel:?}"
        );
    }
}

#[test]
fn gates_and_one_millisecond_triggers_are_all_counted() {
    let mut simulator = replay("trigger_burst");

    assert_eq!(
        simulator
            .app::<DiagnosticApp>()
            .trigger_count(TriggerChannel::One),
        4,
        "four clean gates, four edges"
    );
    assert_eq!(
        simulator
            .app::<DiagnosticApp>()
            .trigger_count(TriggerChannel::Two),
        3,
        "three single-tick triggers, three edges"
    );
    assert_eq!(
        simulator
            .app::<DiagnosticApp>()
            .trigger_count(TriggerChannel::Three),
        0
    );
    assert!(
        simulator
            .app::<DiagnosticApp>()
            .trigger_state(TriggerChannel::Two)
    );

    assert_screen_matches(&mut simulator, "trigger_burst");
}

#[test]
fn the_encoders_select_a_channel_and_dial_an_offset() {
    let mut simulator = replay("encoder_offset");

    assert_eq!(
        simulator.app::<DiagnosticApp>().selected(),
        2,
        "left encoder moved two steps"
    );
    assert_eq!(
        simulator.app::<DiagnosticApp>().offset(),
        1_500,
        "fifteen detents of 100 mV each"
    );

    let levels = simulator.cv_out();
    assert_eq!(levels[2], 1_500, "the selected channel carries the offset");
    assert_eq!(levels[0], 0, "the others mirror their unpatched inputs");

    assert_screen_matches(&mut simulator, "encoder_offset");
}

#[test]
fn a_left_tap_walks_through_the_output_modes() {
    let mut simulator = replay("mode_cycle");

    assert_eq!(
        simulator.app::<DiagnosticApp>().mode(),
        OutputMode::Zero,
        "two taps from OFFS land on ZERO"
    );
    assert_eq!(
        simulator.cv_out(),
        [0; 4],
        "ZERO mode overrides the patched input"
    );

    assert_screen_matches(&mut simulator, "mode_cycle");
}

#[test]
fn the_app_menu_switches_to_the_scope() {
    let mut simulator = replay("app_menu");

    assert!(
        !simulator.menu_is_open(),
        "launching an app closes the menu"
    );
    // SCOPE took DIAGNOSTIC's place (journal/D-046): that up and down fire
    // nothing on the way into the menu is `tests/menu.rs`'s to check.
    assert_eq!(simulator.current_app(), AppId::Scope);
    assert_eq!(
        simulator.cv_out(),
        [adc_reading(1_500); 4],
        "the scope buffers CV1 to every output, which no output mode can do"
    );

    assert_screen_matches(&mut simulator, "app_menu");
}

#[test]
fn the_app_menu_lists_the_apps_right_of_the_scroll_track() {
    let mut simulator = replay("app_menu_open");

    assert!(simulator.menu_is_open(), "nothing was launched");
    assert_screen_matches(&mut simulator, "app_menu_open");
}

#[test]
fn supersaw_reads_melodys_note_through_its_input() {
    use oc_core::apps::supersaw::Setting;
    use oc_core::modulation::{AssignLine, Source};
    let mut simulator = replay("internal_routing");
    assert_eq!(
        simulator.current_app(),
        AppId::Supersaw,
        "in the second slot"
    );
    let supersaw = simulator.app::<SupersawApp>();
    assert_eq!(supersaw.assigning(), Some(AssignLine::Input));
    assert_eq!(
        supersaw
            .assign(Setting::Note, &simulator.assigned::<SupersawApp>())
            .unwrap()
            .input,
        Some(Source::Lane { slot: 0, port: 0 }),
        "MELODY's NOTE"
    );
    assert_eq!(
        simulator.app::<MelodyApp>().sequence().position(),
        Some(3),
        "four clocks"
    );
    assert_screen_matches(&mut simulator, "internal_routing");
}

#[test]
fn supersaw_names_melodys_note_on_its_screen() {
    use oc_core::apps::supersaw::Setting;
    use oc_core::modulation::Source;
    let mut simulator = replay("internal_routing_closed");
    let supersaw = simulator.app::<SupersawApp>();
    assert_eq!(supersaw.assigning(), None, "the submenu closed");
    assert_eq!(
        supersaw
            .assign(Setting::Note, &simulator.assigned::<SupersawApp>())
            .unwrap()
            .input,
        Some(Source::Lane { slot: 0, port: 0 })
    );
    assert_screen_matches(&mut simulator, "internal_routing_closed");
}

#[test]
fn a_port_added_at_half_scale_leaves_the_note_on_the_screen() {
    use oc_core::apps::supersaw::Setting;
    use oc_core::modulation::{Assign, Effect, Source};
    let mut simulator = replay("port_shaped");
    let supersaw = simulator.app::<SupersawApp>();
    assert_eq!(supersaw.assigning(), None, "the submenu closed");
    assert_eq!(
        supersaw
            .assign(Setting::Note, &simulator.assigned::<SupersawApp>())
            .unwrap(),
        Assign {
            input: Some(Source::Lane { slot: 0, port: 0 }),
            effect: Effect::Add,
            ops: Ops::of(&[Op::new(OpKind::Mult, 50)]),
        }
    );
    assert_screen_matches(&mut simulator, "port_shaped");
}

#[test]
fn melody_steps_on_ratchets_thru_through_its_clock() {
    use oc_core::apps::{InputKind, InputSource};
    let mut simulator = replay("internal_clock");
    assert_eq!(simulator.current_app(), AppId::Melody, "in the second slot");
    let clock = simulator
        .apps()
        .inputs_at(1)
        .unwrap()
        .source(InputKind::Trigger, 0);
    assert_eq!(clock, InputSource::lane(0, 0), "CLOCK <- 1:THRU");
    assert_eq!(
        simulator.app::<MelodyApp>().sequence().position(),
        Some(2),
        "three clocks, through RATCHET"
    );
    assert_screen_matches(&mut simulator, "internal_clock");
}

#[test]
fn acidity_strikes_an_accented_note_on_its_filter_page() {
    use oc_core::apps::acidity::{AcidityApp, Setting};
    let mut simulator = replay("acidity");
    assert_eq!(simulator.current_app(), AppId::Acidity);
    let acidity = simulator.app::<AcidityApp>();
    assert_eq!(acidity.selected(), Setting::Cutoff);
    assert_eq!(acidity.value(Setting::Cutoff), 500);
    let note = acidity.note();
    assert!(note.gate && note.accented);
    assert!(
        note.glide,
        "held past 2 ms with LEGATO ON: the next note slides"
    );
    assert_eq!(note.strike, 7, "seven sixteenths");
    assert_screen_matches(&mut simulator, "acidity");
}

#[test]
fn entropic_draws_a_resonant_cluster() {
    use oc_core::apps::entropic::dsp::Mode;
    use oc_core::apps::entropic::{EntropicApp, Setting};
    let mut simulator = replay("entropic");
    assert_eq!(simulator.current_app(), AppId::Entropic);
    let entropic = simulator.app::<EntropicApp>();
    assert_eq!(entropic.selected(), Setting::Resonance);
    assert_eq!(entropic.page(), 1, "NOISE's filter");
    assert_eq!(entropic.value(Setting::Filter), 2, "band-pass");
    assert_eq!(Mode::ALL[2], Mode::BandPass);
    assert_eq!(entropic.value(Setting::Cutoff), 700);
    assert_eq!(entropic.value(Setting::Resonance), 600);
    assert_screen_matches(&mut simulator, "entropic");
}

#[test]
fn mortar_draws_a_kick() {
    use oc_core::apps::mortar::dsp::Model;
    use oc_core::apps::mortar::{MortarApp, Setting};
    let mut simulator = replay("mortar");
    assert_eq!(simulator.current_app(), AppId::Mortar);
    let mortar = simulator.app::<MortarApp>();
    assert_eq!(mortar.model(), Model::Shaped, "909");
    assert_eq!(mortar.selected(), Setting::Decay);
    assert_eq!(mortar.page(), 1);
    assert_eq!(mortar.value(Setting::Decay), 200);
    assert_eq!(mortar.hit().strike, 1);
    assert!(mortar.hit().accented);
    assert!(mortar.picture().complete());
    assert_screen_matches(&mut simulator, "mortar");
}

#[test]
fn entropic_draws_a_flat_pink_noise() {
    use oc_core::apps::entropic::dsp::Program;
    use oc_core::apps::entropic::{EntropicApp, Setting};
    let mut simulator = replay("entropic_colors");
    assert_eq!(simulator.current_app(), AppId::Entropic);
    let entropic = simulator.app::<EntropicApp>();
    assert_eq!(entropic.algo(), Program::Color);
    assert_eq!(entropic.selected(), Setting::Slope);
    assert_eq!(entropic.value(Setting::Slope), -30, "pink");
    let heights = entropic.view().heights();
    let (low, high) = (heights.iter().min(), heights.iter().max());
    assert!(
        high.zip(low).is_some_and(|(high, low)| high - low <= 6),
        "flat within a few pixels: {heights:?}"
    );
    assert_screen_matches(&mut simulator, "entropic_colors");
}

#[test]
fn contour_draws_its_adsr_silhouette_and_playhead() {
    use oc_core::apps::contour::{ContourApp, Model, Phase, Setting};
    let mut simulator = replay("contour");
    assert_eq!(simulator.current_app(), AppId::Contour);
    let contour = simulator.app::<ContourApp>();
    assert_eq!(contour.model(), Model::Adsr);
    assert_eq!(contour.selected(), Setting::Decay);
    assert_eq!(contour.phase(), Phase::Sustain);
    assert_eq!(contour.outputs().env_mv, 3_000, "60 % of 5.0 V");
    assert_screen_matches(&mut simulator, "contour");
}

#[test]
fn contour_draws_its_bounce_model() {
    use oc_core::apps::contour::{ContourApp, Model, Phase, Setting};
    let mut simulator = replay("contour_bounce");
    assert_eq!(simulator.current_app(), AppId::Contour);
    let contour = simulator.app::<ContourApp>();
    assert_eq!(contour.model(), Model::Bounce);
    assert_eq!(contour.selected(), Setting::Count);
    assert_eq!(contour.value(Setting::Count), 6);
    assert_eq!(contour.phase(), Phase::Bounce);
    assert_screen_matches(&mut simulator, "contour_bounce");
}

#[test]
fn melody_plays_its_sixth_step_of_sixteen() {
    let mut simulator = replay("melody");
    assert_eq!(simulator.current_app(), AppId::Melody);
    let melody = simulator.app::<MelodyApp>();
    assert_eq!(melody.sequence().length(), 16);
    assert_eq!(melody.sequence().position(), Some(5));
    assert_screen_matches(&mut simulator, "melody");
}

#[test]
fn melody_edits_a_step_on_the_screen() {
    let mut simulator = replay("melody_edit");
    let melody = simulator.app::<MelodyApp>();
    assert_eq!(melody.editing(), Some(4), "the fifth step");
    assert_eq!(melody.sequence().position(), Some(2), "the clock's own");
    assert_screen_matches(&mut simulator, "melody_edit");
}

#[test]
fn weave_lays_its_steps_out_by_duration() {
    use oc_core::apps::weave::timing::Grid;
    use oc_core::apps::weave::{Setting, WeaveApp};
    let mut simulator = replay("weave_durations");
    let rhythm = simulator.app::<WeaveApp>();
    assert_eq!(rhythm.pattern().length(), 16);
    assert_eq!(rhythm.settings().shape.variation, 100);
    assert_eq!(rhythm.settings().shape.grid, Grid::Eighth);
    assert_eq!(rhythm.selected(), Setting::Grid);
    assert!(rhythm.editing().is_some(), "in the editor");
    let step = rhythm.editing().unwrap();
    assert!(
        rhythm.pattern().fixed()[step].is_some(),
        "a duration of its own"
    );
    assert_screen_matches(&mut simulator, "weave_durations");
}

#[test]
fn weave_draws_its_flow_and_its_groups() {
    use oc_core::apps::weave::{Setting, WeaveApp};
    let mut simulator = replay("weave_flow");
    let rhythm = simulator.app::<WeaveApp>();
    assert_eq!(rhythm.settings().shape.flow, 100);
    assert_eq!(rhythm.selected(), Setting::Flow);
    assert_eq!(rhythm.page(), 1, "the second page");
    assert_screen_matches(&mut simulator, "weave_flow");
}

#[test]
fn notes_marks_its_window_settings() {
    use oc_core::apps::notes::{NotesApp, Setting};
    let mut simulator = replay("notes_window");
    let notes = simulator.app::<NotesApp>();
    let window = notes.settings().window;
    assert_eq!((window.spread, window.center, window.bias), (12, 50, 60));
    assert_eq!(notes.selected(), Setting::Bias);
    assert_screen_matches(&mut simulator, "notes_window");
}

#[test]
fn notes_plays_its_steps_on_a_clock() {
    use oc_core::apps::notes::NotesApp;
    let mut simulator = replay("notes");
    let notes = simulator.app::<NotesApp>();
    assert_eq!(notes.sequence().position(), Some(2), "the third step");
    assert_screen_matches(&mut simulator, "notes");
}

#[test]
fn recorder_plays_back_the_take_it_recorded() {
    use oc_core::apps::recorder::{RecorderApp, Transport};
    let mut simulator = replay("recorder");
    let recorder = simulator.app::<RecorderApp>();
    let take = *recorder.take();
    // A thousand ticks of REC; the simulated clock charges for its reads,
    // so they last a little longer than a second, and the frames follow
    // the time, not the ticks.
    assert!((1_000..1_300).contains(&take.frames), "{take:?}");
    assert_eq!((take.start, take.end), (0, take.frames));
    assert_eq!(recorder.transport(), Transport::Playing);
    assert!(recorder.overview_ready());
    assert_screen_matches(&mut simulator, "recorder");
}

#[test]
fn melody_boxes_one_field_of_a_two_field_row() {
    use oc_core::apps::melody::Setting;
    let mut simulator = replay("melody_chord");
    let melody = simulator.app::<MelodyApp>();
    assert_eq!(melody.selected(), Setting::Invert);
    assert_eq!(melody.settings().inversion, 1, "the lower tone up");
    assert_screen_matches(&mut simulator, "melody_chord");
}

#[test]
fn melody_free_shows_no_root_and_the_cents() {
    use oc_core::apps::melody::scale::Scale;
    let mut simulator = replay("melody_free");
    let melody = simulator.app::<MelodyApp>();
    assert_eq!(melody.settings().scale, Scale::Free);
    assert_eq!(melody.sequence().position(), Some(2), "the third step");
    assert_screen_matches(&mut simulator, "melody_free");
}

#[test]
fn catalyst_plays_four_lanes_from_mother() {
    use oc_core::apps::catalyst::CatalystApp;
    use oc_core::apps::catalyst::bank::Bank;
    use oc_core::apps::catalyst::lanes::Modify;
    let mut simulator = replay("catalyst");
    assert_eq!(simulator.current_app(), AppId::Catalyst);
    let catalyst = simulator.app::<CatalystApp>();
    assert_eq!(catalyst.settings().bank, Bank::Mother);
    assert_eq!(catalyst.settings().modify, Modify::Swap);
    assert_eq!(catalyst.step(), Some(5), "22 clocks: the sixth step");
    assert_screen_matches(&mut simulator, "catalyst");
}

#[test]
fn ratchet_bursts_a_trigger_onto_b() {
    let mut simulator = replay("ratchet");
    assert_eq!(simulator.current_app(), AppId::Ratchet);
    // 250 ms after the trigger: the initial trigger and two repeats sent,
    // 100 ms apart, the burst still running.
    assert_eq!(simulator.app::<RatchetApp>().repeats_sent(), Some(2));
    assert_screen_matches(&mut simulator, "ratchet");
}

#[test]
fn ratchet_marks_where_the_next_trigger_is_due() {
    let mut simulator = replay("ratchet_tempo");
    assert_eq!(simulator.app::<RatchetApp>().bpm(), Some(240));
    assert_screen_matches(&mut simulator, "ratchet_tempo");
}

#[test]
fn ratchet_shows_the_input_submenu() {
    use oc_core::apps::ratchet::Setting;
    use oc_core::modulation::AssignLine;
    use oc_core::platform::CvChannel;
    let mut simulator = replay("ratchet_inputs");
    let ratchet = simulator.app::<RatchetApp>();
    assert_eq!(ratchet.assigning(), Some(AssignLine::Value(0)));
    let assign = RatchetApp::assign(Setting::Count, &simulator.assigned::<RatchetApp>()).unwrap();
    assert_eq!(
        (assign.input, assign.ops),
        (
            Some(CvChannel::Two.into()),
            Ops::of(&[Op::new(OpKind::Mult, 50)])
        )
    );
    assert_screen_matches(&mut simulator, "ratchet_inputs");
}

#[test]
fn a_long_up_opens_the_routing_page_where_sub_goes_off() {
    let mut simulator = replay("routing");
    assert!(simulator.routing_is_open());
    assert_eq!(simulator.current_app(), AppId::Supersaw);
    assert!(
        simulator
            .app::<SupersawApp>()
            .params(&simulator.assigned::<SupersawApp>())
            .as_supersaw()
            .unwrap()
            .parts[2]
            .is_none(),
        "SUB routed nowhere: not prepared"
    );
    assert_screen_matches(&mut simulator, "routing");
}

#[test]
fn supersaw_plays_its_settings_and_cv2_once_assigned() {
    let mut simulator = replay("supersaw");
    assert_eq!(simulator.current_app(), AppId::Supersaw);
    let supersaw = simulator.app::<SupersawApp>();
    assert_eq!(supersaw.note(), 57, "A3");
    assert_eq!(
        supersaw.frequency(&simulator.assigned::<SupersawApp>()),
        220_000
    );
    assert_eq!(supersaw.detune(), 600);
    assert_eq!(
        supersaw.played_detune(&simulator.assigned::<SupersawApp>()),
        800,
        "CV2 adds 20 % a volt"
    );
    assert_screen_matches(&mut simulator, "supersaw");
}

#[test]
fn supersaw_shows_the_input_submenu() {
    use oc_core::apps::supersaw::Setting;
    use oc_core::modulation::AssignLine;
    use oc_core::platform::CvChannel;
    let mut simulator = replay("supersaw_inputs");
    let supersaw = simulator.app::<SupersawApp>();
    assert_eq!(supersaw.assigning(), Some(AssignLine::Input));
    let assign = supersaw
        .assign(Setting::Detune, &simulator.assigned::<SupersawApp>())
        .unwrap();
    assert_eq!(assign.input, Some(CvChannel::Two.into()));
    assert_eq!(
        supersaw.played_detune(&simulator.assigned::<SupersawApp>()),
        800
    );
    assert_screen_matches(&mut simulator, "supersaw_inputs");
}

#[test]
fn supersaw_shows_level_and_stereo_on_its_second_page() {
    use oc_core::apps::supersaw::Setting;
    let mut simulator = replay("supersaw_page2");
    let supersaw = simulator.app::<SupersawApp>();
    assert_eq!((supersaw.selected(), supersaw.page()), (Setting::Stereo, 1));
    assert!(supersaw.stereo());
    assert_screen_matches(&mut simulator, "supersaw_page2");
}

#[test]
fn tone_plays_its_note_raised_by_the_cv1_it_was_given() {
    use oc_core::apps::tone::Setting;
    use oc_core::platform::CvChannel;
    let simulator = replay("tone");
    assert_eq!(simulator.current_app(), AppId::Tone);
    let tone = simulator.app::<ToneApp>();
    assert_eq!(tone.note(), 72, "C5");
    assert_eq!(tone.amplitude(), 1_500);
    assert_eq!(tone.selected(), Setting::Note);
    assert_eq!(tone.assigning(), None);
    assert_eq!(
        ToneApp::assign(Setting::Note, &simulator.assigned::<ToneApp>()).input,
        Some(CvChannel::One.into())
    );
    // Half an octave above C5 (523.25 Hz): 739.99 Hz, CV1 as the module's
    // converter reads 500 mV.
    assert!(
        tone.frequency(&simulator.assigned::<ToneApp>())
            .abs_diff(739_989)
            < 1_000,
        "{}",
        tone.frequency(&simulator.assigned::<ToneApp>())
    );
    let mut simulator = simulator;
    assert_screen_matches(&mut simulator, "tone");
}

#[test]
fn tone_shows_the_input_submenu_of_its_level() {
    use oc_core::apps::tone::Setting;
    use oc_core::modulation::AssignLine;
    use oc_core::platform::CvChannel;
    let mut simulator = replay("tone_inputs");
    let tone = simulator.app::<ToneApp>();
    assert_eq!(tone.selected(), Setting::Level);
    assert_eq!(tone.assigning(), Some(AssignLine::Input));
    assert_eq!(
        ToneApp::assign(Setting::Level, &simulator.assigned::<ToneApp>()).input,
        Some(CvChannel::Two.into())
    );
    assert!(
        tone.played_amplitude(&simulator.assigned::<ToneApp>())
            .abs_diff(1_600)
            <= 5,
        "{}",
        tone.played_amplitude(&simulator.assigned::<ToneApp>())
    );
    assert_screen_matches(&mut simulator, "tone_inputs");
}

#[test]
fn the_graphics_demo_shows_each_of_its_pages() {
    use oc_core::apps::gfx_demo::Page;
    for (name, page) in [
        ("gfx_fonts", Page::Fonts),
        ("gfx_knobs", Page::Knobs),
        ("gfx_curves", Page::Curves),
        ("gfx_sequencer", Page::Sequencer),
        ("gfx_meters", Page::Meters),
    ] {
        let mut simulator = replay(name);
        assert_eq!(simulator.current_app(), AppId::Gfx, "{name}");
        assert_eq!(simulator.app::<GfxDemoApp>().page(), page, "{name}");
        assert_screen_matches(&mut simulator, name);
    }
}

#[test]
fn every_scenario_replays_identically_twice() {
    for name in [
        "cv_passthrough",
        "trigger_burst",
        "encoder_offset",
        "mode_cycle",
        "app_menu",
        "app_menu_open",
        "gfx_curves",
        "gfx_meters",
    ] {
        let mut first = replay(name);
        let mut second = replay(name);
        assert_eq!(
            first.frame().clone(),
            second.frame().clone(),
            "{name} is not deterministic"
        );
        assert_eq!(
            first.cv_out(),
            second.cv_out(),
            "{name} is not deterministic"
        );
    }
}

#[test]
fn a_long_down_opens_the_global_page() {
    let mut simulator = replay("global_page");
    assert!(simulator.global_is_open());
    assert!(!simulator.system_is_open() && !simulator.menu_is_open());
    assert_screen_matches(&mut simulator, "global_page");
}

#[test]
fn the_last_line_of_the_global_page_opens_the_page_version() {
    let mut simulator = replay("version_page");
    assert!(simulator.version_is_open());
    assert_screen_matches(&mut simulator, "version_page");
}

#[test]
fn an_input_reads_the_clock_at_the_ratio_its_row_turns() {
    use oc_core::apps::{InputKind, InputSource};
    use oc_core::shared::clock::Ratio;
    let mut simulator = replay("routing_clock");
    assert!(simulator.routing_is_open());
    let clock = simulator
        .apps()
        .inputs_at(0)
        .unwrap()
        .source(InputKind::Trigger, 0);
    assert_eq!(clock, Ratio::times(4).map(InputSource::Clock));
    assert_screen_matches(&mut simulator, "routing_clock");
}

#[test]
fn the_shared_sources_turn_the_clocks_tempo_from_their_list() {
    let mut simulator = replay("clock_cells_page");
    assert!(simulator.clock_cells_is_open());
    assert_eq!(simulator.apps().clock().settings().bpm, 132);
    assert_screen_matches(&mut simulator, "clock_cells_page");
}

#[test]
fn a_cell_is_set_on_its_own_page() {
    use oc_core::apps::InputSource;
    use oc_core::shared::clock::Ratio;

    let mut simulator = replay("shared_cell");
    let host = simulator.apps();
    let cell = *host.cells().settings(CellId::ALL[1]);
    assert_eq!(cell.kind, CellKind::Env);
    assert_eq!(Some(cell.input), Ratio::times(4).map(InputSource::Clock));
    assert_eq!(cell.hold_ms, 80);
    assert_screen_matches(&mut simulator, "shared_cell");
}

#[test]
fn a_cell_lets_a_cv_through_as_an_envelope_opens_it() {
    use oc_core::apps::InputSource;

    let mut simulator = replay("shared_vca");
    let cells = simulator.apps().cells();
    let [envelope, vca] = [0, 1].map(|index| CellId::ALL[index]);
    assert_eq!(cells.settings(envelope).kind, CellKind::Env);
    let settings = *cells.settings(vca);
    assert_eq!(settings.kind, CellKind::Vca);
    assert_eq!(settings.signal, InputSource::Jack(0));
    assert_eq!(settings.input, InputSource::Cell(envelope));
    assert_eq!(cells.reading(vca).level(), adc_reading(3_000));
    assert_screen_matches(&mut simulator, "shared_vca");
}

#[test]
fn a_cell_is_made_from_the_submenu_that_will_read_it() {
    let mut simulator = replay("cell_from_submenu");
    assert!(!simulator.clock_cells_is_open());
    let cell = CellId::ALL[0];
    let host = simulator.apps();
    assert_eq!(host.cells().settings(cell).kind, CellKind::Lfo);
    assert_eq!(host.cells().settings(cell).rate_mhz, 3_000);
    let detune = host.assign(0, 1).and_then(|assign| assign.input);
    assert_eq!(detune, Some(Source::Cell(cell)));
    assert_screen_matches(&mut simulator, "cell_from_submenu");
}

#[test]
fn the_twelfth_cell_is_set_from_its_page_and_read_by_a_submenu() {
    let mut simulator = replay("twelfth_cell");
    assert!(!simulator.clock_cells_is_open());
    let cell = CellId::ALL[CellId::ALL.len() - 1];
    assert_eq!(cell.name(), "G12");
    let host = simulator.apps();
    assert_eq!(host.cells().settings(cell).kind, CellKind::Volts);
    let detune = host.assign(0, 1).and_then(|assign| assign.input);
    assert_eq!(detune, Some(Source::Cell(cell)));
    assert_screen_matches(&mut simulator, "twelfth_cell");
}

#[test]
fn an_inputs_page_traces_it_before_and_after_its_operations() {
    let mut simulator = replay("input_page");
    let detune = simulator.apps().assign(0, 1).expect("assignable");
    assert_eq!(detune.input, Some(Source::Cell(CellId::ALL[0])));
    let ops: Vec<(OpKind, i32)> = detune
        .ops
        .iter()
        .map(|op| (op.kind, op.hundredths))
        .collect();
    let asked = [(OpKind::Mult, 50), (OpKind::Add, 100), (OpKind::Max, 250)];
    assert_eq!(ops, asked);
    assert_screen_matches(&mut simulator, "input_page");
}

#[test]
fn the_clocks_page_shows_the_tempo_it_follows() {
    let mut simulator = replay("shared_clock");
    assert!(simulator.clock_cells_is_open());
    assert_eq!(simulator.apps().clock().bpm(), Some(150));
    assert_screen_matches(&mut simulator, "shared_clock");
}

#[test]
fn the_patch_page_saves_into_a_slot_and_offers_its_actions() {
    use oc_core::patch::{PatchName, PatchSlot};

    let mut simulator = replay("patch_page");
    assert!(simulator.patches_is_open(), "a save stays on the page");
    let slot = PatchSlot::ALL[1];
    assert_eq!(
        simulator.patch_directory().name(slot),
        Some(PatchName::default_for(slot)),
        "saved in memory, no file attached"
    );
    assert_eq!(simulator.patch_directory().name(PatchSlot::ALL[0]), None);
    assert_screen_matches(&mut simulator, "patch_page");
}

#[test]
fn the_name_editor_writes_a_letter_and_takes_the_last_off() {
    let mut simulator = replay("patch_rename");
    assert!(simulator.patches_is_open());
    let editor = simulator.patch_editor().expect("the name editor is open");
    assert_eq!(editor.name().as_str(), "QATCH ");
    assert_screen_matches(&mut simulator, "patch_rename");
}

#[test]
fn the_setup_screen_previews_a_rotation_before_any_save() {
    let mut simulator = replay("setup_menu");
    assert!(!simulator.menu_is_open());
    assert!(
        simulator.system_is_open(),
        "SETUP opened the settings screen"
    );
    assert!(
        simulator.settings().display.rotated,
        "the draft is in force"
    );
    // The applet plays on behind the screen (journal/D-026, revision of
    // 2026-12-04): the diagnostic sends CV2 to B.
    let out = simulator.cv_out();
    assert!(
        (1_950..2_050).contains(&out[1]),
        "the applet plays on: {out:?}"
    );
    assert_screen_matches(&mut simulator, "setup_menu");
}

#[test]
fn the_wizard_drives_every_output_to_the_point_being_trimmed() {
    let mut simulator = replay("calibration_wizard");
    assert!(simulator.calibration_is_open());
    let levels = simulator.cv_out();
    assert_eq!(levels[1..], [-3_000; 3], "every output at the -3 V point");
    // Three detents up on A's code: the simulated jack, a factory converter,
    // now reads a few millivolts higher, as a meter would.
    assert!(levels[0] > -3_000 && levels[0] < -2_990, "{levels:?}");
    assert_screen_matches(&mut simulator, "calibration_wizard");
}

#[test]
fn every_scenario_file_has_a_test_and_a_snapshot() {
    let known = [
        "cv_passthrough",
        "trigger_burst",
        "encoder_offset",
        "mode_cycle",
        "app_menu",
        "app_menu_open",
        "setup_menu",
        "calibration_wizard",
        "gfx_fonts",
        "gfx_knobs",
        "gfx_curves",
        "gfx_sequencer",
        "internal_clock",
        "internal_routing",
        "internal_routing_closed",
        "gfx_meters",
        "ratchet",
        "ratchet_inputs",
        "ratchet_tempo",
        "tone",
        "tone_inputs",
        "supersaw",
        "supersaw_inputs",
        "supersaw_page2",
        "acidity",
        "entropic",
        "entropic_colors",
        "mortar",
        "routing",
        "melody",
        "melody_edit",
        "melody_chord",
        "melody_free",
        "global_page",
        "version_page",
        "weave_durations",
        "weave_flow",
        "notes",
        "notes_window",
        "patch_page",
        "patch_rename",
        "port_shaped",
        "routing_clock",
        "shared_cell",
        "shared_vca",
        "cell_from_submenu",
        "twelfth_cell",
        "input_page",
        "shared_clock",
        "clock_cells_page",
        "recorder",
        "contour",
        "contour_bounce",
        "catalyst",
    ];

    let mut found: Vec<String> = std::fs::read_dir(scenario_dir())
        .expect("the scenario directory must exist")
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "scn").then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    found.sort();

    let mut expected: Vec<String> = known.iter().map(|&name| name.to_owned()).collect();
    expected.sort();

    assert_eq!(
        found, expected,
        "a scenario file was added or removed without updating this test"
    );
}
