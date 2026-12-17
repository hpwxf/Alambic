//! What `CONTOUR`'s preview draws, column for column (journal/D-066): a
//! checksum per model of its silhouette over a grid of configurations, for
//! every highlight and through a run of the envelope, so that a change of
//! how the preview is built cannot change one column, one highlight, the
//! playhead or the sustain marker unnoticed. The reference screens show two
//! models only; this covers the nine.
//!
//! The checksums were taken on the preview's own code, and held while its
//! staged models were tried as tables of stages, then given up (slower to
//! draw on the module). Retake them only for an intended change, after
//! looking at it.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::fmt::Write as _;

use oc_core::apps::contour::engine::{Config, Contour, Model, Retrig, TrigMode};
use oc_core::apps::contour::preview::{Highlight, Silhouette, sample};
use oc_core::apps::contour::view::COLUMNS;

/// Every highlight the settings ask for.
const HIGHLIGHTS: [Highlight; 9] = [
    Highlight::None,
    Highlight::Delay,
    Highlight::Attack,
    Highlight::Hold,
    Highlight::Decay,
    Highlight::Sustain,
    Highlight::Release,
    Highlight::Surge,
    Highlight::All,
];

/// The checksum of each model's previews, in the order of `Model::ALL`.
const PINNED: [(Model, u64); 9] = [
    (Model::Adsr, 0x12f4_f64b_f8b4_ca04),
    (Model::Ad, 0x518a_3f22_3ed5_04a9),
    (Model::Dadsr, 0x5250_cec9_8ee0_aafb),
    (Model::Vactrol, 0x5655_fdd9_dc94_c62e),
    (Model::Duck, 0x4426_8495_7c89_ffc7),
    (Model::Bounce, 0x7830_03fa_14de_2a29),
    (Model::Cycle, 0x3a64_9807_244f_13af),
    (Model::Step, 0x22b7_396e_8f03_b715),
    (Model::Double, 0x4fc2_0e75_beb2_44ce),
];

/// `model` under both modes and several counts, each with its defaults,
/// with every time short and every amount at one end, and at the other.
fn configs(model: Model) -> Vec<Config> {
    let mut out = Vec::new();
    for trig_mode in [TrigMode::Gate, TrigMode::Trig] {
        for (count, attack_us, odd) in [
            (1, 1_000, false),
            (4, 4_000, true),
            (7, 7_000, false),
            (16, 10_000, true),
            (17, 13_000, false),
        ] {
            let base = Config {
                model,
                trig_mode,
                count,
                retrig: Retrig::Continue,
                ..Config::default()
            };
            out.push(base);
            out.push(Config {
                attack_us,
                decay_us: 2_000_000,
                release_us: 1_000,
                delay_us: if odd { 900_000 } else { 0 },
                hold_us: if odd { 40_000 } else { 0 },
                sustain: 0,
                strike: 0,
                ring: 1_000,
                depth: 1_000,
                gravity: 100,
                break_level: 1_000,
                surge_us: 7_000_000,
                curve: -100,
                level_mv: 2_500,
                span_us: 9_000_000,
                ..base
            });
            out.push(Config {
                attack_us: 10_000_000,
                decay_us: 1_000,
                release_us: 10_000_000,
                delay_us: 1_000,
                hold_us: 10_000_000,
                sustain: 1_000,
                strike: 1_000,
                ring: 0,
                depth: 0,
                gravity: 1_000,
                break_level: 0,
                surge_us: 1_000,
                curve: 100,
                level_mv: 5_000,
                span_us: 1_000,
                ..base
            });
        }
    }
    out
}

/// FNV-1a, a byte at a time.
struct Fnv(u64);

impl Fnv {
    fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn column(&mut self, column: Option<usize>) {
        match column {
            None => self.bytes(&[0]),
            Some(column) => {
                self.bytes(&[1]);
                self.bytes(&u32::try_from(column).unwrap().to_le_bytes());
            }
        }
    }

    fn silhouette(&mut self, silhouette: &Silhouette<COLUMNS>) {
        for height in silhouette.heights {
            self.bytes(&height.to_le_bytes());
        }
        self.column(silhouette.highlight.map(|span| span.start));
        self.column(silhouette.highlight.map(|span| span.end));
        self.column(silhouette.playhead);
        self.column(silhouette.sustain_end);
    }
}

/// The checksum of `model`'s previews: each configuration under every
/// highlight at rest, then while it runs, a gate held 120 ms in 200, its
/// silhouette taken every seventh tick.
fn checksum(model: Model) -> u64 {
    let mut hash = Fnv(0xcbf2_9ce4_8422_2325);
    for config in configs(model) {
        for highlight in HIGHLIGHTS {
            hash.silhouette(&sample::<COLUMNS>(&config, None, highlight));
        }
        let mut contour = Contour::new();
        for tick in 0..400_u32 {
            contour.step(&config, tick % 200 < 120, 0, 7_919 + tick * 1_000);
            if tick % 7 == 0 {
                let running = sample::<COLUMNS>(&config, Some(&contour), Highlight::Attack);
                hash.silhouette(&running);
            }
        }
    }
    hash.0
}

#[test]
fn every_model_s_preview_is_unchanged() {
    let found: Vec<(Model, u64)> = Model::ALL.map(|model| (model, checksum(model))).to_vec();
    let mut table = String::new();
    for (model, sum) in &found {
        writeln!(table, "    (Model::{model:?}, {sum:#018x}),").unwrap();
    }
    assert_eq!(
        found,
        PINNED.to_vec(),
        "a model's preview changed; if on purpose, retake:\n{table}"
    );
}
