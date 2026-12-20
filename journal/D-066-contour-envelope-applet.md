# D-066 — The `CONTOUR` applet: multi-model envelope generator and CV modulator

| | |
|---|---|
| **Identifier** | D-066 |
| **Date** | 2026-12-20 (last revision, [R-new-lifted-limit](#r-new-lifted-limit)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | ADR, applet `oc_core::apps::contour` (`engine`, `preview`, `view`), guide, integration tests and scenarios; [R-new-lifted-limit](#r-new-lifted-limit): branch `shared-sources`, step 28 |
| **Relations** | an applet in D-043's registry, born through `fresh` (D-057); ports routed by D-046, all four CV ports readable by internal routing (D-048); CV inputs through `oc_core::modulation` and the host's pool (D-036, D-045, D-056); control-rate curves via `oc_dsp::approx` in `oc-core` at `opt-level = "s"` to preserve ITCM (D-005, D-038, D-039); tempo tracking shared via `oc_core::tempo::Tempo` (D-032); user guide per D-063 |

## 1. Context

The module had oscillators (`TONE`, `SUPERSAW`, `ACIDITY`, `ENTROPIC`), sequencers (`MELODY`, `RHYTHM`, `NOTES`), a
trigger burst generator (`RATCHET`) and a CV recorder (`RECORDER`), but no standalone envelope generator. `ACIDITY`
and `ENTROPIC` each embed a single fixed decay envelope, which cannot shape another slot's `LEVEL`, `CUTOFF` or
`SHAPE`, nor drive an external VCA with arbitrary contours.

The request (2026-12-12): an envelope generator applet that also multiplies an incoming CV when desired, with:

* a selector of distinct envelope models (in the manner of `ENTROPIC`'s `ALGO`), each keeping its own parameters;
* reaction to a classic `GATE` input as well as a `TRIG` mode with an adjustable effect duration, optionally synced to
  a clock;
* a graphical view in the lower band of the OLED showing the envelope's full shape and live progress.

Because the control loop samples `CV1`–`CV4` at 1 kHz (D-008, D-055), the hardware cannot act as an external audio
VCA; instead, routing `ENV` internally onto another slot's `LEVEL` provides a click-free internal audio VCA (D-048),
while multiplying a CV input provides a two-quadrant CV VCA (`MOD`).

## 2. Options considered

**Identity and menu placement:**

* a VCA-named applet (`VALVE`) placed in `TOOLS` or `TRIGGERS`;
* an envelope-first applet named **`CONTOUR`** opening a new **`MODULATION`** category in the app menu (alongside
  future LFOs or slew limiters).

**Channels per instance:**

* dual independent envelopes in one applet;
* **one envelope per instance** with four complementary CV output ports (`ENV`, `INV`, `MOD`, `EOC`); running two
  envelopes uses two of the four host slots (D-046), each free to pick its own model and chain through `EOC` → `GATE`
  (D-048).

**Signal path and computation:**

* audio-rate generator (a fifth variant of `Sound`, D-044);
* **control-rate envelope at 1 kHz** publishing four `PortSignal::Cv` levels through `BasicParams::levels`, with the
  envelope state machine, curve shaping and preview sampling in `oc_core::apps::contour::{engine, preview}` (compiled
  at `opt-level = "s"` like the other 1 kHz applets, using `oc_dsp::approx::{exp2, log2}` for `f32` curves with integer
  boundaries, D-038, D-039). Placing it in `oc-dsp` (`opt-level = 3`) unrolled the 30 Hz preview loops and overflowed
  ITCM.

**Models:**

* `ADSR` and `AD` only;
* **nine models** covering classic, percussive, organic, sidechain, rhythmic and multi-stage shapes: `ADSR`, `AD`,
  `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`, `DOUBLE`.

**Output level ceiling:**

* 3.0 V (`common::level`, matched to bipolar audio outputs);
* **5.0 V** (`0..=5_000 mV`), matching Eurorack envelopes and the 0–5 V sweep of internal CV modulation (`LEVEL_RATE`,
  `amount::RATE`).

**`VACTROL` under `GATE`:**

* always percussive, ignoring gate hold;
* **maintains excitation while the gate is held**, then decays through its dual time constants (`DECAY` + `RING`).

**Clock source for a length synced to a clock (`MODE SYNC`):**

* `GATE` rate only;
* **dedicated `CLOCK` trigger input port** (`OFF` by default), falling back to `GATE`'s rate when `CLOCK` is `OFF`.

**How the duration of a triggered envelope is set:**

* `MODE` (`GATE` / `TRIG`) and a separate `SYNC` (`OFF` / `ON`), the latter meaningless under `GATE`;
* **`MODE` with three states**, `GATE`, `SPAN` (a triggered gate of a free length) and `SYNC` (a triggered gate of a
  division of the clock), the row below it showing the length, the division or nothing.

**Envelope times under a triggered mode:**

* absolute only (milliseconds);
* absolute or relative per time setting, switched by a press of the left encoder;
* **one choice for the whole envelope, `TIME ABS` / `TIME REL`**, relative times read as a fraction of `SPAN`.

**CV assignment slots:**

* separate slots per model (exceeding `modulation::pool::MAX_SLOTS`, 16);
* **shared settings across models** (`ATTACK`, `DECAY`, `HOLD`, `COUNT`, etc.), keeping assignable parameters to
  exactly 16 slots and leaving no assignment active at start (as in `ENTROPIC`, D-061 R6).

## 3. Decision

Usage details (models, settings, pages, screen, probe) live in the applet's guide,
`crates/oc-core/src/apps/contour/README.md`. This field keeps the architectural choices.

**Name and category:** `AppId::Contour` (`"CONTOUR"`), the first applet in a new `Category::Modulation`
(`"MODULATION"`) category of the app menu.

**Control-rate CV applet with four ports:** `CONTOUR` runs in the 1 kHz control loop and publishes four
`PortSignal::Cv` ports through `BasicParams::levels` (no new variant of `Sound`, zero audio-interrupt cost):

* `ENV` (A): main envelope, `0` to `LEVEL` (`0..=5.0 V`, default `5.0 V`);
* `INV` (B): inverted envelope, `LEVEL - ENV`;
* `MOD` (C): two-quadrant CV VCA, `IN × env_norm × (LEVEL / 5 V)`, clamped to `[CV_OUT_MIN_MV, CV_OUT_MAX_MV]`; when
  `IN` reads nothing (routed `OFF`), the gate played instead, `0` or `+5 V`: the gate in under `MODE GATE`, the span a
  trigger opens under `SPAN` and `SYNC`, from the attack on (after `DADSR`'s `DELAY`). A product with nothing is a
  constant 0 V, so the gate costs no capability; the applet learns it from `App::set_sourced`, which tells CV lanes as
  well as trigger lanes (`Sourced`);
* `EOC` (D): 5 ms, +5 V trigger pulse emitted when a cycle returns to rest.

**Three input ports:** `GATE` (`TR1` at start, `Rest::Low`), `CLOCK` (`OFF` at start, `Rest::Low`) and `IN` (`OFF` at
start). When `CLOCK` is routed it feeds `Tempo`; when `CLOCK` is `OFF`, `GATE` feeds `Tempo` instead.

**Engine in `oc_core::apps::contour::engine`:** nine models (`ADSR`, `AD`, `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`,
`DOUBLE`), a unified continuous `SHAPE` (`-100 %` logarithmic to `+100 %` exponential via `oc_dsp::approx::exp2`, a
small attack bent by it drawn beside its value), `MODE` (`GATE`, the gate's own length; `SPAN`, a triggered gate
of length `SPAN` in milliseconds; `SYNC`, a triggered gate of a division `DIV` of `Tempo`'s period), `TIME` (`ABS`
or `REL`, under `SPAN` and `SYNC` only) and `RETRIG` (`CONT` from the current level, `RESET` from zero, `OFF` ignoring retriggers until `EOC`).

**Relative times:** a time setting keeps one value, in hundredths of an octave (`0..=1_330`, the unit the probe and
the CV inputs use, 1 V/oct). `TIME ABS` reads it as `1 ms × 2^(v/100)` (1 ms to 10 s), `TIME REL` as
`SPAN × 2^((v − 1_000)/100)` (about 0.1 % to 985 % of `SPAN`, 100 % where `ABS` reads about 1 s), clamped to 1 ms –
10 s; the screen shows the fraction played, after the clamp, the value kept as set. `ATTACK`, `DECAY`, `RELEASE`, `DELAY`, `HOLD` and `SURGE` follow it; `SPAN` is the reference, and `STRIKE` an
amount. Under `GATE`, `TIME` and the length row are inactive: kept, unchanged by the panel, reported inactive.

**Clock under `SYNC`:** `Tempo` (`oc_core::tempo`) is measured under every `MODE`, from edges up to 10 s apart for
`CONTOUR` (`Tempo::with_max_period`, its longest span; 2 s for the other applets). Until it has a rate, `SYNC` plays as
`GATE`: no division, no hidden `SPAN`, times absolute.

**`DADSR` and `RETRIG CONT`:** a retrigger on a running `DADSR` does not wait its delay again: past it, the attack
goes on from the level reached; within it, the delay counts on from the first trigger. `RESET` waits it again.

**Pagination and CV pool:** three fixed pages of up to four rows (page 1: `MODEL` and its first three settings; page 2:
any remaining model settings, `SHAPE`, `LEVEL`; page 3: `MODE`, `SPAN` (or `DIV`), `TIME`, `RETRIG`). Exactly 16 assignable
parameters (`MAX_SLOTS`), none assigned at start. A left-encoder press fires a manual trigger/gate.

**Screen picture:** the bottom `128 × 24 px` band draws the complete theoretical silhouette of the active model (with
square-root time compression so short attacks stay visible beside long releases), bolds and underlines the segment of
the selected setting, overlays a live playhead while running, and shows compact `GATE`, `ENV` bar and `EOC` indicators
at the right edge.

## 4. Why

* **`CONTOUR` in `MODULATION` rather than `VALVE` in `TOOLS`:** the applet is an envelope generator first and a CV
  modulator second; `MODULATION` cleanly separates envelopes, LFOs and shapers from sequencers and diagnostic tools.
* **`SHAPE` rather than `CURVE`:** `RATCHET` already names its signed curve `SHAPE`, and it is the usual name of an
  envelope's curve; each applet keeps its own meaning for it (`SUPERSAW`'s is a waveform), none is shared (D-052).
  Beside it, the attack the engine plays (`bend`), as `SUPERSAW` draws its waveform beside its own `SHAPE`.
* **One envelope per instance rather than dual:** keeps all 128 × 64 pixels readable, fits inside `MAX_SLOTS = 16`, and
  lets users combine two different models across two slots with direct `1:EOC` → `2:GATE` chaining (D-048).
* **Control-rate `BasicParams::levels` rather than an audio generator:** `PortSignal::Cv` makes all four ports
  internally routable to every other slot (audio ports cannot be read internally, D-048) and adds zero stack or CPU
  cost to the 47.6 kHz audio interrupt.
* **Engine and preview in `oc-core` (`-Os`) rather than `oc-dsp` (`-O3`):** `CONTOUR` runs once per millisecond (and
  its preview at 30 Hz), not at 47.6 kHz; keeping it in `oc-core` avoids aggressive loop unrolling in ITCM (D-038)
  while reusing `oc_dsp::approx` for `f32` curves.
* **5.0 V ceiling rather than 3.0 V:** matches Eurorack envelope standards and sweeps 100 % of `LEVEL` and amount
  parameters over internal routing without requiring gain scaling in the submenu.
* **Dedicated `CLOCK` input with `GATE` fallback rather than `GATE` alone:** supports independent clock and gate
  triggers without forcing users to waste a second input when `GATE` is already clocked.
* **`MODE` with three states rather than `MODE` and `SYNC`:** `SYNC` had no effect under `GATE` and nothing on the
  screen said so; one choice names the three ways the length is set, and the row below always shows the one in use.
* **One `TIME` choice rather than a switch per setting:** the left encoder's press already fires the manual gate; a
  unit changing setting by setting would make each one's value ambiguous to the probe and its CV input, and an
  envelope mixing both has little use. Keeping each value in octaves, relative to 1 ms or to `SPAN`, leaves the
  probe, the CV rate and the patch files unchanged.
* **`SYNC` as `GATE` until the clock is measured rather than the free `SPAN`:** the row shows `DIV`, and a length
  taken from a hidden `SPAN` matched neither; the first notes before the lock are as long as their gate, which shows.
  The 10 s window lets a clock as slow as a bar at 6 BPM lock, the longest span.
* **A shown fraction after the clamp rather than bounded ranges:** the bounds of a relative time depend on `SPAN`, which
  the encoder, a CV and the clock move; a range following it would overwrite the value set or leave it outside.
* **`CONT` skipping `DADSR`'s delay rather than waiting it again:** triggers closer than `DELAY` never opened the
  envelope, and its gate on `MOD` dropped at each retrigger.
* **The gate on `MOD` when `IN` reads nothing rather than a fifth port or a choice for `EOC`:** an instance published
  four lanes at most (`Bus`), all four in use; widening the bus for every applet, or a setting sharing `EOC` with the
  gate (one page more, a port named by neither), cost more than reusing a product that is 0 V with nothing to
  multiply. The bus is wider since ([R-new-lifted-limit](#r-new-lifted-limit)); a fifth port has not been asked for. What is lost is `IN × ENV` and the gate at once on jacks under `SPAN` or `SYNC`; a second `CONTOUR` on the
  same `GATE`, `IN` at `OFF`, gives the gate (the same one under `SYNC`; under `SPAN`, its own `SPAN` set alike). Inside
  the module `IN × ENV` is an assignment's `MULT` on `ENV` anyway. The gate rather than `ENV > 0`: a release outlasts
  the span, and `DUCK` never rests at zero.
* **No default CV assignments rather than pre-wired `CV1`–`CV4`:** avoids stray modulation from cables patched for
  other slots (D-061 R6).

## 5. What would change our mind

* **Audible stepping on fast audio-rate VCA modulation:** if 1 kHz envelope steps on `SUPERSAW:LEVEL` or `TONE:LEVEL`
  produce audible zipper noise on fast plucks (`ATTACK` / `DECAY` < 5 ms), per-sample level smoothing in `oc-dsp` or
  audio-rate rendering would be considered.
* **`VACTROL` under `GATE` on the module:** if trials on hardware feel better with purely percussive triggering
  regardless of `GATE` length, `VACTROL` can be revised to ignore gate hold.
* **`IN × ENV` and the gate wanted at once:** a fifth port, `GATE`, which D-046 now allows.
* **Relative times wanted under `GATE`:** relative to the last measured gate, a note late; not done.
* **Self-patching demand:** if users want a single `CONTOUR` instance to feed `1:EOC` back into its own `GATE` or
  `1:ENV` into its own `DECAY`, D-048 can be revised separately to allow one-tick-delayed self-routing.

## Revisions

<a id="r0"></a>
### R0 (2026-12-12)

Initial decision, adopted with the implementation of `CONTOUR`.

<a id="r-new-lifted-limit"></a>
### R-new-lifted-limit (2026-12-20)

An instance may have twelve ports (D-046, [R-new-more-ports](D-046-simultaneous-applets-and-routing.md#r-new-more-ports)):
what ruled out a port for the gate is gone. `CONTOUR` keeps its four, the gate on `MOD` when `IN` reads nothing.
