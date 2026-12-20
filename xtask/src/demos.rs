//! The browser simulator's demos (journal/D-064): a patch file, captured on
//! the module by `cargo probe save` or composed for the page, turned into a
//! patches image the page boots with.
//!
//! The patch file is loaded the way `cargo probe load` loads it on the module:
//! through the module's own server (`oc_protocol::server`), here over the
//! simulator instead of a USB port, so a demo plays what the module plays from
//! the same file. It is then saved in the first patch slot, the one the
//! simulator loads at start, and checked: a simulator started on the image
//! must save the same patch again.

use std::fs;
use std::io;
use std::path::Path;

use anyhow::{Context, Result, bail};
use oc_core::patch::store::Started;
use oc_core::patch::{PatchName, PatchOutcome, PatchRequest, PatchSlot};
use oc_core::splash;
use oc_probe::patch::{self, Patch};
use oc_sim::Simulator;

use crate::loopback::session;

/// The demos' directory, under `web/sim/` and `dist/web/sim/`.
pub(crate) const DEMOS_DIR: &str = "demos";

/// The page's list of demos, with each one's inputs and routes.
const INDEX: &str = "index.json";

/// The slot a demo's patch is saved in.
const SLOT: usize = 0;

/// The name a demo's patch takes on the module's patch page: its file's
/// stem, `acid-jam` as `ACID JAM`.
fn patch_name(stem: &str) -> PatchName {
    PatchName::from_text(&stem.replace(['-', '_'], " "))
}

/// The patches image of the patch in `text`, saved under `name`.
///
/// The simulators stay in their boot splash, which holds the applets still:
/// playing, one that redraws its steps (`CHANGE`) would no longer have those
/// of the file, nor the same ones from one reading to the next.
pub(crate) fn image(text: &str, name: PatchName) -> Result<Vec<u8>> {
    let wanted = Patch::from_toml(text).map_err(anyhow::Error::msg)?;
    let mut client = session(Simulator::new())?;
    let skipped = patch::load(&mut client, &wanted)?;
    if !skipped.is_empty() {
        bail!("the simulator passed over: {}", skipped.join("; "));
    }
    let loaded = patch::save(&mut client)?;

    let mut simulator = client.into_inner().simulator;
    simulator.request_patch(PatchRequest::Save(PatchSlot::ALL[SLOT], name));
    simulator.step_many(2);
    if simulator.tick_count() >= u64::from(splash::DURATION_MICROS / 1_000) {
        bail!("the boot splash ended before the patch was read and stored");
    }
    let image = simulator.patches_image().to_vec();

    let mut fresh = Simulator::new();
    let started = fresh
        .keep_patches_image(Some(&image))
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    if started != Started::Loaded(PatchSlot::ALL[SLOT], PatchOutcome::Loaded) {
        bail!("a simulator started on the image did not load the demo: {started:?}");
    }
    let again = patch::save(&mut session(fresh)?)?;
    if again != loaded {
        bail!("the patch saved from the image differs from the one loaded");
    }
    Ok(image)
}

/// Builds every `web/sim/demos/*.toml` into `out` as `<stem>.patches`, and
/// copies the list and the patch files beside them.
pub(crate) fn build(from: &Path, out: &Path) -> Result<usize> {
    let index = fs::read_to_string(from.join(INDEX))
        .with_context(|| format!("cannot read {}", from.join(INDEX).display()))?;
    fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;
    fs::write(out.join(INDEX), &index)?;
    let mut built = 0;
    let mut entries: Vec<_> = fs::read_dir(from)?.collect::<io::Result<_>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != "toml") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if !index.contains(&format!("\"{stem}\"")) {
            bail!("{} is not listed in {INDEX}", path.display());
        }
        let text = fs::read_to_string(&path)?;
        let image = image(&text, patch_name(stem)).with_context(|| format!("demo {stem}"))?;
        fs::write(out.join(format!("{stem}.patches")), image)?;
        fs::write(out.join(format!("{stem}.toml")), text)?;
        built += 1;
    }
    Ok(built)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use oc_core::apps::weave::Signal;
    use oc_core::engine::TICK_RATE_HZ;
    use oc_core::platform::{CV_CHANNELS, MilliVolts};
    use oc_core::playback::Player;
    use oc_core::shared::cell::CellId;
    use oc_probe::patch::{self, Patch};
    use oc_sim::Simulator;

    use super::{DEMOS_DIR, image, patch_name, session};

    /// The page's demos, in the repository.
    fn demos() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../web/sim")
            .join(DEMOS_DIR)
    }

    #[test]
    fn a_demo_is_named_after_its_file() {
        assert_eq!(patch_name("acid-jam").as_str(), "ACID JAM");
    }

    /// Every demo the page offers loads whole on the simulator and comes
    /// back from its image.
    #[test]
    fn every_demo_builds() {
        let mut count = 0;
        for entry in std::fs::read_dir(demos()).unwrap() {
            let path = entry.unwrap().path();
            if path
                .extension()
                .is_some_and(|extension| extension == "toml")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                image(&text, patch_name("demo")).unwrap();
                count += 1;
            }
        }
        assert!(count > 0, "no demo found");
    }

    /// A sixteenth note at 120 beats a minute, in ticks.
    const SIXTEENTH: usize = 125;

    /// The sixteenths of `duet`'s loop, two bars.
    const LOOP_SIXTEENTHS: usize = 32;

    /// The ticks of `duet`'s loop.
    const LOOP_TICKS: usize = LOOP_SIXTEENTHS * SIXTEENTH;

    /// The level from which a port reads high.
    const HIGH_MV: MilliVolts = 1_000;

    /// What moves in `duet` by the links its file's header lists, by slot and
    /// observable: without its link, each stays where the panel left it.
    const MOVED: [(usize, &str, usize); 5] = [
        (2, "FREQ", 5),
        (2, "CUTOFF NOW", 50),
        (3, "FREQ", 3),
        (3, "DETUNE NOW", 20),
        (3, "LEVEL NOW", 50),
    ];

    /// What `duet` does on one tick.
    #[derive(Debug, Clone, Copy)]
    struct Moment {
        /// The gates of the two voices, `ACIDITY`'s then `SUPERSAW`'s.
        gates: [bool; 2],
        /// The note `NOTES` plays.
        note: MilliVolts,
        /// The envelope of `SUPERSAW`'s notes, `G1`.
        envelope: MilliVolts,
    }

    /// `duet` as the page starts it, nothing touched and nothing plugged in.
    fn duet() -> Simulator {
        let text = std::fs::read_to_string(demos().join("duet.toml")).unwrap();
        let image = image(&text, patch_name("duet")).unwrap();
        let mut simulator = Simulator::new();
        simulator.keep_patches_image(Some(&image)).unwrap();
        simulator
    }

    /// Runs one tick of `duet`.
    fn advance(simulator: &mut Simulator) -> Moment {
        simulator.advance();
        let apps = simulator.apps();
        let bus = apps.bus();
        Moment {
            gates: [0, 1].map(|voice| bus.level(0, Signal::Gate(voice).port()) >= HIGH_MV),
            note: bus.level(1, 0),
            envelope: apps.cells().reading(CellId::ALL[0]).level(),
        }
    }

    /// `loops` loops of `duet`, from its first note.
    fn loops(loops: usize) -> Vec<Vec<Moment>> {
        let mut simulator = duet();
        let first = std::iter::repeat_with(|| advance(&mut simulator))
            .take(LOOP_TICKS)
            .find(|moment| moment.gates[0])
            .expect("a note in the first two bars");
        let mut heard = vec![first];
        heard.extend((1..loops * LOOP_TICKS).map(|_| advance(&mut simulator)));
        heard.chunks(LOOP_TICKS).map(<[_]>::to_vec).collect()
    }

    /// The ticks at which `voice` starts a note in `pass`.
    fn starts(pass: &[Moment], voice: usize) -> Vec<usize> {
        (0..pass.len())
            .filter(|&tick| pass[tick].gates[voice] && (tick == 0 || !pass[tick - 1].gates[voice]))
            .collect()
    }

    /// A patch that redraws its steps as it plays builds all the same, and
    /// the image holds the steps of the file.
    #[test]
    fn a_demo_that_never_repeats_builds_as_its_file_has_it() {
        let text = std::fs::read_to_string(demos().join("duet.toml")).unwrap();
        let mut wanted = Patch::from_toml(&text).unwrap();
        let changes = wanted
            .slots
            .iter_mut()
            .filter_map(|slot| slot.params.get_mut("CHANGE"));
        assert_eq!(changes.map(|change| *change = "100".into()).count(), 2);
        let restless = wanted.to_toml().unwrap();
        let image = image(&restless, patch_name("duet")).unwrap();
        let mut simulator = Simulator::new();
        simulator.keep_patches_image(Some(&image)).unwrap();
        let built = patch::save(&mut session(simulator).unwrap()).unwrap();
        for (built, wanted) in built.slots.iter().zip(&wanted.slots) {
            assert_eq!(built.params.get("CHANGE"), wanted.params.get("CHANGE"));
            assert_eq!(built.state, wanted.state, "{}", wanted.app);
        }
    }

    #[test]
    fn the_duet_holds_two_uneven_rhythms_at_120_bpm() {
        assert_eq!(TICK_RATE_HZ, 1_000, "a tick a millisecond");
        let passes = loops(8);
        let rhythm = |pass: &[Moment], voice: usize| -> Vec<usize> {
            starts(pass, voice)
                .into_iter()
                .map(|tick| {
                    let place = (tick + SIXTEENTH / 2) / SIXTEENTH;
                    let off = tick.abs_diff(place * SIXTEENTH);
                    assert!(off <= 1, "voice {voice}: {off} ms off a sixteenth");
                    place
                })
                .collect()
        };
        let [line, pad] = [0, 1].map(|voice| rhythm(&passes[0], voice));
        for pass in &passes {
            assert_eq!(
                [0, 1].map(|voice| rhythm(pass, voice)),
                [&line, &pad].map(Clone::clone)
            );
        }
        assert_ne!(line, pad);
        for voice in [&line, &pad] {
            let gaps: Vec<_> = voice.windows(2).map(|two| two[1] - two[0]).collect();
            assert!(gaps.iter().any(|gap| *gap != gaps[0]), "even: {voice:?}");
        }
        assert!(
            line.iter().any(|place| place % 2 == 1),
            "nothing between the eighths: {line:?}"
        );
        assert!(line.len() < LOOP_SIXTEENTHS / 2, "a note a tick: {line:?}");
    }

    #[test]
    fn the_duet_changes_a_few_notes_at_a_time() {
        let passes = loops(32);
        let notes: Vec<Vec<MilliVolts>> = passes
            .iter()
            .map(|pass| {
                starts(pass, 0)
                    .into_iter()
                    .map(|tick| pass[tick].note)
                    .collect()
            })
            .collect();
        let changed = |from: &[MilliVolts], to: &[MilliVolts]| {
            from.iter().zip(to).filter(|(from, to)| from != to).count()
        };
        // The key's degree moves every two loops: inside them, CHANGE alone.
        let drawn: Vec<_> = notes
            .chunks(2)
            .map(|two| changed(&two[0], &two[1]))
            .collect();
        assert!(drawn.iter().any(|count| *count > 0), "nothing drawn anew");
        assert!(
            drawn.iter().all(|count| 3 * count <= notes[0].len()),
            "too many at once: {drawn:?}"
        );
        // G5 moves the line within its key between them: most of its notes,
        // more than CHANGE draws, unless it draws the same degree again.
        let moved = notes[1..31]
            .chunks(2)
            .filter(|two| 2 * changed(&two[0], &two[1]) > notes[0].len());
        assert!(moved.count() >= 5, "the line stays on its degree");
    }

    /// Every link of the file's header does something.
    #[test]
    fn the_links_of_the_duet_move_what_they_feed() {
        let mut simulator = duet();
        let mut seen = MOVED.map(|_| BTreeSet::new());
        for _ in 0..8 * LOOP_TICKS {
            simulator.advance();
            let apps = simulator.apps();
            for ((slot, name, _), seen) in MOVED.iter().zip(&mut seen) {
                let mut named = apps.at(*slot).unwrap().observables().iter();
                let index = named.position(|spec| spec.name == *name);
                let value = apps.observe(*slot, index.expect(name));
                seen.insert(format!("{value:?}"));
            }
        }
        for ((slot, name, least), seen) in MOVED.iter().zip(&seen) {
            let slot = slot + 1;
            assert!(seen.len() >= *least, "{slot}:{name} {}", seen.len());
        }
        // G1 is the envelope of SUPERSAW's own notes: up after each starts.
        // From the second loop: WEAVE plays the first step of all before it
        // knows the clock's tempo, so short.
        for pass in &loops(3)[1..] {
            for start in starts(pass, 1) {
                let attack = pass[start..].iter().take(80);
                let peak = attack.map(|moment| moment.envelope).max();
                assert!(peak >= Some(4_500), "the note at {start}: {peak:?}");
            }
        }
    }

    /// The envelope that swells `SUPERSAW` lowers `ACIDITY`, heard on the
    /// outputs.
    #[test]
    fn the_duet_lowers_one_voice_under_the_other() {
        const RATE_HZ: u32 = 48_000;
        /// How long each loudness is measured, in ticks.
        const WINDOW: usize = 20;
        let mut simulator = duet();
        let mut player = Player::new(RATE_HZ);
        // The loudness of ACIDITY and of SUPERSAW's left side, each squared
        // and summed, and the windows counted: SUPERSAW at rest, then up.
        let mut heard = [([0.0_f64; 2], 0_u32); 2];
        for _ in 0..4 * LOOP_TICKS / WINDOW {
            let mut samples: Vec<[MilliVolts; CV_CHANNELS]> = Vec::new();
            let moments: Vec<_> = (0..WINDOW)
                .map(|_| {
                    let moment = advance(&mut simulator);
                    samples.extend(
                        (0..RATE_HZ / TICK_RATE_HZ).map(|_| player.play(simulator.patch())),
                    );
                    moment
                })
                .collect();
            if !moments.iter().all(|moment| moment.gates[0]) {
                continue;
            }
            let held = |least: MilliVolts, most: MilliVolts| {
                moments
                    .iter()
                    .all(|moment| (least..=most).contains(&moment.envelope))
            };
            let Some(state) = [held(0, 100), held(3_000, 5_000)]
                .iter()
                .position(|held| *held)
            else {
                continue;
            };
            let count = f64::from(u32::try_from(samples.len()).unwrap());
            for (output, sum) in heard[state].0.iter_mut().enumerate() {
                let level = |sample: &[MilliVolts; CV_CHANNELS]| f64::from(sample[output]);
                let mean = samples.iter().map(level).sum::<f64>() / count;
                *sum += samples
                    .iter()
                    .map(|sample| (level(sample) - mean).powi(2))
                    .sum::<f64>()
                    / count;
            }
            heard[state].1 += 1;
        }
        let [rest, up] = heard.map(|(sums, windows)| {
            assert!(windows > 10, "{windows} windows");
            sums.map(|sum| (sum / f64::from(windows)).sqrt())
        });
        assert!(up[0] < rest[0] / 2.0, "ACIDITY: {rest:?} mV, then {up:?}");
        assert!(
            up[0] > rest[0] / 8.0,
            "ACIDITY gone: {rest:?} mV, then {up:?}"
        );
        assert!(up[1] > 10.0 * rest[1], "SUPERSAW: {rest:?} mV, then {up:?}");
    }
}
