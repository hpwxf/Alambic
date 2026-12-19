# D-061 — The `ENTROPIC` applet: filtered noises in the manner of the Noise Plethora, one more generator

| | |
|---|---|
| **Identifier** | D-061 |
| **Date** | 2026-12-19 (last revision, [R-new-rand](#r-new-rand)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | draft `6d8cc93` (branch `entropic-wip`, numbered D-036, never merged); taken up on `master`: ADR, plan `docs/plan/etape-20-entropic.md`, DSP, applet, scenarios, docs in one commit; [R1](#r1) to [R6](#r6) the same day; [R7](#r7) issue #104; [R-new-rand](#r-new-rand): branch `shared-sources`, step 28 |
| **Relations** | the fourth generator of D-044, composed in `apps/sound.rs`; DSP in `oc-dsp` in `f32` (D-038, D-039), prepared by `Generator::setup` (D-040); an applet in D-043's registry, born through `fresh` (D-057); ports routed by D-046, `RAND` read by internal routing (D-048); CV inputs through `oc_core::modulation` and the host's pool (D-036, D-045, D-056); takes `approx` and the `strike` counter from D-051 |

## 1. Context

The request (2026-11-18): a noise applet "à la Befaco Noise Plethora", named **`ENTROPIC`**. Befaco's module has
three generators: A and B each pick an algorithm from banks (oscillator clusters, ring modulation, sample and holds,
digital noises), set by two parameters X and Y, followed by a multimode filter; C is a white and a "grit" noise of
adjustable density, filtered.

A first version was written the same day on the `entropic` branch, numbered D-036, on the audio path of the time: a
`Noise` channel of D-033's voice, integer computation, reconfiguration without 64-bit division because it ran in the
interrupt, fixed CV inputs, a seven-line menu. It was never merged; D-036 has since been taken by
`oc_core::modulation`.

The request (2026-12-06): take it up on `master`, finish it to today's standard, with a dynamic illustration of the
noise algorithm, around its spectrum or its distribution. The standard had changed meanwhile: generators (D-044),
setups prepared in the loop (D-040), DSP in `oc-dsp` in `f32` with integer accumulators (D-038, D-039), output ports
(D-046), assignable inputs kept by the host (D-045, D-056), `fresh` (D-057), a menu by category, pages of four lines.

No Befaco code is taken (GPL-3; this repository is `MIT OR Apache-2.0`, D-022): the organisation is inspired, the
algorithms written here.

Needs that appeared the same day:

* `NOISE1` and `NOISE2` were the same engine twice ([R1](#r1)); three generators at once were not needed, and the
  filter did not apply to `COLOR` ([R2](#r2));
* a colour had no setting ([R3](#r3));
* more algorithms, an envelope, a crush, a loop, a distribution, a held random level to modulate another applet
  ([R4](#r4));
* the applet's state was the sum of every algorithm's fields, not the worst case ([R5](#r5));
* on the module, an external ramp on `CV2`, assigned by default to `FREQ`, pulsed the pitch ([R6](#r6));
* the levels held per sample by `max` and `min` were floating-point comparisons on the target, against this field 3
  ([R7](#r7)).

## 2. Options considered

**Mechanism:** one more generator (`Sound::Entropic`), as `SUPERSAW` and `ACIDITY`; a noise channel kept in
`audio::basic` (D-033's mechanism no longer exists in that form).

**Computation:** the first version's integers; `f32` with integer edges, as D-039.

**Filter:** a 2× oversampled Chamberlin (the first version, chosen to avoid divisions in the interrupt); a
trapezoidal state variable ("TPT", Simper), stable everywhere, a tangent and a division per change; a biquad.

**How many voices and ports:**

* four ports (two generators, the grit, the colour) ([R0](#r0));
* three, one generator ([R1](#r1));
* **one voice**, an algorithm selector, port `OUT` ([R2](#r2)), plus a held `RAND` level ([R4](#r4)).

**The filter for a colour** ([R2](#r2)): the filter page hidden for a colour; a filter mode `OFF`, the page kept.

**A colour's settings** ([R3](#r3)): five fixed colours; a continuous slope; a sample and hold (`RATE`); a looped
noise (rejected then, taken as `LOOP` in [R4](#r4)).

**Modulating another applet from `ENTROPIC`** ([R4](#r4)): reading `OUT` through internal routing; a held level port,
`RAND`.

**The per-voice data** ([R5](#r5)): flat structures carrying every algorithm's fields; an enum per algorithm.

**The illustration's analysis** ([R5](#r5)): in each instance; shared by the host, lent to the instance with the
focus.

**Inputs at start:**

* fixed, as the first version;
* assignable, with the first version's mapping as default ([R0](#r0)); CV1 on `CUTOFF` and CV2 on `FREQ`
  ([R1](#r1));
* **assignable, none at start** ([R6](#r6)).

**Holding a level per sample** ([R7](#r7)): `max` then `min`; on its bits, in integers; the bound prepared in the
setup where it depends on the parameters alone.

**Illustration:** the spectrum computed analytically (filter response, assumed source slope); a copy of the voice
played by the applet and measured (a filter bank, a histogram); a time trace.

## 3. Decision

Usage details (algorithms, settings, ranges, pages, screen) are in the applet's guide,
`crates/oc-core/src/apps/entropic/README.md`. This field keeps the choices.

**A generator**, `EntropicGenerator`, the fourth variant of `Sound`. Integer parameters (`Eq`, `Hash`); a voice
routed nowhere is `None`, neither prepared nor rendered.

**The DSP** in `oc_dsp::entropic`, in `f32` with integer accumulators: phases, shift registers, counters and
xorshift32 in integers; levels, filters and mixing in `f32`. Coefficients prepared in `Setup::new`, `PRIMES`'s fades
included ([R7](#r7)); per sample, neither division nor floating-point comparison: a level is held at full scale on
its bits (`oc_dsp::approx::hold`), `CHAOS`'s escape decided on its bits ([R7](#r7)). Programs are deterministic (a
fixed seed).

**One voice** ([R2](#r2)): port `OUT` (an audio port, A at start), and `RAND` (a CV port, B at start), a level
drawn from 0 to 5 V at `RND RATE` or on each `TRIG` edge, held between ([R4](#r4)). Input `TRIG`.

**`ALGO`** chooses among seventeen algorithms ([R2](#r2), [R3](#r3), [R4](#r4)): the ten of the first bank, `GRIT`,
`COLOR` (a continuous slope from −6 to +6 dB/oct, sampled by `RATE`), `BAND`, `METAL`, `CHAOS`, `VELVET`, `BYTE`.
Under it, only its own settings; each algorithm keeps its settings; the probe sees the others inactive
(`App::param_active`).

**The filter**, for every algorithm: TPT, low-pass, band-pass (unit peak) or high-pass, mixed by three weights with no
branch per sample; low-pass and high-pass brought back halfway in decibels (`(k/√2)^¼`); a mode **`OFF`**, the
default and first in the list ([R2](#r2), [R3](#r3)). Then `CRUSH`, bits removed after the filter ([R4](#r4)).

**Around the source** ([R4](#r4)): `DIST` (uniform, Gaussian, binary) for `GRIT` and `COLOR`; an envelope relaunched
by a `TRIG` edge, `DECAY` (`OFF` at the top), the edge passed through the parameters by a `strike` counter as in
`ACIDITY`; `LOOP`, the source restarted from its seed at a rate (`OFF` at the bottom).

**Eighteen settings** (`PARAM_SPECS`); the numbers assignable, the names (algorithm, filter, formula) not. **No input
assigned at start** ([R6](#r6)).

**Per-voice data as enums** ([R5](#r5)): the coefficients (`Kind`, a variant per program) and the state (`State`, a
variant per family) beside the common part (filter, crush, loop). A change of family starts from a fresh state; a
change of settings keeps it.

**The illustration, measured**: the applet plays a copy of its voice at 48 kHz, 32 samples a tick, through
`oc_dsp::entropic::Analysis`: twenty half-octave band-pass filters (25 Hz to 18 kHz) and a histogram of levels (in
`u16`, [R5](#r5)). On screen, under the settings: the spectrum in bars, the histogram lying on its side. Each
instance analyses its voice, off screen too.

**Integration**: `SOUND` category, after `ACIDITY`; `AppId::Entropic` (11).

## 4. Why

* **A generator rather than a noise channel.** The repository's only mechanism for a sound; the three backends play
  it with no line more.
* **`f32` and TPT rather than integers and Chamberlin.** Reconfiguration runs in the loop (D-040): the constraint
  that imposed Chamberlin and integers is gone. TPT is stable at any cutoff (bounded at 0.42·fs, `approx::tan`'s)
  and resonance, without oversampling.
* **Low-pass and high-pass brought back halfway in decibels.** White noise through a resonant low-pass grows as `√Q`
  while a sound below the cutoff keeps its level: neither swells too much nor fades.
* **One voice rather than three or four** ([R1](#r1), [R2](#r2)). The two noise generators were the same engine;
  two different noises remain possible as two instances (D-046). Three at once were not needed.
* **A filter mode `OFF` rather than a hidden page** ([R2](#r2)). A colour keeps its spectrum at `OFF` and may still
  be filtered. `OFF` by default so that a colour keeps its slope without thinking about it ([R3](#r3)).
* **A continuous slope rather than five colours** ([R3](#r3)). The five colours are computed from the same draws and
  the slope blends the two named ones around it: an approximate slope, no click when it moves, a few additions.
* **`RAND` rather than reading `OUT`** ([R4](#r4)). An audio port has no held level to publish (its samples are
  rendered in the interrupt); `RAND` has. `Params::held_level` gives the held level of any voice that has one.
* **Levels held on their bits rather than by `max` and `min`** ([R7](#r7)). The target's FPv4 unit has no `VMAXNM` /
  `VMINNM`: a `max` then a `min` of `f32` is three `vcmp`, three `vmrs` and conditional moves with constant bounds, six
  with `WALK`'s, `PRIMES`'s five fades fifteen of each. On the bits the same values come out, NaN included, by integer
  work only; the fades depend on the shape alone, so the setup computes them.
* **Names not assignable.** A program jumping under a noisy CV would be nothing musical.
* **Enums rather than flat structures** ([R5](#r5)). The worst case rather than the sum: `EntropicVoice` 316 → 196
  bytes, the applet's state 776 → 656 bytes, identical output.
* **The analysis in each instance rather than shared** ([R5](#r5)). Shared, the image would restart from zero at each
  change of focus; an instance's image must be there when one comes back to it.
* **No input at start rather than CV1 and CV2** ([R6](#r6)). In a real patch the CVs often carry something meant for
  another applet: an implicit assignment surprises more than it serves.
* **A measured illustration rather than a computed one.** The algorithm itself is shown, program included (a
  `CLUSTER`'s lines, a band-pass hill, the slope of a colour; a square's two-bar histogram, a filtered noise's bell).
  At a fixed rate and by the applet, the image is the same on the three backends and in the reference screens.

## 5. What would change our mind

* `voice` above 2 µs per `ENTROPIC` on the module, or `audio` above half the period with four instances: lighter
  programs, a filter shared between voices, a shorter bank.
* `update` too costly under four instances: the analysis kept to the instance with the focus, or fewer samples a
  tick.
* A stack under the 2 048-byte warning: the real-time state built in place rather than on `oc_realtime::start`'s
  stack, or smaller per-voice coefficients.
* Annoying aliasing at high frequency (`CLUSTER`, `SAWS`, `RING`, `XMOD` are not band-limited, as on the original):
  `oc_dsp::blep`'s PolyBLEP on the squares and saws.
* `voice` on the module higher with the levels held on their bits than with `max` and `min`: the comparisons back
  ([R7](#r7); D-039 field 5).

## Revisions

<a id="r0"></a>

### R0 — 2026-12-06: initial decision, taken up on `master`

* A generator, the DSP in `oc_dsp::entropic` in `f32`, a TPT filter per voice.
* The first version's programs rewritten: ten for the generators, `GRIT`, five colours.
* Four ports `NOISE1`, `NOISE2`, `GRIT`, `COLOR` on A–D; eighteen settings in six pages; CV1–CV4 assigned at start to
  `1 CUTOFF`, `1 FREQ`, `2 CUTOFF`, `2 FREQ`.
* The measured illustration; the voice's coefficients compacted to 64 bytes for the stack (4 192 bytes free).
* Costs: `.text` +10.1 KiB estimated, state 620 bytes; on the host four filtered voices 58 ns a sample.

<a id="r1"></a>

### R1 — 2026-12-06: one generator

`NOISE1` and `NOISE2` were the same engine. Three voices and ports, `NOISE`, `GRIT`, `COLOR` on A, B, C; twelve
settings in four pages, the probe's names without a number; CV1 on `CUTOFF`, CV2 on `FREQ` at start.

<a id="r2"></a>

### R2 — 2026-12-06 (continued): one voice, an algorithm selector, contextual pages

* One voice, one port `OUT`; `ALGO` among sixteen (the ten programs, `GRIT`, the five colours), its own settings
  under it.
* A filter page for every algorithm, with a fourth mode `OFF`; `LEVEL` on its own page; at most three lines a page
  for a larger illustration.
* Eight settings, six assignable.

<a id="r3"></a>

### R3 — 2026-12-06 (end): a colour with a continuous slope, sampled on demand

* `SLOPE`: the five colours become one algorithm, `COLOR`, its slope from −6 to +6 dB/oct, read as a colour name where
  it has one. `RATE`: a sample and hold on the colour, `OFF` at the top. A looped noise was rejected then.
* The filter `OFF` at start and first in the list.
* The screen at the user's request: `ENTROPIC` alone in the title; back to four lines a page, the filter never moved
  to page 1, the illustration 24 pixels high.

<a id="r4"></a>

### R4 — 2026-12-06 (evening): five algorithms, envelope, crush, loop, distribution, `RANDOM`

* `BAND`, `METAL` (six resonators at the TR-808 cymbal's ratios), `CHAOS`, `VELVET`, `BYTE`: `ALGO` among seventeen.
* `DIST`, `CRUSH`, `TRIG` and `DECAY`, `LOOP`, the port `RANDOM` with `RND RATE`.
* Pages: `ALGO` and its settings; `FILTER`, `CUTOFF`, `RESO`, `CRUSH`; `DECAY`, `LEVEL`, `LOOP`, `RND RATE`.
* Costs: `.text` 15.1 KiB estimated, state 776 bytes, stack 4 224 bytes free.

<a id="r5"></a>

### R5 — 2026-12-06 (night): each algorithm's data as an enum

* The coefficients and the state become enums (`Kind`, `State`): `LaneCoefficients` 140 → 96 bytes, `Source` 136 →
  60, the applet's state 776 → 656, the stack 4 224 → 4 896 bytes free; output identical.
* Sharing the analysis through the host was rejected by the user.
* The histogram in `u16`: 48 bytes less per instance; state 608 bytes, stack 5 112 bytes free.

<a id="r6"></a>

### R6 — 2026-12-06 (on the module): no input assigned at start

On the module, `CLUSTER` pulsed with `TRIG`, `LOOP` and `DECAY` at `OFF`: an external ramp on CV2, assigned by default
to `FREQ`, dropped the pitch three octaves each cycle; in Rack CV2 was unplugged. CV1 on `CUTOFF` is withdrawn for the
same reason. An instance already in place, or a saved patch, keeps what it had.

<a id="r7"></a>

### R7 — 2026-12-10: no floating-point comparison per sample, as field 3 says (issue #104)

* The holds of `COLOR` (brown, blue, pink), `BAND`, `METAL` and `WALK` were `x.max(lo).min(hi)` under a lint expectation
  (a comment for `WALK`) saying "two instructions, no flags moved". On `thumbv7em-none-eabihf` (FPv4, no `VMAXNM` /
  `VMINNM`) each was two or three `vcmp` + `vmrs` (six for `WALK`, its bounds known at run time); `PRIMES` held its five
  fades the same way per sample, and `CHAOS` tested its escape by two comparisons. Field 3 promised none.
* Now: `oc_dsp::approx::hold` bounds a level's magnitude on its bits; `PRIMES`'s fades are computed in
  `Lane::coefficients` and kept in `Kind::Primes` (48 bytes, under `METAL`'s 56: the coefficients keep their size);
  `CHAOS`'s escape is `approx::between_zero_and_one`, on the bits.
* Same samples to the bit: `every_program_plays_the_same_samples` pins every program over a grid of settings, taken
  before the change; `hold` and `between_zero_and_one` are checked against the comparisons over a stride of every
  `f32` and the values around their limits.
* The firmware's audio interrupt (`DMA0_DMA16`) held 37 `vcmp` / `vmrs` pairs from `ENTROPIC`, the applet's
  analysis (`EntropicApp::update`) 25; none left. On the module (TLM, `7c606aa` against `cad5100`), `voice`:
  `PRIMES` 0.60 → 0.40 µs, `COLOR` 0.60 → 0.52, `METAL` 0.58 → 0.54, `BAND` 0.47 → 0.41; the others within 0.02 µs.
* Field 5 gains a signal: `voice` on the module higher than with `max` and `min`.

<a id="r-new-rand"></a>

### R-new-rand — 2026-12-19: the port `RANDOM` is named `RAND`

* An output's name has four letters at most (D-048, its revision of the same day). Nothing else changes: `RND RATE` still
  sets its draws, and the probe's reading stays `RANDOM NOW`.
