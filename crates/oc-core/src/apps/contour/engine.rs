//! Multi-model envelope generator and two-quadrant CV modulator
//! (`CONTOUR`, journal/D-066).
//!
//! Runs at the control loop's rate (typically 1 kHz, variable `elapsed_us`),
//! computes its curves in `f32` via [`oc_dsp::approx`] without `std`, and
//! keeps integer millivolts and microseconds at its edges (journal/D-005,
//! D-038, D-039).

use oc_dsp::approx::exp2_outlined;

use crate::calibration::{CV_OUT_MAX_MV as OUT_MAX_MV, CV_OUT_MIN_MV as OUT_MIN_MV};
use crate::platform::MilliVolts;

/// Full-scale envelope ceiling, in millivolts: 5 V, matching Eurorack
/// envelopes and the 0–5 V internal modulation sweep (journal/D-066).
pub const FULL_SCALE_MV: MilliVolts = 5_000;

/// Duration of the end-of-cycle (`EOC`) trigger pulse, in microseconds.
pub const EOC_PULSE_US: u32 = 5_000;

/// Value of [`Config::count`] that means "infinite" for [`Model::Cycle`].
pub const COUNT_INF: u8 = 17;

/// Minimum duration of any timed segment, in microseconds (1 ms).
pub const MIN_TIME_US: u32 = 1_000;

/// Maximum duration of any timed segment, in microseconds (10 s).
pub const MAX_TIME_US: u32 = 10_000_000;

/// Shortest individual bounce duration, in microseconds, so every arch is
/// resolved at 1 kHz.
const MIN_BOUNCE_US: u32 = 4_000;

/// Vactrol threshold below which the tail snaps to rest (0.2 %, 10 mV at 5 V).
const VACTROL_FLOOR: f32 = 0.002;

/// Natural logarithm of 2, used to convert exponential time constants to base 2.
const LN_2: f32 = core::f32::consts::LN_2;

/// One of `CONTOUR`'s nine envelope models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Model {
    /// Classic four-stage envelope: Attack, Decay, Sustain, Release.
    Adsr,
    /// Percussive Attack, optional Hold, Decay (becomes ASR under `GATE`).
    Ad,
    /// Delayed ADSR: waits `DELAY` before Attack.
    Dadsr,
    /// Buchla-style low-pass gate cell: nonlinear strike and dual-constant decay.
    Vactrol,
    /// Inverted / sidechain envelope: rests high, ducks down on trigger/gate.
    Duck,
    /// Bouncing-ball burst of decreasing arches shaped by gravity.
    Bounce,
    /// Repeating Attack/Decay cycles, finite or infinite while held.
    Cycle,
    /// Quantised staircase Attack/Hold/Decay envelope.
    Step,
    /// Dual-peak contour (`Attack -> Break -> Surge -> 100 % -> Decay`).
    Double,
}

impl Model {
    /// All nine models, in menu and parameter-choice order.
    pub const ALL: [Self; 9] = [
        Self::Adsr,
        Self::Ad,
        Self::Dadsr,
        Self::Vactrol,
        Self::Duck,
        Self::Bounce,
        Self::Cycle,
        Self::Step,
        Self::Double,
    ];

    /// Short uppercase label for the screen, probe and patch file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Adsr => "ADSR",
            Self::Ad => "AD",
            Self::Dadsr => "DADSR",
            Self::Vactrol => "VACTROL",
            Self::Duck => "DUCK",
            Self::Bounce => "BOUNCE",
            Self::Cycle => "CYCLE",
            Self::Step => "STEP",
            Self::Double => "DOUBLE",
        }
    }

    /// Model at choice index `index`, defaulting to [`Self::Adsr`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        if index < Self::ALL.len() {
            Self::ALL[index]
        } else {
            Self::Adsr
        }
    }

    /// Whether the model rests at full scale (1.0) rather than zero.
    #[must_use]
    pub const fn rests_high(self) -> bool {
        matches!(self, Self::Duck)
    }
}

/// How the `GATE` input drives the envelope's active duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrigMode {
    /// Follows the `GATE` input's high/low level directly.
    Gate,
    /// Reacts to rising edges and holds an internal synthetic gate for `SPAN`.
    Trig,
}

impl TrigMode {
    /// All modes in choice order.
    pub const ALL: [Self; 2] = [Self::Gate, Self::Trig];

    /// Screen label.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gate => "GATE",
            Self::Trig => "TRIG",
        }
    }

    /// Mode at `index`, defaulting to [`Self::Gate`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        if index == 1 { Self::Trig } else { Self::Gate }
    }
}

/// How a rising edge behaves when a cycle is already running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Retrig {
    /// Restarts the attack from the current level (click-free legato).
    Continue,
    /// Resets the envelope to its resting level and restarts from the beginning.
    Reset,
    /// Ignores new rising edges until the running cycle finishes.
    Off,
}

impl Retrig {
    /// All retrigger modes in choice order.
    pub const ALL: [Self; 3] = [Self::Continue, Self::Reset, Self::Off];

    /// Screen label.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Continue => "CONT",
            Self::Reset => "RESET",
            Self::Off => "OFF",
        }
    }

    /// Mode at `index`, defaulting to [`Self::Continue`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Reset,
            2 => Self::Off,
            _ => Self::Continue,
        }
    }
}

/// The active stage of the envelope, reported to the probe and the screen view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// At rest (0 V, or `LEVEL` for `DUCK`).
    Idle,
    /// Waiting during `DADSR`'s `DELAY`.
    Delay,
    /// Moving from start to peak (or down to floor for `DUCK`).
    Attack,
    /// Holding at peak (`AD`, `STEP`).
    Hold,
    /// Falling from peak towards sustain or zero.
    Decay,
    /// Holding while the gate is active.
    Sustain,
    /// Returning to rest after gate release.
    Release,
    /// Second stage of `DOUBLE` (`BREAK -> 100 %`).
    Surge,
    /// Playing a bounce arch (`BOUNCE`).
    Bounce,
    /// Playing a repeating cycle (`CYCLE`).
    Cycle,
}

impl Phase {
    /// Short uppercase name for probe observables.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "IDLE",
            Self::Delay => "DELAY",
            Self::Attack => "ATTACK",
            Self::Hold => "HOLD",
            Self::Decay => "DECAY",
            Self::Sustain => "SUSTAIN",
            Self::Release => "RELEASE",
            Self::Surge => "SURGE",
            Self::Bounce => "BOUNCE",
            Self::Cycle => "CYCLE",
        }
    }
}

/// Physical parameters fed to [`Contour::step`] and [`preview::sample`] on each tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// Active envelope model.
    pub model: Model,
    /// Attack time, in microseconds (`1_000..=10_000_000`).
    pub attack_us: u32,
    /// Decay time, in microseconds (`1_000..=10_000_000`).
    pub decay_us: u32,
    /// Sustain level, in thousandths (`0..=1_000`).
    pub sustain: u16,
    /// Release time, in microseconds (`1_000..=10_000_000`).
    pub release_us: u32,
    /// Pre-attack delay for `DADSR`, in microseconds (`0` = off).
    pub delay_us: u32,
    /// Peak hold time for `AD` and `STEP`, in microseconds (`0` = off).
    pub hold_us: u32,
    /// Vactrol strike intensity, in thousandths (`0..=1_000`).
    pub strike: u16,
    /// Vactrol slow-tail ring proportion, in thousandths (`0..=1_000`).
    pub ring: u16,
    /// Ducking depth, in thousandths (`0..=1_000`).
    pub depth: u16,
    /// Bounce gravity, in thousandths (`0..=1_000`, `500` = even).
    pub gravity: u16,
    /// Count of bounces (`1..=16`), cycles (`1..=16` or [`COUNT_INF`]), or steps (`2..=16`).
    pub count: u8,
    /// `BREAK`: the level where `DOUBLE`'s attack stops, in thousandths (`0..=1_000`).
    pub break_level: u16,
    /// `SURGE`: `DOUBLE`'s second rise, from `BREAK` to full, in microseconds.
    pub surge_us: u32,
    /// Segment curve, in percent (`-100` log to `+100` exp, `0` linear).
    pub curve: i16,
    /// Peak output level, in millivolts (`0..=5_000`).
    pub level_mv: MilliVolts,
    /// `GATE` or `TRIG` behaviour.
    pub trig_mode: TrigMode,
    /// Synthetic gate duration when `trig_mode == TrigMode::Trig`, in microseconds.
    pub span_us: u32,
    /// Retrigger behaviour.
    pub retrig: Retrig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            model: Model::Adsr,
            attack_us: 10_000,
            decay_us: 200_000,
            sustain: 600,
            release_us: 300_000,
            delay_us: 50_000,
            hold_us: 0,
            strike: 700,
            ring: 600,
            depth: 800,
            gravity: 750,
            count: 4,
            break_level: 450,
            surge_us: 180_000,
            curve: 40,
            level_mv: FULL_SCALE_MV,
            trig_mode: TrigMode::Gate,
            span_us: 200_000,
            retrig: Retrig::Continue,
        }
    }
}

impl Config {
    /// Vactrol attack time derived from `strike` (`0` = 40 ms, `1000` = 1 ms).
    #[must_use]
    pub fn vactrol_attack_us(&self) -> u32 {
        let norm = permille_to_f32(self.strike);
        let micros = 40_000.0 * exp2_outlined(-5.321_928 * norm);
        let clamped = clamp01((micros - 1_000.0) / 39_000.0) * 39_000.0 + 1_000.0;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "within 1_000..=40_000"
        )]
        let result = clamped as u32;
        result
    }

    /// Bounce duration ratio between consecutive arches (`500` = 1.0, `1000` ≈ 0.536, `0` ≈ 1.866).
    #[must_use]
    pub fn bounce_ratio(&self) -> f32 {
        let g = permille_to_f32(self.gravity);
        exp2_outlined((0.5 - g) * 1.8)
    }

    /// Duration of bounce arch `index` (0-based), in microseconds.
    #[must_use]
    pub fn bounce_duration_us(&self, index: u8) -> u32 {
        let ratio = self.bounce_ratio();
        let mut factor = 1.0_f32;
        for _ in 0..index {
            factor *= ratio;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "microseconds up to 10_000_000 fit comfortably in f32 for envelope timing"
        )]
        let base = self.decay_us.clamp(MIN_TIME_US, MAX_TIME_US) as f32;
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to MIN_BOUNCE_US..=MAX_TIME_US"
        )]
        let micros = (base * factor)
            .max(MIN_BOUNCE_US as f32)
            .min(MAX_TIME_US as f32) as u32;
        micros
    }

    /// Peak amplitude of bounce arch `index` out of `total` arches (`1..=16`).
    #[must_use]
    pub fn bounce_peak(index: u8, total: u8) -> f32 {
        let total = total.clamp(1, 16);
        let remaining = f32::from(total.saturating_sub(index)) / f32::from(total);
        // Smooth power 1.3 via x * 2^(0.3 * log2(x)) avoided for tiny x; quadratic blend gives natural decay.
        let linear = clamp01(remaining);
        linear * (0.35 + 0.65 * linear)
    }
}

/// The four CV levels emitted on a tick, in millivolts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outputs {
    /// Main envelope (`0..=LEVEL`).
    pub env_mv: MilliVolts,
    /// Inverted envelope (`LEVEL - ENV`).
    pub inv_mv: MilliVolts,
    /// Two-quadrant CV VCA (`IN * ENV / 5 V`).
    pub mod_mv: MilliVolts,
    /// End-of-cycle pulse (`0` or `5_000 mV`).
    pub eoc_mv: MilliVolts,
    /// The gate played (`0` or `5_000 mV`): the gate in under `MODE GATE`,
    /// the span opened by a trigger otherwise, from the attack on.
    pub gate_mv: MilliVolts,
}

/// Stateful envelope generator engine.
#[derive(Debug, Clone)]
pub struct Contour {
    model: Model,
    phase: Phase,
    /// Current continuous envelope level in `[0.0, 1.0]` (before step quantisation).
    raw: f32,
    /// Current displayed / output normalised level in `[0.0, 1.0]`.
    level: f32,
    /// Level at the start of the active timed segment.
    start: f32,
    /// Elapsed microseconds in the active segment.
    elapsed_us: u32,
    /// Previous raw `gate_high` state for rising-edge detection.
    prev_gate: bool,
    /// Remaining synthetic gate time in `TrigMode::Trig`, in microseconds.
    span_remaining_us: u32,
    /// Remaining `EOC` pulse time, in microseconds.
    eoc_remaining_us: u32,
    /// Current arch / cycle index (0-based) for `BOUNCE` and `CYCLE`.
    step_index: u8,
    /// Whether `CYCLE` is currently in its falling half.
    cycle_falling: bool,
    /// Fast decay reservoir for `VACTROL`.
    vactrol_fast: f32,
    /// Slow decay reservoir for `VACTROL`.
    vactrol_slow: f32,
}

impl Contour {
    /// A silent envelope at rest, ready to run (`const` for `fresh::Blank`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            model: Model::Adsr,
            phase: Phase::Idle,
            raw: 0.0,
            level: 0.0,
            start: 0.0,
            elapsed_us: 0,
            prev_gate: false,
            span_remaining_us: 0,
            eoc_remaining_us: 0,
            step_index: 0,
            cycle_falling: false,
            vactrol_fast: 0.0,
            vactrol_slow: 0.0,
        }
    }

    /// Current envelope phase.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// Current normalised output level in `[0.0, 1.0]`.
    #[must_use]
    pub const fn level(&self) -> f32 {
        self.level
    }

    /// Whether the `EOC` trigger pulse is currently high.
    #[must_use]
    pub const fn eoc_high(&self) -> bool {
        self.eoc_remaining_us > 0
    }

    /// Elapsed microseconds in the current stage (for live playhead placement).
    #[must_use]
    pub const fn stage_elapsed_us(&self) -> u32 {
        self.elapsed_us
    }

    /// Current bounce or cycle index (0-based).
    #[must_use]
    pub const fn step_index(&self) -> u8 {
        self.step_index
    }

    /// Whether `CYCLE` is in its falling half.
    #[must_use]
    pub const fn cycle_falling(&self) -> bool {
        self.cycle_falling
    }

    /// Advances the envelope by `elapsed_us` and returns the four CV outputs.
    pub fn step(
        &mut self,
        config: &Config,
        gate_high: bool,
        mod_in_mv: MilliVolts,
        elapsed_us: u32,
    ) -> Outputs {
        // Switching models cleanly resets to the new model's resting state.
        if self.model != config.model {
            self.reset_to_model(config.model);
        }

        let rising = gate_high && !self.prev_gate;
        self.prev_gate = gate_high;

        // Tick down active EOC pulse before any new EOC can be fired this tick.
        self.eoc_remaining_us = self.eoc_remaining_us.saturating_sub(elapsed_us);

        // Handle rising edge according to RETRIG.
        if rising {
            let ignored = config.retrig == Retrig::Off && self.phase != Phase::Idle;
            if !ignored {
                self.trigger(config);
            }
        }

        // Compute effective gate (external gate in GATE mode; synthetic SPAN in TRIG mode).
        // For DADSR in TRIG mode, SPAN starts counting once DELAY finishes.
        let effective_gate = match config.trig_mode {
            TrigMode::Gate => gate_high,
            TrigMode::Trig => {
                let high = self.span_remaining_us > 0;
                if !(config.model == Model::Dadsr && self.phase == Phase::Delay) {
                    self.span_remaining_us = self.span_remaining_us.saturating_sub(elapsed_us);
                }
                high
            }
        };

        // Advance the active model.
        match config.model {
            Model::Adsr => self.step_adsr(config, effective_gate, elapsed_us),
            Model::Ad => self.step_ad(config, effective_gate, elapsed_us, false),
            Model::Dadsr => self.step_dadsr(config, effective_gate, elapsed_us),
            Model::Vactrol => self.step_vactrol(config, effective_gate, elapsed_us),
            Model::Duck => self.step_duck(config, effective_gate, elapsed_us),
            Model::Bounce => self.step_bounce(config, elapsed_us),
            Model::Cycle => self.step_cycle(config, effective_gate, elapsed_us),
            Model::Step => self.step_ad(config, effective_gate, elapsed_us, true),
            Model::Double => self.step_double(config, effective_gate, elapsed_us),
        }

        // `DADSR` plays nothing yet while it waits out `DELAY`.
        let gate_played = effective_gate && self.phase != Phase::Delay;
        self.outputs(config.level_mv, mod_in_mv, gate_played)
    }

    /// Resets state cleanly when switching to another model.
    fn reset_to_model(&mut self, model: Model) {
        let rest = if model.rests_high() { 1.0 } else { 0.0 };
        self.model = model;
        self.phase = Phase::Idle;
        self.raw = rest;
        self.level = rest;
        self.start = rest;
        self.elapsed_us = 0;
        self.span_remaining_us = 0;
        self.step_index = 0;
        self.cycle_falling = false;
        self.vactrol_fast = 0.0;
        self.vactrol_slow = 0.0;
    }

    /// Starts (or retriggers) a cycle for `config.model`.
    fn trigger(&mut self, config: &Config) {
        let (was, waited_us) = (self.phase, self.elapsed_us);
        let rest = if config.model.rests_high() { 1.0 } else { 0.0 };
        if config.retrig == Retrig::Reset {
            self.raw = rest;
            self.level = rest;
            self.vactrol_fast = 0.0;
            self.vactrol_slow = 0.0;
        }
        self.start = self.raw;
        self.elapsed_us = 0;
        self.step_index = 0;
        self.cycle_falling = false;

        if config.trig_mode == TrigMode::Trig {
            self.span_remaining_us = config.span_us.clamp(MIN_TIME_US, MAX_TIME_US);
        } else {
            self.span_remaining_us = 0;
        }

        self.phase = match config.model {
            Model::Dadsr if config.delay_us > 0 => Phase::Delay,
            Model::Bounce => Phase::Bounce,
            Model::Cycle => Phase::Cycle,
            _ => Phase::Attack,
        };
        // `CONT` on a running `DADSR` does not wait its delay again: past
        // it, the attack goes on from the level reached; within it, the
        // delay counts on from the first trigger, so that triggers closer
        // than `DELAY` still open the envelope.
        if self.phase == Phase::Delay && config.retrig == Retrig::Continue {
            match was {
                Phase::Idle => {}
                Phase::Delay => self.elapsed_us = waited_us,
                _ => self.phase = Phase::Attack,
            }
        }
    }

    /// Marks the cycle complete and starts a fresh `EOC` pulse.
    fn finish_cycle(&mut self, rest: f32) {
        self.raw = rest;
        self.level = rest;
        self.phase = Phase::Idle;
        self.elapsed_us = 0;
        self.eoc_remaining_us = EOC_PULSE_US;
    }

    /// Classic `ADSR` (also shared by `DADSR` after its delay stage).
    fn step_adsr(&mut self, config: &Config, gate: bool, dt_us: u32) {
        let sustain = permille_to_f32(config.sustain);
        match self.phase {
            Phase::Idle => {
                self.raw = 0.0;
            }
            Phase::Attack => {
                if !gate {
                    self.start = self.raw;
                    self.elapsed_us = 0;
                    self.phase = Phase::Release;
                    self.step_adsr_release(config, dt_us);
                    return;
                }
                let dur = config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.raw = 1.0;
                    self.start = 1.0;
                    self.elapsed_us = 0;
                    self.phase = Phase::Decay;
                } else {
                    let u = progress(self.elapsed_us, dur);
                    self.raw = lerp(self.start, 1.0, bend(u, config.curve));
                }
            }
            Phase::Decay => {
                if !gate {
                    self.start = self.raw;
                    self.elapsed_us = 0;
                    self.phase = Phase::Release;
                    self.step_adsr_release(config, dt_us);
                    return;
                }
                let dur = config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.raw = sustain;
                    self.elapsed_us = 0;
                    self.phase = Phase::Sustain;
                } else {
                    let u = progress(self.elapsed_us, dur);
                    self.raw = lerp(1.0, sustain, bend(u, config.curve));
                }
            }
            Phase::Sustain => {
                self.raw = sustain;
                if !gate {
                    self.start = self.raw;
                    self.elapsed_us = 0;
                    self.phase = Phase::Release;
                }
            }
            Phase::Release => {
                self.step_adsr_release(config, dt_us);
                return;
            }
            _ => {
                self.phase = Phase::Idle;
                self.raw = 0.0;
            }
        }
        self.level = clamp01(self.raw);
    }

    fn step_adsr_release(&mut self, config: &Config, dt_us: u32) {
        let dur = config.release_us.clamp(MIN_TIME_US, MAX_TIME_US);
        self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
        if self.elapsed_us >= dur {
            self.finish_cycle(0.0);
        } else {
            let u = progress(self.elapsed_us, dur);
            self.raw = lerp(self.start, 0.0, bend(u, config.curve));
            self.level = clamp01(self.raw);
        }
    }

    /// `DADSR`: waits `DELAY`, cancels silently if gate drops during delay in `GATE` mode.
    fn step_dadsr(&mut self, config: &Config, gate: bool, dt_us: u32) {
        if self.phase == Phase::Delay {
            if config.trig_mode == TrigMode::Gate && !gate {
                self.raw = 0.0;
                self.level = 0.0;
                self.phase = Phase::Idle;
                self.elapsed_us = 0;
                return;
            }
            let dur = config.delay_us.min(MAX_TIME_US);
            self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
            if self.elapsed_us >= dur {
                self.elapsed_us = 0;
                self.start = self.raw;
                self.phase = Phase::Attack;
            }
            self.level = clamp01(self.raw);
            return;
        }
        self.step_adsr(config, gate, dt_us);
    }

    /// `AD` (and `STEP` when `quantise == true`).
    fn step_ad(&mut self, config: &Config, gate: bool, dt_us: u32, quantise: bool) {
        match self.phase {
            Phase::Idle => {
                self.raw = 0.0;
            }
            Phase::Attack => {
                let dur = config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.raw = 1.0;
                    self.start = 1.0;
                    self.elapsed_us = 0;
                    if config.hold_us > 0 || gate {
                        self.phase = Phase::Hold;
                    } else {
                        self.phase = Phase::Decay;
                    }
                } else {
                    let u = progress(self.elapsed_us, dur);
                    self.raw = lerp(self.start, 1.0, bend(u, config.curve));
                }
            }
            Phase::Hold => {
                self.raw = 1.0;
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= config.hold_us && !gate {
                    self.start = 1.0;
                    self.elapsed_us = 0;
                    self.phase = Phase::Decay;
                }
            }
            Phase::Decay => {
                let dur = config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.finish_cycle(0.0);
                    return;
                }
                let u = progress(self.elapsed_us, dur);
                self.raw = lerp(self.start, 0.0, bend(u, config.curve));
            }
            _ => {
                self.phase = Phase::Idle;
                self.raw = 0.0;
            }
        }
        let clamped = clamp01(self.raw);
        self.level = if quantise {
            quantise_steps(clamped, config.count)
        } else {
            clamped
        };
    }

    /// `VACTROL`: nonlinear strike, holds excitation while gate is high, then decays with dual constants.
    fn step_vactrol(&mut self, config: &Config, gate: bool, dt_us: u32) {
        let ring_norm = permille_to_f32(config.ring);
        let ring_mix = 0.45 * ring_norm;
        match self.phase {
            Phase::Idle => {
                self.raw = 0.0;
            }
            Phase::Attack => {
                let dur = config.vactrol_attack_us();
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.raw = 1.0;
                    self.vactrol_fast = 1.0 - ring_mix;
                    self.vactrol_slow = ring_mix;
                    self.elapsed_us = 0;
                    self.phase = if gate { Phase::Sustain } else { Phase::Decay };
                } else {
                    let u = progress(self.elapsed_us, dur);
                    // Vactrol LED charge is naturally brisk; SHAPE biases around +50 %.
                    let effective_curve = (config.curve / 2 + 50).clamp(-100, 100);
                    self.raw = lerp(self.start, 1.0, bend(u, effective_curve));
                }
            }
            Phase::Sustain => {
                self.raw = 1.0;
                self.vactrol_fast = 1.0 - ring_mix;
                self.vactrol_slow = ring_mix;
                if !gate {
                    self.elapsed_us = 0;
                    self.phase = Phase::Decay;
                }
            }
            Phase::Decay => {
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "microseconds up to 10_000_000 fit comfortably in f32"
                )]
                let decay = config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US) as f32;
                let curve_scale = exp2_outlined(-f32::from(config.curve.clamp(-100, 100)) * 0.008);
                let tau_fast = (decay * 0.25 * curve_scale).max(500.0);
                let tau_slow = (decay * (1.0 + 3.5 * ring_norm) * curve_scale).max(1_000.0);
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "tick duration is around 1_000 us"
                )]
                let dt = dt_us as f32;
                self.vactrol_fast *= exp2_outlined(-dt / (tau_fast * LN_2));
                self.vactrol_slow *= exp2_outlined(-dt / (tau_slow * LN_2));
                self.raw = clamp01(self.vactrol_fast + self.vactrol_slow);
                if self.raw < VACTROL_FLOOR {
                    self.vactrol_fast = 0.0;
                    self.vactrol_slow = 0.0;
                    self.finish_cycle(0.0);
                    return;
                }
            }
            _ => {
                self.phase = Phase::Idle;
                self.raw = 0.0;
            }
        }
        self.level = clamp01(self.raw);
    }

    /// `DUCK`: rests at 1.0, ducks down by `DEPTH` over `ATTACK`, holds while gate is high, recovers over `RELEASE`.
    fn step_duck(&mut self, config: &Config, gate: bool, dt_us: u32) {
        let floor = 1.0 - permille_to_f32(config.depth);
        match self.phase {
            Phase::Idle => {
                self.raw = 1.0;
            }
            Phase::Attack => {
                let dur = config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.raw = floor;
                    self.start = floor;
                    self.elapsed_us = 0;
                    self.phase = if gate { Phase::Sustain } else { Phase::Release };
                } else {
                    let u = progress(self.elapsed_us, dur);
                    self.raw = lerp(self.start, floor, bend(u, config.curve));
                }
            }
            Phase::Sustain => {
                self.raw = floor;
                if !gate {
                    self.start = floor;
                    self.elapsed_us = 0;
                    self.phase = Phase::Release;
                }
            }
            Phase::Release => {
                let dur = config.release_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.finish_cycle(1.0);
                    return;
                }
                let u = progress(self.elapsed_us, dur);
                self.raw = lerp(self.start, 1.0, bend(u, config.curve));
            }
            _ => {
                self.phase = Phase::Idle;
                self.raw = 1.0;
            }
        }
        self.level = clamp01(self.raw);
    }

    /// `BOUNCE`: `COUNT` parabolic arches with decreasing amplitude and gravity-scaled durations.
    fn step_bounce(&mut self, config: &Config, dt_us: u32) {
        if self.phase != Phase::Bounce {
            self.raw = 0.0;
            self.level = 0.0;
            return;
        }
        let total = config.count.clamp(1, 16);
        self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
        loop {
            let dur = config.bounce_duration_us(self.step_index);
            if self.elapsed_us >= dur {
                self.elapsed_us -= dur;
                self.step_index = self.step_index.saturating_add(1);
                if self.step_index >= total {
                    self.finish_cycle(0.0);
                    return;
                }
            } else {
                let u = progress(self.elapsed_us, dur);
                let peak = Config::bounce_peak(self.step_index, total);
                let arch = peak * bounce_arch(u, config.curve);
                // A retrigger under `CONT` starts where the previous cycle
                // was: the first arch falls from there until it overtakes
                // it, so the level never jumps (`start` is 0 otherwise).
                self.raw = if self.step_index == 0 {
                    arch.max(self.start * (1.0 - u))
                } else {
                    arch
                };
                self.level = clamp01(self.raw);
                return;
            }
        }
    }

    /// `CYCLE`: finite `1..=16` Attack/Decay cycles, or infinite (`COUNT_INF`) while gate is high.
    fn step_cycle(&mut self, config: &Config, gate: bool, dt_us: u32) {
        if self.phase != Phase::Cycle {
            self.raw = 0.0;
            self.level = 0.0;
            return;
        }
        let infinite = config.count >= COUNT_INF;
        let total = config.count.clamp(1, 16);
        let attack = config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US);
        let decay = config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US);

        self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
        if !self.cycle_falling {
            if self.elapsed_us >= attack {
                self.elapsed_us -= attack;
                self.cycle_falling = true;
                self.raw = 1.0;
                self.start = 1.0;
            } else {
                let u = progress(self.elapsed_us, attack);
                self.raw = lerp(self.start, 1.0, bend(u, config.curve));
                self.level = clamp01(self.raw);
                return;
            }
        }

        if self.cycle_falling {
            if self.elapsed_us >= decay {
                self.elapsed_us = 0;
                self.cycle_falling = false;
                self.start = 0.0;
                if infinite {
                    if !gate {
                        self.finish_cycle(0.0);
                        return;
                    }
                    self.raw = 0.0;
                } else {
                    self.step_index = self.step_index.saturating_add(1);
                    if self.step_index >= total {
                        self.finish_cycle(0.0);
                        return;
                    }
                    self.raw = 0.0;
                }
            } else {
                let u = progress(self.elapsed_us, decay);
                self.raw = lerp(1.0, 0.0, bend(u, config.curve));
            }
        }
        self.level = clamp01(self.raw);
    }

    /// `DOUBLE`: `Attack -> Break -> Surge -> 100 % -> (Sustain if gate) -> Decay`.
    fn step_double(&mut self, config: &Config, gate: bool, dt_us: u32) {
        let break_level = permille_to_f32(config.break_level);
        match self.phase {
            Phase::Idle => {
                self.raw = 0.0;
            }
            Phase::Attack => {
                let dur = config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.raw = break_level;
                    self.start = break_level;
                    self.elapsed_us = 0;
                    self.phase = Phase::Surge;
                } else {
                    let u = progress(self.elapsed_us, dur);
                    self.raw = lerp(self.start, break_level, bend(u, config.curve));
                }
            }
            Phase::Surge => {
                let dur = config.surge_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.raw = 1.0;
                    self.start = 1.0;
                    self.elapsed_us = 0;
                    self.phase = if gate { Phase::Sustain } else { Phase::Decay };
                } else {
                    let u = progress(self.elapsed_us, dur);
                    self.raw = lerp(self.start, 1.0, bend(u, config.curve));
                }
            }
            Phase::Sustain => {
                self.raw = 1.0;
                if !gate {
                    self.start = 1.0;
                    self.elapsed_us = 0;
                    self.phase = Phase::Decay;
                }
            }
            Phase::Decay => {
                let dur = config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US);
                self.elapsed_us = self.elapsed_us.saturating_add(dt_us);
                if self.elapsed_us >= dur {
                    self.finish_cycle(0.0);
                    return;
                }
                let u = progress(self.elapsed_us, dur);
                self.raw = lerp(self.start, 0.0, bend(u, config.curve));
            }
            _ => {
                self.phase = Phase::Idle;
                self.raw = 0.0;
            }
        }
        self.level = clamp01(self.raw);
    }

    /// Converts normalised level to the CV levels in millivolts.
    fn outputs(&self, level_mv: MilliVolts, mod_in_mv: MilliVolts, gate: bool) -> Outputs {
        let ceiling = level_mv.clamp(0, FULL_SCALE_MV);
        #[expect(
            clippy::cast_precision_loss,
            reason = "ceiling is at most 5_000, exact in f32"
        )]
        let scaled = clamp01(self.level) * ceiling as f32 + 0.5;
        #[expect(clippy::cast_possible_truncation, reason = "clamped within 0..=5_000")]
        let env_mv = (scaled as i32).clamp(0, ceiling);
        let inv_mv = ceiling - env_mv;
        let mod_wide = i64::from(mod_in_mv) * i64::from(env_mv) / i64::from(FULL_SCALE_MV);
        let mod_mv =
            MilliVolts::try_from(mod_wide.clamp(i64::from(OUT_MIN_MV), i64::from(OUT_MAX_MV)))
                .unwrap_or(0);
        let eoc_mv = if self.eoc_remaining_us > 0 {
            FULL_SCALE_MV
        } else {
            0
        };
        Outputs {
            env_mv,
            inv_mv,
            mod_mv,
            eoc_mv,
            gate_mv: if gate { FULL_SCALE_MV } else { 0 },
        }
    }
}

impl Default for Contour {
    fn default() -> Self {
        Self::new()
    }
}

/// Maps normalised progress `u` in `[0, 1]` through the continuous curve `curve`
/// (`-100` logarithmic / bulging to `+100` exponential / snappy, `0` linear).
#[inline(never)]
#[must_use]
pub fn bend(u: f32, curve: i16) -> f32 {
    let u = clamp01(u);
    let k = f32::from(curve.clamp(-100, 100)) * 0.06;
    if k.abs() < 0.01 {
        return u;
    }
    let denom = 1.0 - exp2_outlined(-k);
    if denom.abs() < 1e-6 {
        return u;
    }
    clamp01((1.0 - exp2_outlined(-k * u)) / denom)
}

/// Ballistic arch `0 -> 1 -> 0` for one bounce of `BOUNCE`.
#[must_use]
pub fn bounce_arch(u: f32, curve: i16) -> f32 {
    let u = clamp01(u);
    let parabola = clamp01(4.0 * u * (1.0 - u));
    bend(parabola, curve)
}

/// Quantises `level` in `[0, 1]` onto `count` discrete steps (`2..=16`), keeping
/// `0.0` at `0.0` and `1.0` at `1.0`.
#[must_use]
pub fn quantise_steps(level: f32, count: u8) -> f32 {
    let intervals = f32::from(count.clamp(2, 16) - 1);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped within 0..=15"
    )]
    let step = (clamp01(level) * intervals + 0.5) as u32;
    #[expect(
        clippy::cast_precision_loss,
        reason = "step is at most 15, exact in f32"
    )]
    let out = (step as f32 / intervals).min(1.0);
    out
}

/// Linear interpolation from `a` to `b` by `t`.
#[inline]
#[must_use]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Converts a thousandth (`0..=1_000`) to `[0.0, 1.0]`.
#[inline]
#[must_use]
pub fn permille_to_f32(value: u16) -> f32 {
    f32::from(value.min(1_000)) * 0.001
}

/// Clamps `x` to `[0.0, 1.0]` without propagating NaN.
#[inline]
#[must_use]
pub fn clamp01(x: f32) -> f32 {
    #[expect(
        clippy::manual_clamp,
        reason = "`max` then `min` compiles to two instructions and turns NaN into 0"
    )]
    x.max(0.0).min(1.0)
}

/// Normalised progress `elapsed / duration` in `[0.0, 1.0]`.
#[inline]
#[must_use]
fn progress(elapsed: u32, duration: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "durations up to 10_000_000 us have ample precision in f32"
    )]
    let ratio = elapsed as f32 / duration.max(1) as f32;
    clamp01(ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_ms(env: &mut Contour, cfg: &Config, gate: bool, mod_in: i32, ms: u32) -> Outputs {
        let mut out = Outputs::default();
        for _ in 0..ms {
            out = env.step(cfg, gate, mod_in, 1_000);
        }
        out
    }

    #[test]
    fn bend_endpoints_and_monotonicity() {
        for curve in [-100_i16, -50, 0, 40, 100] {
            assert!(bend(0.0, curve).abs() < 1e-4);
            assert!((bend(1.0, curve) - 1.0).abs() < 1e-4);
            let mut prev = 0.0;
            for i in 1..=20 {
                #[expect(clippy::cast_precision_loss, reason = "small loop index")]
                let u = i as f32 / 20.0;
                let y = bend(u, curve);
                assert!(y >= prev - 1e-5, "non-monotonic for curve {curve}");
                prev = y;
            }
        }
        // Positive curve rises faster at the start than linear; negative slower.
        assert!(bend(0.5, 80) > 0.65);
        assert!(bend(0.5, -80) < 0.35);
    }

    #[test]
    fn adsr_gate_lifecycle_and_eoc() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Adsr,
            attack_us: 20_000,
            decay_us: 30_000,
            sustain: 500,
            release_us: 40_000,
            curve: 0,
            ..Config::default()
        };
        let out = run_ms(&mut env, &cfg, true, 2_000, 20);
        assert_eq!(out.env_mv, 5_000);
        assert_eq!(out.inv_mv, 0);
        assert_eq!(out.mod_mv, 2_000);
        assert_eq!(env.phase(), Phase::Decay);

        let out = run_ms(&mut env, &cfg, true, 2_000, 35);
        assert_eq!(env.phase(), Phase::Sustain);
        assert_eq!(out.env_mv, 2_500);
        assert_eq!(out.inv_mv, 2_500);
        assert_eq!(out.mod_mv, 1_000);

        let out = run_ms(&mut env, &cfg, false, 2_000, 41);
        assert_eq!(env.phase(), Phase::Idle);
        assert_eq!(out.env_mv, 0);
        assert_eq!(out.eoc_mv, FULL_SCALE_MV);

        // EOC pulse ends after 5 ms.
        let out = run_ms(&mut env, &cfg, false, 2_000, 5);
        assert_eq!(out.eoc_mv, 0);
    }

    #[test]
    fn adsr_trig_mode_holds_for_span() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Adsr,
            attack_us: 10_000,
            decay_us: 10_000,
            sustain: 600,
            release_us: 20_000,
            trig_mode: TrigMode::Trig,
            span_us: 50_000,
            curve: 0,
            ..Config::default()
        };
        // Short 2 ms trigger pulse starts the synthetic 50 ms gate.
        run_ms(&mut env, &cfg, true, 0, 2);
        let mid = run_ms(&mut env, &cfg, false, 0, 30);
        assert_eq!(env.phase(), Phase::Sustain);
        assert_eq!(mid.env_mv, 3_000);

        // After 50 ms total, release runs for 20 ms then hits Idle + EOC.
        run_ms(&mut env, &cfg, false, 0, 22);
        assert_eq!(env.phase(), Phase::Release);
        let done = run_ms(&mut env, &cfg, false, 0, 25);
        assert_eq!(env.phase(), Phase::Idle);
        assert_eq!(done.env_mv, 0);
    }

    #[test]
    fn retrig_modes_continue_reset_and_off() {
        let base = Config {
            model: Model::Ad,
            attack_us: 10_000,
            hold_us: 0,
            decay_us: 100_000,
            curve: 0,
            trig_mode: TrigMode::Trig,
            span_us: 1_000,
            ..Config::default()
        };

        // Continue: restarts from current level without dropping to zero.
        let mut env = Contour::new();
        run_ms(&mut env, &base, true, 0, 10);
        run_ms(&mut env, &base, false, 0, 50); // ~50 % down
        let before = env.level();
        assert!(before > 0.4 && before < 0.6);
        let re = env.step(&base, true, 0, 1_000);
        assert!(re.env_mv >= 2_000, "continue retrig must not jump to zero");

        // Reset: drops back near zero on the retrigger tick.
        let reset_cfg = Config {
            retrig: Retrig::Reset,
            ..base
        };
        let mut env = Contour::new();
        run_ms(&mut env, &reset_cfg, true, 0, 10);
        run_ms(&mut env, &reset_cfg, false, 0, 50);
        let re = env.step(&reset_cfg, true, 0, 1_000);
        assert!(re.env_mv < 1_000, "reset retrig starts from 0");

        // Off: ignores retrigger while decaying.
        let off_cfg = Config {
            retrig: Retrig::Off,
            ..base
        };
        let mut env = Contour::new();
        run_ms(&mut env, &off_cfg, true, 0, 10);
        run_ms(&mut env, &off_cfg, false, 0, 50);
        assert_eq!(env.phase(), Phase::Decay);
        env.step(&off_cfg, true, 0, 1_000);
        assert_eq!(env.phase(), Phase::Decay);
    }

    /// The ticks, out of `ticks` of 1 ms with a gate high on the first
    /// `held`, during which the gate output is high.
    fn gate_ticks(cfg: &Config, held: u32, ticks: u32) -> (Option<u32>, Option<u32>) {
        let mut env = Contour::new();
        let (mut first, mut last) = (None, None);
        for tick in 0..ticks {
            let out = env.step(cfg, tick < held, 0, 1_000);
            assert!(out.gate_mv == 0 || out.gate_mv == FULL_SCALE_MV);
            if out.gate_mv == FULL_SCALE_MV {
                first.get_or_insert(tick);
                last = Some(tick);
            }
        }
        (first, last)
    }

    #[test]
    fn the_gate_output_is_the_gate_played() {
        let gate = Config {
            release_us: 50_000,
            ..Config::default()
        };
        // `MODE GATE`: the gate in, whatever the release does after it.
        assert_eq!(gate_ticks(&gate, 10, 100), (Some(0), Some(9)));
        // `SPAN` or `SYNC`: a pulse of one tick opens a gate of the span.
        let span = Config {
            trig_mode: TrigMode::Trig,
            span_us: 20_000,
            ..gate
        };
        assert_eq!(gate_ticks(&span, 1, 100), (Some(0), Some(19)));
        // `DADSR`: it opens once `DELAY` is over, with the attack.
        let delayed = Config {
            model: Model::Dadsr,
            delay_us: 5_000,
            ..span
        };
        let (first, last) = gate_ticks(&delayed, 1, 100);
        assert!(
            matches!(first, Some(4..=5)),
            "after the 5 ms delay: {first:?}"
        );
        // The span counts from the tick after the delay's last, within one.
        let held = last.zip(first).map(|(l, f)| l - f + 1);
        assert!(matches!(held, Some(20 | 21)), "the span: {held:?}");
        // `DUCK` never rests at zero; its gate still closes with the span.
        let duck = Config {
            model: Model::Duck,
            ..span
        };
        assert_eq!(gate_ticks(&duck, 1, 100), (Some(0), Some(19)));
    }

    #[test]
    fn a_continued_retrigger_on_dadsr_does_not_wait_its_delay_again() {
        let cfg = Config {
            model: Model::Dadsr,
            delay_us: 20_000,
            trig_mode: TrigMode::Trig,
            span_us: 100_000,
            ..Config::default()
        };
        // Past its delay, `CONT` goes on from the attack, its gate held.
        let mut env = Contour::new();
        env.step(&cfg, true, 0, 1_000);
        run_ms(&mut env, &cfg, false, 0, 40);
        assert_ne!(env.phase(), Phase::Delay);
        let out = env.step(&cfg, true, 0, 1_000);
        assert_eq!(env.phase(), Phase::Attack);
        assert_eq!(out.gate_mv, FULL_SCALE_MV);
        // Triggers closer than the delay: it still opens, counted from the first.
        let mut env = Contour::new();
        let mut opened = None;
        for tick in 0..30 {
            env.step(&cfg, tick % 5 == 0, 0, 1_000);
            if env.phase() != Phase::Delay {
                opened.get_or_insert(tick);
            }
        }
        assert!(matches!(opened, Some(19..=21)), "opened at {opened:?}");
        // `RESET` starts it all again, the delay too.
        let reset = Config {
            retrig: Retrig::Reset,
            ..cfg
        };
        let mut env = Contour::new();
        env.step(&reset, true, 0, 1_000);
        run_ms(&mut env, &reset, false, 0, 40);
        env.step(&reset, true, 0, 1_000);
        assert_eq!(env.phase(), Phase::Delay);
    }

    #[test]
    fn dadsr_cancels_silently_if_gate_drops_during_delay() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Dadsr,
            delay_us: 50_000,
            attack_us: 10_000,
            trig_mode: TrigMode::Gate,
            ..Config::default()
        };
        run_ms(&mut env, &cfg, true, 0, 20);
        assert_eq!(env.phase(), Phase::Delay);
        let out = run_ms(&mut env, &cfg, false, 0, 5);
        assert_eq!(env.phase(), Phase::Idle);
        assert_eq!(out.eoc_mv, 0, "cancelled delay must not fire EOC");
    }

    #[test]
    fn vactrol_holds_on_gate_and_rings_with_dual_tail() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Vactrol,
            strike: 800,
            decay_us: 60_000,
            ring: 800,
            trig_mode: TrigMode::Gate,
            ..Config::default()
        };
        run_ms(&mut env, &cfg, true, 0, 50);
        assert_eq!(env.phase(), Phase::Sustain);
        assert!((env.level() - 1.0).abs() < 1e-4);

        // Release: decays first rapidly then with a lingering tail.
        run_ms(&mut env, &cfg, false, 0, 60);
        let mid = env.level();
        assert!(mid > 0.05 && mid < 0.6, "ringing tail present: {mid}");
        run_ms(&mut env, &cfg, false, 0, 2_000);
        assert_eq!(env.phase(), Phase::Idle);
    }

    #[test]
    fn duck_rests_high_and_dips_by_depth() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Duck,
            depth: 800,
            attack_us: 10_000,
            release_us: 20_000,
            curve: 0,
            ..Config::default()
        };
        let idle = env.step(&cfg, false, 0, 1_000);
        assert_eq!(idle.env_mv, 5_000);
        let dipped = run_ms(&mut env, &cfg, true, 0, 15);
        assert_eq!(dipped.env_mv, 1_000);
        let recovered = run_ms(&mut env, &cfg, false, 0, 25);
        assert_eq!(recovered.env_mv, 5_000);
        assert_eq!(env.phase(), Phase::Idle);
    }

    #[test]
    fn bounce_produces_multiple_arches_then_eoc() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Bounce,
            decay_us: 40_000,
            gravity: 750,
            count: 4,
            ..Config::default()
        };
        let mut peaks = 0;
        let mut was_above = false;
        let mut saw_eoc = false;
        for tick in 0..300 {
            let out = env.step(&cfg, tick == 0, 0, 1_000);
            let above = out.env_mv > 500;
            if above && !was_above {
                peaks += 1;
            }
            was_above = above;
            if out.eoc_mv > 0 {
                saw_eoc = true;
            }
        }
        assert_eq!(peaks, 4);
        assert!(saw_eoc);
        assert_eq!(env.phase(), Phase::Idle);
    }

    #[test]
    fn cycle_finite_and_infinite_counts() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Cycle,
            attack_us: 10_000,
            decay_us: 10_000,
            count: 3,
            curve: 0,
            ..Config::default()
        };
        let mut eoc = false;
        for tick in 0..80 {
            let out = env.step(&cfg, tick == 0, 0, 1_000);
            if out.eoc_mv > 0 {
                eoc = true;
            }
        }
        assert!(eoc);
        assert_eq!(env.phase(), Phase::Idle);

        // Infinite while gate stays high.
        let inf = Config {
            count: COUNT_INF,
            ..cfg
        };
        run_ms(&mut env, &inf, true, 0, 120);
        assert_eq!(env.phase(), Phase::Cycle);
        run_ms(&mut env, &inf, false, 0, 30);
        assert_eq!(env.phase(), Phase::Idle);
    }

    #[test]
    fn step_quantises_to_discrete_levels() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Step,
            attack_us: 40_000,
            hold_us: 0,
            decay_us: 40_000,
            count: 5,
            curve: 0,
            trig_mode: TrigMode::Trig,
            span_us: 1_000,
            ..Config::default()
        };
        for tick in 0..90 {
            let out = env.step(&cfg, tick == 0, 0, 1_000);
            // 5 steps over 5000 mV => multiples of 1250 mV.
            assert_eq!(out.env_mv % 1_250, 0, "unexpected level {}", out.env_mv);
        }
    }

    #[test]
    fn double_reaches_its_break_then_surges_then_decays() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Double,
            attack_us: 20_000,
            break_level: 400,
            surge_us: 20_000,
            decay_us: 20_000,
            curve: 0,
            trig_mode: TrigMode::Trig,
            span_us: 1_000,
            ..Config::default()
        };
        let at_break = run_ms(&mut env, &cfg, true, 0, 20);
        assert_eq!(at_break.env_mv, 2_000);
        assert_eq!(env.phase(), Phase::Surge);
        let at_full = run_ms(&mut env, &cfg, false, 0, 20);
        assert_eq!(at_full.env_mv, 5_000);
        assert_eq!(env.phase(), Phase::Decay);
        let done = run_ms(&mut env, &cfg, false, 0, 21);
        assert_eq!(done.env_mv, 0);
        assert_eq!(env.phase(), Phase::Idle);
    }

    /// The extreme `ENV` reaches over `ms` ticks: the highest, or the lowest
    /// for `DUCK`, which dips from its rest.
    fn extreme_ms(env: &mut Contour, cfg: &Config, gate: bool, ms: u32) -> i32 {
        let dips = cfg.model.rests_high();
        let mut extreme = if dips { i32::MAX } else { i32::MIN };
        for _ in 0..ms {
            let env_mv = env.step(cfg, gate, 0, 1_000).env_mv;
            extreme = if dips {
                extreme.min(env_mv)
            } else {
                extreme.max(env_mv)
            };
        }
        extreme
    }

    #[test]
    fn a_short_gate_lets_the_attack_complete() {
        // A 5 ms trigger from a sequencer or a kick, in the default `MODE
        // GATE`: the gate only lengthens the hold, it never cuts the attack
        // short (what VACTROL already did).
        for (model, full) in [
            (Model::Ad, 5_000),
            (Model::Step, 5_000),
            (Model::Duck, 1_000),
            (Model::Double, 5_000),
        ] {
            let mut env = Contour::new();
            let cfg = Config {
                model,
                attack_us: 50_000,
                surge_us: 20_000,
                decay_us: 50_000,
                release_us: 50_000,
                curve: 0,
                ..Config::default()
            };
            let during_gate = extreme_ms(&mut env, &cfg, true, 5);
            let after = extreme_ms(&mut env, &cfg, false, 100);
            let reached = if model.rests_high() {
                during_gate.min(after)
            } else {
                during_gate.max(after)
            };
            assert_eq!(reached, full, "{model:?} reaches its full attack");
        }
    }

    #[test]
    fn a_continued_retrigger_on_bounce_starts_from_the_current_level() {
        // `RETRIG CONT` promises no click: the first arch rises from where
        // the previous one was, not from 0 V.
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Bounce,
            decay_us: 400_000,
            count: 4,
            curve: 0,
            ..Config::default()
        };
        let mut before = env.step(&cfg, true, 0, 1_000).env_mv;
        let mut ticks = 0;
        while before < 2_000 && ticks < 400 {
            before = env.step(&cfg, false, 0, 1_000).env_mv;
            ticks += 1;
        }
        assert!(before >= 2_000, "the first arch rises past 2 V");
        let after = env.step(&cfg, true, 0, 1_000).env_mv;
        assert!(
            (after - before).abs() <= 100,
            "retriggered at {before} mV, jumped to {after} mV"
        );
    }

    #[test]
    fn two_quadrant_vca_preserves_sign_and_scales_with_level() {
        let mut env = Contour::new();
        let cfg = Config {
            model: Model::Adsr,
            attack_us: 1_000,
            decay_us: 1_000,
            sustain: 500,
            level_mv: 5_000,
            ..Config::default()
        };
        let pos = run_ms(&mut env, &cfg, true, 4_000, 10);
        assert_eq!(pos.mod_mv, 2_000);
        let neg = env.step(&cfg, true, -2_000, 1_000);
        assert_eq!(neg.mod_mv, -1_000);
    }
}
