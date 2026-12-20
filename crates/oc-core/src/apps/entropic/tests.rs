//! What `ENTROPIC`'s control part must do, tick by tick (journal/D-061).

use super::dsp::{COURSE, Mode, Program};
use super::view::BINS;
use super::{
    EntropicApp, OBSERVABLES, PAGE_ROWS, PARAM_SPECS, RANDOM_TOP_MV, Setting, millihertz, sweep,
    value_text,
};
use crate::apps::param::ParamValue;
use crate::apps::{App, InputSnapshot, TickContext};
use crate::framebuffer::FrameBuffer;
use crate::modulation::slots::slot_of;
use crate::modulation::{Assign, Effect, Source};
use crate::platform::CvChannel;
use crate::testing::Standalone;

extern crate std;
use std::vec::Vec;

/// `ALGO`'s index of some algorithms.
const GRIT: u8 = 10;
const COLOR: u8 = 11;
const METAL: u8 = 13;
const VELVET: u8 = 15;
const BYTE: u8 = 16;

fn turn(left: i8, right: i8) -> InputSnapshot {
    let mut input = InputSnapshot::default();
    input.controls.encoder_delta = [left, right];
    input
}

/// A millisecond, `TRIG` (`TR1`) as given.
fn tick(trigger: bool) -> InputSnapshot {
    InputSnapshot {
        triggers: [trigger, false, false, false],
        elapsed_micros: 1_000,
        ..InputSnapshot::default()
    }
}

/// The settings the left encoder reaches from the first on, each once: it
/// stops at the last.
fn walked(app: &mut Standalone<EntropicApp>) -> Vec<(Setting, usize)> {
    app.update(&turn(-40, 0));
    let mut seen = Vec::new();
    for _ in 0..Setting::ALL.len() + 2 {
        seen.push((app.selected(), app.page()));
        app.update(&turn(1, 0));
    }
    seen.dedup();
    seen
}

#[test]
fn it_starts_with_a_cluster_unfiltered_on_a_and_random_on_b() {
    let mut app = Standalone::new(EntropicApp::new());
    let sound = app.update(&InputSnapshot::default()).as_entropic().copied();
    let sound = sound.expect("ENTROPIC publishes its noise");
    let lane = sound.lane.unwrap_or_else(|| unreachable!());
    assert_eq!(lane.program, Program::Cluster);
    assert_eq!(lane.mode, Mode::Off);
    assert_eq!((lane.crush, lane.looping), (0, 0));
    assert_eq!(sound.decay, COURSE, "no envelope");
    assert_eq!(sound.amplitude, 1_500);
    let ports: Vec<_> = app
        .output_ports()
        .iter()
        .map(crate::apps::Port::name)
        .collect();
    assert_eq!(ports, ["OUT", "RAND"]);
    assert_eq!(app.input_ports().len(), 1, "TRIG");
}

#[test]
fn no_input_moves_a_setting_at_start() {
    let mut app = Standalone::new(EntropicApp::new());
    let input = InputSnapshot {
        cv: [1_000, 2_000, -1_000, 500],
        ..InputSnapshot::default()
    };
    let sound = app.update(&input).as_entropic().copied();
    let lane = sound.and_then(|sound| sound.lane);
    let lane = lane.unwrap_or_else(|| unreachable!());
    assert_eq!(lane.cutoff, 900, "CV1 moves nothing");
    assert_eq!(lane.frequency, 400, "CV2 moves nothing");
}

#[test]
fn the_first_page_shows_what_each_algorithm_takes() {
    let mut app = Standalone::new(EntropicApp::new());
    let expected: [(u8, &[Setting]); 6] = [
        (GRIT, &[Setting::Algo, Setting::Density, Setting::Dist]),
        (
            COLOR,
            &[Setting::Algo, Setting::Slope, Setting::Rate, Setting::Dist],
        ),
        (12, &[Setting::Algo, Setting::Frequency, Setting::Width]),
        (
            METAL,
            &[
                Setting::Algo,
                Setting::Frequency,
                Setting::Shape,
                Setting::Sustain,
            ],
        ),
        (VELVET, &[Setting::Algo, Setting::Density]),
        (BYTE, &[Setting::Algo, Setting::Frequency, Setting::Formula]),
    ];
    assert_eq!(
        app.rows(0),
        [Setting::Algo, Setting::Frequency, Setting::Shape]
    );
    for (algo, rows) in expected {
        assert!(app.set(0, ParamValue::Choice(algo)).is_ok());
        assert_eq!(app.rows(0), rows, "{:?}", app.algo());
        assert!(app.rows(0).len() <= PAGE_ROWS);
        for setting in Setting::ALL {
            let shown = (0..3).any(|page| app.rows(page).contains(&setting));
            assert_eq!(app.param_active(setting as usize), shown, "{setting:?}");
        }
    }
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
            (Setting::Crush, 1),
            (Setting::Decay, 2),
            (Setting::Level, 2),
            (Setting::Loop, 2),
            (Setting::RandomRate, 2),
        ]
    );
    // The velvet: its density alone under ALGO, the filter not moved up.
    assert!(app.set(0, ParamValue::Choice(VELVET)).is_ok());
    let seen: Vec<_> = walked(&mut app)
        .into_iter()
        .map(|(setting, _)| setting)
        .collect();
    assert_eq!(
        seen[..3],
        [Setting::Algo, Setting::Density, Setting::Filter]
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
    assert_eq!(app.algo(), Program::Byte);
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
fn each_algorithm_takes_its_own_settings_into_its_lane() {
    let mut app = Standalone::new(EntropicApp::new());
    let set = |app: &mut Standalone<EntropicApp>, setting: Setting, value| {
        assert!(app.set(setting as usize, ParamValue::Number(value)).is_ok());
    };
    set(&mut app, Setting::Dist, 500);
    set(&mut app, Setting::Sustain, 800);
    set(&mut app, Setting::Width, 100);
    assert!(app.set(0, ParamValue::Choice(GRIT)).is_ok());
    let lane = app.lane(&app.assigned());
    assert_eq!((lane.frequency, lane.extra), (700, 500), "DENSITY, DIST");
    assert!(app.set(0, ParamValue::Choice(METAL)).is_ok());
    let lane = app.lane(&app.assigned());
    assert_eq!((lane.shape, lane.extra), (500, 800), "SHAPE, SUSTAIN");
    assert!(app.set(0, ParamValue::Choice(12)).is_ok());
    assert_eq!(app.lane(&app.assigned()).shape, 100, "BAND's WIDTH");
    assert!(
        app.set(Setting::Formula as usize, ParamValue::Choice(5))
            .is_ok()
    );
    assert!(app.set(0, ParamValue::Choice(BYTE)).is_ok());
    assert_eq!(app.lane(&app.assigned()).extra, 5, "the formula");
}

#[test]
fn crush_and_loop_reach_the_lane_from_the_second_and_third_pages() {
    let mut app = Standalone::new(EntropicApp::new());
    assert!(
        app.set(Setting::Crush as usize, ParamValue::Number(12))
            .is_ok()
    );
    assert!(
        app.set(Setting::Loop as usize, ParamValue::Number(450))
            .is_ok()
    );
    let lane = app.lane(&app.assigned());
    assert_eq!((lane.crush, lane.looping), (12, 450));
}

#[test]
fn a_trigger_counts_a_strike_and_decay_reaches_the_voice() {
    let mut app = Standalone::new(EntropicApp::new());
    assert!(
        app.set(Setting::Decay as usize, ParamValue::Number(500))
            .is_ok()
    );
    let strike = |params: crate::apps::sound::Params| {
        params
            .as_entropic()
            .map(|sound| (sound.strike, sound.decay))
    };
    assert_eq!(strike(app.update(&tick(false))), Some((0, 500)));
    assert_eq!(strike(app.update(&tick(true))), Some((1, 500)));
    assert_eq!(strike(app.update(&tick(true))), Some((1, 500)), "held");
    app.update(&tick(false));
    assert_eq!(strike(app.update(&tick(true))), Some((2, 500)));
}

#[test]
fn random_draws_at_its_rate_within_zero_to_five_volts() {
    let mut app = Standalone::new(EntropicApp::new());
    // 0.05 Hz · 2^6 = 3.2 Hz: three or four draws a second.
    let mut levels = Vec::new();
    for _ in 0..1_000 {
        let params = app.update(&tick(false));
        levels.push(params.held_level(1).unwrap_or(-1));
    }
    let mut changes = levels.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!((2..=4).contains(&changes), "{changes}");
    assert!(
        levels
            .iter()
            .all(|level| (0..=RANDOM_TOP_MV).contains(level))
    );
    // At TRIG, a draw at each rising edge, none between.
    assert!(
        app.set(Setting::RandomRate as usize, ParamValue::Number(0))
            .is_ok()
    );
    let before = app.random();
    for _ in 0..500 {
        app.update(&tick(false));
    }
    assert_eq!(app.random(), before, "no trigger, no draw");
    changes = 0;
    for _ in 0..5 {
        let held = app.random();
        app.update(&tick(true));
        app.update(&tick(false));
        changes += usize::from(app.random() != held);
    }
    assert!(changes >= 4, "{changes}");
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
fn values_read_as_names_where_they_have_one() {
    assert_eq!(value_text(Setting::Slope, -60).as_str(), "BROWN");
    assert_eq!(value_text(Setting::Slope, -30).as_str(), "PINK");
    assert_eq!(value_text(Setting::Slope, 0).as_str(), "WHITE");
    assert_eq!(value_text(Setting::Slope, 30).as_str(), "BLUE");
    assert_eq!(value_text(Setting::Slope, 60).as_str(), "VIOLET");
    assert_eq!(value_text(Setting::Slope, -45).as_str(), "-4.5DB");
    assert_eq!(value_text(Setting::Slope, 5).as_str(), "+0.5DB");
    assert_eq!(value_text(Setting::Dist, 0).as_str(), "UNIFORM");
    assert_eq!(value_text(Setting::Dist, 500).as_str(), "GAUSS");
    assert_eq!(value_text(Setting::Dist, 1_000).as_str(), "BINARY");
    assert_eq!(value_text(Setting::Dist, 250).as_str(), "25%");
    assert_eq!(value_text(Setting::Rate, 1_000).as_str(), "OFF");
    assert_eq!(value_text(Setting::Rate, 564).as_str(), "997HZ");
    assert_eq!(value_text(Setting::Crush, 0).as_str(), "OFF");
    assert_eq!(value_text(Setting::Crush, 8).as_str(), "8BIT");
    assert_eq!(value_text(Setting::Decay, 1_000).as_str(), "OFF");
    assert_eq!(value_text(Setting::Decay, 500).as_str(), "64MS");
    assert_eq!(value_text(Setting::Decay, 990).as_str(), "1.9S");
    assert_eq!(value_text(Setting::Loop, 0).as_str(), "OFF");
    assert_eq!(value_text(Setting::Loop, 500).as_str(), "320HZ");
    assert_eq!(value_text(Setting::RandomRate, 0).as_str(), "TRIG");
    assert_eq!(value_text(Setting::RandomRate, 600).as_str(), "3.2HZ");
    assert_eq!(value_text(Setting::RandomRate, 100).as_str(), "0.10HZ");
    assert_eq!(value_text(Setting::Formula, 2).as_str(), "3");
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
        effect: Effect::Add,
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
}

#[test]
fn a_lane_routed_nowhere_is_not_prepared() {
    let mut app = Standalone::new(EntropicApp::new());
    app.set_routed(core::array::from_fn(|port| port != 0));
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
    assert!(app.set(0, ParamValue::Choice(17)).is_err());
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
    assert_eq!(app.observe(2), Some(ParamValue::Number(app.random())));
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
    assert_eq!(value_text(Setting::Algo, 16).as_str(), "BYTE");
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
fn it_renders_every_page_of_every_algorithm() {
    let mut app = Standalone::new(EntropicApp::new());
    let mut frame = FrameBuffer::new();
    for algo in 0..17 {
        assert!(app.set(0, ParamValue::Choice(algo)).is_ok());
        app.update(&turn(-40, 0));
        for _ in 0..Setting::ALL.len() {
            app.update(&turn(1, 0));
            app.render(&mut frame, &TickContext::default());
            assert!(frame.as_bytes().iter().any(|&byte| byte != 0));
        }
    }
}

#[test]
fn random_draws_the_same_levels_whatever_the_tick_length() {
    // 0.05 Hz · 2^10 = 51 Hz: a draw every 20 ms, several in a long tick.
    let fastest = |app: &mut Standalone<EntropicApp>| {
        assert!(
            app.set(Setting::RandomRate as usize, ParamValue::Number(1_000))
                .is_ok()
        );
    };
    let mut short = Standalone::new(EntropicApp::new());
    let mut long = Standalone::new(EntropicApp::new());
    fastest(&mut short);
    fastest(&mut long);
    let long_tick = InputSnapshot {
        elapsed_micros: 50_000,
        ..InputSnapshot::default()
    };
    for round in 0..40 {
        for _ in 0..50 {
            short.update(&tick(false));
        }
        long.update(&long_tick);
        assert_eq!(short.random(), long.random(), "after {round} long ticks");
    }
}

#[test]
fn a_stalled_tick_draws_random_at_most_its_bound() {
    // 51.2 Hz for ten seconds: 512 cycles, of which the bound draws.
    let mut stalled = super::Random::NEW;
    stalled.follow(51_200, 10_000_000);
    let mut bounded = super::Random::NEW;
    for _ in 0..super::Random::MOST_DRAWS {
        bounded.draw();
    }
    assert_eq!(
        (stalled.state, stalled.level, stalled.phase),
        (bounded.state, bounded.level, 0)
    );
}
