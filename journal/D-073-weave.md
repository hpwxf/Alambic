# D-073 — `WEAVE`: the rhythm applet in four voices, the others derived from the first

| | |
|---|---|
| **Identifier** | D-073 |
| **Date** | 2026-12-20 (last revision, [R-new-twelve-ports](#r-new-twelve-ports)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `rhythm-trig`: this entry with the four ports' picks, then the derived voices, the screen, the name `WEAVE` and its column; [R17](#r17): branch `weave-flow-cv`; [R-new-twelve-ports](#r-new-twelve-ports): branch `shared-sources`, step 28 |
| **Relations** | reworks `RHYTHM` ([D-058](D-058-notes-and-rhythm.md), its revisions on this line included); takes `CATALYST`'s `MODIFY` / `FACTOR` ([D-068](D-068-catalyst-applet.md)); a port per signal, twelve, the most an instance may have (D-046), readable by other instances (D-048), found in a patch by name (D-050, D-060) |

## 1. Context

`RHYTHM` (D-058) plays one voice: random steps whose durations share a group of clock periods, a trigger, a gate,
an accent and the loop's start on its four ports. `CATALYST` (D-068) plays four lanes derived from one pattern, but
every step on the clock.

The request (2026-12-16): `RHYTHM` in several voices, as `CATALYST`, renamed `WEAVE` and moved to `TRIGGERS` once
done. The first voice stays drawn at random, may change at random, and keeps its editor. The others are derived
from it, reproducibly: each reads the series of values of a group in its own way, so that its steps differ from the
first voice's. Within a group the voices are free, their gates starting at other times than the first voice's; every
group, they realign on the clock. Editing several voices by hand is not wanted.

## 2. Options considered

**Where the other voices come from:**

* drawn at random each, with ranks of their own: as many more ranks per step, past the 256 bytes an applet keeps
  in a patch (`STATE_MAX`);
* edited by hand each: an editor per voice;
* **derived from the first voice's group**, by a rule and a factor, as `CATALYST`'s lanes from `PRIME`.

**What a derived voice changes:**

* only which steps play, on the first voice's timeline: every gate starts with one of the first voice's;
* **its durations too**, within the group: its steps start at other times.

**How the rule is set:**

* a rule and an amount per voice;
* **one rule for all (`MODIFY`) and a factor per voice (`FACTOR 2` to `FACTOR 4`)**, as `CATALYST`.

**The rules:**

* a rotation of the weights alone, which keeps a set of durations;
* an even division of the group, which ignores the first voice;
* **`SHIFT`, `MERGE`, `INVERT`, `CONTRAST`, `FILL`**: moving, joining, reversing or flattening the first voice's
  steps, or playing in its rests.

**The ports:**

* `TRIG`, `GATE`, `ACCENT`, `LOOP` of the first voice, the others unheard but by another applet;
* four ports picking what they carry, as `CATALYST`'s `OUT1` to `OUT4` did, the first choice;
* **a port per signal of each voice**, twelve ([R-new-twelve-ports](#r-new-twelve-ports)), voice by voice; or nine, the
  triggers of voices 2 to 4 left out, their gates rising with them.

**How long a trigger stays high:**

* a pulse of 1 ms, as `RHYTHM`'s;
* `GATE` percent of the step, a gate per note;
* **as long as the clock's last pulse**, as `CATALYST`'s, falling before the next step.

**Patches saved before the name `WEAVE`:**

* `RHYTHM` kept as a former name, which finds `WEAVE`;
* **none kept**: such a patch does not find the applet.

## 3. Decision

Usage details (settings, ranges, controls, screen) are in the guide, `crates/oc-core/src/apps/weave/README.md`.
This field keeps the choices.

**Four voices.** The first is the one D-058 sets: drawn, redrawn by `CHANGE`, edited by hand, its ties
and its own durations. Voices 2 to 4 are derived from it, group by group, and edited through it only.

**A derived voice**, at the clock edge that starts a group of `N` steps, reads the first voice's group: each step's
ranks (play, accent, weight, own duration) and its length in units. `MODIFY` picks one rule for the three, `FACTOR 2`
to `FACTOR 4` (0 to 15) each voice's factor. The voice gets `N` slots whose lengths sum to the group's units, a slot
of 0 absorbed:

* `SHIFT`: slot `i` takes step `i − f` of the group, round it: its length and its ranks;
* `MERGE`: the first voice's lengths, each step `i` past the first joined to the slot before it when bit
  `(i − 1) mod 4` of `f` is set: fewer, longer notes;
* `INVERT`: the weights moved towards their reverse, `w + (254 − 2w)·f/15`, then shared as the first voice's: the
  long steps become short;
* `CONTRAST`: the weights shared with a variation of `f·100/15 %` of their own: from even (`f` 0) to the widest;
* `FILL`: the first voice's lengths; a slot plays where the first voice rests, a step silenced in the editor too
  ([R3](#r3)), when its own fill rank (below) is under `256·(16 − f)/16`: every rest at 0, a sixteenth of them at 15
  ([R1](#r1)).

**The editor's work, an edit over the draw** ([R3](#r3)): the click sets a step's edit, `NORMAL`, `ACCENT`,
`SILENCE` or none, two bits a step (`Edits`, 8 bytes, kept in the patch beside the ranks); the drawn ranks stay
under it, and taking the edit off gives the step back as drawn. The first voice plays the edit over the draw.
`UNEDIT`, an action beside `REROLL`, gives every step back as drawn at once, its edit and its own duration taken
off, the draw kept ([R15](#r15)). A step edited, its play or its duration, shows a dot at the top of its column, in
inverse video ([R16](#r16)).

**A voice's own reading of the ranks** ([R1](#r1), [R3](#r3)): each derived voice `v` reads the first voice's drawn
play and accent ranks through maps of its own on the drawn ranks 0 to 254, `r ↦ (r·m + c) mod 255`: for the plays
`(m, c)` (97, 37), (151, 113), (211, 181), for the accents (61, 17), (179, 71), (233, 139), each `m` prime to 255.
Each voice plays the same share of the steps as the first at any `DENSITY`, raising it only adds steps, but its
rests and its accents fall elsewhere; two voices that fill take other rests. **The edit sways that reading** without
deciding it, by a quarter of the ranks (`PERTURBATION`, 64), never past the highest drawn rank: `NORMAL` and `ACCENT`
the play rank down and the fill rank up, `SILENCE` the play rank up and the fill rank down; `ACCENT` the accent rank
down, `NORMAL` up.

`FACTOR 0` gives the first voice's durations in `SHIFT`, `MERGE` and `INVERT`. Own durations given in the editor
stay own durations in `INVERT` and `CONTRAST`, and move with their steps in `SHIFT` and `MERGE`. A slot plays and is
accented by its own reading of its step's ranks against `DENSITY` and `ACCENTS`, read as it starts. A derived voice never ties:
each slot that plays opens its gate for `GATE` percent of its own duration. A
change of `MODIFY`, of a factor or of the first voice's group takes effect at the next group.

**What a derived voice keeps** between two clocks ([R8](#r8)): where its next slot starts, in the group's units, and
how many it has started; its slots' lengths and sources are rebuilt from the first voice's group as each slot is due,
once a tick at most. The group's drawn weights and the settings read as it began (`MODIFY`, the factors, the
durations' shape) are kept once for the three, since a step reached is redrawn under the group; the steps' own
durations are read as they are, an edit under the group heard from a voice's next slot. Every applet instance being
as large as the largest (D-038), three plans kept would make `WEAVE` the largest by about 100 bytes.

**The probe**: `WEAVE`'s description, its four ports picking among twelve signals, was the largest, about 1.5 KiB
(`CONTOUR`'s is now, under 1.4 KiB);
the room kept for a reply (`REPLY_ROOM`, D-029) grows to 1.75 KiB, and the outgoing queue to 5 KiB, so that the
stream still fills more than half of it.

**At start** `MODIFY` is `SHIFT` and the factors 1, 2, 3: each voice a step later than the one before, within the
group.

**The ports** ([R-new-twelve-ports](#r-new-twelve-ports)): each voice's trigger, gate and accent, voice by voice, `TRG1`,
`GAT1`, `ACC1`, `TRG2`, and so on to `ACC4`; no loop's start (D-058, [R10](D-058-notes-and-rhythm.md#r10)). The first
four take the free jacks, the first three on the lanes `RHYTHM`'s ports had. Another instance reads a port by its rank,
a patch finds it by name. A trigger stays high as long as
the clock's last pulse did, 1 ms until it has fallen once, and falls two ticks before its step ends, a tick at least;
the next trigger, should it come while one is high, starts a tick low.

**`FLOW`** ([R7](#r7)), in place of `SKEW`, −100 to +100 %: one amount that leans the group's durations and orders
them. At 0, `VARIATION` alone, in the order drawn. Above 0, each share is drawn towards the mirror of `VARIATION`'s
contrast, `c(1) + c(−1) − c(−o)` for a weight at `o` from the middle, so that most steps weigh nearly the heaviest
and a few light ones fall away: mostly long, a few short among them. Below 0, the weights are bent towards the
light end, `x^(2^f)` before the contrast: mostly short, a few long. Either way, each step shared by weight moves
from its place in the draw towards its place in the order, the long ones first above 0, last below, by the share
`|f|`; a step with a duration of its own keeps its place. Its marks show where the steps would start, time running
to the right. It takes an input ([R17](#r17)), 20 % a volt both ways, read at the clock that
starts a group as `VARIATION`'s.

**The screen's layout** ([R9](#r9)): where each voice's steps start, in columns, is computed from the plans of the
whole loop, each group planned once, and kept from frame to frame in the applet (a `Cell`, drawing taking `&self`)
with what it was computed from folded into 32 bits: the loop's length, each step's weight and own duration, the
groups, the durations' shape, `MODIFY` and the factors. A frame whose inputs fold alike draws from it without
planning; one in four thousand million changes would fold alike and leave the previous layout until the next.

**The screen**: the first voice's steps as before, over the three other voices' steps, each in a row of its own,
laid out by its own durations: four pixels a row, a step three pixels high when accented, one when plain
([R2](#r2), [R6](#r6)).

**The name**: `WEAVE` (`AppId::Weave`, `apps/weave/`), in `TRIGGERS` after `CATALYST`, last of `AppId::ALL`, so that
the probe numbers the applets after it one less, the protocol's version raised to 17 for it, so that a probe and a
module of different numberings refuse each other at their hello. No former name is kept: a patch or a probe's file
saved before, which names the applet `RHYTHM`, does not find it.

## 4. Why

* **Derived voices rather than drawn or edited ones.** Derived, they follow every draw and every edit of the first
  voice, reproducibly, with no rank more to keep: drawn, they would not fit a patch; edited, they would need an
  editor per voice, which the request rules out.
* **Durations of their own rather than the first voice's timeline.** On a shared timeline every gate starts with one
  of the first voice's: the voices differ in which steps play, never in when. The request asks for steps that start
  within another voice's gate. Realigning every group keeps the voices on the clock.
* **`MODIFY` and a factor per voice rather than a rule per voice.** As `CATALYST`: one rule reads the whole groove,
  the factors are numbers a CV can sweep, and the same settings always give the same voices.
* **Five rules rather than a rotation or an even division alone.** A rotation keeps a set of durations, and leaves
  even steps even; an even division ignores the first voice and its edits. The five each answer a use: `SHIFT` a
  canon of durations, `MERGE` a slower voice, `INVERT` the long against the short, `CONTRAST` a steadier or a wilder
  voice, `FILL` an answer in the rests.
* **Each voice its own reading of the ranks rather than the first voice's ranks** ([R1](#r1)). Read as they are,
  the ranks made every voice rest where the first does (`INVERT`, `CONTRAST`, `MERGE`), or a step or three off
  within the same group (`SHIFT`): heard on the module, the voices thinned together. A map per voice, rather than
  ranks drawn per voice, keeps the patch's state.
* **An edit kept over the draw rather than written into it** ([R3](#r3)). Written into the ranks, an edit silenced
  a step in every voice, and taking it off could not give the draw back. Kept apart, in two bits a step, it leaves
  the draw for the other voices to read and comes off whole.
* **An edit that sways the other voices rather than decides for them or leaves them be** ([R3](#r3)). Deciding
  silenced every voice at once; leaving them be cut the editor off from three voices of four. A sway is heard as
  the edit moving the groove, a manual push on the signal the voices read.
* **`FILL` from every rest down rather than up to every rest** ([R1](#r1)). The factors at start, 1 to 3, took an
  eighth to a quarter of the rests, nested, so the filling voices were heard nearly empty.
* **No tie in a derived voice rather than the first voice's ties.** A tie joins two steps that play in turn; a
  derived voice's slots do not follow the first voice's, so a tie would join notes the first voice never joined.
* **A trigger as wide as the clock's pulses rather than 1 ms or a gate per note.** As `CATALYST`: the clock's duty
  sets the width, so the two applets drive the same modules alike, and a level-reading input gets a usable pulse. A
  gate per note would repeat `GATE` but for the ties. Two ticks before the step's end keep a tick low before the next
  step, which may start a tick after its time.
* **A port per signal rather than four picking theirs** ([R-new-twelve-ports](#r-new-twelve-ports)). Its name says what it
  carries wherever it is read, every voice is there to be read at once, and a page of settings goes. The order by voice
  keeps at start what the four ports picked, on the same jacks.
* **Twelve rather than nine.** A step tied to the one before gives a trigger and no edge of the gate: the first voice needs
  both. The others never tie, so their triggers repeat their gates' edges, but with the clock's width; they were there,
  they are kept, for 48 bytes.

* **No former name rather than `RHYTHM` kept as an alias.** The request (2026-12-16) wants no backward compatibility:
  an alias would stay in the code for patches that are only trials so far. A patch saved before loses its rhythm
  applet, its steps and its links.
* **`WEAVE` last of `AppId::ALL` rather than in place.** The menu lists a column in that order; `WEAVE` after
  `CATALYST` takes the last place. Patches name applets, not numbers, so only the probe's numbering moves.

## 5. What would change our mind

* Derived voices still too close to the first one in use: ranks drawn per voice, or a factor past 15.
* A canon of plays missed in `SHIFT`: `SHIFT` reading its source step's ranks as they are.
* A need to edit a derived voice by hand: an editor for its factor's result, kept as an own state.
* `MERGE`'s bits too hard to read on a group longer than four steps: a mask by the group's length.
* A derived voice that needs its ties: ties where two of its slots that play follow each other on the first voice's.
* The derived voices' plans too costly at a fast clock, four plans per group: measure the tick on the module.
* A module that reads a trigger's level and wants it short whatever the clock: a width setting, or 1 ms back.
* A loop's start missed, to realign an app clocked by `TRG1` after an absorbed step: `LOOP` back among the ports, one past the twelve.
* Patches saved under `RHYTHM` worth keeping: `RHYTHM` as a former name, found by the module's patches and the probe.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-16: initial decision

* Four voices, the first `RHYTHM`'s, the others derived by `MODIFY` (`SHIFT`, `MERGE`, `INVERT`, `CONTRAST`,
  `FILL`) and a factor each; their own durations within the group, realigned every group.
* Four ports picking their signal; the screen's rows; the name `WEAVE` in `TRIGGERS`.

<a id="r1"></a>

### R1 — 2026-12-16: each voice reads the ranks its own way, `FILL` from every rest down

* Heard on the module, the derived voices rested where the first did, and `FILL` at the factors at start was
  nearly empty. Each derived voice now reads a step's play and accent ranks through an affine map of its own on the
  drawn ranks, those the editor sets kept; `SHIFT` is a canon of durations no longer of plays.
* `FILL` takes every rest at factor 0 and a sixteenth of them at 15, by its own play rank, never a step silenced
  in the editor.

<a id="r2"></a>

### R2 — 2026-12-16: the derived voices' rows a pixel higher

* Each row four pixels, a step three high when accented, two when plain, rather than three, two and one: the
  accents read apart better; the first voice's bars give up three pixels.

<a id="r3"></a>

### R3 — 2026-12-16: an edit over the draw, swaying the other voices

* Heard on the module, a step silenced in the editor was silenced in every voice, and cycling back did not give
  the draw back: the editor wrote its values over the drawn ranks. An edit is now kept apart, two bits a step, the
  drawn ranks under it; the click goes round `NORMAL`, `ACCENT`, `SILENCE` from what the step plays, then takes
  the edit off once back at the state it was drawn in. The derived voices read the drawn ranks, swayed by the edit
  by a quarter of the ranks; `FILL` plays in a step silenced for the first voice, likelier there.

<a id="r4"></a>

### R4 — 2026-12-16: the settings' pages by group

* The pages follow the settings' groups rather than the order they came in: `LENGTH`, `GROUP`, `GRID`, `DENSITY`
  (the loop's frame and how much of it plays); `SKEW`, `VARIATION`, `LEGATO`, `ACCENTS` (how it plays); `MODIFY`,
  `FACTOR 2` to `FACTOR 4`; `GATE`, `CHANGE`, `REROLL`; the ports' picks last, changed least often. The fourth page
  has three rows, so that each group keeps a page of its own. Merging settings to save rows was weighed and left:
  the three factors move the voices one at a time, `SKEW` and `VARIATION` part spread from slant, `GATE` and
  `LEGATO` give short gates with a few ties.

<a id="r5"></a>

### R5 — 2026-12-16: the frame blinks when an edit comes off

* Once round its three states, the click that takes a step's edit off left nothing to see: the step plays as drawn,
  which may be what the last edit played. The editor's frame blinks off and on three times over 600 ms, so that the
  hand knows the draw is back.

<a id="r6"></a>

### R6 — 2026-12-16: a plain derived step one pixel high

* In a derived voice's row, a plain step is one pixel high rather than two, an accented one still three: the accents
  stand out of the line the steps draw.

<a id="r7"></a>

### R7 — 2026-12-16: `FLOW` in place of `SKEW`

* Measured, `SKEW` moved the durations along the same line as `VARIATION`: towards − as a lower variation, towards +
  as a higher one, the "mostly long, a few bursts" it promised never coming, `VARIATION`'s exponential contrast
  already leaning the other way and the group's fixed sum bringing it back. `FLOW` takes its row: above 0 the
  mirrored contrast, mostly long steps with a few short, the long ones first; below 0 mostly short with a few long,
  the long ones last; 0 changes nothing. A group of four drawn `170, 10, 250, 90` at `VARIATION 100 %` on `1/64`
  lasts `2 0 13 1` at 0, `5 5 5 1` at +100, `0 0 1 15` at −100.
* Ordering the durations rather than only leaning them: a group that holds back then hurries, or rolls into a long
  note, is a gesture `VARIATION` cannot give. The bend below 0 is an octave at most, not two, so that fewer steps
  are absorbed.

<a id="r8"></a>

### R8 — 2026-12-16: the derived voices rebuilt as their slots start

* Each derived voice kept its group's plan, 68 bytes; three made `WEAVE`'s state 712 bytes, every instance as large.
  A voice now keeps where its next slot starts, and its plan is rebuilt from the group as it began when a slot is
  due: 544 bytes, `ENTROPIC`'s 608 the largest again.
* Measured on the host, a group of 32 steps on `FREE`, `FLOW 60 %`, `CONTRAST`: the 320 ticks of a group from 60 to
  343 µs, about 3 µs a rebuild; its slowest tick unchanged, about 14 µs. On the module, the same setting on a clock of
  5 Hz for 90 s: `update` 16.5 µs on average before, 17.2 after, at most about 500 µs either way, on the tick a group
  starts (its plan and the three derived ones, about 120 µs each with `FLOW`); a frame's `render` 775 µs either way,
  and a tick past the millisecond once in 90 s in both, where a group start meets a frame. Kept the group's weights rather than the
  pattern's, which a step reached redraws; its own durations live, an edit under a group rarer than its cost.

<a id="r9"></a>

### R9 — 2026-12-17: the screen's layout kept from frame to frame

* Measured on the module, a loop of 32 steps in one group, `FLOW 60 %`, `CONTRAST`: a frame took 776 µs, of which
  about 600 to plan the loop five times over (once for the first voice's columns, then each group again with its
  three derived voices); a group's start, four plans in one tick, about 500 µs; on a tick where both fell, past the
  millisecond. Each frame now plans nothing while the plans' inputs stay, and plans each group once when they change.
* Kept in a `Cell` rather than computed in `update`: a layout computed on every change would plan on every tick an
  input moves a setting, frame or not. Folded rather than its inputs kept: the weights and the steps' own durations
  alone would take 96 bytes more. The layout itself takes 168 bytes; `WEAVE`'s state is 712 bytes again, the largest.
* Measured on the module after it and the insertion sort of `FLOW`'s order, the same setting on a clock of 5 Hz for
  90 s: a frame 128 µs, the steps unchanged, at most 522 µs when `CHANGE 100 %` has redrawn a step since the last;
  a group's start at most 345 to 364 µs; the slowest tick 483 µs, 862 µs with `CHANGE 100 %`; none past the
  millisecond, where one in 90 s was before.

<a id="r10"></a>

### R10 — 2026-12-18: finer grids in place of `FREE`

* `FREE` planned in 48ths of a period, a 1/768 note at a clock of sixteenths, and its editor moved by two of them, a
  grid apart from the others: a detent and a shortest duration of their own, a title that named them as 1/96 and
  1/192 notes, four times too long. `GRID` now ends `1/128`, `1/128T`, `1/256`, `1/256T` (8, 12, 16 and 24 units a
  period), each a note value whose unit is the editor's detent and its shortest duration.
* Weighed: a coarsest base of 12 or 24 units a period would not let a group's units fit a byte (384 or 768 for 32
  periods), nor make a plan cheaper, whose cost goes with its steps, not its units; `Ticks` stays a 48th, the least
  every grid divides. The durations shared by weight are at worst twice as coarse as `FREE`'s: 5.2 ms at 120 BPM
  in sixteenths, against 2.6.
* The title's longest duration, a whole group of 32 periods on `1/256T` (`~768/256T`), takes nine characters: the
  title's step moves 8 pixels left, a const assertion keeping the two apart.

<a id="r11"></a>

### R11 — 2026-12-18: the layout kept in the render cache

* The layout of [R9](#r9) moves from `WEAVE`'s state to the render cache ([D-071](D-071-render-cache.md),
  [R1](D-071-render-cache.md#r1)): `WEAVE`'s state goes from 712 to 544 bytes, no
  longer the largest (`ENTROPIC`'s, 608); every instance 104 bytes smaller, the DTCM 520 bytes.
* Marked with all it was laid out from, rather than folded: the cache serves whichever instance is in front, and
  sessions after one another, where a fold could match another instance's loop; the 96 bytes more are the cache's,
  taken in place each frame, and the layout reads the weights and durations from it rather than copying them.
* Laid out out of line, and `App::render` receiving the cache, so that no drawing lays out on the stack: the deepest
  stack path from `main` goes from 12 096 to 11 576 bytes, 4 048 free, the deepest applet method from 2 544 to
  2 352. The code: `WEAVE` 64 bytes smaller, the image 4 bytes smaller.
* Measured on the host (`cargo bench --bench engine -- weave`): a frame with its layout kept 4.5 µs, unchanged; laid
  out anew 10.1 µs. On the module, the setting of [R9](#r9) (32 steps, `1/256T` in place of `FREE`) for 90 s each,
  `App::render` receiving the cache: a frame 128 to 134 µs, at most 350 µs with `CHANGE 100 %`; a group's start at
  most 186 to 191 µs; the slowest tick 239 µs, 528 µs with `CHANGE 100 %`; none past the millisecond. The same as
  with the cache lent through a method of its own, and as with the layout in `WEAVE`'s state ([R9](#r9)): what the
  cache saves is memory, not time.

<a id="r12"></a>

### R12 — 2026-12-18: the editor's durations accelerated

* The editor moved a step's duration a unit of the grid a detent, whatever the pace: a whole group of 32 periods on
  `1/256T`, 768 units, took 768 detents. It now takes the encoder's pace as the settings do (D-059), capped by the
  number of units the step can take, so a slow detent still moves one unit.

<a id="r13"></a>

### R13 — 2026-12-18: the layout prepared a voice a tick

* Measured on the module, four `WEAVE` of 32 steps in one group on one clock, `1/256T`, `FLOW 60 %`, `CONTRAST`,
  `CHANGE 100 %`, their groups started on the same tick by loading them together: the update of that tick at most
  708 to 717 µs, four plans an instance; a frame that lays the steps out again at most 350 µs; one tick in 90 s of
  1 058 µs, where the two fell together. Started apart, their groups fall on different ticks: the slowest tick
  335 µs, 507 µs with `CHANGE 100 %`.
* The layout is now prepared a voice a tick before the frame that needs it, through `App::prepare`
  ([D-071](D-071-render-cache.md), [R2](D-071-render-cache.md#r2)): the first voice's columns,
  starts and lengths, then each derived voice's row from them; the frame waits four ticks for a layout to redo,
  drawn on the fifth, and lays out what is left itself if drawn sooner. What it lays out is what `Drawn` holds, so
  that the voices of one layout are laid out from the same loop.
* Measured on the host: a frame laid out anew 10.4 µs, of which about 5.7 to lay out, now about 1.6 µs a tick over
  four ticks. The deepest stack path from `main` 11 576 to 11 440 bytes; the layout in the cache 196 bytes larger
  (the first voice's starts and lengths), within its budget; the image 696 bytes larger.
* Measured on the module after it, the same four instances aligned, three times 90 s: drawing at most 141 µs, where
  it reached 350 (a step of preparation from 53 µs, about 1 700 of them in 90 s); the update at most 699 to 711 µs;
  the slowest tick 710 to 770 µs, where one reached 1 058; none past the millisecond.
* Measured again on `master`'s screensaver (D-070, its step put off on a tick that has used half its period), 90 s
  a reading: one instance, the slowest tick 239 µs, 256 µs with `CHANGE 100 %`; the four aligned, 708 and 759 µs;
  the four aligned under the screensaver, its 49 steps a frame drawn on top, 726 and 731 µs, a step at most
  370 µs, put off from the ticks of the groups' start; none past the millisecond. Rebased on `MORTAR`, the same
  four under the screensaver, twice 90 s: the slowest tick 711 and 722 µs, 1 800 frames presented in each, 20 a
  second, none dropped (88 204 steps, 49 a frame).
* Left: the update of four groups starting on one tick, about 710 µs, which only planning a group ahead of its
  start would spread, a setting or a step redrawn just before it then heard a group later. And a setting that moves
  every tick (a CV on `VARIATION`, `FLOW`, `GROUP` or a factor, or an input's noise across a percent) undoes every
  preparation: each frame lays out whole again, about 350 µs, as before; not measured with four aligned instances,
  where it may bring the 1 058 µs tick back (a reserve in `docs/plan/roadmap.md`).

<a id="r14"></a>

### R14 — 2026-12-18: the title's step back in its place

* With the grids named for a clock of beats ([D-058](D-058-notes-and-rhythm.md),
  [R16](D-058-notes-and-rhythm.md#r16)), the title's longest duration, a whole group of 32 periods
  on the finest grid, is `~768/64T`, eight characters: the title's step moves back to where it was before
  [R10](#r10), the const assertion keeping the two apart for eight.

<a id="r15"></a>

### R15 — 2026-12-18: `UNEDIT`, every edit taken off at once

* What the editor imposes outlives every draw: a duration given stays through `CHANGE` and `REROLL`, and only the
  long press, step by step, gave it back, redrawing the step's beat as well. `UNEDIT`, a fourth row on the page of
  `REROLL` and a third action for the probe, takes every step's edit and own duration off at once and keeps the
  draw: the pattern plays as drawn, its durations shared by weight. Its row reads `DONE` for half a second, as
  `REROLL`'s. It is not assignable, as no action is.

<a id="r16"></a>

### R16 — 2026-12-18: a dot over a step edited

* An edit that the draw would give as well, a duration equal to the step's share or a play edit the draw plays, left
  nothing to see, and an edited step looked as a drawn one: which steps `UNEDIT` or the long press would free was a
  guess. Each step with an edit or a duration of its own now shows a dot at the top of its column, under the
  playhead's tip, in inverse video: lit over nothing, a notch in the playhead or in an accented bar's top.

<a id="r17"></a>

### R17 — 2026-12-18: `FLOW` takes an input

* `FLOW` shapes the durations as `VARIATION` does, which took an input: a CV swaying the group between holding back
  and rolling on was missing, and with it the load a setting moved every tick puts on the layout prepared a voice a
  tick ([R13](#r13)), which only a CV can show on the module. `FLOW` now takes one, 20 % a volt both ways, `SET` 0 %
  at 0 V, so that ±5 V sweeps it whole; read with the plan, at the clock that starts a group. Its input slot is the
  fifth, after `VARIATION`'s: `ACCENTS` and the factors move one slot on, which a patch names by its setting.
* Measured on the module, the four aligned instances of [R13](#r13) (32 steps, `1/64T`, `FLOW 60 %`, `CONTRAST`,
  `CHANGE 100 %`), `FLOW` on `CV1` in `ADD`, the jack left free: its noise, about ±60 mV, moves `FLOW` by a percent
  or two from tick to tick, a setting moved as often as an input can. Twice 90 s: drawing at most 349 and 356 µs,
  frames laid out whole again where R13's preparation kept them at 141; the slowest tick 742 and 789 µs (710 to 770
  without); none past the millisecond. Under the screensaver, twice 90 s: the slowest tick 752 and 738 µs, 1 800
  frames presented in each, none dropped; 726 µs without the input. A real LFO is not measured.

<a id="r-new-twelve-ports"></a>
### R-new-twelve-ports (2026-12-20)

At the user's request: each signal of each voice has a port of its own, in place of `OUT1` to `OUT4` and the settings
that picked what they carried. An instance had at most four ports until then (D-046,
[R-new-more-ports](D-046-simultaneous-applets-and-routing.md#r-new-more-ports)).

* The triggers and the gates are `TRGn` and `GATn` rather than `TRIGn` and `GATEn`, a port's name having four letters at
  most (D-048).
* Fourteen parameters in place of eighteen, four pages in place of five. The routing page has fourteen lines, and
  scrolls.
* Lost: the same signal on two jacks; and another signal on a jack takes two lines of the routing page, the port that
  has it to `OFF`, then the one wanted.
* No alias: a patch of this branch that names `OUT1` to `OUT4` leaves the ports at `OFF` and loads `IN PART`; what read
  one of them by its rank reads `TRG1`, `GAT1`, `ACC1` or `TRG2`, what those ranks carried at start.
* A file saved by `master`'s probe before this branch finds an output by its name: `OUT1` to `OUT4` in its outputs, its
  parameters and the links of the other applets are passed over and listed, and a reader keeps its source of before. To
  bring one over, write the name of the signal each carried, `TRG1`, `GAT1`, `ACC1` and so on, in their place.
* The demos `acid-jam` and `duet` are converted, and play what they did.
