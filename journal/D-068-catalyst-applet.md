# D-068 — `CATALYST`: four trigger lanes derived from one pattern, with accents

| | |
|---|---|
| **Identifier** | D-068 |
| **Date** | 2026-12-20 (last revision, [R-new-lane-by-lane](#r-new-lane-by-lane)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `catalyst`: this entry and the step's plan, then the applet; [R1](#r1) with `PRODUCT` and the larger `MOTHER`; [R2](#r2) with the patterns' names; [R3](#r3) with the name in place of the label; [R4](#r4) with the names in full; [R5](#r5) with `MASK`; [R-new-nine-ports](#r-new-nine-ports), [R-new-lane-by-lane](#r-new-lane-by-lane): branch `shared-sources`, step 28 |
| **Relations** | the rhythm generator in the Multi Repetitor style that [D-058](D-058-notes-and-rhythm.md) left to a later lot; adds an applet to D-043's registry, in D-021's `TRIGGERS` column; a port per signal, nine, within the twelve an instance may have (D-046), readable by other instances (D-048), found in a patch by the hash of their names (D-060); CV inputs through `oc_core::modulation` (D-036, D-045, D-056); fresh applets of D-057; one directory and guide per applet (D-063) |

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
Zularic Repetitor's thirty patterns ([R1](#r1)).

The module has four jacks, and an instance published at most four ports, one per lane of its generator, then twelve
(D-046, [R-new-more-ports](D-046-simultaneous-applets-and-routing.md#r-new-more-ports)). A patch finds an instance's ports by the hash of their names (D-060): a port cannot change its name with a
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

**Nine signals for four jacks** (four lanes, four accents, the start of the loop):

* **raise the limit: a port per signal, under its own name**, the jacks staying four
  ([R-new-nine-ports](#r-new-nine-ports)). A revision of D-046 and D-048;
* fixed ports `TRIG1`, `ACC1`, `TRIG2`, `ACC2`: two lanes of four reach the outside;
* the accent in the trigger's level: useful only to a module that reads it, and the outputs stop at 6 V;
* four fixed ports, `OUT1` to `OUT4`, each carrying the signal a setting picks among the lanes, the accents
  and the loop, the first choice.

**The accent's form:**

* a gate, as the model's: a state that toggles on the hits, meaningless without its lane's trigger;
* **a trigger on the accented hits alone**: a sparser rhythm of its own, usable without its lane.

**The length of a pulse:**

* a fixed pulse, as `RHYTHM`'s `TRIG` (1 ms);
* a share of the measured period;
* **the clock's own high time**: high from the rising edge that reaches the step until the clock falls.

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
`oc_core::apps::catalyst`. Deterministic: no draw, no state of its own in a patch.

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

**Ports**: nine ([R-new-nine-ports](#r-new-nine-ports)), each a `PortSignal::Cv`, lane by lane
([R-new-lane-by-lane](#r-new-lane-by-lane)): `TRG1`, the hits, then `ACC1`, the accented ones, and so on to `ACC4`; then
`LOOP`, a pulse on step 1 of `PRIME`'s loop. Lane 1 alone starts on the jacks, `TRG1` on A and `ACC1` on B. Every signal is high from
the clock's rising edge that reaches the step until the clock falls, 5 V.

**Settings**: `BANK`, `PRIME`, `MODIFY`, `ACCENT`; `FACTOR 1` to `FACTOR 4`; two pages of four.
`PRIME` and the four `FACTOR`s take an input.

**The screen**: the four lanes at the bottom, a cell per step, the accents as last played; on `PRIME`'s row, the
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
* **A port per signal rather than four picked by settings** ([R-new-nine-ports](#r-new-nine-ports)). A name that says what
  it carries, wherever a port is named: `1:OUT3` said nothing without `CATALYST`'s third page. Every signal is there to
  be read at once, the jacks full or not. `WEAVE` had the same need, and more signals (D-073): the raised limit no longer
  serves one applet alone.
* **Rather than fixed `TRIG` / `ACC` ports.** Half the lanes would never reach a jack.
* **Listed lane by lane rather than by signal** ([R-new-lane-by-lane](#r-new-lane-by-lane)). What belongs to a lane is
  found together, as in `WEAVE`.
* **One lane on the jacks at start rather than four.** Enough to hear it, and two jacks are left for the applet that
  plays it.
* **An accent as a trigger of the accented hits rather than a gate.** A gate means nothing without its lane's
  trigger; a trigger of the accented hits is a rhythm of its own, so any port makes sense alone on a jack.
* **The clock's high time rather than a fixed pulse or a share of the period.** No tempo to measure before the
  first step, the model's behaviour, and every pulse ends before the next edge, so another instance reading the
  port sees each one.
* **A lane per pattern length rather than every pattern on 16 steps.** A 12-step bell pattern stretched to 16 is
  no longer itself; lanes of different lengths in `SWAP` give polymeters for free.
* **Lengths of 4 to 16 rather than those dividing 48** ([R1](#r1)). The best-documented traditional rhythms
  include odd meters; a counter wrapping at the least common multiple of every length costs nothing.
* **A fourth mode rather than masks in `MULT` or a setting per lane** ([R1](#r1)). `MULT` keeps `FACTOR 0` as
  `PRIME` on every lane; a mode is one more value of a setting already there, not four more rows.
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

<a id="r-new-nine-ports"></a>
### R-new-nine-ports (2026-12-20)

At the user's request: each signal has a port of its own, in place of `OUT1` to `OUT4` and the settings that picked what
they carried.

* Lost: the same signal on two jacks; and another signal on a jack takes two lines of the routing page, the port that
  has it to `OFF`, then the one wanted.
* `LANES` triggers first, so that the four lanes start on A to D as before.
* No alias: a patch of this branch that names `OUT1` to `OUT4` leaves the ports at `OFF` and loads `IN PART`; what read
  one of them by its rank reads the lane of that rank, whatever the port had picked. No release held `CATALYST`.
* A file saved by `master`'s probe before this branch finds an output by its name: `OUT1` to `OUT4` in its outputs, its
  parameters and the links of the other applets are passed over and listed, and a reader keeps its source of before. To
  bring one over, write the name of the signal each carried, `TRG1` to `TRG4`, `ACC1` to `ACC4` or `LOOP`, in their place.

<a id="r-new-lane-by-lane"></a>
### R-new-lane-by-lane (2026-12-20)

At the user's request: the ports go lane by lane, `TRG1`, `ACC1`, `TRG2`, `ACC2` and so on, `LOOP` last, as `WEAVE`'s go
voice by voice, rather than the four lanes then the four accents.

* Lane 1 alone starts on the jacks, `TRG1` on A and `ACC1` on B, rather than the four lanes on A to D: one is enough to
  start, and C and D are left to another applet (D-046,
  [R-new-unrouted-start](D-046-simultaneous-applets-and-routing.md#r-new-unrouted-start)).
* A patch keeps another applet's reading of a port by its rank: one saved on this branch before reads the port that has
  that rank now, `ACC1` for `TRG2`. Its own routes, and a file, go by name and are unchanged.
