//! What `ENTROPIC`'s control part must do, tick by tick (journal/D-061).

use super::dsp::{COURSE, Mode, Program};
use super::view::BINS;
use super::{
    COLOR, EntropicApp, GRIT, NOISE1, NOISE2, OBSERVABLES, PAGES, PARAM_SPECS, Setting, millihertz,
    sweep, value_text,
};
use crate::apps::param::ParamValue;
use crate::apps::{App, InputSnapshot, TickContext};
use crate::framebuffer::FrameBuffer;
use crate::modulation::slots::slot_of;
use crate::testing::Standalone;

extern crate std;
use std::vec::Vec;

fn turn(left: i8, right: i8) -> InputSnapshot {
    let mut input = InputSnapshot::default();
    input.controls.encoder_delta = [left, right];
    input
}

#[test]
fn it_starts_with_a_cluster_a_ring_the_grit_and_white() {
    let mut app = Standalone::new(EntropicApp::new());
    let sound = app.update(&InputSnapshot::default()).as_entropic().copied();
    let sound = sound.expect("ENTROPIC publishes its noises");
    let programs = sound.lanes.map(|lane| lane.map(|lane| lane.program));
    assert_eq!(
        programs,
        [
            Some(Program::Cluster),
            Some(Program::Ring),
            Some(Program::Grit),
            Some(Program::White)
        ]
    );
    assert_eq!(sound.amplitude, 1_500);
    let colour = sound.lanes[COLOR].unwrap_or_else(|| unreachable!());
    assert_eq!(colour.mode, Mode::Off, "a colour is its spectrum");
}

#[test]
fn the_four_jacks_move_the_first_two_lanes_at_one_volt_per_octave() {
    let mut app = Standalone::new(EntropicApp::new());
    let input = InputSnapshot {
        cv: [1_000, 2_000, -1_000, 500],
        ..InputSnapshot::default()
    };
    let sound = app.update(&input).as_entropic().copied();
    let [first, second, grit, _] = sound.map_or_else(Default::default, |sound| sound.lanes);
    let (first, second) = (
        first.unwrap_or_else(|| unreachable!()),
        second.unwrap_or_else(|| unreachable!()),
    );
    assert_eq!(first.cutoff, 900 + 100, "CV1: an octave up");
    assert_eq!(first.frequency, 400 + 200, "CV2: two octaves up");
    assert_eq!(second.cutoff, 900 - 100, "CV3: an octave down");
    assert_eq!(second.frequency, 600 + 50, "CV4: half an octave up");
    assert_eq!(grit.map(|grit| grit.frequency), Some(700), "no input");
}

#[test]
fn the_left_encoder_walks_the_settings_and_the_pages_follow_the_lanes() {
    let mut app = Standalone::new(EntropicApp::new());
    let mut seen = Vec::new();
    for _ in 0..Setting::ALL.len() + 2 {
        seen.push((app.selected(), app.page(), app.page_lane()));
        app.update(&turn(1, 0));
    }
    assert_eq!(seen[0], (Setting::Program1, 0, NOISE1));
    assert_eq!(seen[3], (Setting::Filter1, 1, NOISE1));
    assert_eq!(seen[6], (Setting::Program2, 2, NOISE2));
    assert_eq!(seen[12], (Setting::Density, 4, GRIT));
    assert_eq!(seen[17], (Setting::Level, 5, COLOR));
    assert_eq!(seen[19], (Setting::Level, 5, COLOR), "stops at the end");
    for (page, &(first, end)) in PAGES.iter().enumerate() {
        assert!(end - first <= 4, "page {page}: four rows at most");
        let lanes: Vec<_> = Setting::ALL[first..end]
            .iter()
            .map(|setting| setting.knob().0)
            .collect();
        assert!(
            lanes.windows(2).all(|pair| pair[0] == pair[1]),
            "one lane a page"
        );
    }
}

#[test]
fn a_name_is_picked_by_the_detents_and_stops_at_its_ends() {
    let mut app = Standalone::new(EntropicApp::new());
    app.update(&turn(0, 3));
    assert_eq!(app.value(Setting::Program1), 3);
    app.update(&turn(0, 100));
    assert_eq!(app.value(Setting::Program1), 9);
    let lane = app.lane(NOISE1, &app.assigned());
    assert_eq!(lane.program, Program::Dust);
    app.update(&turn(0, -100));
    assert_eq!(app.value(Setting::Program1), 0);
}

#[test]
fn a_number_turns_by_its_step_within_its_course() {
    let mut app = Standalone::new(EntropicApp::new());
    app.update(&turn(1, 0));
    assert_eq!(app.selected(), Setting::Frequency1);
    app.update(&turn(0, 2));
    assert_eq!(app.value(Setting::Frequency1), 420);
    for _ in 0..200 {
        app.update(&turn(0, 1));
    }
    assert_eq!(app.value(Setting::Frequency1), i32::from(COURSE));
}

#[test]
fn a_lane_routed_nowhere_is_not_prepared() {
    let mut app = Standalone::new(EntropicApp::new());
    app.set_routed([true, false, true, false]);
    let sound = app.update(&InputSnapshot::default()).as_entropic().copied();
    let lanes = sound.map(|sound| sound.lanes.map(|lane| lane.is_some()));
    assert_eq!(lanes, Some([true, false, true, false]));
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
    assert_eq!(app.lane(NOISE1, &app.assigned()).program, Program::Fm);
    assert!(app.set(0, ParamValue::Choice(10)).is_err());
    assert_eq!(
        app.set(1, ParamValue::Number(250)),
        Ok(ParamValue::Number(250))
    );
    assert!(app.set(1, ParamValue::Number(1_001)).is_err());
    let color = Setting::Color as usize;
    assert_eq!(
        app.set(color, ParamValue::Choice(2)),
        Ok(ParamValue::Choice(2))
    );
    assert_eq!(app.lane(COLOR, &app.assigned()).program, Program::Brown);
    assert_eq!(app.observables().len(), OBSERVABLES.len());
    // 10 Hz · 2^2.5.
    assert_eq!(app.observe(0), Some(ParamValue::Number(56_568)));
}

#[test]
fn the_screen_names_a_setting_without_its_lane() {
    assert_eq!(Setting::Program1.screen_label(), "PROG");
    assert_eq!(Setting::Program2.screen_label(), "PROG");
    assert_eq!(Setting::GritCutoff.screen_label(), "CUTOFF");
    assert_eq!(Setting::Density.screen_label(), "DENSITY");
    assert_eq!(Setting::Level.screen_label(), "LEVEL");
    assert_eq!(
        Setting::Program1.label(),
        "1 PROG",
        "the probe's name keeps it"
    );
}

#[test]
fn a_position_reads_in_hertz() {
    assert_eq!(millihertz(10, 0), 10_000);
    assert_eq!(millihertz(10, 100), 20_000);
    assert_eq!(millihertz(20, 1_000), 20_480_000);
    assert_eq!(value_text(Setting::Frequency1, 400).as_str(), "160HZ");
    assert_eq!(value_text(Setting::Cutoff1, 900).as_str(), "10KHZ");
    assert_eq!(value_text(Setting::Density, 700).as_str(), "1.3KHZ");
    assert_eq!(value_text(Setting::Program2, 3).as_str(), "RING");
    assert_eq!(value_text(Setting::GritFilter, 2).as_str(), "HP");
    assert_eq!(value_text(Setting::Shape1, 500).as_str(), "50%");
    assert_eq!(value_text(Setting::Level, 1_500).as_str(), "1.5 V");
}

#[test]
fn the_picture_follows_the_lane_on_the_page() {
    let mut app = Standalone::new(EntropicApp::new());
    // A cluster in unison is a square: its levels mostly at the two ends.
    assert!(
        app.set(Setting::Shape1 as usize, ParamValue::Number(0))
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
    // The grit's page: mostly at zero.
    for _ in 0..12 {
        app.update(&turn(1, 0));
    }
    assert_eq!(app.page_lane(), GRIT);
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
