//! What `MORTAR`'s voice must do, sample by sample
//! (journal/D-new-mortar-applet).

#![expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "sample counts and times measured in `f32`, far below `2^24`"
)]

extern crate std;

use std::vec::Vec;

use super::{
    Coefficients, FULL, Hit, LONGEST_BEND_MS, LONGEST_DECAY_MS, MOST_SWEEP, Model, Mortar,
    MortarVoice, SHORTEST_BEND_MS, SHORTEST_DECAY_MS, TAIL_S,
};

const RATE: u32 = 48_000;

/// A1, a clean sine: no sweep, tone, click nor drive, a long decay, at 1 V.
fn kick(model: Model) -> Mortar {
    Mortar {
        model,
        frequency: 55_000,
        decay_ms: LONGEST_DECAY_MS,
        sweep: 0,
        bend_ms: 20,
        tone: 0,
        click: 0,
        drive: 0,
        accent: 0,
        amplitude: 1_000,
        hit: Hit::default(),
    }
}

/// `params` struck once more, accented as `accented`.
fn struck(mut params: Mortar, accented: bool) -> Mortar {
    params.hit.strike = params.hit.strike.wrapping_add(1);
    params.hit.accented = accented;
    params
}

/// `samples` samples of a voice struck once by `params`, as fractions of
/// the peak.
fn hit(params: Mortar, samples: usize) -> Vec<f32> {
    let mut voice = MortarVoice::new();
    voice.apply(&Coefficients::new(&struck(params, false), RATE));
    (0..samples).map(|_| voice.next_level()).collect()
}

/// The sample at `seconds`.
fn at(seconds: f32) -> usize {
    (seconds * RATE as f32) as usize
}

/// The times of the rising zero crossings, in samples, interpolated.
fn rising(samples: &[f32]) -> Vec<f32> {
    samples
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(index, pair)| index as f32 + pair[0] / (pair[0] - pair[1]))
        .collect()
}

/// The mean period of `samples`, in samples.
fn period(samples: &[f32]) -> f32 {
    let crossings = rising(samples);
    let (first, last) = (crossings[0], crossings[crossings.len() - 1]);
    (last - first) / (crossings.len() - 1) as f32
}

/// The highest magnitude of `samples`.
fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |most, sample| sample.abs().max(most))
}

/// The magnitude of `samples` at `hertz`, against a full-scale sine's
/// (Goertzel).
fn magnitude(samples: &[f32], hertz: f32) -> f32 {
    let w = core::f32::consts::TAU * hertz / RATE as f32;
    let (sin, cos) = (
        libm_free_sin(w),
        libm_free_sin(w + core::f32::consts::FRAC_PI_2),
    );
    let (mut re, mut im) = (0.0_f32, 0.0_f32);
    let (mut s, mut c) = (0.0_f32, 1.0_f32);
    for sample in samples {
        re += sample * c;
        im += sample * s;
        (s, c) = (s * cos + c * sin, c * cos - s * sin);
    }
    2.0 * (re * re + im * im).sqrt() / samples.len() as f32
}

/// `sin` through `std`, kept out of the voice's own code.
fn libm_free_sin(x: f32) -> f32 {
    std::primitive::f32::sin(x)
}

/// The energy of the first differences against the signal's: how much of
/// it lies high in the spectrum.
fn brightness(samples: &[f32]) -> f32 {
    let energy: f32 = samples.iter().map(|sample| sample * sample).sum();
    let moves: f32 = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) * (pair[1] - pair[0]))
        .sum();
    moves / energy.max(f32::MIN_POSITIVE)
}

#[test]
fn silent_until_the_first_strike() {
    for model in Model::ALL {
        let mut voice = MortarVoice::new();
        voice.apply(&Coefficients::new(&kick(model), RATE));
        assert!((0..2_000).all(|_| voice.next_sample() == 0), "{model:?}");
    }
}

#[test]
fn each_model_settles_on_the_note_s_pitch() {
    for model in Model::ALL {
        let params = Mortar {
            sweep: 24,
            bend_ms: 10,
            ..kick(model)
        };
        let samples = hit(params, at(0.8));
        let measured = period(&samples[at(0.2)..]);
        let expected = RATE as f32 / 55.0;
        assert!(
            (measured / expected - 1.0).abs() < 0.02,
            "{model:?}: {measured} samples, {expected} expected"
        );
    }
}

#[test]
fn the_sweep_starts_higher_and_falls() {
    for model in Model::ALL {
        let params = Mortar {
            sweep: 24,
            bend_ms: 50,
            ..kick(model)
        };
        let samples = hit(params, at(0.6));
        let early = period(&samples[..at(0.03)]);
        let late = period(&samples[at(0.4)..]);
        assert!(early * 2.0 < late, "{model:?}: {early} then {late}");
    }
}

#[test]
fn decay_falls_sixty_decibels() {
    for model in Model::ALL {
        let params = Mortar {
            decay_ms: 600,
            ..kick(model)
        };
        let samples = hit(params, at(0.7));
        // A cycle's peak around each time, against the first cycle's.
        let cycle = at(1.0 / 55.0);
        let around = |seconds: f32| peak(&samples[at(seconds)..at(seconds) + cycle]);
        let first = peak(&samples[..cycle]);
        let third = around(0.2) / first;
        let end = around(0.6) / first;
        assert!(third > 0.03, "{model:?}: {third} at a third of DECAY");
        assert!(end < 0.003_2, "{model:?}: {end} at DECAY");
    }
}

#[test]
fn the_same_strike_does_not_start_again() {
    let params = struck(kick(Model::Sine), false);
    let mut voice = MortarVoice::new();
    voice.apply(&Coefficients::new(&params, RATE));
    for _ in 0..at(0.5) {
        voice.next_level();
    }
    let mut untouched = voice.clone();
    voice.apply(&Coefficients::new(&params, RATE));
    for _ in 0..at(0.05) {
        let (taken, left) = (voice.next_level(), untouched.next_level());
        assert!(
            (taken - left).abs() < 1e-6,
            "{taken} against {left}: started again"
        );
    }
}

#[test]
fn a_restrike_starts_the_hit_afresh() {
    // `BASS` glides from the pitch still sounding, `RESONANT` adds to it.
    let afresh = Model::ALL
        .into_iter()
        .filter(|model| !matches!(model, Model::Glide | Model::Bridged));
    for model in afresh {
        // The noise burst draws on, strike after strike: no click here.
        let params = Mortar {
            sweep: 24,
            tone: FULL / 2,
            ..kick(model)
        };
        let mut ringing = MortarVoice::new();
        ringing.apply(&Coefficients::new(&struck(params, false), RATE));
        for _ in 0..at(0.3) {
            ringing.next_level();
        }
        ringing.apply(&Coefficients::new(
            &struck(struck(params, false), false),
            RATE,
        ));
        let again: Vec<f32> = (0..at(0.05)).map(|_| ringing.next_level()).collect();
        let fresh = hit(params, at(0.05));
        // Once the old hit's tail has faded, the new one is a fresh hit.
        for (index, (again, fresh)) in again.iter().zip(&fresh).enumerate().skip(at(0.006)) {
            assert!(
                (again - fresh).abs() < 1e-3,
                "{model:?} at {index}: {again} against {fresh}"
            );
        }
    }
}

#[test]
fn a_late_accent_raises_the_hit_without_a_step() {
    let params = Mortar {
        accent: FULL,
        frequency: 110_000,
        ..kick(Model::Sine)
    };
    let plain = struck(params, false);
    let mut voice = MortarVoice::new();
    voice.apply(&Coefficients::new(&plain, RATE));
    let mut last = 0.0;
    for _ in 0..at(0.001) {
        last = voice.next_level();
    }
    // The accent, read a tick after its strike: the same strike.
    voice.apply(&Coefficients::new(
        &Mortar {
            hit: Hit {
                accented: true,
                ..plain.hit
            },
            ..plain
        },
        RATE,
    ));
    let mut widest = 0.0_f32;
    for _ in 0..at(0.002) {
        let next = voice.next_level();
        widest = widest.max((next - last).abs());
        last = next;
    }
    assert!(widest < 0.03, "a step of {widest}");
    let raised = peak(
        &(0..at(0.02))
            .map(|_| voice.next_level())
            .collect::<Vec<_>>(),
    );
    let lower = peak(&hit(params, at(0.023))[at(0.003)..]);
    assert!(raised > 1.8 * lower, "{raised} against {lower}: raised");
}

#[test]
fn a_strike_starts_on_a_zero_crossing() {
    for model in Model::ALL {
        let samples = hit(
            Mortar {
                sweep: 12,
                tone: FULL,
                ..kick(model)
            },
            4,
        );
        assert!(samples[0].abs() < 1e-3, "{model:?}: {}", samples[0]);
        assert!(samples[1] > 0.0, "{model:?}: rising");
    }
}

#[test]
fn a_retrigger_does_not_step() {
    for model in Model::ALL {
        let params = Mortar {
            frequency: 110_000,
            ..kick(model)
        };
        let mut voice = MortarVoice::new();
        voice.apply(&Coefficients::new(&struck(params, false), RATE));
        // Struck again near a crest, where a restart would step the most:
        // the lower one for a shape off its centre.
        let mut last = 0.0_f32;
        let mut crest = false;
        for _ in 0..at(0.1) {
            let next = voice.next_level();
            crest = next.abs() > 0.8 && next.abs() < last.abs();
            last = next;
            if crest {
                break;
            }
        }
        assert!(crest, "{model:?}: no crest");
        voice.apply(&Coefficients::new(
            &struck(struck(params, false), false),
            RATE,
        ));
        let mut widest = 0.0_f32;
        for _ in 0..at(0.005) {
            let next = voice.next_level();
            widest = widest.max((next - last).abs());
            last = next;
        }
        // A step is a move beyond the hit's own steepest and the old
        // output's fade together.
        let steepest = hit(params, at(0.01))
            .windows(2)
            .fold(0.0_f32, |most, pair| most.max((pair[1] - pair[0]).abs()));
        let fade = 1.0 / (TAIL_S * RATE as f32);
        assert!(
            widest < steepest + fade + 0.01,
            "{model:?}: a step of {widest}, against {steepest}"
        );
    }
}

#[test]
fn an_unaccented_hit_is_lower() {
    for model in Model::ALL {
        let params = Mortar {
            accent: FULL,
            ..kick(model)
        };
        let mut voice = MortarVoice::new();
        voice.apply(&Coefficients::new(&struck(params, true), RATE));
        let accented = peak(
            &(0..at(0.05))
                .map(|_| voice.next_level())
                .collect::<Vec<_>>(),
        );
        let plain = peak(&hit(params, at(0.05)));
        assert!(
            (plain / accented - 0.5).abs() < 0.02,
            "{model:?}: {plain} against {accented}"
        );
    }
}

#[test]
fn the_peak_stays_within_level() {
    for model in Model::ALL {
        let params = Mortar {
            sweep: MOST_SWEEP,
            bend_ms: SHORTEST_BEND_MS,
            tone: FULL,
            click: FULL,
            drive: FULL,
            accent: FULL,
            amplitude: 3_000,
            ..kick(model)
        };
        let mut voice = MortarVoice::new();
        voice.apply(&Coefficients::new(&struck(params, true), RATE));
        let highest = (0..at(0.2)).map(|_| voice.next_sample().abs()).max();
        assert!(highest <= Some(3_000), "{model:?}: {highest:?} mV");
        assert!(highest > Some(2_000), "{model:?}: {highest:?} mV");
    }
}

#[test]
fn click_adds_a_transient() {
    for model in Model::ALL {
        let dry = kick(model);
        let clicked = Mortar { click: FULL, ..dry };
        let tone = Mortar { tone: FULL, ..dry };
        let (without, with) = (
            brightness(&hit(tone, at(0.005))),
            brightness(&hit(
                Mortar {
                    tone: FULL,
                    ..clicked
                },
                at(0.005),
            )),
        );
        assert!(with > 5.0 * without, "{model:?}: {without} then {with}");
    }
}

#[test]
fn tone_brightens_every_model() {
    for model in Model::ALL {
        // `808`'s tone filters the click, `SIMMONS`'s the noise, and
        // `RESONANT`'s shapes the pulse: something to filter.
        let click = if matches!(model, Model::Sine | Model::Filtered | Model::Bridged) {
            FULL / 2
        } else {
            0
        };
        let dull = Mortar {
            click,
            ..kick(model)
        };
        let bright = Mortar { tone: FULL, ..dull };
        let (dull, bright) = (
            brightness(&hit(dull, at(0.005))),
            brightness(&hit(bright, at(0.005))),
        );
        assert!(bright > 2.0 * dull, "{model:?}: {dull} then {bright}");
    }
}

#[test]
fn no_nan_at_the_ends() {
    for model in Model::ALL {
        for frequency in [1_000, 55_000, 20_000_000] {
            for (decay_ms, sweep, bend_ms, amount) in [
                (SHORTEST_DECAY_MS, 0, SHORTEST_BEND_MS, 0),
                (LONGEST_DECAY_MS, MOST_SWEEP, LONGEST_BEND_MS, FULL),
                (0, u8::MAX, 0, u16::MAX),
            ] {
                let params = Mortar {
                    model,
                    frequency,
                    decay_ms,
                    sweep,
                    bend_ms,
                    tone: amount,
                    click: amount,
                    drive: amount,
                    accent: amount,
                    amplitude: 3_000,
                    hit: Hit::default(),
                };
                for sample in hit(params, 2_000) {
                    assert!(
                        sample.is_finite() && sample.abs() <= 1.0,
                        "{model:?} {params:?}: {sample}"
                    );
                }
            }
        }
    }
}

#[test]
fn acoustic_s_overtones_are_inharmonic_and_fall_first() {
    let samples = hit(
        Mortar {
            tone: FULL,
            ..kick(Model::Membrane)
        },
        at(1.6),
    );
    let (early, late) = (&samples[..at(0.1)], &samples[at(1.4)..at(1.6)]);
    let overtone = |window: &[f32]| magnitude(window, 55.0 * 1.59) / magnitude(window, 55.0);
    assert!(
        overtone(early) > 0.3,
        "{}: no overtone at first",
        overtone(early)
    );
    assert!(
        overtone(late) < 0.1,
        "{}: the overtone outlasts",
        overtone(late)
    );
    // Inharmonic: nothing at the harmonic beside it.
    assert!(magnitude(early, 110.0) < 0.3 * magnitude(early, 55.0 * 1.59));
}

#[test]
fn hard_folds_and_leans() {
    let lean = |model: Model| {
        let samples = hit(
            Mortar {
                tone: FULL,
                ..kick(model)
            },
            at(0.3),
        );
        // Eleven whole cycles: nothing leaks from one harmonic to another.
        let window = &samples[at(0.1)..at(0.3)];
        (magnitude(window, 110.0), magnitude(window, 55.0 * 5.0))
    };
    let (sine_even, sine_folds) = lean(Model::Sine);
    let (even, folds) = lean(Model::Folded);
    // Off its centre: an even harmonic, which a symmetric shape has not.
    assert!(
        even > 0.01 && even > 5.0 * sine_even,
        "{sine_even} then {even}"
    );
    // Folded: high harmonics.
    assert!(
        folds > 0.05 && folds > 20.0 * sine_folds,
        "{sine_folds} then {folds}"
    );
}

#[test]
fn bass_glides_from_the_pitch_still_sounding() {
    let low = Mortar {
        bend_ms: 30,
        ..kick(Model::Glide)
    };
    let high = Mortar {
        frequency: 110_000,
        ..low
    };
    let mut voice = MortarVoice::new();
    voice.apply(&Coefficients::new(&struck(high, false), RATE));
    for _ in 0..at(0.2) {
        voice.next_level();
    }
    // A1 struck while A2 still sounds: it starts from A2 and falls to A1.
    voice.apply(&Coefficients::new(&struck(struck(low, false), false), RATE));
    let samples: Vec<f32> = (0..at(0.4)).map(|_| voice.next_level()).collect();
    let (early, late) = (period(&samples[..at(0.03)]), period(&samples[at(0.25)..]));
    let a1 = RATE as f32 / 55.0;
    assert!(early < 0.8 * a1, "{early} samples at first: no glide");
    assert!((late / a1 - 1.0).abs() < 0.02, "{late} samples at the end");
    // Struck after silence, it starts on its own note.
    let short = Mortar {
        decay_ms: 100,
        ..high
    };
    let mut voice = MortarVoice::new();
    voice.apply(&Coefficients::new(&struck(short, false), RATE));
    for _ in 0..at(0.5) {
        voice.next_level();
    }
    voice.apply(&Coefficients::new(&struck(struck(low, false), false), RATE));
    let samples: Vec<f32> = (0..at(0.1)).map(|_| voice.next_level()).collect();
    let alone = period(&samples[..at(0.06)]);
    assert!(
        (alone / a1 - 1.0).abs() < 0.02,
        "{alone} samples after silence"
    );
}

#[test]
fn layer_s_punch_sits_above_and_fades_first() {
    for (tone, octaves) in [(0, 1.0_f32), (FULL, 4.0)] {
        let samples = hit(
            Mortar {
                tone,
                ..kick(Model::Layered)
            },
            at(1.0),
        );
        let punch = 55.0 * octaves.exp2();
        // Whole cycles of the sub: nothing leaks from it to the punch.
        let (early, late) = (&samples[..at(2.0 / 55.0)], &samples[at(0.8)..at(1.0)]);
        let ratio = |window: &[f32]| magnitude(window, punch) / magnitude(window, 55.0);
        assert!(
            ratio(early) > 0.2,
            "{octaves} octaves: {} at first",
            ratio(early)
        );
        assert!(
            ratio(late) < 0.01,
            "{octaves} octaves: {} at the end",
            ratio(late)
        );
    }
}

#[test]
fn simmons_closes_with_the_bend() {
    let samples = hit(
        Mortar {
            tone: FULL,
            click: FULL / 2,
            bend_ms: 30,
            ..kick(Model::Filtered)
        },
        at(0.3),
    );
    let (open, closed) = (
        brightness(&samples[..at(0.01)]),
        brightness(&samples[at(0.2)..at(0.21)]),
    );
    assert!(open > 10.0 * closed, "{open} then {closed}");
}

#[test]
fn resonant_s_restrike_adds_to_what_rings() {
    let params = Mortar {
        decay_ms: 2_000,
        ..kick(Model::Bridged)
    };
    let mut voice = MortarVoice::new();
    voice.apply(&Coefficients::new(&struck(params, false), RATE));
    for _ in 0..at(0.513) {
        voice.next_level();
    }
    let mut ringing = voice.clone();
    voice.apply(&Coefficients::new(
        &struck(struck(params, false), false),
        RATE,
    ));
    let fresh = hit(params, at(0.7));
    let both: Vec<f32> = (0..at(0.7)).map(|_| voice.next_level()).collect();
    let old: Vec<f32> = (0..at(0.7)).map(|_| ringing.next_level()).collect();
    // Once all three are low enough to be linear: the sum of the two hits.
    let mut widest = 0.0_f32;
    for index in at(0.6)..at(0.7) {
        widest = widest.max((both[index] - old[index] - fresh[index]).abs());
    }
    assert!(peak(&old[at(0.6)..]) > 0.01, "the old hit has faded");
    assert!(widest < 1e-3, "{widest} from the sum");
}

#[test]
fn resonant_s_plain_restrike_after_an_accent_does_not_step() {
    let params = Mortar {
        accent: FULL,
        frequency: 110_000,
        ..kick(Model::Bridged)
    };
    let mut voice = MortarVoice::new();
    voice.apply(&Coefficients::new(&struck(params, true), RATE));
    let mut last = 0.0_f32;
    for _ in 0..at(0.1) {
        let next = voice.next_level();
        let crest = next.abs() > 0.5 && next.abs() < last.abs();
        last = next;
        if crest {
            break;
        }
    }
    voice.apply(&Coefficients::new(
        &struck(struck(params, true), false),
        RATE,
    ));
    let mut widest = 0.0_f32;
    for _ in 0..at(0.005) {
        let next = voice.next_level();
        widest = widest.max((next - last).abs());
        last = next;
    }
    assert!(widest < 0.05, "a step of {widest}");
}

#[test]
fn a_bass_roll_does_not_climb() {
    let params = Mortar {
        sweep: 24,
        bend_ms: 50,
        ..kick(Model::Glide)
    };
    let mut voice = MortarVoice::new();
    let mut strikes = params;
    let mut first = Vec::new();
    // Sixteen strikes 30 ms apart on one note: each starts where the first
    // did, `SWEEP` above the note, not above the sweep still under way.
    for strike in 0..16 {
        strikes = struck(strikes, false);
        voice.apply(&Coefficients::new(&strikes, RATE));
        let samples: Vec<f32> = (0..at(0.03)).map(|_| voice.next_level()).collect();
        if strike == 0 {
            first = samples;
        } else if strike == 15 {
            let (once, last) = (period(&first[at(0.002)..]), period(&samples[at(0.002)..]));
            assert!(
                (last / once - 1.0).abs() < 0.05,
                "{once} samples at the first strike, {last} at the last"
            );
        }
    }
}

#[test]
fn a_strike_that_turns_to_resonant_fades_the_last_hit() {
    let mut voice = MortarVoice::new();
    let sine = kick(Model::Sine);
    voice.apply(&Coefficients::new(&struck(sine, false), RATE));
    let mut last = 0.0_f32;
    for _ in 0..at(0.1) {
        let next = voice.next_level();
        let crest = next > 0.8 && next < last;
        last = next;
        if crest {
            break;
        }
    }
    let resonant = Mortar {
        model: Model::Bridged,
        ..struck(struck(sine, false), false)
    };
    voice.apply(&Coefficients::new(&resonant, RATE));
    let next = voice.next_level();
    assert!((next - last).abs() < 0.1, "{last} then {next}");
}

#[test]
fn acoustic_and_layer_ring_on_at_full_level() {
    // Once the partials have faded, the body rings as loud as `808`'s.
    let tail = |model: Model| {
        let samples = hit(
            Mortar {
                tone: FULL,
                ..kick(model)
            },
            at(1.6),
        );
        peak(&samples[at(1.4)..at(1.6)])
    };
    let sine = tail(Model::Sine);
    for model in [Model::Membrane, Model::Layered] {
        let ringing = tail(model);
        assert!(
            (ringing / sine - 1.0).abs() < 0.05,
            "{model:?}: {ringing} against {sine}"
        );
    }
}

#[test]
fn resonant_struck_over_itself_keeps_a_tail_still_fading() {
    // A hit turned to `RESONANT` leaves its last output fading; a second
    // strike a millisecond later does not cut what is left of it.
    let mut voice = MortarVoice::new();
    let sine = kick(Model::Sine);
    voice.apply(&Coefficients::new(&struck(sine, false), RATE));
    let mut last = 0.0_f32;
    for _ in 0..at(0.1) {
        let next = voice.next_level();
        let crest = next > 0.8 && next < last;
        last = next;
        if crest {
            break;
        }
    }
    let resonant = Mortar {
        model: Model::Bridged,
        ..struck(struck(sine, false), false)
    };
    voice.apply(&Coefficients::new(&resonant, RATE));
    for _ in 0..at(0.001) {
        last = voice.next_level();
    }
    voice.apply(&Coefficients::new(&struck(resonant, false), RATE));
    let next = voice.next_level();
    assert!((next - last).abs() < 0.05, "{last} then {next}");
}

#[test]
fn a_strike_of_zero_starts_nothing() {
    // A fresh applet's hit, after a patch is loaded over a voice that
    // has played: no hit, whatever the voice's count.
    let mut voice = MortarVoice::new();
    let mut params = kick(Model::Sine);
    params.decay_ms = SHORTEST_DECAY_MS;
    params.hit.strike = 37;
    voice.apply(&Coefficients::new(&params, RATE));
    for _ in 0..at(0.5) {
        voice.next_level();
    }
    params.hit.strike = 0;
    voice.apply(&Coefficients::new(&params, RATE));
    let after = (0..at(0.1)).map(|_| voice.next_level()).collect::<Vec<_>>();
    assert!(peak(&after) < 1e-3, "{}", peak(&after));
    // The next strike plays (a long decay, to see its crest).
    params.decay_ms = LONGEST_DECAY_MS;
    params.hit.strike = 1;
    voice.apply(&Coefficients::new(&params, RATE));
    let played = (0..at(0.01))
        .map(|_| voice.next_level())
        .collect::<Vec<_>>();
    assert!(peak(&played) > 0.5, "{}", peak(&played));
}

#[test]
fn a_level_moved_during_a_hit_glides() {
    // `LEVEL` under a CV, read once a tick: no step at the tick.
    let params = struck(
        Mortar {
            amplitude: 3_000,
            ..kick(Model::Sine)
        },
        false,
    );
    let mut steady = MortarVoice::new();
    let mut moved = MortarVoice::new();
    steady.apply(&Coefficients::new(&params, RATE));
    moved.apply(&Coefficients::new(&params, RATE));
    loop {
        let level = steady.next_sample();
        moved.next_sample();
        if level.abs() > 1_000 {
            break;
        }
    }
    moved.apply(&Coefficients::new(
        &Mortar {
            amplitude: 1_000,
            ..params
        },
        RATE,
    ));
    let (kept, glided) = (steady.next_sample(), moved.next_sample());
    assert!(
        (kept - glided).abs() * 10 < kept.abs(),
        "{kept} then {glided}"
    );
}
