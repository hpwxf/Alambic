#![expect(
    clippy::cast_precision_loss,
    reason = "measurements in `f64`, signals in `f32`"
)]

extern crate std;

use std::vec::Vec;

use super::analysis::{Analysis, BANDS, PREVIEW_RATE_HZ, band_hz};
use super::{
    COURSE, Coefficients, Entropic, EntropicVoice, FULL, LFSR_MIN_BITS, LFSR_TAPS, Lane,
    LaneCoefficients, LaneVoice, Mode, Program, SvfCoefficients,
};

const RATE: u32 = 48_000;

/// A lane of `program` at `frequency` (hundredths of an octave above 10 Hz)
/// and `shape`, unfiltered.
const fn lane(program: Program, frequency: u16, shape: u16) -> Lane {
    Lane {
        program,
        frequency,
        shape,
        extra: 0,
        mode: Mode::Off,
        cutoff: COURSE,
        resonance: 0,
        crush: 0,
        looping: 0,
    }
}

/// `count` samples of `lane` at [`RATE`].
fn samples(lane: &Lane, count: usize) -> Vec<f32> {
    let coefficients = lane.coefficients(RATE);
    let mut voice = LaneVoice::new(0x1234_5678);
    voice.apply(&coefficients);
    (0..count).map(|_| voice.next(&coefficients)).collect()
}

fn every_program() -> impl Iterator<Item = Program> {
    Program::ALL.into_iter()
}

/// The slopes of the named colours, in the colour's shape: brown, pink,
/// white, blue, violet.
const BROWN: u16 = 0;
const PINK: u16 = 250;
const WHITE: u16 = 500;
const BLUE: u16 = 750;
const VIOLET: u16 = 1_000;

/// The coloured noise at `slope`, not held, unfiltered.
const fn colour(slope: u16) -> Lane {
    lane(Program::Color, COURSE, slope)
}

#[test]
fn every_program_stays_within_full_scale_and_moves() {
    for program in every_program() {
        for shape in [0, 500, FULL] {
            // 1.28 kHz.
            let played = samples(&lane(program, 700, shape), 4_800);
            assert!(
                played.iter().all(|value| (-1.0..=1.0).contains(value)),
                "{program:?} {shape}"
            );
            let low = played.iter().copied().fold(f32::MAX, f32::min);
            let high = played.iter().copied().fold(f32::MIN, f32::max);
            assert!(high > low + 0.1, "{program:?} {shape}: silent");
        }
    }
}

#[test]
fn a_lane_depends_on_its_parameters_only() {
    let setting = lane(Program::Dust, 800, 300);
    assert_eq!(samples(&setting, 2_000), samples(&setting, 2_000));
}

#[test]
fn a_cluster_in_unison_is_one_square() {
    // 10 Hz · 2^(log2(100)) = 1 kHz: 24 samples up, 24 down at 48 kHz.
    let frequency = 664;
    let played = samples(&lane(Program::Cluster, frequency, 0), 96);
    assert!(
        played[1..23].iter().all(|&value| value > 0.99),
        "{played:?}"
    );
    assert!(
        played[26..46].iter().all(|&value| value < -0.99),
        "{played:?}"
    );
}

#[test]
fn every_shift_register_has_its_full_length() {
    for (extra, taps) in (0..).zip(LFSR_TAPS) {
        let bits = LFSR_MIN_BITS + extra;
        let mut register = 1u16;
        let mut period = 0u32;
        loop {
            let out = register & 1;
            register >>= 1;
            register ^= taps & out.wrapping_neg();
            period += 1;
            if register == 1 || period > 1u32 << bits {
                break;
            }
        }
        assert_eq!(period, (1 << bits) - 1, "{bits} bits");
    }
}

#[test]
fn the_grit_fires_at_its_density_on_average() {
    // 10 Hz · 2^(log2(100)): a thousand a second.
    let frequency = 664;
    let played = samples(&lane(Program::Grit, frequency, 0), RATE as usize);
    let impulses = played.iter().filter(|value| value.to_bits() != 0).count();
    assert!(impulses.abs_diff(1_000) < 150, "{impulses}");
}

#[test]
fn new_coefficients_keep_the_phase_and_the_filter() {
    let mut voice = EntropicVoice::new();
    let mut sound = Entropic {
        lane: Some(lane(Program::Cluster, 600, 0)),
        amplitude: 1_000,
        ..Entropic::OFF
    };
    voice.apply(&Coefficients::new(&sound, RATE));
    for _ in 0..10 {
        voice.next_sample();
    }
    let phase = voice.lane().source().phase();
    sound.lane = Some(lane(Program::Cluster, 900, 400));
    voice.apply(&Coefficients::new(&sound, RATE));
    assert_eq!(voice.lane().source().phase(), phase);
}

#[test]
fn a_lane_plays_within_its_level_and_rests_at_zero_when_routed_nowhere() {
    let mut voice = EntropicVoice::new();
    let mut sound = Entropic {
        lane: Some(colour(WHITE)),
        amplitude: 2_000,
        ..Entropic::OFF
    };
    voice.apply(&Coefficients::new(&sound, RATE));
    let played: Vec<_> = (0..256).map(|_| voice.next_sample()).collect();
    assert!(played.iter().any(|&level| level != 0));
    assert!(played.iter().all(|level| level.abs() <= 2_000));
    sound.lane = None;
    voice.apply(&Coefficients::new(&sound, RATE));
    assert!((0..256).all(|_| voice.next_sample() == 0));
}

/// The share of a noise's power in its sample-to-sample changes (two for
/// white, less for darker colours, more for brighter ones), and its mean
/// square against full scale.
fn brightness(slope: u16) -> (f64, f64) {
    let played = samples(&colour(slope), RATE as usize);
    let (mut power, mut change, mut previous) = (0.0, 0.0, 0.0);
    for &value in &played {
        let value = f64::from(value);
        power += value * value;
        change += (value - previous) * (value - previous);
        previous = value;
    }
    (change / power, power / f64::from(RATE))
}

#[test]
fn the_colours_are_ordered_from_dark_to_bright_at_similar_levels() {
    // The named colours, and a slope between each pair.
    let order = [BROWN, 125, PINK, 375, WHITE, 625, BLUE, 875, VIOLET];
    let measured = order.map(brightness);
    for pair in measured.windows(2) {
        assert!(pair[0].0 < pair[1].0, "{order:?}: {measured:?}");
    }
    // Root mean squares between 0.15 and 0.65 of full scale.
    for (slope, (_, mean_square)) in order.into_iter().zip(measured) {
        assert!(
            (0.0225..0.4225).contains(&mean_square),
            "{slope}: {measured:?}"
        );
    }
}

#[test]
fn the_filter_passes_and_stops_where_its_mode_says() {
    // A cutoff of 20 Hz · 2^6.64 ≈ 2 kHz.
    let cutoff = 664;
    let low = SvfCoefficients::new(Mode::LowPass, cutoff, 0, RATE);
    let band = SvfCoefficients::new(Mode::BandPass, cutoff, 0, RATE);
    let high = SvfCoefficients::new(Mode::HighPass, cutoff, 0, RATE);
    let off = SvfCoefficients::new(Mode::Off, cutoff, FULL, RATE);
    assert!(low.gain_at(200.0, RATE) > 0.98);
    assert!(low.gain_at(16_000.0, RATE) < 0.03, "12 dB an octave");
    assert!(high.gain_at(200.0, RATE) < 0.02);
    assert!(high.gain_at(16_000.0, RATE) > 0.97);
    assert!((band.gain_at(1_995.0, RATE) - 1.0).abs() < 0.02, "its peak");
    assert!(band.gain_at(200.0, RATE) < 0.2);
    assert!((off.gain_at(5_000.0, RATE) - 1.0).abs() < 1e-3);
}

#[test]
fn the_resonance_sharpens_the_band_and_raises_the_low_pass_peak() {
    let cutoff = 664;
    let wide = SvfCoefficients::new(Mode::BandPass, cutoff, 0, RATE);
    let narrow = SvfCoefficients::new(Mode::BandPass, cutoff, FULL, RATE);
    assert!(narrow.gain_at(1_000.0, RATE) < wide.gain_at(1_000.0, RATE) / 5.0);
    let flat = SvfCoefficients::new(Mode::LowPass, cutoff, 0, RATE);
    let peaked = SvfCoefficients::new(Mode::LowPass, cutoff, FULL, RATE);
    assert!(peaked.gain_at(1_995.0, RATE) > 2.0 * flat.gain_at(1_995.0, RATE));
}

#[test]
fn the_filter_is_stable_at_every_cutoff_and_resonance() {
    for cutoff in [0, 250, 500, 750, COURSE] {
        for resonance in [0, 500, FULL] {
            for mode in Mode::ALL {
                let mut filtered = colour(WHITE);
                filtered.mode = mode;
                filtered.cutoff = cutoff;
                filtered.resonance = resonance;
                let played = samples(&filtered, 24_000);
                let tail = &played[12_000..];
                assert!(
                    tail.iter()
                        .all(|value| value.is_finite() && value.abs() < 8.0),
                    "{mode:?} {cutoff} {resonance}"
                );
            }
        }
    }
}

#[test]
fn a_cutoff_above_its_ceiling_is_held_there() {
    // 20.48 kHz at 8 kHz: held at 0.42 of the rate, stable.
    let held = SvfCoefficients::new(Mode::LowPass, COURSE, FULL, 8_000);
    assert!(held.gain_at(100.0, 8_000).is_finite());
}

/// What the analysis finds in a second of `lane` at its rate.
fn analysed(lane: &Lane) -> Analysis<16> {
    let coefficients: LaneCoefficients = lane.coefficients(PREVIEW_RATE_HZ);
    let mut voice = LaneVoice::new(7);
    let mut analysis = Analysis::<16>::NEW;
    for _ in 0..PREVIEW_RATE_HZ {
        analysis.feed(voice.next(&coefficients));
    }
    analysis
}

/// The slope of a spectrum from the band at 100 Hz to the one at 6.4 kHz,
/// in decibels per octave.
fn slope(analysis: &Analysis<16>) -> f32 {
    // Bands 4 and 16: six octaves apart.
    (analysis.level_db(16) - analysis.level_db(4)) / 6.0
}

#[test]
fn the_spectrum_shows_each_colour_s_slope() {
    let white = slope(&analysed(&colour(WHITE)));
    let pink = slope(&analysed(&colour(PINK)));
    let brown = slope(&analysed(&colour(BROWN)));
    let violet = slope(&analysed(&colour(VIOLET)));
    let between = slope(&analysed(&colour(375)));
    // Constant-Q bands: white rises 3 dB an octave, pink lies flat.
    assert!((white - 3.0).abs() < 1.0, "white {white}");
    assert!(pink.abs() < 1.0, "pink {pink}");
    assert!((brown + 3.0).abs() < 1.0, "brown {brown}");
    // Steeper than the skirts of a band of two poles: the low bands catch
    // what lies above them, and the slope reads short of its 9 dB.
    assert!(violet > white + 2.5, "violet {violet}");
    assert!(
        pink < between && between < white,
        "between pink and white {between}"
    );
}

#[test]
fn the_spectrum_shows_a_filter_s_band() {
    let mut band = colour(WHITE);
    band.mode = Mode::BandPass;
    // 20 Hz · 2^5.32 ≈ 800 Hz: band 10.
    band.cutoff = 532;
    band.resonance = 700;
    let analysis = analysed(&band);
    let loudest = (0..BANDS)
        .max_by(|&a, &b| analysis.level_db(a).total_cmp(&analysis.level_db(b)))
        .unwrap_or(0);
    assert_eq!(loudest, 10, "{} Hz", band_hz(loudest));
    assert!(analysis.level_db(10) > analysis.level_db(4) + 20.0);
    assert!(analysis.level_db(10) > analysis.level_db(16) + 20.0);
}

#[test]
fn the_histogram_shows_each_distribution() {
    // A square sits at its two ends.
    let square = analysed(&lane(Program::Cluster, 500, 0));
    let bins = square.bins().map(u32::from);
    let ends = bins[0] + bins[15];
    let middle: u32 = bins[1..15].iter().sum();
    assert!(ends > 100 * middle.max(1), "{bins:?}");
    // White noise everywhere alike.
    let white = analysed(&colour(WHITE));
    let bins = white.bins().map(u32::from);
    let (low, high) = (bins.iter().min(), bins.iter().max());
    let (low, high) = (low.copied().unwrap_or(0), high.copied().unwrap_or(0));
    assert!(high * 10 < low * 13, "{bins:?}");
    // The grit mostly at zero.
    let grit = analysed(&lane(Program::Grit, 500, 0));
    let bins = grit.bins().map(u32::from);
    let centre = bins[7] + bins[8];
    let total: u32 = bins.iter().sum();
    assert!(centre * 10 > total * 9, "{bins:?}");
}

#[test]
fn the_bank_s_bands_are_half_an_octave_apart() {
    assert!((band_hz(0) - 25.0).abs() < 0.01);
    assert!((band_hz(2) - 50.0).abs() < 0.01);
    assert!((band_hz(BANDS - 1) / PREVIEW_RATE_HZ as f32 - 0.377).abs() < 0.01);
}

#[test]
fn a_held_colour_changes_at_its_rate_only() {
    // 20 Hz · 2^5.64 ≈ 1 kHz: a thousand levels a second.
    let held = lane(Program::Color, 564, WHITE);
    let played = samples(&held, RATE as usize);
    let changes = played
        .windows(2)
        .filter(|pair| pair[0].to_bits() != pair[1].to_bits())
        .count();
    assert!(changes.abs_diff(1_000) < 20, "{changes}");
    // At the top of its course, not held: a new level every sample.
    let free = samples(&colour(WHITE), 1_000);
    assert!(
        free.windows(2)
            .all(|pair| pair[0].to_bits() != pair[1].to_bits())
    );
}

/// The root mean square of a second of `lane`.
fn rms(lane: &Lane) -> f64 {
    let played = samples(lane, RATE as usize);
    let power: f64 = played.iter().map(|&value| f64::from(value).powi(2)).sum();
    (power / f64::from(RATE)).sqrt()
}

#[test]
fn band_is_a_band_around_its_frequency() {
    // 10 Hz · 2^7.64 ≈ 2 kHz, a narrow band.
    let narrow = lane(Program::Band, 764, 0);
    let analysis = analysed(&narrow);
    let loudest = (0..BANDS)
        .max_by(|&a, &b| analysis.level_db(a).total_cmp(&analysis.level_db(b)))
        .unwrap_or(0);
    // 25 Hz · 2^(13 / 2) ≈ 2.26 kHz, the band holding 2 kHz.
    assert!((12..=13).contains(&loudest), "{} Hz", band_hz(loudest));
    assert!(analysis.level_db(loudest) > analysis.level_db(4) + 20.0);
    let level = rms(&narrow);
    assert!((0.2..0.5).contains(&level), "{level}");
    let wide = rms(&lane(Program::Band, 764, FULL));
    assert!((0.2..0.5).contains(&wide), "{wide}");
}

#[test]
fn metal_rings_at_its_inharmonic_partials() {
    let metal = Lane {
        extra: 700,
        ..lane(Program::Metal, 600, FULL)
    };
    // About the same level, low or high, ringing or not.
    for frequency in [300, 600, 900] {
        for extra in [0, 700, FULL] {
            let level = rms(&Lane {
                frequency,
                extra,
                ..metal
            });
            assert!((0.15..0.6).contains(&level), "{frequency} {extra}: {level}");
        }
    }
}

#[test]
fn chaos_doubles_its_period_then_turns_chaotic() {
    // A clock of a few samples a step, so that each step shows.
    let count_levels = |shape: u16| {
        let played = samples(&lane(Program::Chaos, 900, shape), 4_800);
        let mut levels: Vec<u32> = played[2_400..]
            .iter()
            .map(|value| value.to_bits())
            .collect();
        levels.sort_unstable();
        levels.dedup();
        levels.len()
    };
    // r = 3.2: a cycle of two.
    assert_eq!(count_levels(200), 2);
    // r = 3.5: a cycle of four.
    assert_eq!(count_levels(500), 4);
    // r = 4: chaos, a new level almost every step.
    assert!(count_levels(FULL) > 50);
}

#[test]
fn velvet_places_one_impulse_a_period() {
    // 10 Hz · 2^6.64 ≈ 1 kHz: a thousand a second, each of full scale.
    let played = samples(&lane(Program::Velvet, 664, 0), RATE as usize);
    let impulses: Vec<_> = played.iter().filter(|value| value.to_bits() != 0).collect();
    // 997 Hz in fact.
    assert!(impulses.len().abs_diff(997) <= 2, "{}", impulses.len());
    assert!(
        impulses
            .iter()
            .all(|value| value.abs().to_bits() == 1.0f32.to_bits())
    );
}

#[test]
fn every_formula_of_byte_plays() {
    for formula in 0..u16::from(super::FORMULAS) {
        let byte = Lane {
            extra: formula,
            ..lane(Program::Byte, 1_000, 0)
        };
        let played = samples(&byte, 9_600);
        let low = played.iter().copied().fold(f32::MAX, f32::min);
        let high = played.iter().copied().fold(f32::MIN, f32::max);
        assert!(high > low, "formula {formula}");
        assert!(played.iter().all(|value| (-1.0..=1.0).contains(value)));
    }
}

#[test]
fn dist_moves_the_levels_from_uniform_through_gaussian_to_binary() {
    let with = |extra: u16| {
        let noise = Lane {
            extra,
            ..colour(WHITE)
        };
        let played = samples(&noise, RATE as usize);
        let centre = played.iter().filter(|value| value.abs() < 0.25).count();
        let ends = played.iter().filter(|value| value.abs() > 0.99).count();
        (centre, ends)
    };
    let (uniform, _) = with(0);
    let (gaussian, _) = with(500);
    let (_, binary) = with(FULL);
    // A quarter of a uniform's levels lie within 0.25; about half of a
    // Gaussian's, three fifths as wide.
    assert!(gaussian > uniform * 6 / 5, "{uniform} {gaussian}");
    assert!(binary > RATE as usize * 9 / 10, "{binary}");
}

#[test]
fn crush_quantises_the_levels() {
    // Fifteen bits taken: one left, two levels.
    let crushed = Lane {
        crush: 15,
        ..colour(WHITE)
    };
    let mut levels: Vec<u32> = samples(&crushed, 4_800)
        .iter()
        .map(|value| value.to_bits())
        .collect();
    levels.sort_unstable();
    levels.dedup();
    assert!(levels.len() <= 3, "{levels:?}");
}

#[test]
fn a_loop_repeats_the_noise_at_its_rate() {
    // 10 Hz · 2^5 = 320 Hz: a period of 150 samples at 48 kHz.
    let looped = Lane {
        looping: 500,
        ..colour(WHITE)
    };
    let played = samples(&looped, 4_800);
    let period = 150;
    let repeats = (1_000..4_000)
        .filter(|&index| played[index].to_bits() == played[index + period].to_bits())
        .count();
    assert!(repeats > 2_900, "{repeats}");
}

#[test]
fn a_trigger_starts_the_envelope_which_falls_with_its_decay() {
    let mut voice = EntropicVoice::new();
    let mut sound = Entropic {
        lane: Some(colour(WHITE)),
        amplitude: 1_000,
        strike: 0,
        // 2 ms · 2^5 = 64 ms to a tenth.
        decay: 500,
        random: 0,
    };
    voice.apply(&Coefficients::new(&sound, RATE));
    let peak = |voice: &mut EntropicVoice, count: usize| {
        (0..count)
            .map(|_| voice.next_sample().abs())
            .max()
            .unwrap_or(0)
    };
    assert!(peak(&mut voice, 480) > 500, "open at first");
    // Half a second on: silent.
    for _ in 0..24_000 {
        voice.next_sample();
    }
    assert!(peak(&mut voice, 480) < 5);
    sound.strike = 1;
    voice.apply(&Coefficients::new(&sound, RATE));
    assert!(peak(&mut voice, 480) > 500, "a trigger opens it again");
    // No envelope: it holds.
    sound.decay = COURSE;
    voice.apply(&Coefficients::new(&sound, RATE));
    for _ in 0..24_000 {
        voice.next_sample();
    }
    assert!(peak(&mut voice, 480) > 500);
}

#[test]
fn a_decay_turned_back_off_opens_the_level_without_a_trigger() {
    let mut voice = EntropicVoice::new();
    let mut sound = Entropic {
        lane: Some(colour(WHITE)),
        amplitude: 1_000,
        strike: 0,
        decay: COURSE,
        random: 0,
    };
    let peak = |voice: &mut EntropicVoice, count: usize| {
        (0..count)
            .map(|_| voice.next_sample().abs())
            .max()
            .unwrap_or(0)
    };
    // A decay set, left to fall to silence, no trigger.
    sound.decay = 500;
    voice.apply(&Coefficients::new(&sound, RATE));
    for _ in 0..24_000 {
        voice.next_sample();
    }
    assert!(peak(&mut voice, 480) < 5);
    // Back to `OFF`: the noise again, continuous.
    sound.decay = COURSE;
    voice.apply(&Coefficients::new(&sound, RATE));
    assert!(peak(&mut voice, 480) > 500);
}

/// Rising and falling edges in `played`.
fn transitions(played: &[f32]) -> usize {
    played
        .windows(2)
        .filter(|pair| pair[0].to_bits() != pair[1].to_bits())
        .count()
}

#[test]
fn a_walk_moves_at_its_rate_whatever_byte_left() {
    // 10 Hz · 2^6 = 640 Hz, wandering as far as it can.
    let walk = lane(Program::Walk, 600, FULL).coefficients(RATE);
    let fresh = transitions(&samples(&lane(Program::Walk, 600, FULL), RATE as usize));
    // `BYTE`'s first formula starts at its lowest level, minus full scale,
    // which the clocked programs' shared state keeps across the change.
    let byte = lane(Program::Byte, 1_000, 0).coefficients(RATE);
    let mut voice = LaneVoice::new(0x1234_5678);
    voice.apply(&byte);
    for _ in 0..10 {
        voice.next(&byte);
    }
    voice.apply(&walk);
    let played: Vec<f32> = (0..RATE).map(|_| voice.next(&walk)).collect();
    let after = transitions(&played);
    assert!(after * 10 > fresh * 9, "{after} after BYTE, {fresh} fresh");
}

#[test]
fn a_gaussian_draw_is_rarely_clipped() {
    let gaussian = Lane {
        extra: FULL / 2,
        ..colour(WHITE)
    };
    let played = samples(&gaussian, 10 * RATE as usize);
    let ends = played.iter().filter(|value| value.abs() >= 1.0).count();
    // About one in a thousand at full scale: between one in two thousand
    // and three in a thousand.
    assert!(
        (played.len() / 2_000..played.len() * 3 / 1_000).contains(&ends),
        "{ends} of {}",
        played.len()
    );
    assert!(played.iter().all(|value| value.abs() <= 1.0));
}

#[test]
fn a_gaussian_draw_sits_four_decibels_under_a_uniform_one() {
    let with = |extra: u16| {
        rms(&Lane {
            extra,
            ..colour(WHITE)
        })
    };
    let (uniform, gaussian) = (with(0), with(FULL / 2));
    let below = 20.0 * (gaussian / uniform).log10();
    assert!((below + 4.4).abs() < 0.5, "{below:.2} dB");
}

#[test]
fn chaos_never_settles_on_a_cycle() {
    // A step each sample, `r` from 3.7 to 4, where the map is chaotic: in
    // `f32` it would fall into a cycle of a few thousand steps.
    for shape in [700, 800, 900, FULL] {
        let mut coefficients = lane(Program::Chaos, 1_000, shape).coefficients(RATE);
        if let super::kind::Kind::Chaos(clock) = &mut coefficients.kind {
            clock.step = u32::MAX;
        }
        let mut voice = LaneVoice::new(0x1234_5678);
        voice.apply(&coefficients);
        let played: Vec<u32> = (0..200_000)
            .map(|_| voice.next(&coefficients).to_bits())
            .collect();
        // The last thousand steps never played within 50 000 steps before.
        let window = 1_024;
        let last = &played[played.len() - window..];
        let start = played.len() - window;
        let repeat = (start - 50_000..start).rfind(|&from| &played[from..from + window] == last);
        assert_eq!(
            repeat.map(|from| start - from),
            None,
            "a cycle of so many steps, shape {shape}"
        );
    }
}

/// `word` folded into `hash`, a 64-bit FNV-1a: what the pinned samples
/// are compared by.
fn fnv(hash: u64, word: u32) -> u64 {
    word.to_le_bytes().iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The sum of every program's first samples, each one's bits, over a grid
/// of its frequency, shape and third setting: a change of how a sample is
/// held or weighed (issue #104) must not change one bit of it. Taken
/// before that change.
#[test]
fn every_program_plays_the_same_samples() {
    const EXPECTED: [u64; 17] = [
        0xc313_0b0f_ade6_120f, // CLUSTER
        0xbd7c_41bc_6d2e_31b8, // SAWS
        0x5352_9531_9f57_8cb1, // PRIMES
        0xc1ca_5818_1f61_d1a5, // RING
        0x28cc_e8ce_4c67_eba5, // XMOD
        0x895b_9d99_f96e_5652, // FM
        0x6b4f_0297_b0fa_1847, // S&H
        0xf7bb_5ec2_c626_2da5, // WALK
        0x8056_a22c_fddc_c225, // LFSR
        0x378d_5acf_990e_6919, // DUST
        0x1a1d_c7d4_5167_d392, // GRIT
        0xa255_f73a_5e9f_287b, // COLOR
        0xb2e8_828f_1bf3_ab68, // BAND
        0x502c_352b_d7eb_58e8, // METAL
        0xe25d_9d15_f708_464a, // CHAOS
        0xcb53_bee7_d828_4838, // VELVET
        0x661a_7e31_062a_f0d8, // BYTE
    ];
    let mut sums = [0u64; 17];
    for (sum, program) in sums.iter_mut().zip(every_program()) {
        let mut hash = 0xcbf2_9ce4_8422_2325;
        for frequency in [400, 700, 1_000] {
            // The named colours' slopes, a spread of any other shape.
            for shape in [BROWN, PINK, WHITE, BLUE, VIOLET] {
                for extra in [0, 500, FULL] {
                    let setting = Lane {
                        extra,
                        ..lane(program, frequency, shape)
                    };
                    for value in samples(&setting, 4_096) {
                        hash = fnv(hash, value.to_bits());
                    }
                }
            }
        }
        *sum = hash;
    }
    assert_eq!(sums, EXPECTED, "{sums:#018x?}");
}
