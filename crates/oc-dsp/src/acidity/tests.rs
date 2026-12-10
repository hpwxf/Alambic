//! What `ACIDITY`'s voice must do, sample by sample (journal/D-051).

use super::{
    Acidity, AcidityVoice, Coefficients, ENV_ACCENT_MV, ENV_PEAK_MV, FULL, LONGEST_DECAY_MS,
    LONGEST_VCA_DECAY_MS, Note, SHORTEST_DECAY_MS, VCA_HOLD_MS,
};

const RATE: u32 = 47_619;

/// A2, a sawtooth, the cutoff half way, some resonance and envelope, at 1 V.
fn sound() -> Acidity {
    Acidity {
        frequency: 110_000,
        shape: 0,
        width: 500,
        cutoff: 500,
        resonance: 300,
        env_mod: 500,
        decay_ms: 500,
        vca_decay_ms: LONGEST_VCA_DECAY_MS,
        vca_open: false,
        accent: 500,
        slide_ms: 60,
        drive: 0,
        amplitude: 1_000,
        note: Note::default(),
    }
}

/// `params` struck once more, the gate as `gate`.
fn struck(mut params: Acidity, gate: bool) -> Acidity {
    params.note.strike = params.note.strike.wrapping_add(1);
    params.note.gate = gate;
    params
}

fn voice_with(params: &Acidity) -> AcidityVoice {
    let mut voice = AcidityVoice::new();
    voice.apply(&Coefficients::new(params, RATE));
    voice
}

/// The largest output over `samples`.
fn peak(voice: &mut AcidityVoice, samples: usize) -> i32 {
    (0..samples)
        .map(|_| voice.next_frame().out.abs())
        .max()
        .unwrap_or(0)
}

/// Samples in `millis` milliseconds.
fn samples(millis: u32) -> usize {
    usize::try_from(RATE * millis / 1_000).unwrap_or(0)
}

#[test]
fn it_is_silent_until_a_note_is_struck() {
    let mut voice = voice_with(&sound());
    assert_eq!(peak(&mut voice, samples(100)), 0);
    let mut rest = AcidityVoice::new();
    rest.apply(&Coefficients::OFF);
    assert_eq!(peak(&mut rest, 100), 0);
}

#[test]
fn a_struck_note_sounds_and_the_gate_lets_it_fall_silent() {
    let held = struck(sound(), true);
    let mut voice = voice_with(&held);
    let loud = peak(&mut voice, samples(100));
    assert!(loud > 200, "{loud} mV");
    let mut released = held;
    released.note.gate = false;
    voice.apply(&Coefficients::new(&released, RATE));
    let _ = peak(&mut voice, samples(30));
    assert!(
        peak(&mut voice, samples(20)) <= 1,
        "silent 30 ms after the gate"
    );
}

#[test]
fn the_vca_falls_to_a_tenth_in_its_decay_while_the_gate_is_held() {
    let mut held = struck(sound(), true);
    held.vca_decay_ms = 1_000;
    let mut voice = voice_with(&held);
    // Past the attack, the VCA at its top.
    let _ = peak(&mut voice, samples(2));
    let _ = peak(&mut voice, samples(1_000));
    let level = voice.amp_envelope();
    assert!((0.09..=0.11).contains(&level), "{level}");
}

#[test]
fn past_the_longest_decay_the_vca_holds() {
    let mut held = struck(sound(), true);
    held.vca_decay_ms = VCA_HOLD_MS;
    let mut voice = voice_with(&held);
    let _ = peak(&mut voice, samples(5_000));
    assert!((voice.amp_envelope() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn a_vca_held_open_stays_open_whatever_its_decay() {
    let mut open = sound();
    open.note.gate = true;
    open.vca_decay_ms = 100;
    open.vca_open = true;
    let mut voice = voice_with(&open);
    let _ = peak(&mut voice, samples(5_000));
    assert!((voice.amp_envelope() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn a_vca_that_fell_rises_again_once_held_open() {
    // The gate left open, nothing struck: the VCA opens once, then falls.
    let mut open = sound();
    open.note.gate = true;
    open.vca_decay_ms = 100;
    let mut voice = voice_with(&open);
    let _ = peak(&mut voice, samples(1_000));
    assert!(voice.amp_envelope() < 1e-6, "{}", voice.amp_envelope());
    // Held at `HOLD` alone, it stays where it fell.
    let mut hold = open;
    hold.vca_decay_ms = VCA_HOLD_MS;
    voice.apply(&Coefficients::new(&hold, RATE));
    let _ = peak(&mut voice, samples(100));
    assert!(voice.amp_envelope() < 1e-6, "{}", voice.amp_envelope());
    // Held open, it rises by its attack, and stays.
    open.vca_open = true;
    voice.apply(&Coefficients::new(&open, RATE));
    let _ = peak(&mut voice, samples(2));
    assert!((voice.amp_envelope() - 1.0).abs() < f32::EPSILON);
    let loud = peak(&mut voice, samples(1_000));
    assert!(loud > 200, "{loud} mV");
    assert!((voice.amp_envelope() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn a_gate_that_rises_without_a_strike_opens_the_vca() {
    let mut open = sound();
    open.note.gate = true;
    let mut voice = voice_with(&open);
    let loud = peak(&mut voice, samples(100));
    assert!(loud > 200, "{loud} mV: a drone without a strike");
    assert!(
        voice.filter_envelope() < f32::EPSILON,
        "the filter not struck"
    );
}

#[test]
fn the_same_strike_does_not_start_the_envelope_again() {
    let held = struck(sound(), true);
    let mut voice = voice_with(&held);
    let _ = peak(&mut voice, samples(300));
    let fallen = voice.filter_envelope();
    // New settings, the same note: a tie.
    let mut tied = held;
    tied.cutoff = 600;
    voice.apply(&Coefficients::new(&tied, RATE));
    voice.next_frame();
    assert!(voice.filter_envelope() < fallen, "it keeps falling");
    voice.apply(&Coefficients::new(&struck(tied, true), RATE));
    let _ = peak(&mut voice, samples(4));
    assert!(voice.filter_envelope() > 0.95, "a new strike");
}

#[test]
fn the_filter_envelope_falls_to_a_tenth_in_its_decay() {
    for decay_ms in [SHORTEST_DECAY_MS, 700, LONGEST_DECAY_MS] {
        let mut params = struck(sound(), true);
        params.decay_ms = decay_ms;
        let mut voice = voice_with(&params);
        // Three milliseconds of attack, then the fall.
        let attack = samples(3);
        let _ = peak(&mut voice, attack + samples(u32::from(decay_ms)));
        let level = voice.filter_envelope();
        assert!((0.095..=0.105).contains(&level), "{decay_ms} ms: {level}");
    }
}

#[test]
fn an_accented_note_takes_the_shortest_decay_and_sounds_louder() {
    let mut params = struck(sound(), true);
    params.decay_ms = LONGEST_DECAY_MS;
    let plain = peak(&mut voice_with(&params), samples(200));
    params.note.accented = true;
    let mut accented = voice_with(&params);
    let loud = peak(&mut accented, samples(200));
    assert!(loud > plain * 5 / 4, "{loud} against {plain}");
    let level = accented.filter_envelope();
    assert!(level < 0.11, "the shortest decay: {level}");
}

#[test]
fn the_env_output_follows_the_filter_envelope_and_the_accent() {
    let mut params = struck(sound(), true);
    let mut voice = voice_with(&params);
    let highest = (0..samples(10))
        .map(|_| voice.next_frame().env)
        .max()
        .unwrap_or(0);
    assert_eq!(highest, ENV_PEAK_MV, "at the top of the attack");
    params.accent = FULL;
    params.note.accented = true;
    let mut accented = voice_with(&params);
    let highest = (0..samples(100))
        .map(|_| accented.next_frame().env)
        .max()
        .unwrap_or(0);
    assert!(highest > ENV_PEAK_MV && highest <= ENV_PEAK_MV + ENV_ACCENT_MV);
}

#[test]
fn a_slide_glides_in_octaves_and_a_jump_does_not() {
    let low = struck(sound(), true);
    let mut voice = voice_with(&low);
    let start = voice.pitch();
    let mut high = low;
    high.frequency = 220_000;
    high.note.glide = true;
    voice.apply(&Coefficients::new(&high, RATE));
    let target = Coefficients::new(&high, RATE).target;
    assert!((target - start - 1.0).abs() < 1e-5, "an octave up");
    // A time constant is a third of the slide's time: 20 ms.
    let _ = peak(&mut voice, samples(20));
    let done = (voice.pitch() - start) / (target - start);
    assert!((0.60..=0.66).contains(&done), "{done} of the way");
    let _ = peak(&mut voice, samples(200));
    assert_eq!(voice.pitch(), target, "taken exactly once close");
    // Without the slide, at once.
    let mut back = high;
    back.frequency = 110_000;
    back.note.glide = false;
    voice.apply(&Coefficients::new(&back, RATE));
    assert_eq!(voice.pitch(), start);
}

#[test]
fn a_slide_released_halfway_takes_the_note_at_once() {
    let low = struck(sound(), true);
    let mut voice = voice_with(&low);
    let mut high = low;
    high.frequency = 440_000;
    high.note.glide = true;
    voice.apply(&Coefficients::new(&high, RATE));
    let _ = peak(&mut voice, samples(10));
    high.note.glide = false;
    voice.apply(&Coefficients::new(&high, RATE));
    assert_eq!(voice.pitch(), Coefficients::new(&high, RATE).target);
}

#[test]
fn it_stays_bounded_at_full_resonance_drive_and_accent() {
    // The level sits below both rails (-3 V, +6 V), which would hold any
    // sample: what is bounded here is the voice, not the conversion. At a
    // full drive, `tanh(g x) / tanh(g)` holds the level within one (the
    // gain, 8, is past 3, where `approx::tanh` is exactly one), so the
    // output within the level whatever the ladder and the accent do before
    // it. That alone would hide a ladder gone to infinity or NaN, which
    // leaves the saturation pinned at its end: the release after shows the
    // ladder's state stayed finite.
    const LEVEL: i32 = 2_000;
    let mut params = struck(sound(), true);
    params.resonance = FULL;
    params.drive = FULL;
    params.accent = FULL;
    params.env_mod = FULL;
    params.cutoff = FULL;
    params.amplitude = LEVEL;
    params.note.accented = true;
    let mut voice = voice_with(&params);
    let mut loudest = 0;
    for index in 0..samples(10_000) {
        if index % samples(125) == 0 {
            params = struck(params, true);
            params.frequency = [55_000, 110_000, 880_000, 2_000_000][(index / samples(125)) % 4];
            voice.apply(&Coefficients::new(&params, RATE));
        }
        let out = voice.next_frame().out;
        assert!(out.abs() <= LEVEL, "{out} at {index}");
        loudest = loudest.max(out.abs());
    }
    assert!(loudest > LEVEL / 2, "it sounds: {loudest} mV");
    params.note.gate = false;
    voice.apply(&Coefficients::new(&params, RATE));
    let _ = peak(&mut voice, samples(30));
    assert!(
        peak(&mut voice, samples(20)) <= 1,
        "silent 30 ms after the gate"
    );
}

#[test]
fn the_drive_squares_the_wave_within_the_level() {
    let mut params = struck(sound(), true);
    params.resonance = 0;
    params.cutoff = FULL;
    let clean = peak(&mut voice_with(&params), samples(50));
    params.drive = FULL;
    let driven = peak(&mut voice_with(&params), samples(50));
    assert!(
        driven >= clean && driven <= params.amplitude,
        "{driven} against {clean}, within the level"
    );
}

#[test]
fn a_first_note_does_not_slide_from_rest() {
    let mut first = struck(sound(), true);
    first.note.glide = true;
    let voice = voice_with(&first);
    assert_eq!(voice.pitch(), Coefficients::new(&first, RATE).target);
}

#[test]
fn the_level_has_no_step_as_the_drive_leaves_zero() {
    // The issue's measurement (#80): A2, the cutoff half way.
    let held = struck(sound(), true);
    let level = |drive: u16| {
        let mut params = held;
        params.drive = drive;
        peak(&mut voice_with(&params), samples(50))
    };
    let dry = level(0);
    let mut previous = dry;
    for drive in [1, 2, 10] {
        let driven = level(drive);
        assert!(
            driven >= previous && driven - dry <= dry / 100,
            "{driven} mV at {drive} thousandths, {previous} below, {dry} dry"
        );
        previous = driven;
    }
}

#[test]
fn a_drive_leaving_zero_mid_note_does_not_click() {
    // A1 through the lowest cutoff, nothing lifting it: close to a sine,
    // whose own steps are small beside a step in the gain.
    let mut held = struck(sound(), true);
    held.frequency = 55_000;
    held.cutoff = 0;
    held.resonance = 0;
    held.env_mod = 0;
    held.amplitude = 3_000;
    let mut voice = voice_with(&held);
    let mut last = 0;
    let mut steepest = 0;
    for _ in 0..samples(50) {
        let out = voice.next_frame().out;
        steepest = steepest.max((out - last).abs());
        last = out;
    }
    let loud = peak(&mut voice_with(&held), samples(50));
    // Near a crest, where a step in the gain shows most: within a period
    // of A1 (18 ms), or the test fails rather than hangs.
    let mut waited = 0;
    while last.abs() < loud * 9 / 10 {
        assert!(waited < samples(20), "no crest within 20 ms");
        waited += 1;
        let out = voice.next_frame().out;
        steepest = steepest.max((out - last).abs());
        last = out;
    }
    let mut driven = held;
    driven.drive = 1;
    voice.apply(&Coefficients::new(&driven, RATE));
    let jump = (0..samples(1))
        .map(|_| {
            let out = voice.next_frame().out;
            let jump = (out - last).abs();
            last = out;
            jump
        })
        .max()
        .unwrap_or(0);
    assert!(
        jump <= steepest,
        "{jump} mV in a sample after the change, {steepest} mV the steepest before"
    );
}

/// `word` folded into `hash`, a 64-bit FNV-1a: what the pinned samples
/// are compared by.
fn fnv(hash: u64, word: u32) -> u64 {
    word.to_le_bytes().iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The sum of the voice's outputs, pitch and envelope over notes that
/// reach every bound the voice holds a level to: the drive and the ladder's
/// `tanh` past its knee, the cutoff at its ceiling, slides up and down to
/// their snap (400 ms a scene: the slide's 60 ms reach it, which 150 ms did
/// not). A change of how a level is held (issue #104) must not change one
/// bit of it. Taken before that change, the snap's removal checked to
/// change it.
#[test]
fn the_voice_plays_the_same_samples() {
    let quiet = struck(sound(), true);
    let loud = Acidity {
        cutoff: FULL,
        resonance: FULL,
        env_mod: FULL,
        accent: FULL,
        drive: FULL,
        amplitude: 5_000,
        note: Note {
            accented: true,
            ..quiet.note
        },
        ..quiet
    };
    let mut half = loud;
    half.drive = 500;
    half.cutoff = 0;
    let mut slide = Acidity {
        frequency: 440_000,
        ..quiet
    };
    slide.note.glide = true;
    let mut down = Acidity {
        frequency: 27_500,
        ..loud
    };
    down.note.glide = true;
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut voice = AcidityVoice::new();
    for scene in [quiet, loud, half, slide, down, struck(loud, false)] {
        voice.apply(&Coefficients::new(&scene, RATE));
        for _ in 0..samples(400) {
            let frame = voice.next_frame();
            for word in [
                frame.out.cast_unsigned(),
                frame.env.cast_unsigned(),
                voice.pitch().to_bits(),
                voice.filter_envelope().to_bits(),
            ] {
                hash = fnv(hash, word);
            }
        }
    }
    assert_eq!(hash, 0x6d2e_3984_bdb8_1723, "{hash:#018x}");
}
