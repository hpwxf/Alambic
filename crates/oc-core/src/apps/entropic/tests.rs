//! What `ENTROPIC`'s control part must do, tick by tick (journal/D-061).

use super::dsp::{COURSE, Mode, Program};
use super::view::BINS;
use super::{
    EntropicApp, OBSERVABLES, PAGE_ROWS, PARAM_SPECS, Setting, millihertz, sweep, value_text,
};
use crate::apps::param::ParamValue;
use crate::apps::{App, InputSnapshot, TickContext};
use crate::framebuffer::FrameBuffer;
use crate::modulation::slots::slot_of;
use crate::modulation::{Assign, Source};
use crate::platform::CvChannel;
use crate::testing::Standalone;

extern crate std;
use std::vec::Vec;

/// `ALGO`'s index of the grit and of the colour.
const GRIT: u8 = 10;
const COLOR: u8 = 11;

fn turn(left: i8, right: i8) -> InputSnapshot {
    let mut input = InputSnapshot::default();
    input.controls.encoder_delta = [left, right];
    input
}

/// The settings the left encoder reaches from the first on, each once: it
/// stops at the last.
fn walked(app: &mut Standalone<EntropicApp>) -> Vec<(Setting, usize)> {
    app.update(&turn(-20, 0));
    let mut seen = Vec::new();
    for _ in 0..Setting::ALL.len() + 2 {
        seen.push((app.selected(), app.page()));
        app.update(&turn(1, 0));
    }
    seen.dedup();
    seen
}

#[test]
fn it_starts_with_a_cluster_unfiltered_on_a() {
    let mut app = Standalone::new(EntropicApp::new());
    let sound = app.update(&InputSnapshot::default()).as_entropic().copied();
    let sound = sound.expect("ENTROPIC publishes its noise");
    let lane = sound.lane.unwrap_or_else(|| unreachable!());
    assert_eq!(lane.program, Program::Cluster);
    assert_eq!(lane.mode, Mode::Off);
    assert_eq!(sound.amplitude, 1_500);
    assert_eq!(app.output_ports().len(), 1, "OUT alone");
}

#[test]
fn cv1_and_cv2_move_the_cutoff_and_the_frequency_at_one_volt_per_octave() {
    let mut app = Standalone::new(EntropicApp::new());
    let input = InputSnapshot {
        cv: [1_000, 2_000, -1_000, 500],
        ..InputSnapshot::default()
    };
    let sound = app.update(&input).as_entropic().copied();
    let lane = sound.and_then(|sound| sound.lane);
    let lane = lane.unwrap_or_else(|| unreachable!());
    assert_eq!(lane.cutoff, 900 + 100, "CV1: an octave up");
    assert_eq!(lane.frequency, 400 + 200, "CV2: two octaves up");
}

#[test]
fn the_first_page_shows_what_the_algorithm_takes() {
    let mut app = Standalone::new(EntropicApp::new());
    assert_eq!(
        app.rows(0),
        [Setting::Algo, Setting::Frequency, Setting::Shape]
    );
    app.update(&turn(0, 10));
    assert_eq!(app.algo(), Program::Grit);
    assert_eq!(app.rows(0), [Setting::Algo, Setting::Density]);
    assert!(!app.param_active(Setting::Frequency as usize));
    assert!(app.param_active(Setting::Density as usize));
    app.update(&turn(0, 1));
    assert_eq!(app.algo(), Program::Color);
    assert_eq!(
        app.rows(0),
        [Setting::Algo, Setting::Slope, Setting::Rate],
        "the colour: its slope and its rate"
    );
    assert!(!app.param_active(Setting::Shape as usize));
    assert!(app.param_active(Setting::Slope as usize));
    assert!(
        app.param_active(Setting::Cutoff as usize),
        "the filter stays"
    );
}

#[test]
fn the_left_encoder_walks_only_the_settings_shown() {
    let mut app = Standalone::new(EntropicApp::new());
    assert_eq!(
        walked(&mut app),
        [
            (Setting::Algo, 0),
            (Setting::Frequency, 0),
            (Setting::Shape, 0),
            (Setting::Filter, 1),
            (Setting::Cutoff, 1),
            (Setting::Resonance, 1),
            (Setting::Level, 1),
        ]
    );
    // The grit: its density alone under ALGO.
    assert!(app.set(0, ParamValue::Choice(GRIT)).is_ok());
    let seen: Vec<_> = walked(&mut app)
        .into_iter()
        .map(|(setting, _)| setting)
        .collect();
    assert_eq!(
        seen[..3],
        [Setting::Algo, Setting::Density, Setting::Filter]
    );
    for page in 0..2 {
        assert!(app.rows(page).len() <= PAGE_ROWS, "page {page}");
    }
    assert_eq!(
        app.rows(0).len(),
        2,
        "a row left empty, the filter not moved up"
    );
}

#[test]
fn a_selection_the_algorithm_hides_starts_again_from_algo() {
    let mut app = Standalone::new(EntropicApp::new());
    app.update(&turn(2, 0));
    assert_eq!(app.selected(), Setting::Shape);
    // The grit, through the probe: SHAPE is no longer shown.
    assert!(app.set(0, ParamValue::Choice(GRIT)).is_ok());
    app.update(&turn(1, 0));
    assert_eq!(app.selected(), Setting::Density, "from ALGO, one along");
}

#[test]
fn a_name_is_picked_by_the_detents_and_stops_at_its_ends() {
    let mut app = Standalone::new(EntropicApp::new());
    app.update(&turn(0, 3));
    assert_eq!(app.algo(), Program::Ring);
    app.update(&turn(0, 100));
    assert_eq!(app.algo(), Program::Color);
    app.update(&turn(0, -100));
    assert_eq!(app.algo(), Program::Cluster);
}

#[test]
fn a_number_turns_by_its_step_within_its_course() {
    let mut app = Standalone::new(EntropicApp::new());
    app.update(&turn(1, 0));
    assert_eq!(app.selected(), Setting::Frequency);
    app.update(&turn(0, 2));
    assert_eq!(app.value(Setting::Frequency), 420);
    for _ in 0..200 {
        app.update(&turn(0, 1));
    }
    assert_eq!(app.value(Setting::Frequency), i32::from(COURSE));
}

#[test]
fn the_filter_starts_off_and_its_modes_follow() {
    let mut app = Standalone::new(EntropicApp::new());
    assert_eq!(app.lane(&app.assigned()).mode, Mode::Off);
    assert!(
        app.set(Setting::Filter as usize, ParamValue::Choice(2))
            .is_ok()
    );
    assert_eq!(app.lane(&app.assigned()).mode, Mode::BandPass);
}

#[test]
fn the_slope_names_its_colours() {
    assert_eq!(value_text(Setting::Slope, -60).as_str(), "BROWN");
    assert_eq!(value_text(Setting::Slope, -30).as_str(), "PINK");
    assert_eq!(value_text(Setting::Slope, 0).as_str(), "WHITE");
    assert_eq!(value_text(Setting::Slope, 30).as_str(), "BLUE");
    assert_eq!(value_text(Setting::Slope, 60).as_str(), "VIOLET");
    assert_eq!(value_text(Setting::Slope, -45).as_str(), "-4.5DB");
    assert_eq!(value_text(Setting::Slope, 5).as_str(), "+0.5DB");
    assert_eq!(value_text(Setting::Rate, 1_000).as_str(), "OFF");
    assert_eq!(value_text(Setting::Rate, 564).as_str(), "997HZ");
}

#[test]
fn the_colour_takes_its_slope_and_its_rate_and_a_volt_moves_three_decibels() {
    let mut app = Standalone::new(EntropicApp::new());
    assert!(app.set(0, ParamValue::Choice(COLOR)).is_ok());
    let lane = app.lane(&app.assigned());
    assert_eq!(
        (lane.shape, lane.frequency),
        (500, COURSE),
        "white, not held"
    );
    // Pink on the panel, a volt up on CV3: white.
    assert!(
        app.set(Setting::Slope as usize, ParamValue::Number(-30))
            .is_ok()
    );
    let on_cv3 = Assign {
        input: Some(Source::Jack(CvChannel::Three)),
        ..Assign::NONE
    };
    assert!(app.set_assign(Setting::Slope as usize, on_cv3).is_ok());
    let input = InputSnapshot {
        cv: [0, 0, 1_000, 0],
        ..InputSnapshot::default()
    };
    let sound = app.update(&input).as_entropic().copied();
    let shape = sound.and_then(|sound| sound.lane).map(|lane| lane.shape);
    assert_eq!(shape, Some(500));
    // Brown at the bottom, violet at the top.
    assert!(
        app.set(Setting::Slope as usize, ParamValue::Number(-60))
            .is_ok()
    );
    assert!(
        app.set_assign(Setting::Slope as usize, Assign::NONE)
            .is_ok()
    );
    assert_eq!(app.lane(&app.assigned()).shape, 0);
}

#[test]
fn a_lane_routed_nowhere_is_not_prepared() {
    let mut app = Standalone::new(EntropicApp::new());
    app.set_routed([false, true, true, true]);
    let sound = app.update(&InputSnapshot::default()).as_entropic().copied();
    assert_eq!(sound.map(|sound| sound.lane.is_some()), Some(false));
}

#[test]
fn every_name_is_unique_and_every_number_takes_an_input_in_order() {
    for (index, spec) in PARAM_SPECS.iter().enumerate() {
        assert!(
            PARAM_SPECS[..index]
                .iter()
                .all(|other| other.name != spec.name),
            "{}",
            spec.name
        );
        let setting = Setting::ALL[index];
        assert_eq!(setting.label(), spec.name);
        assert_eq!(
            setting.input_slot().is_some(),
            spec.assignable,
            "{}",
            spec.name
        );
        assert_eq!(
            setting.input_slot(),
            slot_of(&PARAM_SPECS, index),
            "{}",
            spec.name
        );
        assert_eq!(sweep(setting).is_some(), spec.assignable);
    }
}

#[test]
fn the_parameter_model_reads_and_writes_names_and_numbers() {
    let mut app = Standalone::new(EntropicApp::new());
    assert_eq!(app.get(0), Some(ParamValue::Choice(0)));
    assert_eq!(app.set(0, ParamValue::Choice(5)), Ok(ParamValue::Choice(5)));
    assert_eq!(app.algo(), Program::Fm);
    assert!(app.set(0, ParamValue::Choice(12)).is_err());
    assert_eq!(
        app.set(1, ParamValue::Number(250)),
        Ok(ParamValue::Number(250))
    );
    assert!(app.set(1, ParamValue::Number(1_001)).is_err());
    assert_eq!(app.observables().len(), OBSERVABLES.len());
    // 10 Hz · 2^2.5.
    assert_eq!(app.observe(0), Some(ParamValue::Number(56_568)));
    // The grit: its density, 10 Hz · 2^7.
    assert!(app.set(0, ParamValue::Choice(GRIT)).is_ok());
    assert_eq!(app.observe(0), Some(ParamValue::Number(1_280_000)));
}

#[test]
fn a_position_reads_in_hertz() {
    assert_eq!(millihertz(10, 0), 10_000);
    assert_eq!(millihertz(10, 100), 20_000);
    assert_eq!(millihertz(20, 1_000), 20_480_000);
    assert_eq!(value_text(Setting::Frequency, 400).as_str(), "160HZ");
    assert_eq!(value_text(Setting::Cutoff, 900).as_str(), "10KHZ");
    assert_eq!(value_text(Setting::Density, 700).as_str(), "1.3KHZ");
    assert_eq!(value_text(Setting::Algo, 3).as_str(), "RING");
    assert_eq!(value_text(Setting::Algo, 11).as_str(), "COLOR");
    assert_eq!(value_text(Setting::Filter, 0).as_str(), "OFF");
    assert_eq!(value_text(Setting::Shape, 500).as_str(), "50%");
    assert_eq!(value_text(Setting::Level, 1_500).as_str(), "1.5 V");
}

#[test]
fn the_picture_follows_the_algorithm() {
    let mut app = Standalone::new(EntropicApp::new());
    // A cluster in unison is a square: its levels mostly at the two ends.
    assert!(
        app.set(Setting::Shape as usize, ParamValue::Number(0))
            .is_ok()
    );
    for _ in 0..200 {
        app.update(&InputSnapshot::default());
    }
    let lengths = app.view().lengths();
    let quarter = BINS / 4;
    let outer = lengths[..quarter].iter().chain(&lengths[BINS - quarter..]);
    let inner = &lengths[quarter..BINS - quarter];
    let (outer, inner) = (outer.copied().max(), inner.iter().copied().max());
    assert!(outer > inner.map(|inner| inner * 10), "{lengths:?}");
    // The grit: mostly at zero.
    assert!(app.set(0, ParamValue::Choice(GRIT)).is_ok());
    for _ in 0..200 {
        app.update(&InputSnapshot::default());
    }
    let lengths = app.view().lengths();
    let middle = lengths[BINS / 2 - 1].max(lengths[BINS / 2]);
    assert!(
        middle > lengths[0] && middle > lengths[BINS - 1],
        "{lengths:?}"
    );
    let heights = app.view().heights();
    assert!(heights.iter().any(|&height| height > 1), "{heights:?}");
}

#[test]
fn it_renders_every_page() {
    let mut app = Standalone::new(EntropicApp::new());
    let mut frame = FrameBuffer::new();
    for _ in 0..Setting::ALL.len() {
        app.update(&turn(1, 0));
        app.render(&mut frame, &TickContext::default());
        assert!(frame.as_bytes().iter().any(|&byte| byte != 0));
    }
}
