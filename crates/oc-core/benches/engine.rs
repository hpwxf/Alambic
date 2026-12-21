//! Performance guard rails for the shared core.
//!
//! The firmware runs [`Engine::tick`](oc_core::Engine::tick) at 1 kHz on a
//! 600 MHz Cortex-M7, which is a budget of one millisecond. These benchmarks
//! measure the host, so the absolute numbers are not the target; what matters
//! is catching a regression that makes the tick or the screen rendering
//! dramatically more expensive. Text and shape drawing, against
//! `embedded-graphics`, have their own bench: `benches/graphics.rs`.

#![expect(clippy::unwrap_used, reason = "a bench's panic is its failure report")]
#![expect(
    missing_docs,
    reason = "criterion's macros generate the entry point, without a doc"
)]

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

use oc_core::apps::App as _;
use oc_core::apps::AppId;
use oc_core::apps::acidity::dsp::{Acidity, Note};
use oc_core::apps::diagnostic::DiagnosticApp;
use oc_core::apps::param::ParamValue;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::sound::Params;
use oc_core::apps::supersaw::dsp::{FULL, Part, SQUARE_WIDTH, Supersaw};
use oc_core::apps::supersaw::generator::SupersawParams;
use oc_core::apps::tone::ToneApp;
use oc_core::apps::weave::WeaveApp;
use oc_core::apps::{InputSnapshot, InputSource, TickContext};
use oc_core::audio::Route;
use oc_core::buttons::ButtonReader;
use oc_core::calibration::{CvInputCalibration, CvOutputCalibration};
use oc_core::framebuffer::FrameBuffer;
use oc_core::menu::Menu;
use oc_core::modulation::pool::Assignments;
use oc_core::modulation::{Assign, Effect, Source};
use oc_core::platform::{Button, ControlEvents, CvChannel, TriggerChannel};
use oc_core::playback::{Follower, Patch, Setup, Voice, Voices};
use oc_core::render_cache::RenderCache;
use oc_core::shared::cell::{CellId, CellKind, CellSettings, LfoShape};
use oc_core::shared::clock::Ratio;
use oc_core::testing::{MockEngine, Standalone, mock_engine};

/// A snapshot with all four inputs and all four triggers busy.
fn busy_snapshot() -> InputSnapshot {
    let controls = ControlEvents {
        encoder_delta: [1, -1],
        button_down: [false, false, true, false],
    };
    InputSnapshot {
        cv: [-2_500, 0, 1_234, 4_800],
        triggers: [true, false, true, false],
        buttons: ButtonReader::new().update(&controls),
        controls,
        elapsed_micros: 1_000,
        ..InputSnapshot::default()
    }
}

/// Four applets playing, their settings and their inputs on the module's
/// clock and its twelve cells if `shared`, on the jacks if not
/// (journal/D-074).
fn four_apps(shared: bool) -> MockEngine {
    let mut engine = mock_engine(0);
    let host = engine.apps_mut();
    let apps = [AppId::Melody, AppId::Weave, AppId::Acidity, AppId::Contour];
    for (slot, id) in apps.into_iter().enumerate() {
        assert!(host.select_at(slot, id));
    }
    let clock = InputSource::Clock(Ratio::times(4).unwrap());
    for (index, cell) in CellId::ALL.into_iter().enumerate() {
        let kinds = [
            CellKind::Number,
            CellKind::Lfo,
            CellKind::Env,
            CellKind::Sample,
            CellKind::Vca,
        ];
        let before = CellId::ALL[index.saturating_sub(1)];
        let settings = CellSettings {
            kind: kinds[index % kinds.len()],
            shape: LfoShape::Sine,
            synced: true,
            input: clock,
            signal: InputSource::Cell(before),
            ..CellSettings::DEFAULT
        };
        if shared {
            host.set_cell(cell, settings).unwrap();
        }
    }
    for slot in 0..apps.len() {
        if shared {
            host.set_input(slot, 0, clock).unwrap();
        }
        // The first eight cells, as when there were no more: the same
        // assignments, the four cells past them computed all the same.
        for (count, cell) in CellId::ALL.into_iter().take(8).enumerate() {
            let jack = CvChannel::ALL[count % CvChannel::ALL.len()];
            let assign = Assign {
                input: Some(if shared {
                    Source::Cell(cell)
                } else {
                    Source::Jack(jack)
                }),
                effect: Effect::Add,
                ..Assign::NONE
            };
            // On those of its first eight settings that take one: 22 in all.
            let _ = host.set_assign(slot, count, assign);
        }
    }
    engine
}

fn engine_tick(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("engine");

    group.bench_function("tick_idle", |bencher| {
        let mut engine = mock_engine(0);
        bencher.iter(|| {
            engine.clock().advance(1_000);
            black_box(engine.tick())
        });
    });

    group.bench_function("tick_busy", |bencher| {
        let mut engine = mock_engine(0);
        {
            let (analog_in, _, digital_in, ..) = engine.parts_mut();
            analog_in.patch(CvChannel::One, -2_500);
            analog_in.patch(CvChannel::Two, 1_234);
            analog_in.patch(CvChannel::Four, 4_800);
            digital_in.set(TriggerChannel::One, true);
            digital_in.set(TriggerChannel::Three, true);
        }
        bencher.iter(|| {
            {
                let (_, _, _, controls, _) = engine.parts_mut();
                controls.turn(1, 1);
                controls.hold(Button::Up, true);
            }
            engine.clock().advance(1_000);
            black_box(engine.tick())
        });
    });

    for (name, shared) in [("four_apps", false), ("four_apps_shared", true)] {
        group.bench_function(name, |bencher| {
            let mut engine = four_apps(shared);
            let mut ms = 0_i32;
            bencher.iter(|| {
                // The same steps either way, a sixteenth at 120 BPM, and a
                // ramp on every CV.
                ms = (ms + 1) % 1_000;
                let (analog, _, triggers, ..) = engine.parts_mut();
                triggers.set(TriggerChannel::One, ms % 125 < 62);
                for channel in CvChannel::ALL {
                    analog.patch(channel, ms);
                }
                engine.clock().advance(1_000);
                black_box(engine.tick())
            });
        });
    }

    group.finish();
}

fn applet(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("applet");

    group.bench_function("update", |bencher| {
        let mut app = DiagnosticApp::new();
        let snapshot = busy_snapshot();
        bencher.iter(|| black_box(app.update(black_box(&snapshot))));
    });

    group.bench_function("render", |bencher| {
        let mut app = DiagnosticApp::new();
        app.update(&busy_snapshot());
        let mut frame = FrameBuffer::new();
        let context = TickContext {
            tick_count: 123_456,
            duration_micros: 987,
            cv_out: *app.outputs(),
            outputs_forced: false,
        };
        bencher.iter(|| {
            app.render(&mut frame, &context);
            black_box(frame.lit_pixels())
        });
    });

    group.finish();
}

/// The panel driving a Ratchet tick by tick, its buttons debounced.
struct RatchetPanel {
    app: Standalone<RatchetApp>,
    reader: ButtonReader,
}

impl RatchetPanel {
    /// One tick: the encoders' switches down or up, the left one first, the
    /// right encoder turned, `CV1` at `cv`.
    fn step(&mut self, switches: [bool; 2], turns: i8, cv: i32) {
        let controls = ControlEvents {
            encoder_delta: [0, turns],
            button_down: [switches[0], switches[1], false, false],
        };
        let snapshot = InputSnapshot {
            cv: [cv, 0, 0, 0],
            triggers: [false; 4],
            buttons: self.reader.update(&controls),
            controls,
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        self.app.update(&snapshot);
    }

    /// Clicks the encoders `switches` names.
    fn click(&mut self, switches: [bool; 2]) {
        for down in [switches, [false; 2]] {
            for _ in 0..4 {
                self.step(down, 0, 0);
            }
        }
    }
}

/// A Ratchet with `CV1` on `COUNT`, its input submenu open when `submenu`,
/// `CV1` swinging over the whole span of the page's traces, and the render
/// cache that holds them.
fn ratchet_app(submenu: bool) -> (Standalone<RatchetApp>, RenderCache) {
    let mut panel = RatchetPanel {
        app: Standalone::new(RatchetApp::new()),
        reader: ButtonReader::new(),
    };
    // The right click opens the submenu, the left one closes it.
    panel.click([false, true]);
    panel.step([false; 2], 1, 0);
    let mut cache = RenderCache::Empty;
    let mut frame = FrameBuffer::new();
    for tick in 0..4_200 {
        panel.step([false; 2], 0, (tick % 1_000 - 500_i32).abs() * 16 - 3_500);
        let context = TickContext::default();
        panel
            .app
            .render_with_cache(&mut frame, &context, &mut cache);
    }
    if !submenu {
        panel.click([true, false]);
    }
    assert_eq!(panel.app.assigning().is_some(), submenu);
    (panel.app, cache)
}

fn ratchet(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("ratchet");
    // The submenu's page is drawn in place of the main screen: either is to
    // compare with `applet/render`, whose module cost is measured.
    for (name, submenu) in [("render_main", false), ("render_submenu", true)] {
        group.bench_function(name, |bencher| {
            let (app, mut cache) = ratchet_app(submenu);
            let mut frame = FrameBuffer::new();
            let context = TickContext {
                tick_count: 0,
                duration_micros: 0,
                cv_out: [0; 4],
                outputs_forced: false,
            };
            bencher.iter(|| {
                app.render_with_cache(&mut frame, &context, &mut cache);
                black_box(frame.lit_pixels())
            });
        });
    }
    group.finish();
}

fn menu(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("menu");

    // The menu takes the panel over from the applet, so it is drawn instead of
    // the applet's screen, never on top of it: what matters is that it stays in
    // the same order of magnitude as `applet/render`.
    group.bench_function("render", |bencher| {
        let mut menu = Menu::new();
        menu.open(AppId::Scope);
        let mut frame = FrameBuffer::new();
        bencher.iter(|| {
            menu.render(&mut frame);
            black_box(frame.lit_pixels())
        });
    });

    group.finish();
}

fn conversions(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("conversions");
    let input = CvInputCalibration::FACTORY;
    let output = CvOutputCalibration::FACTORY;

    group.bench_function("adc_code_to_millivolts", |bencher| {
        bencher.iter(|| {
            let mut total = 0i64;
            for code in (0u16..4_096).step_by(16) {
                total += i64::from(input.to_millivolts(black_box(code)));
            }
            black_box(total)
        });
    });

    group.bench_function("millivolts_to_dac_code", |bencher| {
        bencher.iter(|| {
            let mut total = 0u32;
            for millivolts in (-3_000..6_000).step_by(37) {
                total += u32::from(output.to_code(black_box(millivolts)));
            }
            black_box(total)
        });
    });

    group.finish();
}

/// One sample of the four outputs, as the audio interrupt will compute it
/// 48 000 times a second (journal/D-033): `TONE`'s four waveforms, then each
/// sample to a DAC code.
fn voice(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("voice");
    let mut voice = Voice::new(48_000);
    voice.set_params(&ToneApp::new().params(&Assignments::none()));
    let output = CvOutputCalibration::FACTORY;

    group.bench_function("tone_sample_to_codes", |bencher| {
        bencher.iter(|| {
            let samples = voice.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });

    // The seven sawtooths, their sums and high-passes and the sub-octave
    // (journal/D-037), in `f32` (journal/D-039), every part read.
    let mut bank = Voice::new(48_000);
    let mut sound = SupersawParams {
        saw: Supersaw {
            frequency: 110_000,
            detune: FULL / 2,
            mix: FULL / 2,
            shape: 0,
            width: SQUARE_WIDTH,
            amplitude: 1_000,
        },
        parts: [
            Some(Part::Left),
            Some(Part::Right),
            Some(Part::Sub),
            Some(Part::Mono),
        ],
    };
    bank.set_params(&Params::supersaw(sound));
    group.bench_function("supersaw_sample_to_codes", |bencher| {
        bencher.iter(|| {
            let samples = bank.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });

    // The same bank through the voices of every slot, alone along its
    // route, then beside a second bank on C and D (journal/D-046): what the
    // routing costs the interrupt, and what a second instance does.
    let one = Patch::single(Params::supersaw(sound), Route::first(3));
    let mut alone = Voices::new(48_000);
    alone.apply(&Follower::new().follow(&one, 48_000).unwrap());
    group.bench_function("supersaw_routed_sample_to_codes", |bencher| {
        bencher.iter(|| {
            let samples = alone.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });
    let mut two = Patch::OFF;
    two.set_params(0, Params::supersaw(sound));
    two.set_route(0, Route::first(2));
    two.set_params(1, Params::supersaw(sound));
    let mut route = Route::OFF;
    route.set(0, Some(CvChannel::Three));
    route.set(1, Some(CvChannel::Four));
    two.set_route(1, route);
    let mut pair = Voices::new(48_000);
    pair.apply(&Follower::new().follow(&two, 48_000).unwrap());
    group.bench_function("two_supersaws_routed_sample_to_codes", |bencher| {
        bencher.iter(|| {
            let samples = pair.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });

    // The same as squares: one more corrected sawtooth per voice.
    sound.saw.shape = FULL;
    bank.set_params(&Params::supersaw(sound));
    group.bench_function("supersaw_square_sample_to_codes", |bencher| {
        bencher.iter(|| {
            let samples = bank.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });
    sound.saw.shape = 0;

    // What the loop prepares whenever the parameters change, a CV moving
    // them every tick (journal/D-040).
    let params = Params::supersaw(sound);
    group.bench_function("supersaw_setup", |bencher| {
        bencher.iter(|| black_box(Setup::new(black_box(&params), 47_619)));
    });

    group.finish();
}

/// `ACIDITY`'s voice (journal/D-051), its sample and its setup, as `voice`
/// times the others.
fn acidity_voice(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("voice");
    // The oscillator, the envelopes, the
    // ladder at a cutoff that moves every sample, resonant and driven; then
    // the same while it slides, its step and its inverse every sample.
    let mut acidity = Acidity {
        frequency: 55_000,
        shape: FULL / 2,
        width: SQUARE_WIDTH,
        cutoff: 400,
        resonance: 900,
        env_mod: 600,
        decay_ms: 2_000,
        vca_decay_ms: 3_000,
        vca_open: false,
        accent: FULL,
        slide_ms: 200,
        drive: FULL / 2,
        amplitude: 1_000,
        note: Note {
            strike: 1,
            gate: true,
            glide: false,
            accented: true,
        },
    };
    let mut voice = Voice::new(48_000);
    voice.set_params(&Params::acidity(acidity));
    let output = CvOutputCalibration::FACTORY;
    group.bench_function("acidity_sample_to_codes", |bencher| {
        bencher.iter(|| {
            let samples = voice.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });
    acidity.note.glide = true;
    let low = Setup::new(&Params::acidity(acidity), 48_000);
    acidity.frequency = 880_000;
    let high = Setup::new(&Params::acidity(acidity), 48_000);
    let mut sliding = voice.clone();
    let mut count = 0u32;
    group.bench_function("acidity_sliding_sample_to_codes", |bencher| {
        bencher.iter(|| {
            // Four octaves up or down every 4096 samples: always on the way.
            count = count.wrapping_add(1);
            if count.is_multiple_of(4_096) {
                sliding.apply(if count & 4_096 == 0 { &low } else { &high });
            }
            let samples = sliding.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });
    let params = Params::acidity(acidity);
    group.bench_function("acidity_setup", |bencher| {
        bencher.iter(|| black_box(Setup::new(black_box(&params), 47_619)));
    });

    group.finish();
}

/// `ENTROPIC`'s lane (journal/D-061), its costliest program (`METAL`, six
/// resonators) through a resonant filter, crushed; its setup; and the
/// applet's picture, a tick of its own lane analysed.
fn entropic_voice(criterion: &mut Criterion) {
    use oc_core::apps::entropic::EntropicApp;
    use oc_core::apps::entropic::dsp::{Entropic, Lane, Mode, Program};
    let mut group = criterion.benchmark_group("voice");
    let lane = |program, mode| Lane {
        program,
        frequency: 500,
        shape: 700,
        extra: 700,
        mode,
        cutoff: 700,
        resonance: 800,
        crush: 4,
        looping: 0,
    };
    let sound = Entropic {
        lane: Some(lane(Program::Metal, Mode::BandPass)),
        amplitude: 1_500,
        ..Entropic::OFF
    };
    let mut voice = Voice::new(48_000);
    voice.set_params(&Params::entropic(sound));
    let output = CvOutputCalibration::FACTORY;
    group.bench_function("entropic_sample_to_codes", |bencher| {
        bencher.iter(|| {
            let samples = voice.next_sample();
            black_box(samples.map(|level| output.to_code(level)))
        });
    });
    // The programs whose levels are held or weighed every sample: the
    // colour's five noises, three of them held at full scale, and the
    // primes' five faded squares.
    for (name, program) in [
        ("entropic_color_sample_to_codes", Program::Color),
        ("entropic_primes_sample_to_codes", Program::Primes),
    ] {
        let mut voice = Voice::new(48_000);
        voice.set_params(&Params::entropic(Entropic {
            lane: Some(lane(program, Mode::BandPass)),
            ..sound
        }));
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                let samples = voice.next_sample();
                black_box(samples.map(|level| output.to_code(level)))
            });
        });
    }
    let params = Params::entropic(sound);
    group.bench_function("entropic_setup", |bencher| {
        bencher.iter(|| black_box(Setup::new(black_box(&params), 47_619)));
    });
    let mut app = Standalone::new(EntropicApp::new());
    let input = InputSnapshot::default();
    group.bench_function("entropic_update", |bencher| {
        bencher.iter(|| black_box(app.update(black_box(&input))));
    });
    group.finish();
}

/// `MORTAR`'s voice (journal/D-072), each model struck with
/// a sweep, a click and some drive; its setup; and the applet's update while
/// its picture draws (a setting moved every update, so that each draws a
/// slice of a new picture).
fn mortar_voice(criterion: &mut Criterion) {
    use oc_core::apps::App as _;
    use oc_core::apps::mortar::dsp::{Hit, Model, Mortar};
    use oc_core::apps::mortar::{MortarApp, Setting};
    use oc_core::apps::param::ParamValue;
    let mut group = criterion.benchmark_group("voice");
    let sound = |model| Mortar {
        model,
        frequency: 49_000,
        decay_ms: 800,
        sweep: 24,
        bend_ms: 20,
        tone: 500,
        click: 500,
        drive: 300,
        accent: 500,
        amplitude: 2_000,
        hit: Hit {
            strike: 1,
            accented: true,
        },
    };
    let output = CvOutputCalibration::FACTORY;
    for (name, model) in [
        ("mortar_808_sample_to_codes", Model::Sine),
        ("mortar_909_sample_to_codes", Model::Shaped),
        ("mortar_fm_sample_to_codes", Model::Fm),
        ("mortar_acoustic_sample_to_codes", Model::Membrane),
        ("mortar_hard_sample_to_codes", Model::Folded),
        ("mortar_bass_sample_to_codes", Model::Glide),
        ("mortar_layer_sample_to_codes", Model::Layered),
        ("mortar_simmons_sample_to_codes", Model::Filtered),
        ("mortar_resonant_sample_to_codes", Model::Bridged),
    ] {
        let mut voice = Voice::new(47_619);
        voice.set_params(&Params::mortar(sound(model)));
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                let samples = voice.next_sample();
                black_box(samples.map(|level| output.to_code(level)))
            });
        });
    }
    let params = Params::mortar(sound(Model::Fm));
    group.bench_function("mortar_setup", |bencher| {
        bencher.iter(|| black_box(Setup::new(black_box(&params), 47_619)));
    });
    let mut app = Standalone::new(MortarApp::new());
    let input = InputSnapshot::default();
    let mut tone = 0;
    group.bench_function("mortar_update_drawing", |bencher| {
        bencher.iter(|| {
            tone = 1_000 - tone;
            let _ = app.set(Setting::Tone as usize, ParamValue::Number(tone));
            black_box(app.update(black_box(&input)))
        });
    });
    group.finish();
}

/// `WEAVE` at its heaviest: a loop of one group of 32 steps on `1/64T`,
/// `VARIATION 80 %`, `FLOW 60 %`, its derived voices by `CONTRAST`, so that
/// each group start plans the first voice and replans the three others.
fn weave_app() -> Standalone<WeaveApp> {
    let mut app = Standalone::new(WeaveApp::new());
    for (index, value) in [
        (0, ParamValue::Number(32)),
        (2, ParamValue::Number(70)),
        (5, ParamValue::Number(80)),
        (6, ParamValue::Number(32)),
        (7, ParamValue::Choice(11)),
        (8, ParamValue::Number(60)),
        (10, ParamValue::Choice(3)),
    ] {
        app.set(index, value).unwrap();
    }
    app
}

/// A tick of 1 ms, `CLOCK` high for the first 2 of every 10.
fn weave_tick(app: &mut Standalone<WeaveApp>, tick: u32) {
    let mut triggers = [false; 4];
    triggers[0] = tick % 10 < 2;
    black_box(app.update(&InputSnapshot {
        triggers,
        elapsed_micros: 1_000,
        ..InputSnapshot::default()
    }));
}

fn weave(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("weave");

    // A whole group, 32 clocks of 10 ms: the mean tick, group start
    // included.
    group.bench_function("group_of_320_ticks", |bencher| {
        let mut app = weave_app();
        let mut tick = 0;
        bencher.iter(|| {
            for _ in 0..320 {
                weave_tick(&mut app, tick);
                tick += 1;
            }
        });
    });

    // The slowest tick of each group, where a step starts in every voice
    // or the group begins: what the 1 ms budget has to hold.
    group.bench_function("slowest_tick_of_a_group", |bencher| {
        let mut app = weave_app();
        let mut tick = 0;
        bencher.iter_custom(|groups| {
            let mut total = std::time::Duration::ZERO;
            for _ in 0..groups {
                let mut slowest = std::time::Duration::ZERO;
                for _ in 0..320 {
                    let start = std::time::Instant::now();
                    weave_tick(&mut app, tick);
                    slowest = slowest.max(start.elapsed());
                    tick += 1;
                }
                total += slowest;
            }
            total
        });
    });

    let mut app = weave_app();
    for tick in 0..200 {
        weave_tick(&mut app, tick);
    }
    let mut frame = FrameBuffer::new();
    let context = TickContext {
        tick_count: 200,
        duration_micros: 1_000,
        cv_out: [0; 4],
        outputs_forced: false,
    };
    // A frame as most are, its layout kept in the render cache.
    group.bench_function("render", |bencher| {
        let mut cache = RenderCache::Empty;
        bencher.iter(|| {
            app.render_with_cache(&mut frame, &context, &mut cache);
            black_box(frame.lit_pixels())
        });
    });
    // A frame after a change of what its layout is drawn from: the loop
    // planned again, every voice.
    group.bench_function("render_laid_out_anew", |bencher| {
        bencher.iter_batched_ref(
            || RenderCache::Empty,
            |cache| {
                app.render_with_cache(&mut frame, &context, cache);
                black_box(frame.lit_pixels())
            },
            criterion::BatchSize::SmallInput,
        );
    });
    // A tick's step of the preparation of such a frame: the first voice's
    // layout, then a derived voice's.
    group.bench_function("prepare_the_first_voice", |bencher| {
        bencher.iter_batched_ref(
            || RenderCache::Empty,
            |cache| black_box(app.prepare(cache)),
            criterion::BatchSize::SmallInput,
        );
    });
    group.bench_function("prepare_a_derived_voice", |bencher| {
        bencher.iter_batched_ref(
            || {
                let mut cache = RenderCache::Empty;
                app.prepare(&mut cache);
                cache
            },
            |cache| black_box(app.prepare(cache)),
            criterion::BatchSize::SmallInput,
        );
    });

    group.finish();
}

criterion_group!(
    benches,
    weave,
    engine_tick,
    applet,
    ratchet,
    menu,
    conversions,
    voice,
    acidity_voice,
    entropic_voice,
    mortar_voice
);
criterion_main!(benches);
