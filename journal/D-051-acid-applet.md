# D-051 — Applet `ACIDITY`: a TB-303 style voice (oscillator, diode ladder, envelopes, accent, slide)

| | |
|---|---|
| **Identifier** | D-051 |
| **Date** | 2026-12-19 (last revision, [R-new-note-free](#r-new-note-free)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `816f168` (entry, plan `docs/plan/etape-18-acid.md`); DSP `a753c79`; applet `5b54937`; docs and scenario `b41a61e`; measurements on the module `48bcd94`, `6db6aaa`, step closed `8d227b8`; revisions: `e3fbc6a` ([R1](#r1)), `2557b04` ([R2](#r2)), `4693e9c` ([R3](#r3)), `2344614` ([R4](#r4)), `5088d76` ([R5](#r5)), `46321f7` ([R7](#r7)), the fix of issue #80 ([R8](#r8)), branch `acidity-env-cv` ([R9](#r9)), and branch `shared-sources`, step 28 ([R-new-note-free](#r-new-note-free)) |
| **Relations** | the third generator of D-044, composed in `apps/sound.rs`; DSP in `oc-dsp` in `f32` (D-038, D-039), prepared by `Generator::setup` (D-040); an applet of D-043; ports routed by D-046 and D-048 (`GATE` and `STRIKE`: D-046, revision of 2026-12-04); CV inputs through `oc_core::modulation` (D-036, D-045, D-056); `SHAPE` and `WIDTH` shared in `apps::common` (D-052); `MELODY` (D-047) and `RHYTHM` (D-058) as internal sequencers |

## 1. Context

On 2026-12-03 an "ACID VOICE" was asked for, with these features:

* a sawtooth or square oscillator, with PWM if possible;
* an envelope dedicated to the cutoff;
* resonance and saturation, if the processing allows;
* an accent driven by a CV or a trigger;
* slide and tie.

It is the first applet that plays notes rather than a held sound. The sound depends on edges (gate, accent) that
arrive at the control rate (1 kHz), while the envelopes, the glide and the filter move per sample (47 619 Hz). It is
also the first resonant filter, with a cutoff that changes on every sample.

Needs that appeared since:

* a name and a waveform setting shared with `SUPERSAW` ([R1](#r1), [R2](#r2));
* a screen that shows the voice playing rather than its frequency ([R3](#r3));
* `TR1` held two roles, the strike and the gate, which a drone or a plucked sound needs apart ([R4](#r4));
* the applet's state was the largest, and set the size of every `Instance` built on the stack ([R5](#r5));
* `GATE` at `OPEN` with nothing to strike fell silent after `VCA DECAY`, contrary to "the VCA stays open"; `HOLD`
  kept it sounding only when set before `GATE` went to `OFF` ([R7](#r7));
* the level jumped by 1.7 dB as `DRIVE` left 0 %, a click when a CV swept it across ([R8](#r8));
* `ENV`, a control voltage, was shown as a sound and no other instance could read it
  ([R9](#r9)).

## 2. Options considered

**Filter:**

* a 4-pole transistor ladder (Moog), TPT: cheaper, 24 dB/oct, a fat resonance;
* **a diode ladder (TB-303)**: coupled stages that load each other, a thinner resonance shifted in frequency, about
  twice the cost;
* a 2-pole state-variable filter: the cheapest, far from the character.

**Non-linearity of the filter:**

* none (linear, `DRIVE` at the output only);
* `tanh` in every stage, solved iteratively;
* **a single `tanh` on the loop's input**, applied after a linear solution of the feedback (Zavalishin's "cheap
  ZDF").

**Edges:**

* the gate as a level in the parameters, the generator detecting its edges;
* **a note counter (`strike`)** that moves at every note struck, which the generator compares with its own.

**Slide:**

* on a change of note detected while the gate is held;
* an RC on the pitch, engaged by a `SLIDE` input;
* **the same RC, engaged also while the gate is held without a new edge** (legato, the TB-303's meaning).

**Accent:**

* **a trigger input read at the strike**;
* a continuous CV input (an amount of accent);
* an accent port added to `MELODY`.

**Outputs:**

* the sound alone;
* **the sound and the filter envelope**, rendered per sample, for an external filter or VCA.

**What `ENV` is declared as** ([R9](#r9)):

* `Audio`, as rendered per sample: no other instance reads it;
* `Cv`, its level a field of `Acidity`, which then changes every tick;
* `Cv`, held at the tick's level on the jack too, as `ENTROPIC`'s `RAND`;
* **`Cv`, rendered per sample on the jack, its level at the tick given by the applet** (`App::level`).

**Name** ([R1](#r1), [R2](#r2)):

* `ACID`;
* `ACIDIY` on screen, the code keeping `acid`;
* **`ACIDITY`, on screen and in the code**.

**Waveform setting** ([R1](#r1)): its own `WAVE`; **`SUPERSAW`'s `SHAPE` and `WIDTH`**, picture included.

**Under the settings** ([R3](#r3)):

* lamps only, and the frequency in the title;
* a frieze of the notes played;
* **a trace of the envelope, a face, the lamps on the last line**.

**What the trace shows** ([R3](#r3)): the cutoff played, over its 7.6 octaves; **the `ENV` output**.

**Where the trace's envelope comes from** ([R3](#r3)):

* a copy of the voice's envelope in the applet;
* the level the backend put on the jack (`cv_out`);
* **the voice's own envelope (`FilterEnvelope`), run by the applet at 1 kHz**.

**What the `SLIDE` lamp shows** ([R3](#r3)): the note's `glide` flag; **a slide under way**.

**Strike and gate** ([R4](#r4)): `TR1`'s edge and level on one port; **two ports, `GATE` and `STRIKE`**.

**The VCA while the gate is held** ([R4](#r4)): a fixed fall (a 2 s time constant); **`VCA DECAY`, with `HOLD`**.

**The VCA when nothing can strike** ([R7](#r7)):

* `VCA DECAY` applies, as everywhere else, and the guide says so;
* reaching `HOLD` while the gate is high opens the VCA again;
* `GATE` at `OPEN` means no VCA at all, whatever `STRIKE`;
* **the VCA held open and `VCA DECAY` inactive, only while neither `GATE` nor `STRIKE` has a source**.

**What the inactive `VCA DECAY` shows** ([R7](#r7)): `OFF`; `DISABLED`; **`OPEN`**.

**Setting the inactive `VCA DECAY`** ([R7](#r7)): refused everywhere; **refused on the panel, accepted by the probe
and a patch**.

**`DRIVE` near 0 %** ([R8](#r8)):

* the saturation's gain from one, skipped at 0 %: a step out of 0 %;
* a crossfade of the dry and the saturated level over the first part of the course;
* the small-signal gain normalised, `tanh(g x) / g`: a full `DRIVE` eight times quieter;
* **the saturation's gain from zero**, `tanh(g x) / tanh(g)` tending to the dry level.

**What the trace keeps** ([R5](#r5)): the whole `Coefficients` and `Acidity`; **only what the envelope depends on**.

## 3. Decision

**Generator.** `Acidity` (`oc_dsp::acidity`, prepared through `apps/acidity/generator.rs`) is a variant of
`SoundParams`. Its parameters are integers (`Eq`, `Hash`): frequency (mHz), shape, width, cutoff, resonance,
`ENV MOD`, `DECAY`, `VCA DECAY`, accent, slide time, `DRIVE`, level, and the note (`Note`: gate, glide, accented,
`strike`). `Coefficients::new` computes every coefficient (D-040). `AcidityVoice::apply` copies them, and starts the
envelopes again when `strike` differs from its own: one comparison, no division.

**DSP** (`oc_dsp::acidity`), per sample, in `f32`:

* the pitch, in octaves, follows an RC (coefficient 1 without glide), its phase step by `exp2`;
* `SUPERSAW`'s PolyBLEP sawtooth (`oc_dsp::blep`), blended into a pulse, then a 20 Hz high-pass against the pulse's
  DC;
* Zavalishin's linear diode ladder: four coupled stages, the last at double gain (self-oscillation at `k = 17`, peak
  at `√2·ωc`), integrated by TPT; the tridiagonal system solved by Thomas's algorithm, the feedback by one division,
  then the `tanh` at the input; part of the bass lost to the resonance given back;
* the filter envelope (3 ms attack, exponential fall over `DECAY`, the shortest on an accented note) and the accent
  sweep (an RC on the accented envelope, slower as the resonance rises), together `FilterEnvelope`;
* the VCA envelope: 1 ms attack, a fall over `VCA DECAY` while the gate is held ([R4](#r4)), an 8 ms release when it
  drops; held at 1 when nothing can strike ([R7](#r7));
* `DRIVE` by a normalised `tanh`, `tanh(g x) / tanh(g)`, its gain `g` from zero at 0 % to eight at 100 %, so that
  the level leaves the dry one without a step ([R8](#r8)); skipped at 0 %;
* no `libm`: `oc_dsp::approx` gives `exp2` (degree-5 polynomial, relative error 1e-7), `tan` (Padé [5/4], 8e-6 up to
  0.42·fs) and a bounded rational `tanh` (C¹).

**Cutoff.** `CUTOFF` is the frequency of the resonant peak, 50 Hz to 10 kHz. `ENV MOD` lifts it by up to five
octaves, the accent by up to three more. It is bounded at 0.42·fs.

**Strike, gate, accent** ([R4](#r4)):

* `GATE` is a level: the VCA, the tie, the legato. It rests high: routed nowhere (`OPEN`), it reads high.
* `STRIKE` is an edge: both envelopes start again and the accent is read. It reads nothing at first and follows
  `GATE`'s source (`=GATE`), so a gate routed elsewhere strikes too; routed to a jack of its own, it strikes alone.
* A rising gate opens the VCA, strike or not.
* `ACC` high at the strike, or within the next 2 ms, accents the note.
* The filter envelope falls whether the gate is high or not, as on the TB-303.
* **Nothing can strike** when `GATE` is at `OPEN` and `STRIKE` at `=GATE`: both routed nowhere ([R7](#r7)). The VCA
  then rises to 1 by its attack and stays there: `ACIDITY` is an oscillator through its filter at `LEVEL`.
  `VCA DECAY` is inactive (`App::param_active`):
  * the screen shows `OPEN` for its value, and the panel's encoder leaves it unchanged;
  * the probe and a patch still set it; the probe lists it `(inactive)`;
  * an input assigned to it keeps its assignment and acts on nothing;
  * its value is kept, and acts again as soon as `GATE` or `STRIKE` has a source.

**Slide and tie.** The glide (an RC, `SLIDE` from 10 to 200 ms) is engaged while `SLIDE` is high, or with
`LEGATO ON` once the gate has been high 2 ms past the strike. A tied note slides, a struck note jumps. A tie is a gate
held on the same note: nothing starts again. No change of note is detected.

**Applet** `ACIDITY` ([R2](#r2)), category `SOUND`, `AppId::Acidity` at index 8:

* thirteen settings on four pages, `VCA DECAY` alone on the fourth, last so the others keep their rank
  ([R4](#r4)); every one takes an input but `LEGATO`, none at start ([R-new-note-free](#r-new-note-free));
* `SHAPE` and `WIDTH` are `SUPERSAW`'s, from `oc_core::apps::common::shape`: spec, `Rate`, and the waveform drawn
  beside `SHAPE` ([R1](#r1));
* input ports `GATE` (`TR1`), `STRIKE` (off, following `GATE`), `ACC` (`TR2`), `SLIDE` (`TR3`);
* output ports `OUT`, `Audio`, and `ENV` (0 to 5 V), `Cv` ([R9](#r9)): its jack carries the
  voice's envelope, rendered per sample; another instance reads (D-048) the trace's, the same envelope run at 1 kHz,
  which the applet gives through `App::level`, `ENV` routed or not.

**Screen** ([R3](#r3)):

* the title without the frequency;
* under the settings, a trace of what `ENV` puts out over about 1.6 s, drawn from the voice's own `FilterEnvelope`
  run by the applet at 1 kHz;
* a face that repeats what the lamps show;
* four lamps on the last line, `GATE`, `STRIKE`, `ACC`, `SLIDE`; `SLIDE` and the face show a slide under way, a
  pitch that moved while the note glided, not the note's `glide` flag.

**State** ([R5](#r5)): `EnvelopeCoefficients` (what the envelope and the sweep depend on) is part of `Coefficients`.
The voice and the trace take it alike; the trace keeps only it, the key it is prepared again on, and packed columns.

The settings, their ranges, the screen and the probe's names are in the guide,
[`crates/oc-core/src/apps/acidity/README.md`](../crates/oc-core/src/apps/acidity/README.md).

## 4. Why

* **The diode ladder rather than the transistor ladder or the SVF.** Each requested feature is kept, as close to the
  TB-303 as a modular allows. The SVF is far from the character. The budget allows the diode ladder: a 21 µs period,
  `audio` at 6.4 µs with four `SUPERSAW`, about nine divisions per sample for one voice, 40.8 KiB of ITCM free for
  about 12 KiB estimated.
* **One `tanh` on the loop's input rather than one per stage.** A `tanh` per stage needs an iterative solution, which
  costs.
* **A `strike` counter rather than a gate level.** An edge travels through parameters published once a tick, without
  a queue of events; two notes struck on successive ticks with the same settings still differ.
* **A slide engaged by the held gate rather than by a detected change of note.** Detection is fragile with a noisy
  CV; with none, the noise on `CV1` triggers nothing. The held gate is the TB-303's slide, which `MELODY`'s `LEGATO`
  plays without a cable.
* **An `ACC` input rather than an accent port on `MELODY`.** `MELODY`'s four ports are taken: it would need more lanes
  than outputs, or a mode.
* **`ENV` a `Cv` rather than `Audio`** ([R9](#r9)). It is a modulation, as `CONTOUR`'s `ENV`
  (D-066): the rate its jack is rendered at says nothing of what it carries. It was `Audio` because the parameters
  published hold no level for it, which the trace's envelope has since [R3](#r3).
* **Its level given by the applet rather than by a field of `Acidity`** ([R9](#r9)). A field
  that moves every tick would prepare every coefficient again every tick (D-040), for a value the voice does not use.
* **The jack still rendered per sample rather than held at the tick's level**
  ([R9](#r9)). Held, the 3 ms attack would be steps of more than a volt.
* **`ACIDITY` in the code too rather than on screen only** ([R2](#r2)). The module then carries the menu's name, and
  `xtask`'s table of menu names goes.
* **`SHAPE` rather than `WAVE`** ([R1](#r1)). Both oscillators blend the same sawtooth into the same pulse: the
  setting is the same, so are its name, its picture and its `Rate`.
* **The `ENV` output traced rather than the cutoff** ([R3](#r3)). On 14 pixels, a note at `ENV MOD` 50 % rose 2 to 4
  pixels over the cutoff's 7.6 octaves. `ENV` reads without a setting, and is what jack B carries when routed.
* **The voice's own envelope rather than a copy or `cv_out`** ([R3](#r3)). One definition gives identical samples.
  Applets never see a backend's voice (D-044), and `cv_out` would leave the trace blank whenever `ENV` goes nowhere.
* **No frieze of notes** ([R3](#r3)). Showing the notes is the note generator's job (`MELODY`), not the voice's.
* **A slide under way rather than `glide`** ([R3](#r3)). With `LEGATO ON`, every gate held 2 ms sets `glide`, and the
  lamp blinked on every note, without `TR3` nor a change of pitch.
* **`GATE` and `STRIKE` apart rather than one port** ([R4](#r4)). Apart, a strike plucks a sound held open, and an
  open gate without strikes is a drone. `STRIKE` follows `GATE`'s source by default, so nothing changes for an
  existing patch.
* **`VCA DECAY` rather than a fixed fall** ([R4](#r4)). On the TB-303 the fall is fixed, about 3 s: a held note dies
  away, and a gate forced high is no drone. The Devil Fish makes it adjustable, up to an infinite sustain (`HOLD`).
  Its start value is the TB-303's.
* **The VCA held open only when nothing can strike, rather than the other options** ([R7](#r7)). The eight
  combinations of `GATE` (a source or `OPEN`), `STRIKE` (a source or `=GATE`) and `VCA DECAY` (a time or `HOLD`) have
  each a use, but two: `OPEN` and `=GATE` with a time opened the VCA once, when routed, then fell silent for good.
  * `VCA DECAY` applying everywhere, with the guide corrected: the trap stays, only documented.
  * Opening the VCA again on reaching `HOLD`: the order of the settings no longer matters, but `OPEN` alone still
    fades.
  * No VCA at `OPEN` whatever `STRIKE`: it removes the notes plucked by triggers alone (`OPEN`, `STRIKE` on a jack,
    `VCA DECAY` as their length), the use of a trigger sequencer without gates.
  * Held open when nothing can strike: the two useless combinations become the drone, the six others are unchanged.
* **`VCA DECAY` shown inactive rather than left as it is** ([R7](#r7)). A setting that turns and does nothing reads
  as a fault. `OPEN` rather than `OFF`, which reads as a closed VCA, the opposite; rather than `DISABLED`, which says
  nothing of what the VCA does. `OPEN` is the word `GATE` already shows.
* **The panel refused, the probe and a patch accepted** ([R7](#r7)). An inactive setting keeps its value and can still
  be set, as `RATCHET`'s and `ENTROPIC`'s. A patch whose settings are loaded after its routing would otherwise lose
  its `VCA DECAY`.
* **The saturation's gain from zero rather than the other options** ([R8](#r8)). From one, the first thousandth
  gave a small signal 1.3 times the dry level's slope. A crossfade costs a product per sample, and a second law to
  tune, for the continuity a gain from zero gives with the per-sample path unchanged. `tanh(g x) / g` takes the peak
  of a full `DRIVE` to an eighth of `LEVEL`, against the guide's "a full wave's peak stays at `LEVEL`".
* **Only the envelope's coefficients in the trace rather than full copies** ([R5](#r5)). `ACIDITY`'s state (768 B)
  was the largest and set the size of `Instance`, which `AppHost::select_at` builds on the stack.

## 5. What would change our mind

* `voice` above 2.5 µs per `ACIDITY` on the module, or `audio` above half the period with four instances: recompute
  the filter's coefficients every N samples, or a transistor ladder.
* Audible aliasing at high resonance or under `DRIVE` (measured as for `SUPERSAW`, example `aliasing`): oversample the
  filter alone by two.
* A common sequencer that outputs its slides without holding the gate, so that the glide is struck again: `SLIDE`
  would also suppress the strike.
* A use for a gate held open without strikes that fades, a swell started by routing: `VCA DECAY` would act there
  again ([R7](#r7)).

## Revisions

<a id="r0"></a>

### R0 — 2026-12-03: initial decision

* A third generator (D-044), its DSP in `oc-dsp` in `f32`, an applet `ACID` in `SOUND` at `AppId` index 8.
* PolyBLEP sawtooth blended into a pulse; a ZDF diode ladder with one `tanh` at its input and a `DRIVE` at the
  output; a filter envelope with an accent and the TB-303's accent sweep; edges through a `strike` counter; a slide
  by RC, engaged by `SLIDE` or the legato.
* Three questions of scope settled at review: an `ACC` input only (`MELODY` unchanged), the diode ladder, outputs
  `OUT` and `ENV`.
* Twelve settings on three pages, the waveform setting named `WAVE`; input ports `GATE`, `ACC`, `SLIDE` on `TR1` to
  `TR3`, `TR1`'s edge striking and its level gating; the VCA's fall while the gate is held a fixed 2 s time constant.
* A signal recorded then: a need for accents from `MELODY` would call for a mode of its ports (`CH2` → `ACC`), as a
  revision of D-047. Made obsolete by [R6](#r6).

<a id="r1"></a>

### R1 — 2026-12-04: `ACIDIY`, `SHAPE` and `WIDTH` shared with `SUPERSAW`

* The name shown (menu, title, probe) becomes `ACIDIY`; the code keeps `acid`.
* `WAVE` becomes `SHAPE`, with `SUPERSAW`'s picture between its label and its value.
* `oc_core::apps::common::shape` (not an applet, D-052) holds what both share: `SHAPE_SPEC`, `WIDTH_SPEC`, their
  `Rate` (20 % a volt; `WIDTH`'s whole course over 0 to 5 V) and the picture. `oc_dsp::blep` holds `SQUARE_WIDTH`,
  `NARROWEST_WIDTH` and the pulse's lead, until then copied in both DSP modules.
* One change of behaviour: `MUL` on `SUPERSAW`'s `WIDTH` now scales the whole width, as every `Rate` does, rather than
  its distance from the narrowest. Both ends (the narrowest at 0 V, the panel's value at 5 V) are unchanged.

<a id="r2"></a>

### R2 — 2026-12-04 (continued): `ACIDITY`, down to the code

* The name becomes `ACIDITY` on screen, in the probe, in `cargo xtask size`'s report and in the code:
  `oc_core::apps::acidity`, `oc_dsp::acidity`, `AcidityApp`, `Acidity`, `AcidityVoice`, `AcidityGenerator`,
  `AppId::Acidity`; tests, the simulator's scenario (`acidity.scn`), benches and `scripts/profile-acidity.sh` follow.
* `AppId` keeps its index 8, which the saved settings then read the startup applet by. A patch file (D-050) that names
  the app `ACID` or `ACIDIY` no longer loads it.
* The `MENU_NAMES` table that [R1](#r1) added to `xtask` goes: the module carries the menu's name.
* The history (this entry until then, `docs/plan/etape-18-acid.md`, `docs/plan/avancement/etape-18.md`) keeps the name
  of its time.

<a id="r3"></a>

### R3 — 2026-12-04 (screen): the envelope traced, a face, no frequency in the title

* After pixel mock-ups: under the settings, the trace of the filter envelope, a face at the right, the lamps on the
  last line, the title without the frequency. A frieze of the notes played is rejected.
* The trace is the `ENV` output (0 to 4 V at the envelope's peak, 1 V more under a full accent), a column every
  16 ms. A first version traced the cutoff played, which barely moved on 14 pixels.
* `FilterEnvelope` (the filter envelope and the accent sweep) leaves `AcidityVoice`, which uses it unchanged
  (identical samples); the applet runs one at 1 kHz, prepared again when the resonance, `DECAY`, `ACCENT` or the note
  change.
* The face (23 px, dark features on a lit disc) plays along; a livelier mood shows at once, a calmer one after
  250 ms.
* The `SLIDE` lamp and the face show a slide under way rather than `glide`, which blinked on every note with
  `LEGATO ON`. The probe keeps `GLIDE`, the note's state.
* Cost (`docs/plan/avancement/etape-18.md`): `.text` +3.3 KiB, 968 B of stack less to spare.

<a id="r4"></a>

### R4 — 2026-12-04 (inputs): `GATE` and `STRIKE` apart, `VCA DECAY`

* `TR1`'s two roles become two input ports (D-046, revision of the same day): `GATE`, the level, normalised high;
  `STRIKE`, the edge, off at first and following `GATE`'s source. The `STRIKE` lamp stays lit 50 ms after a strike.
* A rising gate opens the VCA, strike or not; only a strike did before.
* `VCA DECAY`, the thirteenth setting, alone on a fourth page: 0.1 to 3 s to a tenth, then `HOLD`. It replaces the
  fixed 2 s time constant. It takes an input, its course over 0 to 5 V, `HOLD` at the top.
* The lamps move to the 4×6 font to make room for `STRIKE`; the face sings while `GATE` is high, so it no longer
  sleeps at `OPEN`.

<a id="r5"></a>

### R5 — 2026-12-05: `ACIDITY`'s state slimmed

* `cargo xtask size` now gives each applet's state size; `ACIDITY`'s, 768 B, set the size of `Instance`.
* `EnvelopeCoefficients` (24 B) leaves `Coefficients` (104 B), which contains it; `FilterEnvelope` takes it, in the
  voice as in the applet. The trace keeps only it, prepared by `EnvelopeCoefficients::new`.
* The key it is prepared again on keeps the resonance, `DECAY`, `ACCENT` and the note (10 B) rather than a whole
  `Acidity` (32 B).
* The trace's columns pack the height on four bits and the accent on one: 62 B rather than 98. The rendering is
  identical to the pixel.
* The state goes from 768 to 628 B, `Instance` from 768 to 632 B; measurements in
  `docs/plan/avancement/etape-18.md`.

<a id="r6"></a>

### R6 — 2026-12-06: accents from `RHYTHM` (recorded on consolidation)

* Since D-058, `RHYTHM` publishes an `ACCENT` port (the weight of its step, 0 to 5 V). `ACC` reads another instance's
  port through the internal routing (D-048), as a trigger crossing 1 V.
* The signal of [R0](#r0), a mode of `MELODY`'s ports for accents, is therefore obsolete; `MELODY` stays as it was
  (D-058).

<a id="r7"></a>

### R7 — 2026-12-07: the VCA held open when nothing can strike

* On the module, `GATE` at `OPEN`, `STRIKE` at `=GATE` and `VCA DECAY` at 3 s: `OUT` was silent, `GATE` read high.
  The VCA had opened once, when `GATE` was routed to `OFF`, then fell by a tenth every 3 s without a floor. Set to
  `HOLD` afterwards, it stayed at 0 V for 12 s: `HOLD` only stops the fall where it is.
* The text in force said "routed nowhere (`OPEN`), the VCA stays open" and "an open gate without strikes is a
  drone"; the code held it only at `HOLD` set first.
* When neither `GATE` nor `STRIKE` has a source, the VCA rises to 1 and stays there; `VCA DECAY` is inactive, shown
  `OPEN`, fixed on the panel, still set by the probe and a patch, its value kept.
* The other six combinations are unchanged.

<a id="r8"></a>

### R8 — 2026-12-09: no step in the level as `DRIVE` leaves 0 % (issue #80)

* At 0 % the saturation was skipped; from one thousandth, `tanh(g x) / tanh(g)` with `g` from one, a small-signal
  gain of about 1.3. Measured by the probe (A2, `CUTOFF` 50 %): a peak of 472 mV at 0, 571, 572 and 582 mV at 1, 2
  and 10 thousandths, +1.7 dB; a click when a CV swept `DRIVE` across 0.
* `g` now goes from zero at 0 % to eight at 100 %, against one to eight before: the top of the course is unchanged,
  the bottom tends to the dry level. Peaks in the voice's tests (A2, `CUTOFF` 50 %, `RESO` 30 %, `LEVEL` 1 V): 791,
  791, 791 and 792 mV at 0, 1, 2 and 10 thousandths, against 791, 862, 863 and 869 before; the RMS at 50 % from 768
  to 735 mV, at 100 % unchanged (878 mV).
* Below about 35 %, a resonant or accented signal peaks above `LEVEL`, as at 0 %; from 37.5 % (`g` = 3, where
  `approx::tanh` clamps) its peak is `LEVEL` exactly, within 0.3 % from 30 %. Before, from one thousandth on, the
  saturation cut it to 1.3 times `LEVEL` at most: with `RESO`, `ACCENT` and `ENV MOD` full on an accented note, a
  peak of 1737 mV at 0, 1235 mV at one thousandth before, 1737 mV now.
* A saved patch sounds different at a low or middle `DRIVE`: less saturated, `g` at 10 % going from 1.7 to 0.8. The
  plain A2 above peaks at 840 mV at 10 % (934 before), 925 mV at 20 % (980 before); from about 40 % the peak is the
  same within 0.3 %.
* The per-sample path is unchanged: one `tanh`, no division.

<a id="r9"></a>

### R9 — 2026-12-19: `ENV` is a CV

* The routing page showed `ENV` with the pictogram of a sound, and no other instance could read it, while it carries an
  envelope, 0 to 5 V.
* `ENV` is declared `Cv`. Its level comes from the trace's envelope through `App::level`, a method of the trait that
  gives nothing by default: every other port's level is still the one its parameters hold (`Params::held_level`).
* Its jack, the sound and the coefficients prepared are unchanged.
* Past the attack, what another instance reads stays within 60 mV of the jack (`crates/oc-core/tests/acidity.rs`).
* A link kept onto a slot's second port when `ACIDITY` replaces its applet (D-048) now reads `ENV`, where it read 0 V.

<a id="r-new-note-free"></a>

### R-new-note-free — 2026-12-19: `NOTE` starts without an input

As `SUPERSAW`'s (D-037, revision of the same day): `NOTE` no longer takes `CV1` at start.
