# D-068 — `CATALYST`: four trigger lanes derived from one pattern, with accents

| | |
|---|---|
| **Identifier** | D-068 |
| **Date** | 2026-12-16 (last revision, [R-new-gate](#r-new-gate)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `catalyst`: this entry and the step's plan, then the applet; [R1](#r1) with `PRODUCT` and the larger `MOTHER`; [R2](#r2) with the patterns' names; [R3](#r3) with the name in place of the label; [R4](#r4) with the names in full; [R5](#r5) with `MASK`; [R-new-gate](#r-new-gate) with the gates |
| **Relations** | the rhythm generator in the Multi Repetitor style that [D-058](D-058-notes-and-rhythm.md) left to a later lot; adds an applet to D-043's registry, in D-021's `TRIGGERS` column; at most four ports per instance (D-046), readable by other instances (D-048), found in a patch by the hash of their names (D-060); CV inputs through `oc_core::modulation` (D-036, D-045, D-056); fresh applets of D-057; one directory and guide per applet (D-063) |

## 1. Context

D-058 split `MELODY` into `NOTES` and `RHYTHM`, and named three styles of rhythm generator: meloDICER, Gamut
Repetitor, Multi Repetitor. `RHYTHM` took the meloDICER's (random steps, durations shared over a group). The Gamut
Repetitor's belongs to the pitches: one `NOTES` instance per lane. The Multi Repetitor's was left to a later lot:
several trigger lanes, accents, Euclidean patterns.

The request (2026-12-15): an applet in that style, named `CATALYST`, deterministic like its model, with all three of
its families of patterns.

What the model does (Noise Engineering, Multi Repetitor manual):

* one base pattern, `PRIME`, picked in one of three banks (`SET`): the Numeric Repetitor's, the Zularic
  Repetitor's, linear (generalised Euclidean) rhythms;
* four lanes derived from it, each by its `FACTOR`, the way `MODIFY` says: a rotation (Zularic), a binary
  multiplication of the pattern (Numeric), or another pattern of the bank for that lane alone;
* an accent per lane, from the coincidence of its hits with the next or the previous lane's (`ACCENT`), never on
  two hits in a row;
* eight outputs: four trigger lanes, four accents. No randomness.

Needs that appeared since, the same day: the Numeric Repetitor's masked products, and a `MOTHER` bank nearer the
Zularic Repetitor's thirty patterns ([R1](#r1)); a duration for the hits, for a bass or a melody, where the
articulation counts, rather than for drums ([R-new-gate](#r-new-gate)).

The module has four jacks, and an instance publishes at most four ports, one per lane of its generator (D-046).
A patch finds an instance's ports by the hash of their names (D-060): a port cannot change its name with a
setting.

## 2. Options considered

**Randomness:**

* none, as the model: the same settings give the same groove;
* a chance per lane to add or drop hits, drawn like `RHYTHM`'s.

**The banks:**

* the model's tables: shown only as pictures in its manual, and not ours to copy;
* **our own, by the same principles**: a bank generated from the Numeric Repetitor's published criteria; a bank of
  traditional patterns; Euclidean rhythms;
* the Euclidean bank alone first.

**Nine signals on four ports** (four lanes, four accents, the start of the loop):

* raise the limit: ports beyond the four lanes, readable by other instances only. A revision of D-046 and D-048
  for one applet; the jacks stay four;
* fixed ports `TRIG1`, `ACC1`, `TRIG2`, `ACC2`: two lanes of four reach the outside;
* the accent in the trigger's level: useful only to a module that reads it, and the outputs stop at 6 V;
* **four fixed ports, `OUT1` to `OUT4`, each carrying the signal a setting picks** among the lanes, the accents
  and the loop.

**The accent's form:**

* a gate, as the model's: a state that toggles on the hits, meaningless without its lane's trigger;
* **a trigger on the accented hits alone**: a sparser rhythm of its own, usable without its lane.

**The length of a pulse:**

* a fixed pulse, as `RHYTHM`'s `TRIG` (1 ms);
* a share of the measured period;
* **the clock's own high time**: high from the rising edge that reaches the step until the clock falls.

**A hit's duration** ([R-new-gate](#r-new-gate)), for a gate rather than a trigger:

* a new applet of segments on four tempo lines: the same lanes, drawn and played again;
* a share of the clock's period, as `RHYTHM`'s `GATE`: unrelated to the rhythm;
* **a share of the steps to the lane's next hit**, `GATE` percent of them, as a fourth kind of signal on the ports:
  the duration follows from the rhythm, staccato to legato.

**The step counter of lanes of different lengths** (the traditional patterns are 4 to 16 steps):

* every pattern stretched or cut to 16 steps;
* **each lane looping on its own pattern's length**, from one counter: lanes of different lengths drift apart and
  meet again (a polymeter).

**The lengths of `MOTHER`'s patterns** ([R1](#r1)):

* 8, 12 and 16 steps only, the lengths that divide a counter of 48: fewer traditional patterns qualify;
* **4 to 16 steps**, the odd meters included (aksak, ruchenitza), the counter wrapping at the least common multiple
  of 1 to 16.

**The Numeric Repetitor's masks** ([R1](#r1)), which keep part of the pattern before multiplying (`0x0F0F` and
`0xF003`):

* fixed in `MULT`, on lanes 3 and 4: `FACTOR 0` no longer gives `PRIME` there;
* a mask setting per lane: four more settings to browse;
* **a fourth mode**: the masks on lanes 3 and 4, `MULT` left whole; named `PRODUCT` after the Numeric Repetitor's
  outputs, or **`MASK`** after what sets it apart from `MULT` ([R5](#r5)).

## 3. Decision

Usage details (settings, ranges, controls, screen) are in the guide, `crates/oc-core/src/apps/catalyst/README.md`.
This field keeps the choices.

**An applet `CATALYST`**, `AppId::Catalyst`, in the `TRIGGERS` category after `RATCHET`, in
`oc_core::apps::catalyst`. Deterministic: no draw, nothing held by a freeze, no state of its own in a patch.

**Inputs**: `CLOCK` (`TR1`), `RESET` (`TR2`). A rising edge on `CLOCK` reaches the next step; on `RESET`, it arms:
the next clock plays step 1.

**Patterns**: a pattern is a set of hits on 4 to 16 steps. Three banks (`BANK`):

* `NUMERIC`: every 16-step pattern meeting the Numeric Repetitor's published criteria, one per rotation: a hit on
  step 1; between 4 and 7 hits; no two hits in a row and no gap over 6 steps, round the loop; in every rotation, the
  two halves within two hits of each other. Ordered by number of hits, then by the evenness of the gaps, then by
  value. A test regenerates the table from the criteria;
* `MOTHER`: thirty traditional patterns: four Western ones, the six 16-step timelines of the clave family, two
  12-step bell patterns, three 8-step Afro-Cuban cells, and fifteen Euclidean rhythms of world music of 4 to 16
  steps, each in the rotation it is played in, from Toussaint (2005) ([R1](#r1)); the list is in the guide;
* `EUCLID`: every Euclidean rhythm `E(k, n)` with `0 < k < n`, `n` being 16, 12 or 8, its first step a hit.

`PRIME` picks the base pattern in the bank, its range narrowed to the bank's size; its input's sweep spans the
bank's patterns.

**Lanes**: four, each derived from `PRIME` by its own `FACTOR` (0 to 15) as `MODIFY` says:

* `SHIFT`: the pattern delayed by `FACTOR` steps, round its loop;
* `MULT`: the pattern, read as a binary number with step 1 as its lowest bit, multiplied by `FACTOR + 1`, kept to
  its length: a power of two delays it, an odd factor keeps step 1;
* `MASK` ([R1](#r1), [R5](#r5)): the Numeric Repetitor's products: the pattern kept whole on lanes 1 and 2, masked
  by `0x0F0F` on lane 3 and `0xF003` on lane 4, then multiplied by `FACTOR + 1` as in `MULT`. The bit order is
  inferred from its manual (odd multipliers keep the downbeat: step 1 is the lowest bit); its own masks are not
  published per step;
* `SWAP`: the pattern `FACTOR` places further in the bank, round it.

The modes go from the nearest to `PRIME` to the furthest ([R5](#r5)). `FACTOR 0` gives `PRIME` itself in every
mode but on `MASK`'s lanes 3 and 4. Each lane loops on its own
pattern's length, all from one step counter, which wraps at 720 720 steps, the least common multiple of 1 to 16
([R1](#r1)): no lane skips a step.

**Accents** (`ACCENT`: `OFF`, `NEXT`, `PREV`): a hit of a lane is accented when the next (or previous) lane, round
the four, hits on the same clock, unless its own last hit was accented.

**Ports**: four, `OUT1` to `OUT4`, each a `PortSignal::Cv` carrying what its setting picks: a lane (`TRIG1` to
`TRIG4`, at start in that order), its accented hits (`ACC1` to `ACC4`), its hits as gates (`GATE1` to `GATE4`,
[R-new-gate](#r-new-gate)) or `LOOP`, a pulse on step 1 of `PRIME`'s loop. Every signal but a gate is high from the clock's rising
edge that reaches the step until the clock falls, 5 V. A gate opens on its lane's hit for `GATE` percent of the
steps to the lane's next hit, at the clock's measured period, and falls at least a tick before that hit; while the
period is unknown, it lasts as the clock is high.

**Settings**: `BANK`, `PRIME`, `MODIFY`, `ACCENT`; `FACTOR 1` to `FACTOR 4`; `OUT1` to `OUT4`; `GATE`; four pages.
`PRIME`, the four `FACTOR`s and `GATE` take an input.

**The screen**: the four lanes at the bottom, a cell per step, the accents as last played, the gates as lines on
the lanes a port carries as gates ([R-new-gate](#r-new-gate)); on `PRIME`'s row, the
pattern's name in place of the label `PRIME` when it has one ([R2](#r2), [R3](#r3)): every pattern of `MOTHER`;
in `NUMERIC`, the rotations of `MOTHER`'s patterns; in `EUCLID`, the `E(k, n)` Toussaint names and four on the
floor; written in full, each fitting left of the value (`FOUR ON FLOOR`, `NGBAKA-MAIBO`) ([R4](#r4)).

## 4. Why

* **Deterministic rather than random.** `RHYTHM` already draws; the two complement each other. A groove that the
  same settings always give back can be rebuilt and followed by CV.
* **Banks of our own by the model's principles rather than its tables.** Its tables are not published as text and
  are not ours; its criteria are, and the traditional patterns and Euclidean rhythms belong to everyone.
* **All three banks at once rather than the Euclidean first.** The lanes, accents and ports are the same work for
  any bank; the tables are the small part.
* **Four ports picked by settings rather than a raised limit.** Four jacks carry four signals whatever the number
  of ports; a raised limit would serve the internal routing alone, for this one applet (`CONTOUR`'s fifth signal,
  D-066, wants a jack). Port names stay fixed, so patches keep them.
* **Rather than fixed `TRIG` / `ACC` ports.** Half the lanes would never reach a jack.
* **An accent as a trigger of the accented hits rather than a gate.** A gate means nothing without its lane's
  trigger; a trigger of the accented hits is a rhythm of its own, so any choice of the four ports makes sense.
* **The clock's high time rather than a fixed pulse or a share of the period.** No tempo to measure before the
  first step, the model's behaviour, and every pulse ends before the next edge, so another instance reading the
  port sees each one.
* **A lane per pattern length rather than every pattern on 16 steps.** A 12-step bell pattern stretched to 16 is
  no longer itself; lanes of different lengths in `SWAP` give polymeters for free.
* **Lengths of 4 to 16 rather than those dividing 48** ([R1](#r1)). The best-documented traditional rhythms
  include odd meters; a counter wrapping at the least common multiple of every length costs nothing.
* **A fourth mode rather than masks in `MULT` or a setting per lane** ([R1](#r1)). `MULT` keeps `FACTOR 0` as
  `PRIME` on every lane; a mode is one more value of a setting already there, not four more rows.
* **A gate as a share of the steps to the next hit rather than a new applet or a share of the period**
  ([R-new-gate](#r-new-gate)). The lanes, their screen and their ports are already there; a share of the period would ignore the
  rhythm, where the interval to the next hit is what a player hears as a note's length.
* **`MASK` rather than `PRODUCT`** ([R5](#r5)). `MULT` and `PRODUCT` both name a multiplication; what sets the mode
  apart is its masks.
* **The coincidence rule for the accent rather than the model's exact one.** Its manual leaves it ambiguous
  ("the modified or the unmodified beat"); the coincidence with the neighbour, never twice in a row, is what it
  describes and can be read on the screen.

## 5. What would change our mind

* Lanes too alike in use, or `FACTOR`'s sixteen values too few: a wider range, or a mask chosen per lane.
* A need for the accent as a level for a module that reads it: a fifth kind of signal on the ports, its level.
* The clock's high time too short for a module downstream (a trigger clock of 1 ms): a minimum width, set per
  applet.
* A wish for chance after use: a lot of its own, `RHYTHM`'s generator reused.
* `NUMERIC`'s 72 patterns too many to browse: a curated subset.

## Revisions

<a id="r0"></a>
### R0 (2026-12-15)

Initial decision, before the implementation of `CATALYST`: deterministic, three banks of our own, four fixed ports
each picking a lane, an accent or `LOOP`, the accent as a trigger of the accented hits.

<a id="r1"></a>
### R1 (2026-12-15)

After the review of lots 26a to 26d, at the user's request: a fourth `MODIFY` mode, `PRODUCT`, applies the
Numeric Repetitor's masks to lanes 3 and 4 before multiplying; `MOTHER` grows from fifteen to thirty patterns with
fifteen Euclidean rhythms of world music from Toussaint's list, of 4 to 16 steps, so the step counter wraps at
720 720 rather than 48. The outputs' choices were renamed `TRIG` and `ACC` before, with no change of decision.

<a id="r2"></a>
### R2 (2026-12-15)

At the user's request: the pattern's name, when it has one, between `PRIME` and its number, in short forms that a
test fits there; `NUMERIC` names its rotations of `MOTHER`'s patterns, `EUCLID` the rhythms Toussaint names.

<a id="r3"></a>
### R3 (2026-12-16)

Lot 26h, at the user's request: the pattern's name replaces the label `PRIME` rather than sitting between it and
the number; a pattern without a name keeps the label. The row's place on the page, and its number or its input,
still say it is `PRIME`.

<a id="r4"></a>
### R4 (2026-12-16)

Lot 26j, at the user's request: with the name in place of the label, the names are written in full where they fit
(`FOUR ON FLOOR`, `SON CLAVE`, `KHAFIF-E-RAMAL`); `MOTHER`'s last pattern, E(9,16), is played from its penultimate
hit, the Ngbaka-Maibo bell of the Central African Republic in Toussaint's paper, rather than as printed, which the
paper names only as a necklace.

<a id="r5"></a>
### R5 (2026-12-16)

Lot 26k, at the user's request: `PRODUCT` renamed `MASK`, `MODIFY`'s modes ordered `SHIFT`, `MULT`, `MASK`, `SWAP`,
from the nearest to `PRIME` to the furthest.

<a id="r-new-gate"></a>
### R-new-gate (2026-12-16)

Lot 26l, at the user's request: `GATE1` to `GATE4` added to the ports' choices, a lane's hits held for `GATE`
percent of the steps to its next hit, with a `GATE` setting on a fourth page, drawn on the lanes a port carries as
gates. The idea came from a separate discussion: an applet of gate segments on four tempo lines, found to be
`CATALYST` with a duration.
