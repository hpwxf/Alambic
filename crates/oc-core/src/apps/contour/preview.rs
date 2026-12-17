//! Theoretical silhouette, highlighted segment and live playhead sampling
//! for `CONTOUR`'s screen picture (journal/D-066).
//!
//! Uses square-root time compression (`exp2(0.5 * log2(t))`) so that a 5 ms
//! attack stays visible beside a 2 s release, while computing the live
//! playhead from the exact same segment layout. Kept compact (one sampling
//! loop, no `[f32; N]` scratch buffer) for ITCM and stack budgets (D-038).

use oc_dsp::approx::{exp2_outlined, log2};

use super::engine::{
    COUNT_INF, Config, Contour, FULL_SCALE_MV, MAX_TIME_US, MIN_TIME_US, Model, Phase, TrigMode,
    bend, bounce_arch, clamp01, lerp, permille_to_f32, quantise_steps,
};

/// Which part of the contour is currently selected on the panel, so the view
/// can bold and underline it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    /// No specific segment (e.g. `MODEL`, `MODE`, `RETRIG`, `SYNC`).
    None,
    /// Pre-attack delay (`DADSR`).
    Delay,
    /// Attack or strike stage.
    Attack,
    /// Hold plateau (`AD`, `STEP`).
    Hold,
    /// Decay stage (`ADSR`, `AD`, `DADSR`, `VACTROL`, `BOUNCE`, `CYCLE`, `STEP`, `DOUBLE`).
    Decay,
    /// Sustain plateau (`ADSR`, `DADSR`, `DUCK`, `SPAN`).
    Sustain,
    /// Release / recovery stage (`ADSR`, `DADSR`, `DUCK`).
    Release,
    /// Second stage of `DOUBLE` (`BREAK` / `SURGE`).
    Surge,
    /// Whole curve (`SHAPE`, `LEVEL`, `GRAVITY`, `COUNT`, `RING`, `DEPTH`).
    All,
}

/// Inclusive column range on the silhouette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnSpan {
    /// First highlighted column (0-based).
    pub start: usize,
    /// Last highlighted column (0-based, inclusive).
    pub end: usize,
}

/// Precomputed silhouette data for `N` columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Silhouette<const N: usize> {
    /// Height per column in thousandths of full scale (`0..=1_000`), already
    /// scaled by `LEVEL / 5 V`.
    pub heights: [u16; N],
    /// Highlighted column span for the selected setting, if any.
    pub highlight: Option<ColumnSpan>,
    /// Live playhead column when the envelope is running.
    pub playhead: Option<usize>,
    /// Column where the sustain hold ends (for a subtle marker on gated models).
    pub sustain_end: Option<usize>,
}

/// Piecewise or procedural layout shared between silhouette evaluation,
/// highlight placement and live playhead tracking.
struct Layout {
    /// The staged models' stages, in order, their ends placed (unused by
    /// `BOUNCE` and `CYCLE`).
    stages: [Stage; MAX_STAGES],
    /// How many of [`Self::stages`] the model has.
    len: usize,
    /// `CYCLE`'s split between its rise and its fall in one cycle.
    split: f32,
    /// Optional per-bounce cumulative weights (used only by `BOUNCE`).
    bounce_weights: [f32; 16],
    bounce_total: f32,
    /// Cycle count shown on screen (`1..=16`, 4 for `INF`).
    shown_cycles: u8,
    /// Highlighted normalised range `(start, end)` if any.
    hi: Option<(f32, f32)>,
    /// Live playhead normalised position if running.
    playhead: Option<f32>,
    /// Sustain end normalised position if applicable.
    sustain_end: Option<f32>,
}

/// The most stages a staged model has: `DADSR`'s five.
const MAX_STAGES: usize = 5;

/// How a stage's height runs from its start to its end.
#[derive(Debug, Clone, Copy)]
enum Curve {
    /// Level at `from` throughout.
    Flat,
    /// From `from` to `to`, bent by the curve.
    Bend(i16),
    /// `VACTROL`'s two-constant tail.
    Vactrol,
}

/// Where the playhead stands while a stage runs.
#[derive(Debug, Clone, Copy)]
enum Timing {
    /// Its elapsed time over this duration, in microseconds.
    Along(u32),
    /// Its middle, for a plateau of no set length.
    Middle,
}

/// The heights a stage runs between, in fractions of full scale.
#[derive(Debug, Clone, Copy)]
struct Heights {
    /// At the stage's start.
    from: f32,
    /// At its end.
    to: f32,
}

impl Heights {
    /// From `from` to `to`.
    const fn ramp(from: f32, to: f32) -> Self {
        Self { from, to }
    }

    /// A plateau at `level`.
    const fn flat(level: f32) -> Self {
        Self {
            from: level,
            to: level,
        }
    }
}

/// One stage of a staged model: its share of the width, the heights it
/// spans, the phase that plays it and the setting that highlights it.
#[derive(Debug, Clone, Copy)]
struct Stage {
    /// Visual weight, before the stages share the width.
    weight: f32,
    /// Normalised end, once the stages share the width.
    end: f32,
    /// The heights it runs between.
    heights: Heights,
    /// How the height runs between them.
    curve: Curve,
    /// The phase that plays it, if any.
    phase: Option<Phase>,
    /// Where the playhead stands while it plays.
    timing: Timing,
    /// The setting that highlights it.
    highlight: Highlight,
}

impl Stage {
    /// A stage of `weight`, not yet placed.
    const fn new(
        weight: f32,
        heights: Heights,
        curve: Curve,
        phase: Phase,
        timing: Timing,
        highlight: Highlight,
    ) -> Self {
        Self {
            weight,
            end: 0.0,
            heights,
            curve,
            phase: Some(phase),
            timing,
            highlight,
        }
    }

    /// The empty stage at the start of a model without `DELAY`, so that
    /// every model's stages start at `0.0`.
    const START: Self = Self {
        weight: 0.0,
        end: 0.0,
        heights: Heights::flat(0.0),
        curve: Curve::Flat,
        phase: None,
        timing: Timing::Middle,
        highlight: Highlight::None,
    };
}

/// Compressed visual weight of a duration in microseconds: proportional to
/// `sqrt(ms)`, floored so no non-zero stage vanishes.
#[inline(never)]
fn visual_weight(micros: u32) -> f32 {
    if micros == 0 {
        return 0.0;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "microseconds up to 10_000_000 fit comfortably in f32"
    )]
    let ms = (micros as f32 * 0.001).max(0.5);
    exp2_outlined(0.5 * log2(ms)).max(1.0)
}

/// [`visual_weight`] of a stage's duration within the engine's bounds.
#[inline(never)]
fn stage_weight(micros: u32) -> f32 {
    visual_weight(micros.clamp(MIN_TIME_US, MAX_TIME_US))
}

/// Visual weight of a sustain plateau: a fixed fraction of the active stages
/// under `MODE GATE`, or `SPAN` under `MODE SPAN` or `SYNC`.
fn sustain_weight(config: &Config, other_weight: f32) -> f32 {
    match config.trig_mode {
        TrigMode::Gate => (other_weight * 0.28).max(4.0),
        TrigMode::Trig => stage_weight(config.span_us),
    }
}

/// Converts a normalised `t` in `[0.0, 1.0]` to a column index in `0..N`.
fn x_to_col(t: f32, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "screen width is around 116 columns"
    )]
    let scaled = clamp01(t) * (len - 1) as f32 + 0.5;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..len"
    )]
    let col = (scaled as usize).min(len - 1);
    col
}

/// Fraction of a timed stage elapsed in `[0.0, 1.0]`.
fn stage_frac(elapsed_us: u32, duration_us: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "durations fit comfortably in f32"
    )]
    let frac = elapsed_us as f32 / duration_us.max(MIN_TIME_US) as f32;
    clamp01(frac)
}

/// The playhead `env`'s elapsed time into a stage of `duration_us`
/// places between `a` and `b`.
#[inline(never)]
fn along(env: &Contour, a: f32, b: f32, duration_us: u32) -> f32 {
    lerp(a, b, stage_frac(env.stage_elapsed_us(), duration_us))
}

/// Normalised progress `(x - a) / (b - a)` across a segment `[a, b]`.
#[inline(never)]
fn seg_bend(x: f32, a: f32, b: f32, curve: i16) -> f32 {
    bend((x - a) / (b - a).max(1e-5), curve)
}

/// Computes stage boundaries, highlight range and playhead once for `config`.
#[inline(never)]
fn build_layout(config: &Config, contour: Option<&Contour>, highlight: Highlight) -> Layout {
    let mut layout = Layout {
        stages: [Stage::START; MAX_STAGES],
        len: 0,
        split: 0.0,
        bounce_weights: [0.0; 16],
        bounce_total: 1.0,
        shown_cycles: 1,
        hi: None,
        playhead: None,
        sustain_end: None,
    };
    let stages = match config.model {
        Model::Bounce | Model::Cycle => {
            fill_repeating_layout(&mut layout, config, contour, highlight);
            return layout;
        }
        Model::Adsr => adsr(config, 0.0),
        Model::Dadsr => adsr(config, visual_weight(config.delay_us)),
        Model::Ad | Model::Step => ad(config),
        Model::Vactrol => vactrol(config),
        Model::Duck => duck(config),
        Model::Double => double(config),
    };
    place(&mut layout, stages, contour, highlight);
    layout
}

/// A staged model's stages, before they share the width.
#[derive(Debug, Clone, Copy)]
struct Stages {
    /// The stages in order, the unused ones at the end and empty.
    list: [Stage; MAX_STAGES],
    /// The one ending at the sustain marker, if any.
    sustain: Option<usize>,
    /// The highlight `ALL` stands for: the whole curve, or one stage.
    all_as: Highlight,
}

impl Stages {
    /// `list`'s stages, `ALL` the whole curve, no sustain marker.
    const fn plain(list: [Stage; MAX_STAGES]) -> Self {
        Self {
            list,
            sustain: None,
            all_as: Highlight::All,
        }
    }
}

/// `ADSR`'s stages, after a delay of visual weight `wait`.
fn adsr(config: &Config, wait: f32) -> Stages {
    let attack = stage_weight(config.attack_us);
    let decay = stage_weight(config.decay_us);
    let release = stage_weight(config.release_us);
    let sustain = sustain_weight(config, wait + attack + decay + release);
    let level = permille_to_f32(config.sustain);
    let curve = Curve::Bend(config.curve);
    let delay_highlight = if wait > 0.0 {
        Highlight::Delay
    } else {
        Highlight::None
    };
    Stages {
        list: [
            Stage::new(
                wait,
                Heights::flat(0.0),
                Curve::Flat,
                Phase::Delay,
                Timing::Along(config.delay_us),
                delay_highlight,
            ),
            Stage::new(
                attack,
                Heights::ramp(0.0, 1.0),
                curve,
                Phase::Attack,
                Timing::Along(config.attack_us),
                Highlight::Attack,
            ),
            Stage::new(
                decay,
                Heights::ramp(1.0, level),
                curve,
                Phase::Decay,
                Timing::Along(config.decay_us),
                Highlight::Decay,
            ),
            Stage::new(
                sustain,
                Heights::flat(level),
                Curve::Flat,
                Phase::Sustain,
                Timing::Middle,
                Highlight::Sustain,
            ),
            Stage::new(
                release,
                Heights::ramp(level, 0.0),
                curve,
                Phase::Release,
                Timing::Along(config.release_us),
                Highlight::Release,
            ),
        ],
        sustain: Some(3),
        all_as: Highlight::All,
    }
}

/// `AD`'s and `STEP`'s stages: attack, hold, decay.
fn ad(config: &Config) -> Stages {
    let curve = Curve::Bend(config.curve);
    let hold = if config.hold_us > 0 {
        Timing::Along(config.hold_us)
    } else {
        Timing::Middle
    };
    Stages::plain([
        Stage::START,
        Stage::new(
            stage_weight(config.attack_us),
            Heights::ramp(0.0, 1.0),
            curve,
            Phase::Attack,
            Timing::Along(config.attack_us),
            Highlight::Attack,
        ),
        Stage::new(
            visual_weight(config.hold_us),
            Heights::flat(1.0),
            Curve::Flat,
            Phase::Hold,
            hold,
            Highlight::Hold,
        ),
        Stage::new(
            stage_weight(config.decay_us),
            Heights::ramp(1.0, 0.0),
            curve,
            Phase::Decay,
            Timing::Along(config.decay_us),
            Highlight::Decay,
        ),
        Stage::START,
    ])
}

/// `VACTROL`'s stages: its strike, the instant it peaks, its tail.
fn vactrol(config: &Config) -> Stages {
    let attack_us = config.vactrol_attack_us();
    let ring_norm = permille_to_f32(config.ring);
    #[expect(
        clippy::cast_precision_loss,
        reason = "decay_us fits in f32 for preview scaling"
    )]
    let d = config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US) as f32;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to MAX_TIME_US * 4"
    )]
    let tail_us = ((d * (1.2 + 2.5 * ring_norm)).min(40_000_000.0) as u32).max(MIN_TIME_US);
    let effective = (config.curve / 2 + 50).clamp(-100, 100);
    Stages {
        list: [
            Stage::START,
            Stage::new(
                visual_weight(attack_us),
                Heights::ramp(0.0, 1.0),
                Curve::Bend(effective),
                Phase::Attack,
                Timing::Along(attack_us),
                Highlight::Attack,
            ),
            Stage::new(
                0.0,
                Heights::flat(1.0),
                Curve::Flat,
                Phase::Sustain,
                Timing::Middle,
                Highlight::None,
            ),
            Stage::new(
                visual_weight(tail_us),
                Heights::ramp(1.0, 0.0),
                Curve::Vactrol,
                Phase::Decay,
                Timing::Along(tail_us),
                Highlight::Decay,
            ),
            Stage::START,
        ],
        sustain: None,
        all_as: Highlight::Decay,
    }
}

/// `DUCK`'s stages: down to the floor, held there, back up.
fn duck(config: &Config) -> Stages {
    let attack = stage_weight(config.attack_us);
    let release = stage_weight(config.release_us);
    let sustain = sustain_weight(config, attack + release);
    let floor = 1.0 - permille_to_f32(config.depth);
    let curve = Curve::Bend(config.curve);
    Stages {
        list: [
            Stage::START,
            Stage::new(
                attack,
                Heights::ramp(1.0, floor),
                curve,
                Phase::Attack,
                Timing::Along(config.attack_us),
                Highlight::Attack,
            ),
            Stage::new(
                sustain,
                Heights::flat(floor),
                Curve::Flat,
                Phase::Sustain,
                Timing::Middle,
                Highlight::Sustain,
            ),
            Stage::new(
                release,
                Heights::ramp(floor, 1.0),
                curve,
                Phase::Release,
                Timing::Along(config.release_us),
                Highlight::Release,
            ),
            Stage::START,
        ],
        sustain: Some(2),
        all_as: Highlight::All,
    }
}

/// `DOUBLE`'s stages: to the break, the surge to the top, held there
/// under `MODE GATE`, the decay.
fn double(config: &Config) -> Stages {
    let attack = stage_weight(config.attack_us);
    let surge = stage_weight(config.surge_us);
    let decay = stage_weight(config.decay_us);
    let held = if config.trig_mode == TrigMode::Gate {
        (attack + surge + decay) * 0.16
    } else {
        0.0
    };
    let level = permille_to_f32(config.break_level);
    let curve = Curve::Bend(config.curve);
    Stages {
        list: [
            Stage::START,
            Stage::new(
                attack,
                Heights::ramp(0.0, level),
                curve,
                Phase::Attack,
                Timing::Along(config.attack_us),
                Highlight::Attack,
            ),
            Stage::new(
                surge,
                Heights::ramp(level, 1.0),
                curve,
                Phase::Surge,
                Timing::Along(config.surge_us),
                Highlight::Surge,
            ),
            Stage::new(
                held,
                Heights::flat(1.0),
                Curve::Flat,
                Phase::Sustain,
                Timing::Middle,
                Highlight::None,
            ),
            Stage::new(
                decay,
                Heights::ramp(1.0, 0.0),
                curve,
                Phase::Decay,
                Timing::Along(config.decay_us),
                Highlight::Decay,
            ),
        ],
        sustain: (held > 0.0).then_some(3),
        all_as: Highlight::All,
    }
}

/// Shares the width among `stages` by weight, then places the highlight,
/// the playhead and the sustain marker on them.
#[inline(never)]
fn place(
    layout: &mut Layout,
    Stages {
        list: mut stages,
        sustain,
        all_as,
    }: Stages,
    contour: Option<&Contour>,
    highlight: Highlight,
) {
    let len = stages
        .iter()
        .rposition(|stage| stage.phase.is_some())
        .map_or(0, |last| last + 1);
    let total = stages[..len]
        .iter()
        .fold(0.0, |sum, stage| sum + stage.weight)
        .max(1.0);
    let mut sum = 0.0;
    for stage in &mut stages[..len] {
        sum += stage.weight;
        stage.end = sum / total;
    }
    let wanted = if highlight == Highlight::All {
        all_as
    } else {
        highlight
    };
    let phase = contour.map(Contour::phase);
    let mut start = 0.0;
    for stage in &stages[..len] {
        if wanted == Highlight::All {
            layout.hi = Some((0.0, 1.0));
        } else if wanted != Highlight::None && stage.highlight == wanted {
            layout.hi = Some((start, stage.end));
        }
        if let Some(env) = contour
            && stage.phase.is_some()
            && stage.phase == phase
        {
            layout.playhead = Some(match stage.timing {
                Timing::Along(duration_us) => along(env, start, stage.end, duration_us),
                Timing::Middle => f32::midpoint(start, stage.end),
            });
        }
        start = stage.end;
    }
    layout.sustain_end = sustain.map(|index| stages[index].end);
    layout.stages = stages;
    layout.len = len;
}

fn fill_repeating_layout(
    layout: &mut Layout,
    config: &Config,
    contour: Option<&Contour>,
    highlight: Highlight,
) {
    if config.model == Model::Bounce {
        let count = config.count.clamp(1, 16);
        let mut total = 0.0_f32;
        for (i, slot) in layout
            .bounce_weights
            .iter_mut()
            .enumerate()
            .take(usize::from(count))
        {
            #[expect(clippy::cast_possible_truncation, reason = "i < 16")]
            let dur = config.bounce_duration_us(i as u8);
            #[expect(clippy::cast_precision_loss, reason = "durations fit in f32")]
            let w = dur as f32;
            *slot = w;
            total += w;
        }
        layout.bounce_total = total.max(1.0);
        layout.hi = match highlight {
            Highlight::Decay | Highlight::All => Some((0.0, 1.0)),
            _ => None,
        };
        layout.playhead = contour
            .filter(|env| env.phase() == Phase::Bounce)
            .map(|env| {
                let idx = usize::from(env.step_index().min(count - 1));
                let mut before = 0.0_f32;
                for &w in layout.bounce_weights.iter().take(idx) {
                    before += w;
                }
                #[expect(clippy::cast_precision_loss, reason = "elapsed_us fits in f32")]
                let elapsed = env.stage_elapsed_us() as f32;
                (before + elapsed.min(layout.bounce_weights[idx])) / layout.bounce_total
            });
    } else {
        let shown = if config.count >= COUNT_INF {
            4_u8
        } else {
            config.count.clamp(1, 16)
        };
        layout.shown_cycles = shown;
        let w1 = stage_weight(config.attack_us);
        let w2 = stage_weight(config.decay_us);
        let split = w1 / (w1 + w2).max(1.0);
        layout.split = split;
        layout.hi = match highlight {
            Highlight::Attack => Some((0.0, split / f32::from(shown))),
            Highlight::Decay => Some((split / f32::from(shown), 1.0 / f32::from(shown))),
            Highlight::All => Some((0.0, 1.0)),
            _ => None,
        };
        layout.playhead = contour
            .filter(|env| env.phase() == Phase::Cycle)
            .map(|env| {
                let idx = if config.count >= COUNT_INF {
                    env.step_index() % shown
                } else {
                    env.step_index().min(shown - 1)
                };
                let local = if env.cycle_falling() {
                    along(env, split, 1.0, config.decay_us)
                } else {
                    along(env, 0.0, split, config.attack_us)
                };
                (f32::from(idx) + local) / f32::from(shown)
            });
    }
}

/// Evaluates the silhouette height in `[0.0, 1.0]` at normalised column `x`.
fn eval_at(config: &Config, layout: &Layout, x: f32) -> f32 {
    match config.model {
        Model::Bounce => eval_bounce(config, layout, x),
        Model::Cycle => {
            let split = layout.split;
            let shown = layout.shown_cycles;
            let scaled = x * f32::from(shown);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "scaled is within 0..=16"
            )]
            let whole = (scaled as u32).min(u32::from(shown) - 1);
            #[expect(clippy::cast_precision_loss, reason = "whole <= 16")]
            let local = clamp01(scaled - whole as f32);
            if local < split {
                seg_bend(local, 0.0, split, config.curve)
            } else {
                lerp(1.0, 0.0, seg_bend(local, split, 1.0, config.curve))
            }
        }
        Model::Step => quantise_steps(eval_stages(config, layout, x), config.count),
        _ => eval_stages(config, layout, x),
    }
}

/// Evaluates a staged model's height at normalised `x`: on the stage it
/// falls in, the last one past the end.
#[inline(never)]
fn eval_stages(config: &Config, layout: &Layout, x: f32) -> f32 {
    let stages = &layout.stages[..layout.len];
    let mut start = 0.0;
    for (index, stage) in stages.iter().enumerate() {
        if x < stage.end || index + 1 == stages.len() {
            return match stage.curve {
                Curve::Flat => stage.heights.from,
                Curve::Bend(curve) => lerp(
                    stage.heights.from,
                    stage.heights.to,
                    seg_bend(x, start, stage.end, curve),
                ),
                Curve::Vactrol => {
                    let ring_norm = permille_to_f32(config.ring);
                    let ring_mix = 0.45 * ring_norm;
                    let u = (x - start) / (1.0 - start).max(1e-5);
                    let fast = (1.0 - ring_mix) * exp2_outlined(-u * 12.0);
                    let slow = ring_mix * exp2_outlined(-u * (4.5 - 2.5 * ring_norm));
                    clamp01(fast + slow)
                }
            };
        }
        start = stage.end;
    }
    0.0
}

/// Evaluates `BOUNCE` height at normalised `x`.
fn eval_bounce(config: &Config, layout: &Layout, x: f32) -> f32 {
    let count = config.count.clamp(1, 16);
    let target = x * layout.bounce_total;
    let mut acc = 0.0_f32;
    for (i, &w) in layout
        .bounce_weights
        .iter()
        .enumerate()
        .take(usize::from(count))
    {
        if target <= acc + w || i + 1 == usize::from(count) {
            let u = clamp01((target - acc) / w.max(1.0));
            #[expect(clippy::cast_possible_truncation, reason = "i < 16")]
            let peak = Config::bounce_peak(i as u8, count);
            return peak * bounce_arch(u, config.curve);
        }
        acc += w;
    }
    0.0
}

/// Samples the complete silhouette, highlighted segment and live playhead of
/// `config` (and optional running `contour`) across `N` columns.
#[must_use]
pub fn sample<const N: usize>(
    config: &Config,
    contour: Option<&Contour>,
    highlight: Highlight,
) -> Silhouette<N> {
    let layout = build_layout(config, contour, highlight);
    #[expect(
        clippy::cast_precision_loss,
        reason = "level_mv is at most 5_000, exact in f32"
    )]
    let level_scale = config.level_mv.clamp(0, FULL_SCALE_MV) as f32 / FULL_SCALE_MV as f32;

    let mut heights = [0_u16; N];
    let denom = if N > 1 {
        #[expect(clippy::cast_precision_loss, reason = "screen width ~116")]
        let d = (N - 1) as f32;
        d
    } else {
        1.0
    };
    for (col, dst) in heights.iter_mut().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "screen width ~116")]
        let x = col as f32 / denom;
        let y = eval_at(config, &layout, x);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped within 0..=1_000"
        )]
        let permille = (clamp01(y * level_scale) * 1_000.0 + 0.5) as u16;
        *dst = permille.min(1_000);
    }

    Silhouette {
        heights,
        highlight: layout.hi.map(|(a, b)| ColumnSpan {
            start: x_to_col(a, N),
            end: x_to_col(b, N),
        }),
        playhead: layout.playhead.map(|p| x_to_col(p, N)),
        sustain_end: layout.sustain_end.map(|s| x_to_col(s, N)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_produces_a_valid_silhouette() {
        for model in Model::ALL {
            let cfg = Config {
                model,
                ..Config::default()
            };
            let sil = sample::<116>(&cfg, None, Highlight::Attack);
            assert!(sil.heights.iter().all(|&h| h <= 1_000));
            let max = sil.heights.iter().copied().max().unwrap_or(0);
            assert!(max >= 900, "model {model:?} silhouette max too low: {max}");
        }
    }

    #[test]
    fn adsr_highlight_follows_selected_stage() {
        let cfg = Config::default();
        let att = sample::<100>(&cfg, None, Highlight::Attack)
            .highlight
            .unwrap();
        let dec = sample::<100>(&cfg, None, Highlight::Decay)
            .highlight
            .unwrap();
        let rel = sample::<100>(&cfg, None, Highlight::Release)
            .highlight
            .unwrap();
        assert!(att.start == 0 && att.end <= dec.start + 1);
        assert!(dec.end < rel.start);
        assert_eq!(rel.end, 99);
    }

    #[test]
    fn level_scales_silhouette_height() {
        let half = Config {
            level_mv: 2_500,
            ..Config::default()
        };
        let sil = sample::<100>(&half, None, Highlight::None);
        let max = sil.heights.iter().copied().max().unwrap_or(0);
        assert!((480..=520).contains(&max), "half level max: {max}");
    }
}
