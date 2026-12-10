//! `RECORDER` (journal/D-062): what a take records, how it plays back, the
//! arena's lease, the overview and the range.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use oc_core::apps::param::ParamValue;
use oc_core::apps::recorder::take::{
    COLUMNS, Carry, Kind, MAX_VOICES, OVERVIEW_WORDS, Position, Rate, Speed, overview,
};
use oc_core::apps::recorder::{RecorderApp, Refusal, Setting, Transport};
use oc_core::apps::{App, AppHost, AppId, InputSnapshot};
use oc_core::arena::{ARENA_WORDS, Memory};
use oc_core::buttons::{ButtonEvents, ButtonReader};
use oc_core::platform::{BUTTONS, Button, ControlEvents, ENCODERS, MilliVolts};
use oc_core::testing::Standalone;

const REC: usize = 0;
const PLAY: usize = 1;
const STOP: usize = 2;

/// An applet and an arena of `words` words.
struct Rig {
    app: Standalone<RecorderApp>,
    words: Vec<i16>,
}

impl Rig {
    fn new(words: usize) -> Self {
        Self {
            app: Standalone::new(RecorderApp::new()),
            words: vec![0; words],
        }
    }

    fn arena() -> Self {
        Self::new(ARENA_WORDS)
    }

    fn set(&mut self, setting: Setting, value: ParamValue) {
        let index = Setting::ALL.iter().position(|&s| s == setting).unwrap();
        self.app.set(index, value).unwrap();
    }

    fn act(&mut self, action: usize) {
        self.app.act(action).unwrap();
    }

    /// One millisecond, the inputs at `cv` and the triggers at `triggers`:
    /// the outputs.
    fn tick_with(&mut self, cv: [MilliVolts; 4], triggers: [bool; 4]) -> [MilliVolts; 4] {
        let input = InputSnapshot {
            cv,
            triggers,
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        self.tick_input(&input)
    }

    /// A tick of `elapsed` microseconds: the outputs.
    fn tick_for(
        &mut self,
        elapsed: u32,
        cv: [MilliVolts; 4],
        triggers: [bool; 4],
    ) -> [MilliVolts; 4] {
        let input = InputSnapshot {
            cv,
            triggers,
            elapsed_micros: elapsed,
            ..InputSnapshot::default()
        };
        self.tick_input(&input)
    }

    fn tick_input(&mut self, input: &InputSnapshot) -> [MilliVolts; 4] {
        self.app
            .update_with_memory(input, Memory::Granted(&mut self.words));
        self.app.outputs()
    }

    fn tick(&mut self, cv: [MilliVolts; 4]) -> [MilliVolts; 4] {
        self.tick_with(cv, [false; 4])
    }

    /// Records `levels` on the first voice, a frame a tick at 1 kHz.
    fn record(&mut self, levels: impl IntoIterator<Item = MilliVolts>) {
        self.act(REC);
        for level in levels {
            self.tick([level, 0, 0, 0]);
        }
        self.act(STOP);
        self.tick([0; 4]);
    }

    /// Plays for `ticks` ticks: the first voice on each.
    fn play(&mut self, ticks: usize) -> Vec<MilliVolts> {
        self.act(PLAY);
        (0..ticks).map(|_| self.tick([0; 4])[0]).collect()
    }
}

#[test]
fn a_take_plays_back_as_it_was_recorded() {
    let mut rig = Rig::arena();
    let levels: Vec<MilliVolts> = (0..10).map(|i| i * 100 - 300).collect();
    rig.record(levels.iter().copied());
    assert_eq!(rig.app.take().frames, 10);
    assert_eq!(rig.app.transport(), Transport::Stopped);
    assert_eq!(rig.play(10), levels);
    assert_eq!(rig.play(3), [-300, -200, -100], "round the loop");
}

#[test]
fn while_recording_the_outputs_follow_the_inputs() {
    let mut rig = Rig::arena();
    rig.act(REC);
    assert_eq!(rig.tick([1, 2, 3, 4]), [1, 2, 0, 0], "two voices");
    assert_eq!(rig.app.transport(), Transport::Recording);
}

#[test]
fn with_one_voice_b_stays_silent_while_recording_as_in_playback() {
    let mut rig = Rig::arena();
    rig.set(Setting::Voices, ParamValue::Number(1));
    rig.act(REC);
    assert_eq!(rig.tick([1, 2, 3, 4]), [1, 0, 0, 0], "recording");
    rig.act(PLAY);
    assert_eq!(rig.tick([1, 2, 3, 4]), [1, 0, 0, 0], "playing");
}

#[test]
fn appending_to_a_take_of_one_voice_keeps_b_silent() {
    let mut rig = Rig::arena();
    rig.set(Setting::Voices, ParamValue::Number(1));
    rig.record([1, 2]);
    // The take's voices win over the settings' while appending.
    rig.set(Setting::Voices, ParamValue::Number(2));
    rig.set(Setting::Mode, ParamValue::Choice(1));
    rig.act(REC);
    assert_eq!(rig.tick([3, 4, 5, 6]), [3, 0, 0, 0]);
    assert_eq!(rig.app.take().voices, 1);
}

#[test]
fn append_goes_on_after_the_take_and_overwrite_starts_afresh() {
    let mut rig = Rig::arena();
    rig.record([10, 20, 30]);
    rig.set(Setting::Mode, ParamValue::Choice(1));
    rig.record([40, 50]);
    assert_eq!(rig.app.take().frames, 5);
    assert_eq!((rig.app.take().start, rig.app.take().end), (0, 5));
    assert_eq!(rig.play(5), [10, 20, 30, 40, 50]);

    rig.act(STOP);
    rig.set(Setting::Mode, ParamValue::Choice(0));
    rig.record([7]);
    assert_eq!(rig.app.take().frames, 1);
}

#[test]
fn the_rec_gate_records_from_its_rising_edge_to_its_falling_one() {
    let mut rig = Rig::arena();
    rig.tick_with([1, 0, 0, 0], [false; 4]);
    for level in [2, 3, 4] {
        rig.tick_with([level, 0, 0, 0], [false, true, false, false]);
    }
    rig.tick_with([5, 0, 0, 0], [false; 4]);
    rig.tick([6, 0, 0, 0]);
    assert_eq!(rig.app.take().frames, 3);
    assert_eq!(rig.play(3), [2, 3, 4]);
}

#[test]
fn the_play_gate_plays_while_high_and_pauses_when_low() {
    let mut rig = Rig::arena();
    rig.record([10, 20, 30, 40]);
    let play = [false, false, true, false];
    assert_eq!(rig.tick_with([0; 4], play)[0], 10);
    assert_eq!(rig.tick_with([0; 4], play)[0], 20);
    rig.tick_with([0; 4], [false; 4]);
    assert_eq!(rig.app.transport(), Transport::Stopped);
    assert_eq!(rig.tick_with([0; 4], play)[0], 30, "on from the pause");
}

#[test]
fn reset_takes_the_playback_to_the_start_of_the_range() {
    let mut rig = Rig::arena();
    rig.record([10, 20, 30, 40]);
    rig.play(3);
    rig.tick_with([0; 4], [false, false, false, true]);
    assert_eq!(rig.tick([0; 4])[0], 20, "the reset's tick played the first");
}

#[test]
fn once_holds_the_last_level_at_the_end() {
    let mut rig = Rig::arena();
    rig.record([10, 20, 30]);
    rig.set(Setting::Loop, ParamValue::Choice(1));
    assert_eq!(rig.play(6), [10, 20, 30, 30, 30, 30]);
    assert_eq!(rig.play(2), [10, 20], "play again from the start");
}

#[test]
fn a_gate_high_on_any_tick_of_a_frame_records_high() {
    let mut rig = Rig::arena();
    rig.set(Setting::Rate, ParamValue::Choice(3)); // 100 Hz: ten ticks a frame
    rig.set(Setting::Kind(0), ParamValue::Choice(1));
    rig.act(REC);
    for tick in 0..20 {
        let level = if tick == 3 { 2_000 } else { 0 };
        rig.tick([level, 0, 0, 0]);
    }
    rig.act(STOP);
    rig.tick([0; 4]);
    assert_eq!(rig.app.take().kinds[0], Kind::Gate);
    assert_eq!(rig.app.take().frames, 2);
    let played = rig.play(20);
    assert!(
        played[..10].iter().all(|&level| level == 5_000),
        "{played:?}"
    );
    assert!(played[10..].iter().all(|&level| level == 0), "{played:?}");
}

#[test]
fn a_cv_is_interpolated_between_frames() {
    let mut rig = Rig::arena();
    rig.set(Setting::Rate, ParamValue::Choice(2)); // 250 Hz: four ticks a frame
    rig.act(REC);
    for level in [0, 0, 0, 400, 400, 400, 400, 800] {
        rig.tick([level, 0, 0, 0]);
    }
    rig.act(STOP);
    rig.tick([0; 4]);
    // A frame keeps the last level of its four ticks.
    assert_eq!(rig.app.take().frames, 2);
    assert_eq!(rig.play(4), [400, 500, 600, 700]);
}

#[test]
fn a_full_arena_stops_the_take() {
    let mut rig = Rig::new(OVERVIEW_WORDS + 3 * MAX_VOICES);
    rig.act(REC);
    for level in 0..5 {
        rig.tick([level, 0, 0, 0]);
    }
    assert_eq!(rig.app.take().frames, 3);
    assert_eq!(rig.app.transport(), Transport::Stopped);
    assert_eq!(rig.app.refusal(), Some(Refusal::Full));
}

#[test]
fn fewer_voices_hold_a_longer_take() {
    let mut rig = Rig::new(OVERVIEW_WORDS + 4);
    rig.set(Setting::Voices, ParamValue::Number(1));
    rig.act(REC);
    for level in 0..6 {
        rig.tick([level, 9, 9, 9]);
    }
    assert_eq!(rig.app.take().frames, 4);
    assert_eq!(rig.app.take().voices, 1);
    let outputs = {
        rig.act(PLAY);
        rig.tick([0; 4])
    };
    assert_eq!(outputs, [0, 0, 0, 0], "the voices not recorded stay at 0 V");
}

#[test]
fn a_ratio_speeds_the_playback_up() {
    let mut rig = Rig::arena();
    rig.record((0..8).map(|i| i * 10));
    rig.set(Setting::Speed, ParamValue::Choice(9)); // X2
    assert_eq!(rig.play(4), [0, 20, 40, 60]);
}

#[test]
fn speed_clock_follows_the_tempo_against_the_one_recorded() {
    let mut rig = Rig::arena();
    // Recorded with a clock every 8 ticks.
    rig.act(REC);
    for tick in 0..32 {
        let clock = tick % 8 == 0;
        rig.tick_with([tick * 10, 0, 0, 0], [clock, false, false, false]);
    }
    rig.act(STOP);
    rig.tick([0; 4]);
    assert_eq!(rig.app.take().period_micros, Some(8_000));
    rig.set(Setting::Speed, ParamValue::Choice(0));
    // Played with a clock every 4 ticks: twice as fast.
    for tick in 0..24 {
        rig.tick_with([0; 4], [tick % 4 == 0, false, false, false]);
    }
    rig.act(PLAY);
    let mut played = Vec::new();
    for tick in 0..4 {
        played.push(rig.tick_with([0; 4], [tick % 4 == 0, false, false, false])[0]);
    }
    assert_eq!(played, [0, 20, 40, 60]);
}

#[test]
fn a_long_tick_against_a_slow_clock_moves_the_playhead_by_all_its_frames() {
    // Issue #76: a 1 kHz take recorded against a clock every 1.9 s, played
    // with `SPEED CLOCK` at `RATIO X4` under the same clock: a 40 ms tick
    // moves 160 frames (it moved 11 once the 16.16 product wrapped).
    let mut rig = Rig::arena();
    rig.act(REC);
    // Ticks of 100 ms, a clock edge every 19 of them.
    for tick in 0..39 {
        rig.tick_for(100_000, [0; 4], [tick % 19 == 0, false, false, false]);
    }
    rig.act(STOP);
    rig.tick_for(1_000, [0; 4], [false; 4]);
    assert_eq!(rig.app.take().frames, 3_900);
    assert_eq!(rig.app.take().period_micros, Some(1_900_000));
    rig.set(Setting::Speed, ParamValue::Choice(0)); // CLOCK
    rig.set(Setting::Ratio, ParamValue::Choice(10)); // X4
    rig.act(PLAY);
    rig.tick_for(40_000, [0; 4], [false; 4]);
    assert_eq!(rig.app.position(), Position::at(160));
    rig.tick_for(40_000, [0; 4], [false; 4]);
    assert_eq!(rig.app.position(), Position::at(320));
}

#[test]
fn the_playback_step_is_exact_at_every_extreme() {
    // (elapsed, rate, ratio, (recorded, now) periods): the issue's case, the
    // largest reachable inputs (a tick of 1 s, `MAX_REPORTED_DURATION_MICROS`;
    // a period of 2 s, `tempo::MAX_PERIOD_MICROS`; 1 kHz; `X4`), the
    // fastest and slowest clocks, a ratio that leaves a remainder, and every
    // `u32` at its largest.
    let cases = [
        (40_000, Rate::Khz1, (4, 1), Some((1_900_000, 1_900_000))),
        (1_000_000, Rate::Khz1, (4, 1), Some((2_000_000, 2_000_000))),
        (1_000_000, Rate::Khz1, (4, 1), Some((2_000_000, 1))),
        (1_000_000, Rate::Hz100, (1, 4), Some((1, 2_000_000))),
        (1_000_000, Rate::Khz1, (4, 1), None),
        (1_000, Rate::Hz250, (2, 3), Some((7, 3))),
        (u32::MAX, Rate::Khz1, (4, 1), Some((u32::MAX, u32::MAX))),
    ];
    for (elapsed, rate, (multiplier, divisor), periods) in cases {
        let speed = Speed::new((multiplier, divisor), periods);
        let (recorded, now) = periods.unwrap_or((1, 1));
        let per_tick = (u128::from(elapsed)
            * u128::from(rate.hertz())
            * u128::from(multiplier)
            * u128::from(recorded))
            << 16;
        let per_second = u128::from(divisor) * u128::from(now) * 1_000_000;
        let mut carry = Carry::ZERO;
        let mut position = 0_u128;
        for ticks in 1..=5 {
            position += u128::from(speed.step(elapsed, rate, &mut carry));
            let exact = ticks * per_tick / per_second;
            assert_eq!(
                position, exact,
                "{elapsed} {rate:?} {multiplier}/{divisor} {periods:?}"
            );
        }
    }
}

#[test]
fn a_step_past_a_u64_saturates() {
    // Out of reach of any tempo: `X255`, every period and tick at its
    // largest against a clock of 1 µs.
    let mut carry = Carry::ZERO;
    let step = Speed::new((255, 1), Some((u32::MAX, 1))).step(u32::MAX, Rate::Khz1, &mut carry);
    assert_eq!(step, u64::MAX);
    let total = (u128::from(u32::MAX) * 1_000 * 255 * u128::from(u32::MAX)) << 16;
    assert_eq!(
        u128::from(carry.remainder()),
        total % 1_000_000,
        "the carry stays exact"
    );
}

#[test]
fn a_change_of_speed_carries_less_than_a_fraction_bit() {
    // A remainder left against a large divisor (`SPEED CLOCK`, `RATIO /4`,
    // a 2 s clock) was once added as it was to the next speed's: at `X4`,
    // the next tick jumped about 121 frames.
    let slow = Speed::new((1, 4), Some((2_000_000, 2_000_000)));
    let fast = Speed::new((4, 1), None);
    let mut carry = Carry::ZERO;
    // 13 µs at a quarter speed: 212.992 bits of a frame's 16-bit fraction.
    assert_eq!(slow.step(13, Rate::Khz1, &mut carry), 212);
    assert_eq!(carry.remainder(), 7_936_000_000_000, "0.992 out of 8e12");
    // 1 ms at four times: 4 frames, the 0.992 carried over at its scale.
    assert_eq!(fast.step(1_000, Rate::Khz1, &mut carry), 4 << 16);
    assert_eq!(carry.remainder(), 992_000, "0.992 out of 1e6");
}

#[test]
fn sample_clock_holds_the_levels_between_clocks() {
    let mut rig = Rig::arena();
    rig.record((0..8).map(|i| i * 10));
    rig.set(Setting::Sample, ParamValue::Choice(1));
    rig.act(PLAY);
    let mut played = Vec::new();
    for tick in 0..8 {
        played.push(rig.tick_with([0; 4], [tick % 3 == 0, false, false, false])[0]);
    }
    assert_eq!(played, [0, 0, 0, 30, 30, 30, 60, 60]);
}

#[test]
fn a_refused_arena_says_busy_and_stays_silent() {
    let mut app = Standalone::new(RecorderApp::new());
    app.act(REC).unwrap();
    let input = InputSnapshot {
        cv: [1_000; 4],
        elapsed_micros: 1_000,
        ..InputSnapshot::default()
    };
    app.update_with_memory(&input, Memory::Busy);
    assert_eq!(app.refusal(), Some(Refusal::Busy));
    assert_eq!(app.outputs(), [0; 4]);
    assert_eq!(app.transport(), Transport::Stopped);
}

#[test]
fn the_host_lends_the_arena_to_one_instance_until_it_is_replaced() {
    let mut host = AppHost::EMPTY;
    let mut words = vec![0; ARENA_WORDS];
    host.select_at(0, AppId::Recorder);
    host.select_at(1, AppId::Recorder);
    let input = InputSnapshot::default();
    host.update_with_memory(&input, &mut words);
    assert_eq!(host.lease(), Some(0));
    let refusal = |host: &AppHost, at: usize| {
        let app: &dyn App = host.at(at).unwrap();
        let app: &dyn core::any::Any = app;
        app.downcast_ref::<RecorderApp>().unwrap().refusal()
    };
    assert_eq!(refusal(&host, 1), Some(Refusal::Busy));

    host.select_at(0, AppId::Nothing);
    assert_eq!(host.lease(), None);
    host.update_with_memory(&input, &mut words);
    assert_eq!(host.lease(), Some(1));
    assert_eq!(refusal(&host, 1), None);
}

#[test]
fn the_overview_is_the_least_and_greatest_level_of_each_column() {
    let mut rig = Rig::arena();
    rig.set(Setting::Voices, ParamValue::Number(2));
    let levels: Vec<MilliVolts> = (0..5_000).map(|i| (i * 37 % 4_001) - 2_000).collect();
    rig.act(REC);
    for &level in &levels {
        rig.tick([level, -level, 0, 0]);
    }
    rig.act(STOP);
    rig.tick([0; 4]);
    while !rig.app.overview_ready() {
        rig.tick([0; 4]);
    }
    let frames = levels.len();
    for column in 0..COLUMNS {
        let first = (column * frames).div_ceil(COLUMNS);
        let last = ((column + 1) * frames).div_ceil(COLUMNS);
        let part = &levels[first..last];
        let expected = (
            i16::try_from(*part.iter().min().unwrap()).unwrap(),
            i16::try_from(*part.iter().max().unwrap()).unwrap(),
        );
        assert_eq!(overview(&rig.words, 0, column), Some(expected), "{column}");
        let negated = (-expected.1, -expected.0);
        assert_eq!(overview(&rig.words, 1, column), Some(negated), "{column}");
    }
}

/// Button events with `button` tapped on this tick.
fn tapped(button: Button) -> ButtonEvents {
    let mut reader = ButtonReader::new();
    let mut controls = ControlEvents {
        encoder_delta: [0; ENCODERS],
        button_down: [false; BUTTONS],
    };
    for down in [true, false] {
        controls.button_down[button.index()] = down;
        for _ in 0..8 {
            let events = reader.update(&controls);
            if events.tapped(button) || events.pressed(button) && !down {
                return events;
            }
        }
    }
    panic!("{button:?} never tapped");
}

/// Button events with `button` pressed on this tick.
fn pressed(button: Button) -> ButtonEvents {
    oc_core::testing::press(button)
}

/// A tick of the panel alone: `buttons`, and the encoders turned.
fn panel(rig: &mut Rig, buttons: ButtonEvents, delta: [i8; ENCODERS]) {
    let input = InputSnapshot {
        buttons,
        controls: ControlEvents {
            encoder_delta: delta,
            button_down: [false; BUTTONS],
        },
        elapsed_micros: 1_000,
        ..InputSnapshot::default()
    };
    rig.tick_input(&input);
}

#[test]
fn transport_records_and_stops_from_the_panel() {
    let mut rig = Rig::arena();
    assert_eq!(rig.app.selected(), Setting::Transport);
    panel(&mut rig, tapped(Button::RightEncoder), [0; ENCODERS]);
    assert_eq!(rig.app.transport(), Transport::Recording);
    panel(&mut rig, tapped(Button::RightEncoder), [0; ENCODERS]);
    assert_eq!(rig.app.transport(), Transport::Stopped);
    // Turned to `PLAY`, the click plays.
    panel(&mut rig, ButtonEvents::default(), [0, 1]);
    panel(&mut rig, tapped(Button::RightEncoder), [0; ENCODERS]);
    assert_eq!(rig.app.transport(), Transport::Playing);
}

#[test]
fn the_left_switch_edits_a_range_whose_ends_never_cross() {
    let mut rig = Rig::arena();
    rig.record((0..1_280).map(|i| i % 100));
    panel(&mut rig, pressed(Button::LeftEncoder), [0; ENCODERS]);
    assert!(rig.app.editing());
    // A detent is a column, ten frames here.
    panel(&mut rig, ButtonEvents::default(), [3, 0]);
    assert_eq!(rig.app.take().start, 30);
    panel(&mut rig, ButtonEvents::default(), [0, -1]);
    assert_eq!(rig.app.take().end, 1_270);
    panel(&mut rig, ButtonEvents::default(), [127, 0]);
    let take = *rig.app.take();
    assert!(take.start < take.end, "{take:?}");
    panel(&mut rig, ButtonEvents::default(), [-127, 0]);
    panel(&mut rig, ButtonEvents::default(), [0, -127]);
    let take = *rig.app.take();
    assert!(take.start < take.end && take.end >= 1, "{take:?}");
    panel(&mut rig, pressed(Button::LeftEncoder), [0; ENCODERS]);
    assert!(!rig.app.editing());
}

#[test]
fn the_playback_stays_in_the_range() {
    let mut rig = Rig::arena();
    rig.record((0..10).map(|i| i * 10));
    panel(&mut rig, pressed(Button::LeftEncoder), [0; ENCODERS]);
    // Ten frames: a column a frame; start at 2, end at 5.
    panel(&mut rig, ButtonEvents::default(), [2, -5]);
    panel(&mut rig, pressed(Button::LeftEncoder), [0; ENCODERS]);
    assert_eq!((rig.app.take().start, rig.app.take().end), (2, 5));
    assert_eq!(rig.play(5), [20, 30, 40, 20, 30]);
}

#[test]
fn a_patch_keeps_the_settings_but_not_the_take() {
    let mut rig = Rig::arena();
    rig.record([1, 2, 3]);
    let app: &RecorderApp = &rig.app;
    let transport = Setting::ALL
        .iter()
        .position(|&s| s == Setting::Transport)
        .unwrap();
    assert_eq!(app.get(transport), None);
    assert_eq!(app.save_state(&mut [0; 256]), None);
}

#[test]
fn the_start_moves_back_as_it_moved_on() {
    let mut rig = Rig::arena();
    rig.record((0..1_280).map(|i| i % 100));
    panel(&mut rig, pressed(Button::LeftEncoder), [0; ENCODERS]);
    panel(&mut rig, ButtonEvents::default(), [3, 0]);
    assert_eq!(rig.app.take().start, 30);
    panel(&mut rig, ButtonEvents::default(), [-1, 0]);
    assert_eq!(rig.app.take().start, 20);
}

#[test]
fn moving_the_start_back_leaves_the_playback_where_it_is() {
    let mut rig = Rig::arena();
    rig.record((0..10).map(|i| i * 10));
    panel(&mut rig, pressed(Button::LeftEncoder), [0; ENCODERS]);
    panel(&mut rig, ButtonEvents::default(), [5, 0]);
    assert_eq!(rig.play(2), [50, 60]);
    // Ten frames, a frame a detent: back to frame 3, the playback going on.
    panel(&mut rig, ButtonEvents::default(), [-2, 0]);
    assert_eq!(rig.app.take().start, 3);
    assert_eq!(rig.app.outputs()[0], 70, "on from where it was");
    // Moved past the playhead, the start takes it along.
    panel(&mut rig, ButtonEvents::default(), [6, 0]);
    assert_eq!(rig.app.take().start, 9);
    assert_eq!(rig.app.outputs()[0], 90);
}

#[test]
fn in_the_editor_the_right_switch_plays_and_stops() {
    let mut rig = Rig::arena();
    rig.record((0..10).map(|i| i * 10));
    panel(&mut rig, pressed(Button::LeftEncoder), [0; ENCODERS]);
    panel(&mut rig, tapped(Button::RightEncoder), [0; ENCODERS]);
    assert_eq!(rig.app.transport(), Transport::Playing);
    assert!(rig.app.editing());
    panel(&mut rig, tapped(Button::RightEncoder), [0; ENCODERS]);
    assert_eq!(rig.app.transport(), Transport::Stopped);
}
