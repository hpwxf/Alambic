# D-058 — Pitches on one side, rhythm on the other: `NOTES` and `WEAVE`, beside `MELODY`

| | |
|---|---|
| **Identifier** | D-058 |
| **Date** | 2026-12-18 (last revision, [R-new-group-mark](#r-new-group-mark)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `melody-timing` (issue #43): this entry, then the update in routing order (D-048, revision of 2026-12-05), `WEAVE`, `NOTES`, `MELODY` put back as on `master`; [R1](#r1) to [R4](#r4) the same day; [R-new-trig-plays](#r-new-trig-plays), [R-new-binary-accent](#r-new-binary-accent), [R-new-ports](#r-new-ports), [R-new-renamed](#r-new-renamed), [R-new-trig-width](#r-new-trig-width), [R-new-no-loop](#r-new-no-loop), [R-new-zero-step](#r-new-zero-step), [R-new-rest-foot](#r-new-rest-foot), [R-new-edit-layer](#r-new-edit-layer), [R-new-flow](#r-new-flow) and [R-new-grids](#r-new-grids): branch `rhythm-trig`; [R-new-beats](#r-new-beats) and [R-new-group-mark](#r-new-group-mark): branch `weave-lean` |
| **Relations** | issue #43; takes over the step durations of the `melody-timing` branch ([D-047](D-047-melody-applet.md), [R4](D-047-melody-applet.md#r4), withdrawn from `MELODY` by its [R6](D-047-melody-applet.md#r6)); relies on D-048's internal routing and its revision of 2026-12-05 (update order); ports of D-046; freeze of D-049; an app's own state from D-050; shared settings and marks of D-052; fresh applets of D-057 |

## 1. Context

`MELODY` (D-047) does two things in one applet:

* pitches: a place per step in a window, quantised to a scale;
* a rhythm: which steps play, which tie, and, on the `melody-timing` branch, how long each lasts, redistributed over
  a group of periods.

In the code, the two halves are already independent. The pitches depend only on the step reached, the rhythm only on
the `Beat`s.

The request (2026-12-05): split the roles, the melodic sequence on one side, rhythm generation on the other, possibly
several generators by style (meloDICER, Gamut Repetitor, Multi Repetitor). `MELODY` stays as it is on `master`, so
that the two can be compared; the new apps come beside it, and use decides.

The step durations answer a gap against the meloDICER (User Guide V 1.4): the length of notes. The meloDICER has
`NOTE VALUE` (a fixed value from 1 to 1/32, triplets included) and `VARIATION` (other values drawn at random), on a
time grid of its own; its number of notes varies. `MELODY` plays one step per clock edge: a duration there is only a
multiple of the period.

Needs that appeared since, the same day:

* an edited step that can take almost its whole group ([R1](#r1));
* a duration per step set in the editor, from the smallest unit to the whole group ([R2](#r2));
* clearer names and page order ([R3](#r3)), the same pictograms for the window's settings ([R4](#r4)).

Seen in use (2026-12-16): a rest pulsed `TRIG` and moved `ACCENT` to its own weight while `GATE` stayed shut; on a
scope, the accent's steps did not line up with the notes heard ([R-new-trig-plays](#r-new-trig-plays)). The
accent, the duration's weight, could not be told from the screen nor set by hand ([R-new-binary-accent](#r-new-binary-accent)).

## 2. Options considered

**Where the rhythm lives:**

* in `MELODY`, the branch's work as it is;
* in an applet of its own, `MELODY` going back to `master`.

**How many rhythm applets:**

* one, growing by styles;
* one per style, with the same port contract, which `NOTES` follows without knowing which one clocks it.

**The shared code:**

* `NOTES`'s pitches taken from `MELODY` (`scale`, `window`, and the drawing of places in `sequence`);
* a shared module `MELODY` would draw on too;
* a copy of the drawing, `MELODY` left untouched.

**The link between the two:**

* an internal port read at the previous tick (D-048 as it was): the pitch then arrives 1 ms after the gate;
* the slots updated in routing order (D-048, revision of 2026-12-05).

**What a rest sends** ([R-new-trig-plays](#r-new-trig-plays)):

* a trigger without a gate, `NOTES` moving on with every step, so that a pitch stays attached to its step;
* **nothing**: `TRIG` clocks only the steps heard, `ACCENT` holds the accent of the last one.

**What `ACCENT` carries** ([R-new-binary-accent](#r-new-binary-accent)):

* the step's duration weight, 0 to 5 V: a level tied to the duration, drawn, never set by hand;
* **an accent or none**, 5 V or 0 V, from a rank of its own against a share, as `CATALYST`'s accents are hits or
  none.

**What `NOTES` gives as its gate:**

* nothing, `WEAVE`'s gate routed directly;
* a gate of its own, with a tempo;
* the echo of a `GATE` input, in the same tick as the pitch.

**Step duration** (taken over from D-047, [R4](D-047-melody-applet.md#r4)):

* one step per clock edge;
* a second app of variable-length events within a bar, as the meloDICER: the number of notes changes, a pitch is no
  longer attached to a step, the editor, screen and `LENGTH` are to be redone;
* "held" (longer) and "split" (burst) steps chosen by rank;
* **a duration per step redistributed over a group of steps**: like the place for the pitch, a raw value drawn once
  and projected by global settings, the sum over a group of N steps being N periods.

**Contrast of the weights** ([R1](#r1)):

* linear around the middle, `w' = m + v·(w − m)`: the heaviest step weighs only twice a middle one;
* an edit weight beyond the drawn ranks: chance unchanged, but two scales;
* lowering the group's other steps when one is raised: intrusive;
* **in octaves**, `w' = 2^(K·v·(w − m)/m)`, the same for draws and edits.

**What the editor sets on a step** ([R2](#r2)):

* the weight, finer and wider (`u16`): still relative to the other steps and to `VARIATION`, with no effect at 0 %;
* **an absolute duration per step**, taken first, the other steps sharing the rest by weight.

**What the editor's click sets on a step** ([R-new-binary-accent](#r-new-binary-accent)):

* play or rest, the accent left to `ACCENTS`;
* **one of three states in turn**, `NORMAL`, `ACCENT`, `SILENCE`: the accent set by hand, whatever `ACCENTS`.

## 3. Decision

Usage details (settings, ranges, controls, screen) are in the guides, `crates/oc-core/src/apps/rhythm/README.md`
and `crates/oc-core/src/apps/notes/README.md`. This field keeps the choices.

**Two new applets**: `AppId::Notes` in the `SEQUENCE` category (after `ACIDITY`), and `AppId::Weave`, in `TRIGGERS`
after `CATALYST` ([R-new-renamed](#r-new-renamed)). `MELODY` is put
back as on `master`: code, tests, reference screens and guide. Its one difference is a name, `CHANGE` ([R3](#r3)).

**`WEAVE`**, the branch's rhythm alone (`apps/weave/`, `timing.rs` and `pattern.rs`):

* inputs `CLOCK`, `RESET`;
* four ports, `OUT1` to `OUT4`, each picking its signal among the voices' since
  [D-new-weave](D-new-weave.md) ([R-new-ports](#r-new-ports)); the first voice's, as D-058 sets them:
* `TRIG1`: a trigger per step that plays, tied or not, as wide as the clock's pulses ([R-new-trig-width](#r-new-trig-width)); a rest sends nothing ([R-new-trig-plays](#r-new-trig-plays));
* `GATE1`: a tie is a gate held over two triggers;
* `ACC1`: 5 V when the step that played last was accented, 0 V when it was not, held over the rests
  ([R-new-trig-plays](#r-new-trig-plays), [R-new-binary-accent](#r-new-binary-accent)). A step's accent rank, drawn with its beat, is compared with
  `ACCENTS`, the share of the played steps accented, as `DENSITY` is with the play rank;
* no loop's start: `LOOP` is gone ([R-new-no-loop](#r-new-no-loop)).

**`NOTES`**, `MELODY`'s pitches without the rhythm (`apps/notes/`):

* inputs `CLOCK`, `RESET`, `GATE`; ports `NOTE`, `CH1`, `CH2`, `GATE`; neither tempo nor plan;
* its gate is the echo of its `GATE` input, in the tick the pitch changes. Routed `OFF`, the input follows `CLOCK`
  (`Rest::Follows`, D-046): alone, `NOTES` gives a gate as wide as the clock's;
* the editor: the right encoder moves the note by a degree, the right click draws a new note for the step.

**The link**: `WEAVE` → `NOTES` through the routing page, its ports as at start (`CLOCK <- n:OUT1`,
`GATE <- n:OUT2`, [R-new-ports](#r-new-ports)) and `RESET` on the reset `WEAVE` reads ([R-new-no-loop](#r-new-no-loop)), the slots updated in routing order (D-048). The pair plays a note per step that plays
([R-new-trig-plays](#r-new-trig-plays)); with every step playing and equal `LENGTH`s, it plays what `MELODY` plays. Any rhythm generator that offers a trigger and a gate can clock `NOTES`.

**An internal trigger** lasts at least a tick, as wide as the clock's pulses ([R-new-trig-width](#r-new-trig-width)). Two steps that play less than 2 ms apart
(`MIN_SPACING_MICROS`): the second is absorbed, sends nothing, and `NOTES` stays a step behind until a reset reaches
both ([R-new-no-loop](#r-new-no-loop)). `NOTES` arms on `RESET` before reading `CLOCK` in the same tick, so that a
reset shared with `WEAVE` and the trigger it starts play its first step.

**Step durations** (from D-047, [R4](D-047-melody-applet.md#r4), with [R1](#r1) and [R2](#r2)):

* a step keeps a duration weight `w`, a rank from 0 to 254 drawn once with its rhythm, like `play` and `tie`;
* **`GROUP`**: the durations of a group of `GROUP` steps add up to exactly `GROUP` periods (at most `LENGTH`; the
  last group shorter if `LENGTH` is not a multiple). `GROUP 1` puts each step on its edge;
* **`VARIATION`**: the weights' contrast around the middle, in octaves, `w' = 2^(K·v·(w − m)/m)`, `m` = 127,
  `K` = 4 (`CONTRAST_OCTAVES`): at 100 % the heaviest step weighs sixteen middle ones ([R1](#r1)). At 0 %, all
  steps are equal: one step per period, as `MELODY`;
* **`FLOW`** ([R-new-flow](#r-new-flow)): in place of `SKEW`, the durations' lean and order
  ([D-new-weave](D-new-weave.md));
* **`GRID`**: the quantum of durations, named for a clock of beats, a period a quarter note as a tempo in BPM
  counts it: `1/2` to `1/64T`, `1/4` a period ([R-new-beats](#r-new-beats)). A group counts `U`
  units, rounded to the nearest, at least one;
* **sharing**: each step gets `U·w'/Σw'` units, rounded by the largest-remainder method (on a tie, the earliest
  step): the sum stays exact. A step given 0 units is absorbed: reached, but silent;
* **an own duration per step** ([R2](#r2)): set in the editor, in 48ths of a period (`Ticks`, a `u16`), from
  nothing, which absorbs the step as a share of nothing does ([R-new-zero-step](#r-new-zero-step)), to the whole
  group; taken first; the other steps share the rest by weight, absorbed if nothing is left; if the own durations
  exceed the group, they share it in proportion; a group whose steps are all given nothing is silent. A draw leaves an own duration; the long press gives the share back;
* **when**: a group's plan is computed at the edge that starts it, then stays fixed until the next group;
* **time**: a step starts when the group's phase (edges counted plus the time since the last over the mean period)
  reaches its start, never past the next edge, which realigns;
* **`GATE`**: a percentage of the step's duration, not of the period;
* **the editor's click** ([R-new-binary-accent](#r-new-binary-accent), [R-new-edit-layer](#r-new-edit-layer)): sets an edit over a step's draw, round
  `NORMAL`, `ACCENT`, `SILENCE` from what the step plays, then off once back at what the draw plays; the step
  plays as if its ranks were values no threshold changes (`ACCENTED` accented at `ACCENTS 0 %`), the drawn ranks kept
  under the edit ([D-new-weave](D-new-weave.md)); a draw takes the edit off;
* **the screen**: one column per step, as wide as the step lasts, a short line between groups above a plain bar's top
  ([R1](#r1), [R-new-group-mark](#r-new-group-mark)); a bar
  at full height for an accented step, at half for a plain one ([R-new-binary-accent](#r-new-binary-accent)), a rest
  dotted at the bars' foot, as `CATALYST`'s ([R-new-rest-foot](#r-new-rest-foot)).

**Pictograms** ([R1](#r1), [R4](#r4), [R-new-flow](#r-new-flow)): seven bars per setting for `FLOW`, `VARIATION` and the window's `SPREAD`,
`CENTER`, `BIAS` (in `NOTES` and `MELODY`), drawn by `apps::common::marks` from three shared primitives (`spread`,
`shift`, `crowd`), in one column per page.

**The code**: `NOTES` has its own `sequence.rs` (the places), a deliberate copy of `MELODY`'s on `master`. It draws
`scale` and `window` from `melody`.

**Freeze (D-049)**: each frozen applet holds its own draws (`App::hold_draws`). Freezing `NOTES` lets `WEAVE` draw.
`MELODY` does not hold its draws.

**Patch (D-050)**: each applet's own state (`NOTES`'s places; `WEAVE`'s ranks, weights, own durations and accent ranks, [R-new-binary-accent](#r-new-binary-accent)) goes
through `save_state` / `load_state`, written as bytes in the file.

## 4. Why

* **The rhythm out of `MELODY` rather than in it.** Comparing `MELODY` on `master` with the pair makes sense only if
  `MELODY` does not move. D-047 records the move in its [R6](D-047-melody-applet.md#r6).
* **One rhythm applet first, with a port contract, rather than one per style now.** Any generator that offers a
  trigger, a gate and a loop's start can clock `NOTES`. The Multi Repetitor style (several trigger lanes, accents, a
  Euclidean pattern) is a later lot, an applet or modes of `WEAVE`, to decide in use. The Gamut Repetitor style
  belongs to the pitches: one `NOTES` instance per lane.
* **A copy of the drawing rather than a shared module.** If one of the two ways is abandoned, nothing is to be
  untangled. `scale` and `window` move to a shared module if `MELODY` goes.
* **Routing order rather than a tick's delay.** The pitch and the gate change in the same tick.
* **The gate echoed by `NOTES` rather than `WEAVE`'s gate routed directly.** A downstream module that samples the
  pitch on the gate's edge (sample and hold, quantiser, digital voice) reads the right note. The trigger delay
  (D-053) applies to both inputs at once: pitch and gate stay together.
* **A rest that sends nothing rather than a trigger without a gate** ([R-new-trig-plays](#r-new-trig-plays)). What `TRIG` counts and what
  `ACCENT` carries are the notes heard: an envelope or a VCA set by `ACCENT` is not moved during a release, and the
  accent's steps line up with the gates. In exchange, `NOTES` gives its notes to the steps that play in turn: below
  `DENSITY 100 %` its pitches no longer stay on their steps as `MELODY`'s do, and a change of `DENSITY` shifts them.
* **An accent or none rather than a weight** ([R-new-binary-accent](#r-new-binary-accent)). The weight already sets the duration; as the accent too, the
  two could not be told apart nor set one without the other. An accent by share is drawn, set by a CV, and kept on
  the same steps as the share grows.
* **A duration redistributed over a group rather than variable-length events or held and split steps.** Steps stay
  steps and each keeps its note: the rhythm moves without moving the melody, and the loop lands right every N steps.
* **A plan fixed per group rather than recomputed.** A latency of at most `GROUP` steps, in exchange for a group that
  always lands on the clock.
* **Contrast in octaves rather than linear** ([R1](#r1)). Linear, the heaviest step was only 40 % of a group of four;
  in octaves, its share tends to the whole group as the others lighten. The same scale serves draws and edits.
* **An absolute duration per step rather than an edited weight** ([R2](#r2)). A weight is relative to the other
  steps and to `VARIATION`, and does nothing at 0 %. The editor stops at both ends, without cycling. The weight is
  still drawn, and sets the duration alone ([R-new-binary-accent](#r-new-binary-accent)).
* **`CHANGE` rather than `PROB`** ([R3](#r3)). `PROB` did not say that it is the probability that a step changes.
  `RATCHET` keeps `PROB`, the chance a repeat fires, which changes nothing.
* **Positions from three shared primitives rather than per setting** ([R4](#r4)). Each setting only converts its
  value into the argument of one of them.

## 5. What would change our mind

* The pair not replacing `MELODY` in use (a pitch and its duration wanted together, two slots too many): keep
  `MELODY` and remove the pair, or the reverse if the pair convinces.
* Too many absorbed steps on a fast clock: a shorter trigger on internal ports, to the tick.
* A second rhythm generator that does not fit the contract (a trigger, a gate, a loop's start): review it before
  adding a third.
* A freeze of `NOTES` that surprises because `WEAVE` keeps drawing: hold every instance.
* A fixed plan too slow to follow a CV on `VARIATION`: redistribute the rest of the current group.
* Bursts too systematic after a long note: choose where the compensation goes, or the variable-note-count model in
  a second app.
* `GRID` names misleading on a clock other than beats (a ×4 of the beat, for sixteenths): divisions of the period
  (×2, ×3), or a setting for what a pulse is worth.
* Draws too extreme at `VARIATION 100 %` ([R1](#r1)): a smaller `K`, or a setting for the contrast's reach.
* Accents wanted at several levels ([R-new-binary-accent](#r-new-binary-accent)): a second share, or a level per step in the editor.
* Own durations made absurd by a change of `GROUP` ([R2](#r2)): reset them when the group changes.
* Pitches wanted on their steps below `DENSITY 100 %`, as in `MELODY` ([R-new-trig-plays](#r-new-trig-plays)): a port that pulses on every step
  reached, for `NOTES`'s `CLOCK`.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-05: initial decision

* `RHYTHM` and `NOTES`, `AppId` 9 and 10, `MELODY` back as on `master`.
* `RHYTHM` takes the branch's rhythm (`DENSITY`, `LEGATO`, the rhythm's `PROB`, `REROLL`, `VARIATION`, `GROUP`,
  `GRID`, `SKEW`, `GATE`, `LENGTH`); `NOTES` the pitches.
* The link through the routing page, the slots in routing order; `NOTES`'s gate echoing its `GATE` input.
* The step durations as D-047 [R4](D-047-melody-applet.md#r4) set them: a linear contrast,
  `w' = m + v·(w − m)`; `GRID` from `1/8` to `1/32T` and `FREE`; `SKEW` drawn as a seven-pixel square.
* The `RHYTHM` editor: columns as wide as the duration, a bar as high as the weight; the right encoder changes the
  weight, the click toggles play / rest, the long press draws the step's rhythm again.
* Holding every instance on a freeze, proposed by the issue, left to decide in use.

<a id="r1"></a>

### R1 — 2026-12-05: a contrast in octaves, `1/64`, the groups on screen

* Tried in the simulator: an edited step could not take more room; at the limit it should take almost its whole
  group.
* The contrast moves to octaves, `K` = 4. A heavy step against three middle ones takes 13 units of 16 at `1/64`.
  Random draws become more contrasted at 100 %; `VARIATION` moderates them.
* `1/64` (four units per period) and `1/64T` (six) added before `FREE`; the grids' index, not yet published, changes.
* `SKEW` stays a power, `k` from ¼ to 4; its square pictogram is replaced the same day by seven bars at the places of
  evenly drawn weights. `VARIATION` gets seven bars too, in the same column; they follow the CV input.
* The groups: a dotted line in the gap between two columns.

<a id="r2"></a>

### R2 — 2026-12-05: an own duration per step, in the editor

* The editor set a weight (0 to 254, by sixteen per detent): a relative share, with no effect at `VARIATION 0 %`.
* Each step may have an own duration (`Beat::fixed`, `Ticks`), in 48ths of a period, every grid unit being a whole
  multiple (8 for `1/64T`, 96 for `1/8`). `Plan::with_fixed` takes them first.
* The right encoder moves by a `GRID` unit per detent, from one unit to the whole group, and stops at both ends;
  first it gave the share back under one unit, replaced at the user's request by a stop. Only the long press gives the
  share back. The title writes the duration as a note value (`12/64`, `~` before a share by weight).
* The weight is no longer edited. The patch state gains `durations` (0: share by weight).

<a id="r3"></a>

### R3 — 2026-12-05: `CHANGE`, the order of `RHYTHM`'s pages

* `PROB` becomes `CHANGE` in `NOTES`, `RHYTHM` and `MELODY` (`CHANGE`, `R CHANGE`); the probe names it so
  (`cargo probe set notes change 25`). D-047 records it in its [R7](D-047-melody-applet.md#r7).
* `RHYTHM`'s pages: `LENGTH`, `CHANGE`, `DENSITY`, `LEGATO`; then `SKEW`, `VARIATION`, `GROUP`, `GRID`; then `GATE`
  and `REROLL`. The parameters' order (probe, patch) does not change.
* The `SKEW` and `VARIATION` bars move down a pixel and take a fixed place per row.

<a id="r4"></a>

### R4 — 2026-12-05: bars for the window, one column per page

* The same bars for `SPREAD`, `CENTER` and `BIAS` in `NOTES` and `MELODY`, on a scale of four octaves with the root
  in the middle; for `MELODY`, a drawing more, with no effect on what it plays.
* The drawing moves to `apps::common::marks`; one column per page, centred between the longest label and the widest
  value.
* The positions come from three shared primitives: `spread` (`SPREAD`, `VARIATION`), `shift` (`CENTER`), `crowd`
  (`SKEW` with `o = 2·s`, `BIAS` with `o = −2·b`).

<a id="r-new-trig-plays"></a>

### R-new-trig-plays — 2026-12-16: a rest sends no trigger

* A rest pulsed `TRIG` without a gate, and `ACCENT` took its weight: on a scope the accent moved while the gate was
  shut, out of line with the notes heard.
* A rest now sends nothing. `TRIG`, and `LOOP` with it, pulse only on a step that plays; `ACCENT` holds the weight
  of the last one, taken as it played, 0 before any. `LOOP` comes with the first step of the pass that plays. A rest
  no longer counts for the 2 ms spacing: only two steps that play can absorb one another.
* `NOTES` clocked by `TRIG` plays its notes on the steps heard, in turn: the pair plays what `MELODY` plays only
  with every step playing.

<a id="r-new-binary-accent"></a>

### R-new-binary-accent — 2026-12-16: an accent or none

* `ACCENT` carried the duration weight, a level that could be neither told from the screen nor set by hand.
* Each step draws a fourth rank, its accent, after the other three; a played step is accented when the rank is under
  `ACCENTS`' threshold (0 to 100 %, 0 at start, assignable, the fifth input slot). `ACCENT` is 5 V or 0 V. The draws
  of the steps after the first change, and with them the patterns drawn so far.
* The patch state gains the accent ranks; a patch saved before brings its beats back with accent ranks drawn: none
  accented at `ACCENTS 0 %`, which such a patch does not hold, and `ACCENTS` acts on them when raised.
* The screen draws a bar at full height for an accented step, at half for a plain one, a rest's dotted top at half:
  the weight no longer shows, the width already gives the duration.
* The editor's click cycles a step through `NORMAL`, `ACCENT` and `SILENCE` rather than play / rest; an accent
  given holds at `ACCENTS 0 %`, a step made `NORMAL` is never accented.
* Field 5's signal "a need to edit the accent: the weight on a second gesture" no longer holds: the weight is no
  longer the accent.

<a id="r-new-ports"></a>

### R-new-ports — 2026-12-16: four ports picking their signal

* `RHYTHM`'s ports become `OUT1` to `OUT4`, each picking among the voices' triggers, gates, accents and `LOOP`
  ([D-new-weave](D-new-weave.md)); at start `TRIG1`, `GATE1`, `ACC1`, `LOOP`, on the lanes `TRIG`, `GATE`, `ACCENT`,
  `LOOP` had, so another instance reading them by lane reads the same. A patch saved before finds no port by the
  former names: the ports are left unrouted, and a probe's file that names them is refused. No former name is kept.
* The contract `NOTES` follows is a trigger, a gate and a loop's start, whatever ports carry them.

<a id="r-new-renamed"></a>

### R-new-renamed — 2026-12-16: `RHYTHM` becomes `WEAVE`

* The rhythm applet, now in four voices ([D-new-weave](D-new-weave.md)), is renamed `WEAVE` and moves to the
  `TRIGGERS` column, after `CATALYST`; `AppId::Weave`, `apps/weave/`. A patch or a probe's file that names `RHYTHM`
  no longer finds it. The text above names it `WEAVE`; the revisions before this one keep `RHYTHM`.

<a id="r-new-trig-width"></a>

### R-new-trig-width — 2026-12-16: a trigger as wide as the clock's pulses

* A trigger stays high as long as the clock's last pulse did, as `CATALYST`'s, rather than 1 ms; it falls two ticks
  before its step ends ([D-new-weave](D-new-weave.md)).

<a id="r-new-no-loop"></a>

### R-new-no-loop — 2026-12-16: `LOOP` removed

* `LOOP` is gone, for now, and with it its choice among the ports' signals; `OUT4` carries `TRIG2` at start. `NOTES`
  takes the reset `WEAVE` reads; after an absorbed step it stays behind until that reset. The option and its reason,
  "`LOOP` with the pass's first trigger rather than with step 1", are dropped with it.

<a id="r-new-zero-step"></a>

### R-new-zero-step — 2026-12-16: an own duration of nothing

* The editor goes down to a duration of nothing, below a grid unit (below `FREE`'s 48th), so that a step can be
  absorbed by hand as the sharing absorbs it. A group whose steps are all given nothing is silent rather than shared
  alike. The patch state keeps a duration plus one, 0 still a share by weight.

<a id="r-new-rest-foot"></a>

### R-new-rest-foot — 2026-12-16: a rest at the bars' foot

* A rest's dotted line moves from half height to the bars' foot, where `CATALYST` marks its rests, so that the two
  applets read alike; the dotted line between groups stops above it.

<a id="r-new-edit-layer"></a>

### R-new-edit-layer — 2026-12-16: an edit over the draw

* The editor's click no longer writes its values into a step's ranks: it sets an edit kept apart, the draw under
  it ([D-new-weave](D-new-weave.md)), and once round its three states takes the edit off, the step back as drawn.

<a id="r-new-flow"></a>

### R-new-flow — 2026-12-16: `FLOW` in place of `SKEW`

* `SKEW` moved the durations along `VARIATION`'s own line; `FLOW` leans them and orders them, the long ones first
  or last ([D-new-weave](D-new-weave.md)). Its bars show where the steps would start.

<a id="r-new-grids"></a>

### R-new-grids — 2026-12-18: finer grids in place of `FREE`

* `FREE` was not free: a 48th of a period, a 1/768 note, its editor's detent two of them, and its title named them
  four times too long (`1/96`, `/192`). `1/128`, `1/128T`, `1/256` and `1/256T` take its place, each a note value
  ([D-new-weave](D-new-weave.md)); `Ticks` stays a 48th of a period, every grid a whole number of them.

<a id="r-new-beats"></a>

### R-new-beats — 2026-12-18: the grids named for a clock of beats

* The names supposed a clock of sixteenths, where every applet that shows a tempo counts the clock's pulses as
  beats (`120 BPM` a pulse each half second) and where a clock divider or a ×1 output gives one a beat: on such a
  clock `1/16` lasted a quarter note. The same twelve grids are now named for a clock of beats, a period a quarter
  note: `1/2`, `1/2T`, `1/4` (at start), `1/4T` down to `1/64`, `1/64T`, the finest a value a musician meets, where
  `1/256T` was not. The durations, the plans and the settings' indices do not change, only their names, but for
  `1/2T`, whose unit was a period and a half where a half-note triplet is 4/3 of one (`1/8T` before, as wrong on a
  clock of sixteenths): three in a group of four as before, six in eight where it gave five.

<a id="r-new-group-mark"></a>

### R-new-group-mark — 2026-12-18: the line between groups above the bars

* The dotted line between two groups ran down the one-pixel gap between two bars, lit every other row: on the bars'
  rows it filled the gap and joined the two bars into one, twice as wide, so that steps of equal durations looked
  uneven at each group's start, and even again at `GROUP 1`, where every gap was filled alike. It is now a solid
  line under the playhead's rows that stops above a plain bar's top: every bar stays apart; an accented bar, as tall
  as the line, still meets it.
