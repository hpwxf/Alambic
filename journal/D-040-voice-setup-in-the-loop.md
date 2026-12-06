# D-040 — The voice prepared in the loop: the audio interrupt receives ready coefficients only

| | |
|---|---|
| **Identifier** | D-040 |
| **Date** | 2026-12-06 (last revision, [R5](#r5)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `d8b0970` (ADR and code); `f162933` ([R1](#r1)); `178002f`, `c339f5c` ([R2](#r2)); `48f3fab` ([R3](#r3)); `78604b6` ([R4](#r4)) |
| **Relations** | revises D-033 (the split of work between the loop and the interrupt, revision of 2026-11-19); measured by D-029 (the `voice`, `voice_params` and `publish` steps); the Supersaw bank of D-037 and D-039 its first beneficiary; the setup is a generator's (D-044); one voice and one setup per slot (D-046); the real-time side in `oc-realtime` (D-033, revisions of 2026-11-25 and 2026-11-26) |

## 1. Context

D-033 has the loop publish an applet's parameters (what each output carries) and the interrupt at 47 619 Hz take
them into its own `Voice`. Until 2026-11-19, `Voice::set_params` recomputed there, when the parameters changed, each
output's phase step and, for the Supersaw, the whole bank: eight `u64` divisions, two `u64` roots, the high-pass
coefficient, and since D-039 the `f32` bank's preparation. The Cortex-M7 has no hardware 64-bit division: these
divisions are software routines.

Surveyed on the module on 2026-11-19: `audio` reached 4.9 µs with fixed parameters, and **11 µs** when a CV changed
the note every tick. That peak exceeded the wait for the DAC's burst by 6 µs, in a period of 21 µs: it delayed the
screen's chunks and cut the interrupt's margin on every tick an input moved, that is all the time once a CV is
patched (even unplugged: `CV1`'s noise on `NOTE` changes the frequency). This work has nothing to do at 48 kHz: it
depends on the parameters only, which change at most once a tick.

Needs that appeared since:

* comparing the parameters every tick to know whether to publish cost 1.55 µs a tick under a critical section,
  changed or not ([R1](#r1));
* the engine rendered its own voice at 1 kHz that, on the module and in Rack, nobody played, costing a second setup
  every tick under a moving CV ([R2](#r2));
* `Setup` and `Voice` kept copies of the parameters that nothing on the audio side read ([R3](#r3));
* the engine and the follower each compared parameters to know what changed ([R4](#r4)).

## 2. Options considered

**Where the preparation runs:**

* **A — in the loop**: a pure function, `Setup::new(&Params, rate)`, computes everything the parameters decide (steps,
  inverses, gains, normalisers, coefficients); `Voice::apply(&Setup)` only copies, keeping the phases and the filters'
  state. The loop computes the setup outside the critical section and leaves it in `MAILBOX`;
* B — in the interrupt, made cheaper: inverses in `f32` or 32 bits, an approximate root;
* C — spread over several periods (one voice a period).

**How the loop knows the parameters changed** ([R1](#r1), [R4](#r4)):

* compare the parameters and the output calibration with those in `MAILBOX` every tick;
* a revision the engine advances when its parameters change;
* **the patch numbering its own changes**, overall and per slot.

**Who plays the voice** ([R2](#r2)):

* the engine renders a sample every tick, for the outputs it writes itself;
* the engine keeps its voice, cut on the module by a mode (`play_elsewhere`), tried first;
* **the engine renders none; each backend plays the voice at its own rate**.

**What the setup and the voice keep** ([R3](#r3)):

* a copy of the parameters beside the generator's setup and state;
* **the generator's setup alone; the voice its rate and the generator's state**.

## 3. Decision

**The rule:** everything that depends on the parameters alone is computed in `Setup::new` (through
`Generator::setup`, D-044), never per sample nor in `apply`. The audio context only copies a setup and renders
samples; `voice_params` measures that copy.

* `Setup<G>` holds `G::Setup` alone ([R3](#r3)). Building it touches no voice, so a backend runs it outside its audio
  context.
* `Voice` keeps its rate and the generator's state only. `Voice::apply` copies, keeping phases and filter states;
  `Voice::set_params` prepares then applies (tests, benches); `set_rate` changes the rate of the next preparations.
* **The engine renders no voice** ([R2](#r2)). `Engine::tick` publishes its `Patch`; what the outputs carry is an
  input of the tick, like the CVs read, which the engine reports in `TickReport::cv_out` and to the screen, one tick
  late.
* **The patch numbers its changes** ([R4](#r4)): a revision that moves on any change, and one per slot that moves
  when that slot's parameters change. Its fields are private; the engine writes into it (`set_parts`, `hold`).
* **`Follower`** keeps numbers only. `follow(&patch, rate)` returns, when the patch moved, the `Changes` to apply:
  the setups of the slots that moved, prepared at the given rate, and every route and held level (D-046,
  [R5](#r5)). It is the only code that decides to prepare, shared by every backend.
* **`Player`** (`Voices` and a `Follower`, one context) renders millivolts at the backend's rate:
  * the simulator plays it once per tick, after `Engine::tick`, and writes the sample through
    `Engine::write_outputs`, which converts it by the engine's calibration (D-027); `testing::MockEngine` does the
    same;
  * Rack plays it at every `process()` and reports the sample by `Engine::set_played`; `Player::set_rate` forgets
    what it followed, so the next `play` prepares every slot at the new rate, phases kept.
* **The firmware** splits it across its contexts: `oc_realtime::dac::Publisher` prepares with a `Follower` at
  47 619 Hz in the loop and leaves the `Changes` in `MAILBOX`; the interrupt applies them, plays, and leaves the last
  sample's millivolts, which the loop gives to the engine before each tick (`Engine::set_played`) ([R5](#r5)).
* The mechanism is generic in `oc_core::audio`; `oc_core::playback` makes it concrete for the image (D-044, [R5](#r5)).

## 4. Why

* **Preparing in the loop rather than a cheaper preparation in the interrupt.** A cheaper preparation lowers the peak
  without removing it, and every future oscillator would have to do the exercise again.
* **Preparing in the loop rather than spreading it over several periods.** Spreading removes the peak, but a change
  takes several periods to apply, voices change at different instants, and the intermediate state needs testing.
  Preparing in the loop keeps the same latency (the next period); its price is a larger `MAILBOX`, copied under a
  critical section on the loop's side.
* **`set_params` as prepare-then-apply rather than a path of its own.** Behaviour is the same by construction, and the
  reference screens did not move.
* **The patch's numbers rather than comparing parameters** ([R1](#r1), [R4](#r4)). The comparison ran every tick under
  a critical section, changed or not: 1.55 µs. With a revision, an unchanged tick cost 1.02 µs to `publish` instead
  of 1.46 to 1.56. Numbering per slot then removed the remaining two comparisons and a third copy of the parameters:
  `publish` −25 % with two modulated `SUPERSAW` (28.1 → 21.1 µs), −23 % with four (41.9 → 32.3 µs).
* **No voice in the engine rather than a mode that cuts it on the module** ([R2](#r2)). The mode was a backend's
  choice hidden in the engine. The engine's voice was played by nobody on the module and overwritten at once in Rack,
  yet cost a second setup every tick under a moving CV (about 4.7 µs in `f32`). A setup depends on the sample rate:
  the engine's could not serve the interrupt.
* **`Engine::tick` stays the one entry point.** Behaviour stays in the engine, and the `Voice` every backend calls is
  `oc-core`'s code, tested once. The simulator needs no thread: it stays deterministic by playing at the rhythm of its
  ticks.
* **No copies of the parameters in `Setup` or `Voice`** ([R3](#r3)). Nothing on the audio side read them, and the
  control context is the one that knows what changed. At most two copies per context remain: the current and the new
  patch in the loop, the setup handed over and the state played in the interrupt.

## 5. What would change our mind

* `voice_params` still beyond a microsecond on the module: the copy itself weighs; move to a double buffer whose index
  the interrupt swaps.
* A setup that grows enough to make the loop's critical section visible (several kilobytes, with applets of several
  banks): the same remedy.
* A parameter that must change faster than once a tick (audio-rate modulation): it would enter the per-sample
  computation, not the setup.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-19: initial decision

* Option A, after the module's surveys (D-039, lot 9b). `Voice::set_params` stays, defined as
  `apply(&Setup::new(params, rate))`, for the engine's 1 kHz voice, the simulator and Rack. The setup is `Copy`, with
  no allocation; it is built outside the critical section.
* The loop left a setup of about 300 bytes in `MAILBOX` on each change.

<a id="r1"></a>

### R1 — 2026-11-21: a revision rather than a comparison

* `audio::publish` compared the `Params` (80 bytes) and the output calibration with `MAILBOX`'s every tick, under a
  critical section: 1.55 µs a tick on the module (D-044, `publish` step).
* The engine numbered its parameters (`Engine::params_revision`); the firmware's `audio::Publisher` kept the revision
  and calibration published, and took the critical section only when one of them changed. `rest_outputs` forgot the
  revision so that the next publication sent the parameters again.
* Measured: an unchanged tick cost 1.02 µs to `publish` instead of 1.46 to 1.56.

<a id="r2"></a>

### R2 — 2026-11-22: the engine renders no voice, each backend plays its own

* The engine rendered a sample of its own voice every tick, a legacy of CV outputs before the audio path. On the
  module those outputs were muted (`MutedOutputs`); in Rack, `oc_engine_audio`'s voice overwrote them. Only the
  simulator really played the engine's voice.
* A first attempt cut the engine's voice on the module by a mode (`play_elsewhere`); replaced by an engine that renders
  no voice, with `Follower` and `Player` in `oc_core::audio`.
* Consequences: what the engine sees of the outputs is one tick late; what the jacks carry does not change; on the
  module, `cv_out` shows the interrupt's samples. The profile's `outputs` step measures `Engine::write_outputs` and
  disappears from the module and Rack. Measurements: `docs/plan/avancement/etape-11.md`.

<a id="r3"></a>

### R3 — 2026-11-25: a setup without parameters, a voice without parameters

* `audio::Setup` carried the rate and a copy of its `Params`; `Voice` another, for `Voice::params()`, `set_rate` and
  for not preparing unchanged parameters: leftovers of the engine that rendered its voice.
* `Setup<G>` holds `G::Setup` only; `Setup::REST` replaces `Setup::rest(rate)`. `Voice` keeps its rate and the
  generator's state; `set_params` always prepares. `Player::set_rate` (Rack) forgets what it followed
  (`Follower::forget`).
* Firmware `.text` −716 bytes, `.rodata` −208, `.data` −400 (`MAILBOX`: one `Params` less per slot), stack −8;
  samples bit for bit the same.

<a id="r4"></a>

### R4 — 2026-11-25: the patch numbers its changes, slot by slot

* The engine compared a new `Patch` with its own every tick and advanced a global revision; the `Follower` then
  compared each slot's `Params` with a copy of the last prepared.
* `Patch` numbers its own changes, overall and per slot; its fields are private (`set_params`, `set_route`, `hold`,
  `set_parts`, `update` count what differs). The engine writes into its patch; `Engine::params_revision` gives way to
  `Engine::patch().revision()`. `Follower` keeps `[Option<u32>; N]` rather than `[Option<Params>; N]`.
* Firmware `.text` −1 656 bytes, `.rodata` −248, stack −40; samples bit for bit the same. On the module, after
  [R3](#r3) and this revision (`docs/plan/avancement/nettoyage-audio.md`): `publish` −25 % with two modulated
  `SUPERSAW`, −23 % with four, `voice_params` −23 %, `audio` unchanged. A fixed cost of about 10 µs per changing tick
  remains, that of the four slots of `Changes`.

<a id="r5"></a>

### R5 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found on consolidation:

* The firmware's publisher is `oc_realtime::dac::Publisher`, and `MAILBOX` lives in `oc-realtime`, no longer in the
  firmware's `audio` module (D-033, revisions of 2026-11-25 and 2026-11-26).
* `Follower`, `Player`, `Voices` and `Changes` are generic in `oc_core::audio` and made concrete for the image in
  `oc_core::playback`, not in `audio` alone (D-044, revision of 2026-11-25).
* `Follower::follow` returns `Changes` (the setups of the slots that moved, every route and held level), not one
  setup; `Player` holds `Voices`, one voice per slot (D-046).
