# D-044 — Generators for the audio output: the voice no longer names the Supersaw

| | |
|---|---|
| **Identifier** | D-044 |
| **Date** | 2026-12-06 (last revision, [R5](#r5)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `7ac8496` (entry); `bbc05ae` (11a); adopted in `13d85a6` (11b); revisions `61b26ea`, `c102866` |
| **Relations** | step 2 of D-043's path; revises D-033 (the shape of `Params` and `Voice`) and D-037 (where the Supersaw's bank lives); keeps D-040 (the `Setup` prepared in the loop, copied by the interrupt) and D-042 (one sample per period); a voice per instance and routes since D-046; generators added by D-051 and D-061; `oc-dsp` compiled for speed by D-038; measured by D-029 (`voice`, `voice_params`, `audio`) |

## 1. Context

D-043 took the apps out of the core on the control side: the engine reaches them only through the `App` trait. On
2026-11-21 the signal side still named an app (`crates/oc-core/src/audio/mod.rs`):

* `Channel` was a closed enum: `Level`, `Tone`, `Supersaw(Part)`;
* `Params` carried a `supersaw` field for every app;
* `Setup` carried a `supersaw::Setup` and a `bank_used` flag;
* `Voice` held the Supersaw's bank, and `next_sample` dispatched on `Channel` at every sample;
* the bank lived in `audio/supersaw/`, beside the generic blocks (`wave`, the sine table).

A new sound app therefore changed `Channel`, `Params`, `Setup` and `Voice`. Two sound apps at once were impossible
(one bank). The `Setup` the interrupt copies was the **sum** of what every source could ask for, while only one
served at a time.

Constraints that do not change:

* the interrupt runs at 47 619 Hz, without allocation;
* whatever depends on the parameters alone is computed in the loop (`Setup::new`, D-040); the interrupt only copies
  and renders;
* a tone keeps its phase when its parameters change (no click, D-033).

Set on 2026-11-21: **the Supersaw's bank lives in the `SUPERSAW` app**. If it is ever shared, that goes through a
common DSP library, not by leaving it in `audio`.

Two needs appeared later: backends playing types that the applets had no use for ([R3](#r3)), and a release profile
that compiles `oc-core` for size ([R4](#r4)).

## 2. Options considered

**How the voice reaches a sound:**

* **A** — the closed enum, as it was. Nothing to do; the coupling stays.
* **B** — a `Generator` trait and a composed enum of generators, dispatched statically. A generator renders one
  sample of the four lanes from its prepared state (a bank feeds several outputs at once: the unit is not one
  output).
* **C** — generators behind `dyn` in the interrupt. Open without a macro, but an indirect call per sample, a state
  to place in static memory without an allocator, and a `Setup` that is no longer a `Copy` value of fixed size to
  put in `MAILBOX`: D-040 would have to be redone.
* **D** — the app renders its own samples (an audio method on `App`). It mixes the two contexts: the app lives in
  the loop, its samples in the interrupt; contrary to D-033 and D-040.

**Where the bank lives:** in `audio` (a reusable block the voice no longer names); in the app; in a shared DSP
library ([R4](#r4)).

**How the list of generators is composed:** a macro that writes the enums; or the enums written by hand ([R1](#r1)).

**Where a probe's held output applies:** in each generator; or as an overlay on the voice ([R1](#r1)).

**Where the backends' concrete types live:** in `apps::sound`, beside the composition; or in a module of their own
([R3](#r3)).

## 3. Decision

**B.** `oc_core::audio` holds the mechanism and names no applet:

* the `Generator` trait (`Params`, `Setup`, `State`, `REST`, `REST_SETUP`, `START`, `setup`, `apply`, `next`); a
  generator is named by a marker type;
* the generic `Params`, `Setup`, `Voice`, and since D-046 the `Route`, the `Patch` of every slot and the `Voices`
  that play it ([R5](#r5));
* the generic blocks: `wave`, `phase_step`, and `basic`, the `Basic` generator (held levels and tones) shared by the
  CV apps and `TONE`.

**The composition** is `crates/oc-core/src/apps/sound.rs`, written by hand ([R1](#r1)): `Sound` and its three enums
(`SoundParams`, `SoundSetup`, `SoundState`), one variant per kind of sound: `Basic`, `Supersaw`, `Acidity` (D-051),
`Entropic` (D-061) ([R5](#r5)). The voice dispatches on it once a sample. The `Setup` the interrupt copies is the
**largest** of the generators' setups, not their sum.

**What a backend plays with** is `oc_core::playback` ([R3](#r3)): the concrete `Patch`, `Voices`, `Follower`,
`Player`, `Setup`, `Voice` for this image. Applets see only `apps::sound::Params`.

**The DSP** of each generator lives in `oc-dsp` ([R4](#r4)): `supersaw`, `acidity`, `entropic`, and the blocks they
share (`blep`, `fixed`, `approx`). The applet keeps its settings, screen, CV inputs and generator
(`apps/<name>/generator.rs`), and re-exports its DSP (`apps::<name>::dsp`).

**A change of generator** starts from a fresh state, the constant `START` stored in place ([R5](#r5)); keeping the same
generator keeps its phases. **A probe's held output** is an overlay applied after the generators, only when an
output is held ([R1](#r1)); since D-046 the `Patch` carries it ([R5](#r5)).

## 4. Why

* **B rather than C.** It is D-043's option C kept for the path where the cost per sample counts: no indirect call,
  a `Setup` always `Copy` and of fixed size, D-040's rule intact.
* **B rather than D.** The app lives in the loop and its samples in the interrupt; D-033 and D-040 keep them apart.
* **The bank in the app rather than in `audio`.** Set on 2026-11-21: `audio` keeps the mechanism, an app's sound
  goes with the app.
* **The DSP in `oc-dsp` rather than in `oc-core`** ([R4](#r4)). With fat LTO a function keeps its crate's optimisation
  level; the coefficients' preparation, compiled at `s` in `oc-core`, cost `publish` +33 % with four `SUPERSAW`
  modulated (D-038).
* **The enums by hand rather than a macro** ([R1](#r1)). The list is short; a macro comes if it grows.
* **An overlay for a held output rather than each generator** ([R1](#r1)). The sound goes on underneath: a released
  tone resumes at the phase it reached.
* **`playback` apart rather than in `apps::sound`** ([R3](#r3)). Applets read only `Params`; `Player` and the other
  backends' types did not concern them.
* **A constant `START` rather than a function** ([R5](#r5)). Building a fresh state per arm put one temporary of each
  kind side by side on the audio interrupt's stack (issue #38).

## 5. What would change our mind

* `voice` rising beyond the noise: the dispatch costs more than it should; revisit its shape (one match per sample,
  not per output).
* The hand-written composition growing long or error-prone: a macro that writes the three enums.
* A generator whose state does not fit reasonable static memory (a reverb, several kilobytes): where its state lives
  becomes a question of its own (the arena of D-038).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-21: initial decision, proposed

* Option B, the bank in the `SUPERSAW` app (set on 2026-11-21), a DSP library only once a block is shared.
* What moves: `audio/supersaw/` to `apps/supersaw/bank/`; `audio` keeps the voice, the trait, `wave`, the sine
  table, `phase_step` and `Basic`. The Supersaw's parts (`Mono`, `Left`, `Right`, `Sub`) become its generator's
  parameters.
* Left to settle: the shape of the composition macro, and where a probe's held output applies.
* Acceptance criteria: samples identical to the bit, criterion `voice/*` unchanged, `voice`, `audio` and
  `voice_params` unchanged on the module, `.text` cost measured (the ITCM at 163 KiB of 192 after D-043).
* Signal recorded then: two apps wanting the same DSP block would bring the shared library; see [R4](#r4) and
  [R5](#r5).

<a id="r1"></a>

### R1 — 2026-11-21: lot 11a, the generators on the host

* The trait as in field 3, with a `start` function then; `Setup::rest` a `const fn`, since `MAILBOX` is a `static`.
* The bank moved to `apps/supersaw/bank/`, with the `SupersawBank` generator.
* The composition written by hand in `apps/sound.rs`, the first open point.
* A held output as an overlay (`Params::held`), applied only when an output is held, the second open point.
* Samples identical to the bit (`tests/voice_samples.rs`, recorded before the lot); reference screens intact.
* Criterion against `master`: `voice/tone` within noise, `voice/supersaw` 36.5 → 30.8 ns. A first version lost up
  to 26 %: the generic voice is instantiated in the caller's crate, and without `#[inline]` the bank's per-sample
  path was not inlined under thin LTO.
* Firmware: `.text` +1 380 B (164 KiB of 192 of ITCM).

<a id="r2"></a>

### R2 — 2026-11-21: lot 11b, measured on the module, adopted

* `cargo probe stats`, D-043's settings (`SUPERSAW` in `F32`, `NOTE` and `DETUNE` modulated by noise): `voice`
  1.68 → 1.56 µs (−7 %), `audio` 4.22 → 4.21 µs, `voice_params` 0.47 → 0.50 µs, `tick` 26.65 → 25.71 µs (means).
* `voice_params` rose by about twenty cycles instead of falling: the Supersaw's `Setup` already dominated the sum.
  Within noise, far from D-040's one-microsecond threshold.
* `update` and `outputs` moved by −1.2 and +0.8 µs: loop stages are measured in elapsed time, interrupts included,
  and the audio interrupt lands in one or the other.
* Without modulation, `tick` 15.25 µs: modulation costs the loop about 10.5 µs per tick, the interrupt almost
  nothing.
* Status `adopted`; D-033 and D-037 revised accordingly.

<a id="r3"></a>

### R3 — 2026-11-25: `apps::sound` for the applets, `playback` for the backends

* `apps/sound.rs` also held the backends' concrete types added in step 13 (`Patch`, `Changes`, `Voices`, `Follower`,
  `Player`, `Setup`, `Voice`).
* They move to `oc_core::playback`, a top-level module depending on `apps` and `audio`; nothing in `apps` depends on
  it. `apps::sound` keeps the composition and `Params`.
* Generated code unchanged: aliases moved.

<a id="r4"></a>

### R4 — 2026-11-26: the supersaw's DSP in `oc-dsp`

* The bank leaves the applet for a reason other than sharing: the release profile goes to `s` by default and keeps
  `3` only where justified (D-038, revision of the same day).
* `crates/oc-dsp` holds the DSP (`supersaw`, `fixed`, `phase_step`); the applet keeps its settings, screen, CV inputs
  and generator (`apps/supersaw/generator.rs`), and re-exports the DSP (`apps::supersaw::dsp`).

<a id="r5"></a>

### R5 — 2026-12-06: recorded on consolidation, what later decisions changed

The text had not followed these changes; the code had.

* **Instances (D-046).** A `Voice` per instance slot, lanes placed on the outputs by a `Route`, the whole a `Patch`
  that also carries the held outputs; the overlay of [R1](#r1) now lives there.
* **More generators.** `Acidity` (D-051) and `Entropic` (D-061) join `Basic` and `Supersaw`; their DSP is in
  `oc-dsp`, which also holds the blocks they share (`blep`, used by the supersaw, `ACIDITY` and `ENTROPIC`). R0's
  signal, two apps wanting the same block, has been met by `oc-dsp`.
* **`START` (2026-12-03, issue #38).** `Generator::start` became the constant `START`, stored in place on a change of
  kind: the audio interrupt's deepest frame went from 904 to 648 B.
