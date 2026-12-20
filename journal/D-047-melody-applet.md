# D-047 — The Melody applet: a looping sequence of random but controllable notes, a scale, diatonic chords

| | |
|---|---|
| **Identifier** | D-047 |
| **Date** | 2026-12-20 (last revision, [R-new-fifth-port](#r-new-fifth-port)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `af6ee37` (ADR, plan `docs/plan/etape-14-melodie.md`); implementation `ee8914c`; revisions: see each section [R1](#r1) to [R8](#r8); `eab677b` puts `MELODY` back as on `master` ([R6](#r6)); [R-new-long-press-free](#r-new-long-press-free): branch `shared-sources`, with the end of the freeze (D-049); [R-new-fifth-port](#r-new-fifth-port): same branch, step 28 |
| **Relations** | adds an applet to D-043's registry and a category to D-021's menu; inputs and outputs routed by D-046; CV inputs through `oc_core::modulation` (D-036, D-045); outputs as held millivolts (D-005, D-033); rounding to the millivolt left to D-041; tempo taken from Ratchet (D-032); the right click on release of D-049; steps saved in the patch by D-050; step duration and the `CHANGE` renaming in D-058 |

## 1. Context

The request (2026-11-26): an applet that generates melodies, "a succession of random but controllable notes". The
models named are the meloDICER (Vermona), Mimetic Digitalis (Noise Engineering) and Marbles (Mutable Instruments).
It must offer:

* looping sequences of adjustable length;
* at the bottom of the screen, the notes' pitches and a pointer on the current position;
* random generation by a replacement probability;
* a choice of scale;
* the note on the first output, chords on the next ones;
* a clock trigger and a reset trigger;
* editing of the steps on screen.

It is the first "sequence" applet. It reads triggers and publishes pitch CVs. Ratchet publishes triggers; `TONE`
and `SUPERSAW` publish audio.

Three needs appeared later:

* **A loop that deforms live** ([R2](#r2)). On the Gamut Repetitor (Noise Engineering), a locked loop narrows,
  stretches or slides when `Spread` or `Down/Up` is turned, without losing its shape. A memory of fixed semitones
  does not allow it: the settings only act on later draws.
* **A random rhythm that loops** ([R3](#r3)). The Gamut Repetitor and the meloDICER draw rests and ties apart from
  the melody. A gate on every step does not allow it.
* **Pitches between the notes** ([R5](#r5)). The voices show their pitch as the nearest note and an offset in
  cents. An unquantised scale gives that offset a meaning.

## 2. Options considered

**What a step holds as its pitch:**

* a **scale degree**: always in key, but changing the scale shifts the octaves (five notes against seven);
* a **semitone above the root**, quantised at the output: changing the scale is reversible;
* semitones plus a **window offset** in semitones: centring, but nothing live on the loop;
* a **normalised place in a window**, projected at the output: every window setting acts live.

**Drawing:**

* replacing a step as it is reached, with a probability (Turing Machine, meloDICER);
* regenerating the whole sequence every time round;
* a uniform distribution, or one **concentrated at draw time** round a centre (Marbles' `SPREAD` / `BIAS`);
* a random walk from the previous note (Mimetic Digitalis).

**Chords:**

* thirds stacked in the scale, of adjustable type;
* fixed chromatic intervals (major, minor…), which leave the scale;
* a free degree offset per output.

**What the jacks carry.** There are four jacks, and a route had four lanes, one per jack (D-044, D-046). The note, three
chord tones and a gate would make five ports.

* an **applet setting** (`OUT D`) chooses what D carries: the third tone or the gate;
* **four ports** `NOTE`, `CH1`, `CH2`, `GATE`, the chord cut to two tones;
* **more lanes than jacks** (up to eight ports), the routing page choosing what reaches A–D;
* no gate, four pitch ports.

**Transposition:**

* none;
* through a CV input at V/oct, quantised to the scale, **wired by default** to `CV1` in `ADD`;
* through a setting assignable like the others, **with no input at start**.

**Reset:**

* an immediate return to the first step;
* an **armed** return: the next clock plays the first step (the Eurorack convention).

**Rhythm:**

* a gate on every step;
* density and tie thresholds over ranks drawn per step, **apart** from the note;
* the same thresholds, drawn **with** the note.

**Step duration:**

* one step per clock edge;
* a second app of variable-length events, like the meloDICER;
* in `MELODY`, "held" or "split" steps chosen by rank;
* in `MELODY`, a duration per step **redistributed over a group** of steps;
* the same redistribution, in a **separate `RHYTHM` applet** (D-058).

**Pitches outside the scale:**

* a **`FREE` scale to the cent**;
* a pitch directly **in millivolts**: closest to the output, but in 1.2-cent steps, hard to read;
* a **quantisation setting**, on / off: two settings for one idea, and a root with no purpose.

**Picking a field on a two-field row:**

* the left encoder walks the fields one by one;
* a right click moves from one field to the other.

## 3. Decision

Usage details (ranges, defaults, controls, screen, probe, CV input scales) are in the applet's guide,
`crates/oc-core/src/apps/melody/README.md`. This field keeps the choices only.

**What a step holds:**

* a **place `u`** in a window, 0 to 1 on 16 bits, drawn once ([R2](#r2));
* two **rhythm ranks**, `r` (play) and `l` (tie), drawn once, apart from the place ([R3](#r3));
* nothing else: a step lasts one clock period ([R6](#r6)). Variable duration lives in `RHYTHM` (D-058).

**The pitch played** is a projection of the place, computed at the output ([R2](#r2)):

1. `BIAS` bends `u`, its ends fixed;
2. `SPREAD` (width) and `CENTER` (position round the root) place the result in the window;
3. `TRANSPOSE` is added in semitones;
4. the scale quantises to the nearest note, ties going down; `FREE` does not quantise and keeps the cents
   ([R5](#r5));
5. `ROOT` and `OCTAVE` place the whole.

Each stage is monotonic and acts live: the melody's contour survives any setting. The projection is computed per
tick for the step playing, never per sample.

**Drawing:**

* each time a step is reached, replacement with the probability `CHANGE` ([R7](#r7));
* a uniform draw in `u`, with no concentration ([R2](#r2));
* `JUMP`: a free draw, a draw without repeats, or a walk in degrees from the note played, turned back into `u` by
  the inverted projection ([R1](#r1), [R2](#r2));
* a fixed-seed generator, as in Ratchet: a replay is identical.

**Rhythm** ([R3](#r3)):

* `DENSITY` and `LEGATO` are thresholds compared live with the ranks `r` and `l`: they always add or remove the
  same steps;
* the rhythm is drawn apart from the notes (`R CHANGE`, `R REROLL`);
* a silent step opens no gate; the pitches keep the last note played.

**Chords** ([R1](#r1)): two tones counted in degrees of the scale from A's note, of type `CHORD` (thirds, a
seventh, suspended, octaves), a three-state inversion. Scales without thirds of their own (chromatic, `FREE`) borrow the major scale's intervals.

**Ports** ([R1](#r1)):

* outputs `NOTE`, `CH1`, `CH2`, `GATE`, each routed or cut by the routing page (D-046);
* inputs `CLOCK` and `RESET`, routable;
* outputs as held levels (`Params::levels`); rounding to the millivolt belongs to D-041.

**Reset arms**: the next clock plays the first step, and the outputs do not move before it ([R1](#r1)).

**CV inputs**: continuous settings assignable through the shared submenu (D-036, D-045), no input at start
([R1](#r1)). A setting that replaces another takes over its slot (`SPREAD` took `RANGE`'s) ([R2](#r2)).

**Panel:**

* two-field rows (`KEY`, `CHORD`); the left encoder walks the fields one by one ([R1](#r1));
* editing a step goes through the inverted projection, as the walk does ([R2](#r2));
* outside the editor, the right long press does nothing ([R-new-long-press-free](#r-new-long-press-free));
* an options page for the app is still to do. It cannot open from `down`, which belongs to the panel since D-046
  ([R8](#r8)).

**Integration**: menu category `SEQUENCE`; `AppId::Melody` after `NOTHING` (persisted index 7); Ratchet's tempo
moves to `oc_core::tempo`; the steps (places and rhythm ranks) are saved in the patch as the app's own state
(D-050).

## 4. Why

* **A place in a window rather than fixed semitones** ([R2](#r2)). Every window setting acts live on the loop. A
  monotonic projection keeps the contour. Fixed semitones already kept the sequence across scales; the place keeps
  it too. A window offset alone would have given centring, but nothing live.
* **No concentration at draw time** ([R2](#r2)). It recreated the delayed behaviour being removed. Narrowing round
  the centre now means lowering `SPREAD`.
* **Degrees of the scale rather than chromatic intervals.** The request asks for diatonic chords: the chord stays in
  the scale. Chromatic
  intervals left it.
* **Four ports, a two-tone chord** ([R1](#r1)). Deciding what reaches a jack is the routing page's job, not an
  applet setting's: `OUT D` is rejected for that reason. More ports than jacks would have revised D-044 and D-046. D-046
  has been since ([R-new-fifth-port](#r-new-fifth-port)); a third tone has not been asked for again.
* **No input at start** ([R1](#r1)). `TRANSPOSE` is a setting modulated like the others. A `CV1` patched for
  another app does not transpose `MELODY` by surprise.
* **Armed reset.** A reset and a clock arriving together do not play the first step twice.
* **Rhythm drawn apart** ([R3](#r3)). A rhythm frozen under a changing melody, or the other way round: this is what
  the meloDICER allows. Thresholds compared live always add or remove the same steps.
* **Step duration outside `MELODY`** ([R6](#r6)). Issue #43 splits pitches and rhythm into two applets (`NOTES`,
  `RHYTHM`, D-058). `MELODY` stays as it is, to compare in use.
* **`FREE` to the cent** ([R5](#r5)). A separate quantisation setting would have made two settings for one idea.
  The millivolt was unreadable on screen.
* **The left encoder walks the fields** ([R1](#r1)). A right click to change fields was considered and rejected at
  review, as a matter of handling preference.
* **Held levels.** They cost the audio path nothing. Everything lives in `oc-core` and can be tried in the
  simulator.

## 5. What would change our mind

* A chord that grates on the module (inversions, the chromatic scale): free intervals per output.
* A three-tone chord wanted together with the gate: a fifth port, `CH3`, which D-046 now allows.
* Rounding to the millivolt audible on held chords: settle D-041.
* Loops that sound poor once narrowed (too many steps on one note): keep a concentration at draw time as well.
* A walk (`JUMP`) that drifts in degrees after window changes: keep it in absolute degrees, outside the projection.
* The place's extra cost (32 bytes more for 32 steps, per slot) in D-038's budget: `u` on 8 bits (≈ 0.19 semitone
  at a 48-semitone width).
* A tie that sounds wrong with short gates: hold it for `GATE`'s length, without stretching it to the next step.
* A manual rhythm overridden by `DENSITY 0 %`: a per-step lock, outside the thresholds.
* A `FREE` melody that merely sounds out of tune: a grid finer than the semitone (the quarter tone) instead of the
  cent.
* A root missed in `FREE` to place the window: keep it as the centre, without quantising.
* ITCM cost (`cargo xtask size`) under the 16 KiB warning: applet code in flash (D-038).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-26: initial decision

* A step holds a semitone above the root (0 to 48), quantised at the output.
* New notes within `RANGE` octaves, uniform at `SPREAD` 100 %, triangular round `BIAS` below. `REPEAT OFF` redraws
  a note equal to the previous one. `JUMP` 1 to 7 for the walk.
* Three-tone chords on B, C, D; `OUT D` makes D a gate on request, the chord by default.
* `TRANSPOSE` takes `CV1` in `ADD` at start, like `SUPERSAW`'s `NOTE`.
* A scale among thirteen; armed reset; `SEQUENCE` menu; tempo in `oc_core::tempo`.
* Conditions for change withdrawn since: a sequence that sounds wrong after a scale change would have meant a
  memory in degrees; a need for rests would have meant a gate per step. [R2](#r2) and [R3](#r3) answered them
  otherwise.

<a id="r1"></a>

### R1 — 2026-11-26: the gate is a port, the chord has two tones, three pages

* `OUT D` removed: four ports `NOTE`, `CH1`, `CH2`, `GATE`. The chord drops to two tones; `INVERT` is 0 or 1.
* A reset arms without touching the outputs. Before, they jumped to the first step on the reset.
* `TRANSPOSE` has no input at start any more.
* Fifteen rows over four pages become twelve over three:
  * `REPEAT` merges into `JUMP` (`OFF`, `NO REP`, 1 to 7);
  * `KEY` and `CHORD` become two-field rows;
  * `INVERT` gets three states, shown as an arrow.
* The applet gets its guide, `crates/oc-core/src/apps/melody/README.md`.

<a id="r2"></a>

### R2 — 2026-11-27: a loop that deforms without getting lost

* A step holds a place `u` in a window instead of fixed semitones. The 32 steps take 64 bytes instead of 32.
* `SPREAD` becomes the window's width (in semitones) and replaces `RANGE` (in octaves).
* `CENTER` appears; `BIAS` becomes a live curve instead of a concentration at draw time.
* The former `SPREAD`, a concentration at draw time, goes.
* The walk and editing go through the inverted projection.
* The row count does not change. The app's options page is announced.
* Implemented in `melody/window.rs` and `melody/sequence.rs`.

<a id="r3"></a>

### R3 — 2026-11-27: a random rhythm that loops

* Adds `r` and `l` per step, `DENSITY`, `LEGATO`, `R PROB` and `R REROLL`.
* `PROB` and `REROLL` now draw the places only.
* Editor: the short right click toggles the gate; the right long press draws a note, which the right click used to
  do.
* Screen: dots for a rest, a link for a tie.
* A fourth page of settings.
* The same day, D-049 took the right long press outside the editor for the freeze; the options page will open
  from `down` alone.

<a id="r4"></a>

### R4 — 2026-11-27: step duration, redistributed over a group (withdrawn from `MELODY` by [R6](#r6))

Implemented on the `melody-timing` branch only (`melody/timing.rs`). Its reasoning holds for `RHYTHM` (D-058),
which takes it over.

* **The gap**: note duration, against the meloDICER's `NOTE VALUE` and `VARIATION` (User Guide V 1.4).
* **The option kept**: a duration per step redistributed over a group. Steps stay steps and keep their note; the
  loop lands right every N steps.
* **A weight per step**, `w` from 0 to 254, drawn with the rhythm and saved in the patch state (D-050).
* **`GROUP`** (1 to 32, 4 by default): the durations of `GROUP` steps add up to `GROUP` periods.
* **`VARIATION`** (0 to 100 %): the weights' contrast, `w' = m + v·(w − m)`, `m` = 127.
* **`GRID`**: the duration quantum, named for a sixteenth-note clock (`1/8` to `1/32T`, `FREE`).
* **Sharing out**: `U·w'/Σw'` units per step, rounded by the largest-remainder method. A step with 0 units is
  absorbed: reached, but silent.
* **When**: a group's plan is computed at the edge that starts it, then stays fixed.
* **Time**: a step starts when the group's phase reaches its start; every edge realigns.
* **`GATE`** as a percentage of the step's duration.
* **`SKEW`** (−100 to +100 %): the durations' asymmetry, a curve over the weights, like `BIAS` over the places.
* **The screen**: one column per step, as wide as the step lasts.
* **Conditions for change**: a fixed plan too slow under a CV; bursts too systematic; `GRID` names misleading with
  another clock.

<a id="r5"></a>

### R5 — 2026-12-05: a `FREE` scale, to the cent and without a root

* Adds `FREE`, the last scale of `SCALE`.
* A step's pitch becomes a pitch in cents (`scale::Pitch`). The other scales give whole semitones, computed as
  before.
* `ROOT` reads `--` in `FREE`; the chord borrows the major scale; editing and the walk move by semitone.

<a id="r6"></a>

### R6 — 2026-12-05: step duration leaves `MELODY` for `RHYTHM`

* `MELODY` stays as on `master`: one step per clock edge, the gate as a share of the period, four pages, patch
  state without weights.
* [R4](#r4) lives in `RHYTHM`, the pitches in `NOTES` (D-058, issue #43).
* Commit `eab677b`.

<a id="r7"></a>

### R7 — 2026-12-05: `PROB` becomes `CHANGE` (decided in D-058)

* `PROB` did not say it is the probability that a step changes.
* `PROB` becomes `CHANGE`, `R PROB` becomes `R CHANGE`. Only the name changes.
* Decided in D-058 (revision "suite 2"), without a revision of D-047 at the time; recorded here on consolidation.

<a id="r8"></a>

### R8 — 2026-12-06: no options page on `down` (recorded on consolidation)

* [R1](#r1) and [R3](#r3) planned an options page for the app, opened from a long press on `down`.
* Since D-046, `up` and `down` belong to the panel: a short press moves the focus, a long press on `down` opens the
  global settings page (D-054). The module comment of `melody/mod.rs` already said so.
* The options page stays to do, with another gesture; the text in force no longer names `down`.

<a id="r-new-long-press-free"></a>

### R-new-long-press-free — 2026-12-20: the right long press is free outside the editor

* It was the freeze, which is gone (D-049). In the editor it still draws a new note ([R1](#r1)).

<a id="r-new-fifth-port"></a>

### R-new-fifth-port — 2026-12-20: what ruled out a fifth port is gone

* An instance may have twelve ports (D-046,
  [R-new-more-ports](D-046-simultaneous-applets-and-routing.md#r-new-more-ports)), read inside the module whether a jack is
  left for them or not. `MELODY` keeps its four and its chord of two tones ([R1](#r1)).
