//! Theoretical silhouette, highlighted segment and live playhead sampling
//! for `CONTOUR`'s screen picture (journal/D-new-contour-envelope-applet).
//!
//! Uses square-root time compression (`exp2(0.5 * log2(t))`) so that a 5 ms
//! attack stays visible beside a 2 s release, while computing the live
//! playhead from the exact same segment layout. Kept compact (one sampling
//! loop, no `[f32; N]` scratch buffer) for ITCM and stack budgets (D-038).

use oc_dsp::approx::{exp2, log2};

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
    /// Up to four stage boundary fractions in `[0.0, 1.0]`.
    t: [f32; 4],
    /// Optional per-bounce cumulative weights (used only by `BOUNCE`).
    bounce_weights: [f32; 16],
    bounce_total: f32,
    /// Vactrol tail reference duration in microseconds.
    vactrol_tail_us: u32,
    /// Cycle count shown on screen (`1..=16`, 4 for `INF`).
    shown_cycles: u8,
    /// Highlighted normalised range `(start, end)` if any.
    hi: Option<(f32, f32)>,
    /// Live playhead normalised position if running.
    playhead: Option<f32>,
    /// Sustain end normalised position if applicable.
    sustain_end: Option<f32>,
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
    exp2(0.5 * log2(ms)).max(1.0)
}

/// Visual weight of a sustain plateau: a fixed fraction of the active stages
/// under `MODE GATE`, or `SPAN` under `MODE SPAN` or `SYNC`.
fn sustain_weight(config: &Config, other_weight: f32) -> f32 {
    match config.trig_mode {
        TrigMode::Gate => (other_weight * 0.28).max(4.0),
        TrigMode::Trig => visual_weight(config.span_us.clamp(MIN_TIME_US, MAX_TIME_US)),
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

/// Normalised progress `(x - a) / (b - a)` across a segment `[a, b]`.
#[inline(never)]
fn seg_bend(x: f32, a: f32, b: f32, curve: i16) -> f32 {
    bend((x - a) / (b - a).max(1e-5), curve)
}

/// Computes stage boundaries, highlight range and playhead once for `config`.
#[inline(never)]
fn build_layout(config: &Config, contour: Option<&Contour>, highlight: Highlight) -> Layout {
    let mut layout = Layout {
        t: [0.0; 4],
        bounce_weights: [0.0; 16],
        bounce_total: 1.0,
        vactrol_tail_us: MIN_TIME_US,
        shown_cycles: 1,
        hi: None,
        playhead: None,
        sustain_end: None,
    };

    match config.model {
        Model::Adsr | Model::Dadsr | Model::Ad | Model::Step => {
            fill_staged_layout(&mut layout, config, contour, highlight);
        }
        Model::Vactrol | Model::Duck => {
            fill_shaped_layout(&mut layout, config, contour, highlight);
        }
        Model::Double => {
            fill_double_layout(&mut layout, config, contour, highlight);
        }
        Model::Bounce | Model::Cycle => {
            fill_repeating_layout(&mut layout, config, contour, highlight);
        }
    }

    layout
}

fn fill_staged_layout(
    layout: &mut Layout,
    config: &Config,
    contour: Option<&Contour>,
    highlight: Highlight,
) {
    if matches!(config.model, Model::Adsr | Model::Dadsr) {
        let w0 = if config.model == Model::Dadsr {
            visual_weight(config.delay_us)
        } else {
            0.0
        };
        let w1 = visual_weight(config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let w2 = visual_weight(config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let w4 = visual_weight(config.release_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let w3 = sustain_weight(config, w0 + w1 + w2 + w4);
        let total = (w0 + w1 + w2 + w3 + w4).max(1.0);
        let t0 = w0 / total;
        let t1 = (w0 + w1) / total;
        let t2 = (w0 + w1 + w2) / total;
        let t3 = (w0 + w1 + w2 + w3) / total;
        layout.t = [t0, t1, t2, t3];
        layout.sustain_end = Some(t3);
        layout.hi = match highlight {
            Highlight::Delay if t0 > 0.0 => Some((0.0, t0)),
            Highlight::Attack => Some((t0, t1)),
            Highlight::Decay => Some((t1, t2)),
            Highlight::Sustain => Some((t2, t3)),
            Highlight::Release => Some((t3, 1.0)),
            Highlight::All => Some((0.0, 1.0)),
            _ => None,
        };
        layout.playhead = contour.and_then(|env| match env.phase() {
            Phase::Delay => Some(lerp(
                0.0,
                t0,
                stage_frac(env.stage_elapsed_us(), config.delay_us),
            )),
            Phase::Attack => Some(lerp(
                t0,
                t1,
                stage_frac(env.stage_elapsed_us(), config.attack_us),
            )),
            Phase::Decay => Some(lerp(
                t1,
                t2,
                stage_frac(env.stage_elapsed_us(), config.decay_us),
            )),
            Phase::Sustain => Some(f32::midpoint(t2, t3)),
            Phase::Release => Some(lerp(
                t3,
                1.0,
                stage_frac(env.stage_elapsed_us(), config.release_us),
            )),
            _ => None,
        });
    } else {
        let w1 = visual_weight(config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let w2 = visual_weight(config.hold_us);
        let w3 = visual_weight(config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let total = (w1 + w2 + w3).max(1.0);
        let t1 = w1 / total;
        let t2 = (w1 + w2) / total;
        layout.t = [0.0, t1, t2, 1.0];
        layout.hi = match highlight {
            Highlight::Attack => Some((0.0, t1)),
            Highlight::Hold => Some((t1, t2.max(t1))),
            Highlight::Decay => Some((t2, 1.0)),
            Highlight::All => Some((0.0, 1.0)),
            _ => None,
        };
        layout.playhead = contour.and_then(|env| match env.phase() {
            Phase::Attack => Some(lerp(
                0.0,
                t1,
                stage_frac(env.stage_elapsed_us(), config.attack_us),
            )),
            Phase::Hold => {
                let f = if config.hold_us > 0 {
                    stage_frac(env.stage_elapsed_us(), config.hold_us)
                } else {
                    0.5
                };
                Some(lerp(t1, t2, f))
            }
            Phase::Decay => Some(lerp(
                t2,
                1.0,
                stage_frac(env.stage_elapsed_us(), config.decay_us),
            )),
            _ => None,
        });
    }
}

fn fill_shaped_layout(
    layout: &mut Layout,
    config: &Config,
    contour: Option<&Contour>,
    highlight: Highlight,
) {
    if config.model == Model::Vactrol {
        let att_us = config.vactrol_attack_us();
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
        let tail_us = (d * (1.2 + 2.5 * ring_norm)).min(40_000_000.0) as u32;
        layout.vactrol_tail_us = tail_us.max(MIN_TIME_US);
        let w1 = visual_weight(att_us);
        let w2 = visual_weight(layout.vactrol_tail_us);
        let t1 = w1 / (w1 + w2).max(1.0);
        layout.t = [0.0, t1, 1.0, 1.0];
        layout.hi = match highlight {
            Highlight::Attack => Some((0.0, t1)),
            Highlight::Decay | Highlight::All => Some((t1, 1.0)),
            _ => None,
        };
        layout.playhead = contour.and_then(|env| match env.phase() {
            Phase::Attack => Some(lerp(0.0, t1, stage_frac(env.stage_elapsed_us(), att_us))),
            Phase::Sustain => Some(t1),
            Phase::Decay => Some(lerp(
                t1,
                1.0,
                stage_frac(env.stage_elapsed_us(), layout.vactrol_tail_us),
            )),
            _ => None,
        });
    } else {
        let w1 = visual_weight(config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let w3 = visual_weight(config.release_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let w2 = sustain_weight(config, w1 + w3);
        let total = (w1 + w2 + w3).max(1.0);
        let t1 = w1 / total;
        let t2 = (w1 + w2) / total;
        layout.t = [0.0, t1, t2, 1.0];
        layout.sustain_end = Some(t2);
        layout.hi = match highlight {
            Highlight::Attack => Some((0.0, t1)),
            Highlight::Sustain => Some((t1, t2)),
            Highlight::Release => Some((t2, 1.0)),
            Highlight::All => Some((0.0, 1.0)),
            _ => None,
        };
        layout.playhead = contour.and_then(|env| match env.phase() {
            Phase::Attack => Some(lerp(
                0.0,
                t1,
                stage_frac(env.stage_elapsed_us(), config.attack_us),
            )),
            Phase::Sustain => Some(f32::midpoint(t1, t2)),
            Phase::Release => Some(lerp(
                t2,
                1.0,
                stage_frac(env.stage_elapsed_us(), config.release_us),
            )),
            _ => None,
        });
    }
}

fn fill_double_layout(
    layout: &mut Layout,
    config: &Config,
    contour: Option<&Contour>,
    highlight: Highlight,
) {
    let w1 = visual_weight(config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US));
    let w2 = visual_weight(config.surge_us.clamp(MIN_TIME_US, MAX_TIME_US));
    let w4 = visual_weight(config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US));
    let w3 = if config.trig_mode == TrigMode::Gate {
        (w1 + w2 + w4) * 0.16
    } else {
        0.0
    };
    let total = (w1 + w2 + w3 + w4).max(1.0);
    let t1 = w1 / total;
    let t2 = (w1 + w2) / total;
    let t3 = (w1 + w2 + w3) / total;
    layout.t = [0.0, t1, t2, t3];
    layout.sustain_end = (w3 > 0.0).then_some(t3);
    layout.hi = match highlight {
        Highlight::Attack => Some((0.0, t1)),
        Highlight::Surge => Some((t1, t2)),
        Highlight::Decay => Some((t3, 1.0)),
        Highlight::All => Some((0.0, 1.0)),
        _ => None,
    };
    layout.playhead = contour.and_then(|env| match env.phase() {
        Phase::Attack => Some(lerp(
            0.0,
            t1,
            stage_frac(env.stage_elapsed_us(), config.attack_us),
        )),
        Phase::Surge => Some(lerp(
            t1,
            t2,
            stage_frac(env.stage_elapsed_us(), config.surge_us),
        )),
        Phase::Sustain => Some(f32::midpoint(t2, t3)),
        Phase::Decay => Some(lerp(
            t3,
            1.0,
            stage_frac(env.stage_elapsed_us(), config.decay_us),
        )),
        _ => None,
    });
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
        let w1 = visual_weight(config.attack_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let w2 = visual_weight(config.decay_us.clamp(MIN_TIME_US, MAX_TIME_US));
        let split = w1 / (w1 + w2).max(1.0);
        layout.t = [0.0, split, 1.0, 1.0];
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
                    lerp(
                        split,
                        1.0,
                        stage_frac(env.stage_elapsed_us(), config.decay_us),
                    )
                } else {
                    lerp(
                        0.0,
                        split,
                        stage_frac(env.stage_elapsed_us(), config.attack_us),
                    )
                };
                (f32::from(idx) + local) / f32::from(shown)
            });
    }
}

/// Evaluates the silhouette height in `[0.0, 1.0]` at normalised column `x`.
fn eval_at(config: &Config, layout: &Layout, x: f32) -> f32 {
    let [t0, t1, t2, t3] = layout.t;
    match config.model {
        Model::Adsr | Model::Dadsr => {
            let sustain = permille_to_f32(config.sustain);
            if x < t0 {
                0.0
            } else if x < t1 {
                seg_bend(x, t0, t1, config.curve)
            } else if x < t2 {
                lerp(1.0, sustain, seg_bend(x, t1, t2, config.curve))
            } else if x < t3 {
                sustain
            } else {
                lerp(sustain, 0.0, seg_bend(x, t3, 1.0, config.curve))
            }
        }
        Model::Ad | Model::Step => {
            let val = if x < t1 {
                seg_bend(x, 0.0, t1, config.curve)
            } else if x < t2 {
                1.0
            } else {
                lerp(1.0, 0.0, seg_bend(x, t2, 1.0, config.curve))
            };
            if config.model == Model::Step {
                quantise_steps(val, config.count)
            } else {
                val
            }
        }
        Model::Vactrol => {
            let ring_norm = permille_to_f32(config.ring);
            let ring_mix = 0.45 * ring_norm;
            let effective_curve = (config.curve / 2 + 50).clamp(-100, 100);
            if x < t1 {
                seg_bend(x, 0.0, t1, effective_curve)
            } else {
                let u = (x - t1) / (1.0 - t1).max(1e-5);
                let fast = (1.0 - ring_mix) * exp2(-u * 12.0);
                let slow = ring_mix * exp2(-u * (4.5 - 2.5 * ring_norm));
                clamp01(fast + slow)
            }
        }
        Model::Duck => {
            let floor = 1.0 - permille_to_f32(config.depth);
            if x < t1 {
                lerp(1.0, floor, seg_bend(x, 0.0, t1, config.curve))
            } else if x < t2 {
                floor
            } else {
                lerp(floor, 1.0, seg_bend(x, t2, 1.0, config.curve))
            }
        }
        Model::Bounce => eval_bounce(config, layout, x),
        Model::Cycle => {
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
            if local < t1 {
                seg_bend(local, 0.0, t1, config.curve)
            } else {
                lerp(1.0, 0.0, seg_bend(local, t1, 1.0, config.curve))
            }
        }
        Model::Double => {
            let break_level = permille_to_f32(config.break_level);
            if x < t1 {
                lerp(0.0, break_level, seg_bend(x, 0.0, t1, config.curve))
            } else if x < t2 {
                lerp(break_level, 1.0, seg_bend(x, t1, t2, config.curve))
            } else if x < t3 {
                1.0
            } else {
                lerp(1.0, 0.0, seg_bend(x, t3, 1.0, config.curve))
            }
        }
    }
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
