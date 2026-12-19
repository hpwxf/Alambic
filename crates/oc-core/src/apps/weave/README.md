# `WEAVE` — a random rhythm in four voices, its durations shared over the clock

`WEAVE` is `MELODY`'s rhythm on its own (journal/D-058): a looping pattern
of steps that play, rest or tie, each lasting its share of a group of clock
periods. It plays no pitch: it writes triggers, gates and accents for
another app to read, `NOTES` first of all, or for a module downstream. It
plays four voices: the first drawn at random and edited by hand, the three
others derived from it (journal/D-073), each starting its notes at
other times within a group, all of them together at the next. It sits in
the `TRIGGERS` column of the app menu, after `CATALYST`.

## Patching

| Port | Default jack | What it carries |
|---|---|---|
| `CLOCK` (input) | `TR1` | each rising edge counts a clock period |
| `RESET` (input) | `TR2` | a rising edge arms the pattern: the next clock starts a group on step 1 |
| `OUT1` to `OUT4` | the first free jacks | what `OUT1` to `OUT4` pick (*Settings*); at start `TRIG1`, `GATE1`, `ACC1`, `TRIG2` |

What a port may carry:

* `TRIG1`: high on each step that plays, tied or not, as long as the
  clock's last pulse was (*Triggers*); none on a
  rest or an absorbed step (*Durations*);
* `GATE1`: 5 V for `GATE` percent of the step's duration on a step that
  plays; held into the next step when it ties; nothing on a rest;
* `ACC1`: 5 V when the step that played last was accented as it played,
  0 V when it was not; held over the rests, 0 V before any step plays;
* `TRIG2` to `TRIG4`, `GATE2` to `GATE4`, `ACC2` to `ACC4`: the same for
  the voices 2 to 4 (*The other voices*), whose gates never tie.

The ports keep their names whatever they carry: a patch, or another app's
routing page, finds `OUT2` whether it carries `GATE1` or `TRIG3`. Every port
carries a level, so another app reads it without a cable, routed to a jack
or not (journal/D-048). With `NOTES`, the ports as at start, on `NOTES`'s
routing page:

| `NOTES` input | Reads | So that |
|---|---|---|
| `CLOCK` | `n:OUT1` (`TRIG1`) | `NOTES` moves on with each step that plays |
| `RESET` | `TR2`, as `WEAVE`'s `RESET` | both loops start together on a reset |
| `GATE` | `n:OUT2` (`GATE1`) | `NOTES` plays the gate on the tick its note changes |

where `n` is `WEAVE`'s slot. The pair plays a note per step that plays:
the notes follow one another over the steps heard, where `MELODY` skips the
note of a rest. With every step playing (`DENSITY` 100 %, as at start) and
equal `LENGTH`s, it plays what `MELODY` plays; with default settings,
exactly. The host updates `WEAVE`
before the apps that read it, so they see its ports on the same tick
(journal/D-048, revision of 2026-12-05).

With no clock in the rack, `WEAVE`'s `CLOCK` reads the module's, `CLKx4` for a
step per sixteenth, and both `RESET`s `RST` (README, *The module's clock*).
One `LENGTH` for the two apps: both settings on the same cell, a `NUM`
(README, *The shared cells*).

### Triggers

A trigger, on `TRIG1` to `TRIG4`, stays high as long as the clock's last
pulse did, as `CATALYST`'s: a clock of 50 % gives triggers of half a clock,
a trigger clock triggers as short as its own; 1 ms until the clock has
once fallen. It falls at least 2 ms before its step ends, so that the next
one, even a tick late, comes after a tick low; it lasts a tick at least.
An input that reads the level rather than the edge (an envelope in gate
mode, a track and hold, a reset held) sees that width: give such a module
a clock of short pulses. Two steps that play less than 2 ms apart cannot
both be seen: the second is absorbed, as a step with no share is.

## A step's beat

Each step keeps four ranks, drawn once and looping with it:

* its **play** rank, against `DENSITY`, 0 to 100 % (100 % at start): the
  share of the steps that play. It acts at once and keeps the same steps:
  raising it adds steps, lowering it takes some away, always in the same
  order. A step that does not play sends nothing: `TRIG1` and `GATE1` stay
  low, `ACC1` keeps the accent of the last step that played, so that an
  envelope still sounding is not moved.
* its **tie** rank, against `LEGATO`, 0 to 100 % (0 at start): the share of
  the played steps that tie to the step before when it plays too: `GATE1`
  stays high from one to the other, across the trigger. A step after a held
  gate that does not tie starts its gate a tick low, so an envelope sees
  the edge.
* its **accent** rank, against `ACCENTS`, 0 to 100 % (0 at start): the
  share of the played steps accented. It acts at once and keeps the same
  steps first, as `DENSITY` does; `ACC1` is 5 V or 0 V, an accent or none,
  never a level in between.
* its **weight**, which shares the group's time (*Durations*).

`CHANGE`, 0 to 100 % (0 at start), is the chance a step's beat is drawn anew
as the clock reaches it. `REROLL` draws every beat anew. `UNEDIT` takes
every edit off (*Editing the steps*) and keeps the draw. While the app is
frozen (README; journal/D-049), the clock draws nothing: the pattern plays
on as it was drawn until the edits are published.

The draws come from one random generator that always starts from the same
seed: the same patch played the same way replays the same rhythm on the
module, the simulator and VCV Rack.

## Durations

A step lasts a clock period at start. It can also last its share of a
*group* of steps, which always takes as many clock periods as it has steps:
the steps move off the clock, some longer, some shorter, and the pattern
falls back on it at every group.

* `GROUP`, 1 to 32 (4 at start): the steps in a group, from step 1; at most
  the loop's length, the last group shorter when the loop is not a multiple
  of it. At 1, every step falls on its clock.
* `VARIATION`, 0 to 100 % (0 at start): how far the durations part. At 0
  every step lasts a period (as near as the grid allows: `1/2T` gives three
  steps to four clocks); towards 100 % the heavier steps take more of the
  group, the lighter less. The scale is one of octaves: at 100 % the
  heaviest step weighs sixteen steps of the middle, the lightest a
  sixteenth of one, at 50 % four and a quarter. Between its label and its
  value, seven short bars show where it puts weights drawn evenly, on that scale: all on
  the middle at 0 %, spread over the width at 100 %; they follow the input
  too, even when `SET` hides the value. So one heavy step can take
  nearly all its group: against three steps of the middle, 13 of 16 units
  at `1/16`.
* `GRID`: the quantum of the durations, named for a clock of beats, a
  period being a quarter note, as the tempo in BPM counts them: `1/2`,
  `1/2T`, `1/4` (at start, a period), `1/4T`, `1/8`, `1/8T`, `1/16`,
  `1/16T`, `1/32`, `1/32T`, `1/64` or `1/64T` (a 24th of a period). On a
  clock four times faster (a ×4 of the beat), read every value four times
  shorter. A group holds a whole number of them, rounded when the grid
  does not fit it, so its end stays on the clock: `1/2T` over a group of
  four gives half-note triplets.
* `FLOW`, −100 to +100 % (0 at start): how the durations lean and in what
  order they come. At 0, `VARIATION` alone, the steps in the order drawn.
  Towards +, most steps long and nearly alike, a few short ones among them,
  the long ones first: the group holds back, then hurries. Towards −, most
  steps short and a few long, the long ones last: the group rolls into a
  long note. Halfway, each step moves halfway from where it was drawn to its
  place in that order; a step with a duration of its own stays where it
  is. Between its label and its value, seven short bars show where the
  steps would start, time running to the right: evenly spaced at 0,
  crowded to the right above (the short steps last), to the left below;
  they follow the input too. It acts through `VARIATION`, so not at 0 %,
  but for the steps a grid that does not fit the group absorbs, which it
  moves.

Each share is rounded so that the group's sum stays exact. A step given no
share is absorbed: the clock passes it (`CHANGE` still applies) but it sends
nothing, `GATE1` left as it was; the lightest steps go first as `VARIATION`
rises, and a grid coarser than the clock (`1/2`, two periods a unit)
always absorbs some. An app clocked by `TRIG1` then falls a step behind for
the rest of the pass, and stays behind until a reset reaches both; an
absorbed rest moves nothing, as a rest sends nothing anyway.

A group is planned at the clock that starts it, with `VARIATION` and
`FLOW` (and their inputs), `GROUP`, `GRID` and the weights as they read then, and
holds to the next group. Between two clocks, a step starts on the clock's
period as measured; each clock realigns the group, and a step not started
when the next group's clock comes is passed. Until two clocks give the
rate, the steps start on the clocks. A reset abandons the group under way.

## The other voices

Voices 2 to 4 are derived from the first, a group at a time, at the clock
that starts it: each reads the first voice's steps in that group, their
lengths and their beats, and makes as many steps of its own, lasting the
group's periods between them, a step of no length absorbed. Each voice
reads the drawn beats its own way: it plays as many steps as the first at
any `DENSITY`, and raising `DENSITY` only adds steps, but its rests fall
elsewhere than the first voice's and than the other voices', and so do its
accents. What the editor sets on a step for the first voice sways the other
voices there without deciding for them: a step made to play makes them
likelier to play on it, a step silenced likelier to rest, and a voice that
fills likelier to fill it; an accent placed or taken away does the same
for their accents. At `DENSITY 50%`, a derived voice plays about one step
in four where the first was silenced, three in four where it was made to
play; at 100 % every voice still plays. `MODIFY` says
how, for the three, and `FACTOR 2` to `FACTOR 4` (0 to 15) how far, for
each:

| `MODIFY` | A voice's steps, by its factor `f` |
|---|---|
| `SHIFT` | the first voice's steps moved `f` steps later round the group, their lengths and their beats: a canon of durations within the group |
| `MERGE` | the first voice's steps, each joined to the step before it when its bit of `f` is set (bit 0 the second step, bit 1 the third, bit 2 the fourth, bit 3 the fifth, then again): fewer, longer notes |
| `INVERT` | the weights turned towards their reverse, all the way at 15: the long steps short and the short long; `FLOW` away from 0 orders them again as the first voice's, its long steps where the first voice has them |
| `CONTRAST` | the weights shared with a `VARIATION` of their own, `f` × 100 / 15 %: even at 0, the widest at 15 |
| `FILL` | the first voice's steps, playing where it rests, a step silenced in the editor too, and likelier there: every rest at 0, fewer as `f` rises, a sixteenth of them at 15; two voices that fill take other rests |

`SHIFT`, `MERGE` and `INVERT` at 0 give the first voice's durations. A step
that the editor gave a duration keeps it in `INVERT` and `CONTRAST`, and
moves with its beat in `SHIFT` and `MERGE`. A derived step plays and is
accented by the beat it took, as the voice reads it, against `DENSITY` and
`ACCENTS` as they read when it starts; its gate lasts `GATE` percent of its
own duration, and never ties. Its trigger is absorbed less than 2 ms
after its last, as the first voice's. At start `MODIFY` is `SHIFT` and the
factors 1, 2, 3: each voice a step later than the one before. With
`DENSITY` at 100 % and `VARIATION` at 0 %, as at start, every step plays
and lasts a clock: every voice then plays what the first plays, and
`FILL` finds no rest to play in; lower `DENSITY` or raise `VARIATION` to
hear the voices part.

A change to `MODIFY` or to a factor, or to the first voice's weights or
durations, takes effect at the next group; an edit or a redraw of a step's
beat is heard on each voice's next slot, which reads it as it starts.

## Settings

Five pages of four rows at most, a page a group: the loop's frame and how
much of it plays, then the durations' shape, the ties and the accents, the
other voices, the gate and the draws, and last the ports, changed least
often; the scroll bar left of the list shows which page is on screen. The left encoder picks a row, stopping at the
first and the last; the right one changes it.

| Page | Row | Range | Default | What it does |
|---|---|---|---|---|
| 1 | `LENGTH` | 1–32 | 8 | steps in the loop; a shorter loop wraps at once, steps past the end keep their beats |
| 1 | `GROUP` | 1–32 | 4 | steps whose durations sum to as many clock periods |
| 1 | `GRID` | `1/2` to `1/64T` | `1/4` | the quantum of the durations, for a clock of beats (a period a quarter note); stops at its ends |
| 1 | `DENSITY` | 0–100 % | 100 % | the share of the steps that play, at once |
| 2 | `FLOW` | −100 to +100 % | 0 % | towards + mostly long steps, a few short among them, the long ones first; towards − mostly short, the long ones last; its marks drawn between its label and its value |
| 2 | `VARIATION` | 0–100 % | 0 % | how far the steps' durations part within a group; its marks drawn between its label and its value |
| 2 | `LEGATO` | 0–100 % | 0 % | the share of the first voice's played steps tied to the one before, its gate held over; the other voices never tie |
| 2 | `ACCENTS` | 0–100 % | 0 % | the share of the played steps accented, at once |
| 3 | `MODIFY` | `SHIFT`, `MERGE`, `INVERT`, `CONTRAST`, `FILL` | `SHIFT` | how the voices 2 to 4 read the first (*The other voices*); stops at its ends |
| 3 | `FACTOR 2` to `FACTOR 4` | 0–15 | 1, 2, 3 | each derived voice's factor, read at the clock that starts a group |
| 4 | `GATE` | 1–99 % | 50 % | the gate's length, in percent of the step's duration (10 ms until two clocks give the rate) |
| 4 | `CHANGE` | 0–100 % | 0 % | the chance a step's beat is drawn anew as the clock reaches it |
| 4 | `REROLL` | `PRESS` | — | an action: the right encoder's click draws every beat anew; the row reads `DONE` for half a second |
| 4 | `UNEDIT` | `PRESS` | — | an action: the right encoder's click gives every step back as drawn, its edit and its own duration taken off, the draw kept; the row reads `DONE` for half a second |
| 5 | `OUT1` to `OUT4` | `TRIG1` to `TRIG4`, `GATE1` to `GATE4`, `ACC1` to `ACC4` | `TRIG1`, `GATE1`, `ACC1`, `TRIG2` | what each port carries; stops at its ends |

## Editing the steps

A click on the **left encoder** enters the steps; `EDIT` replaces `WEAVE`
in the title, and the edited step's duration shows at the right, as a note
value on a clock of beats in units of `GRID` (`12/16`, `5/8T`,
`40/64T`), after a `~` while it is its share by weight.

* The left encoder picks a step, framed on screen, round the loop.
* The right encoder gives the step a duration of its own, a unit of `GRID` a
  detent from its share, several when turned fast: from nothing (`0/16`: the step absorbed, as a
  share of nothing is) through one unit (1/64T at the finest grid) up to its
  whole group, stopping at both ends. Every step of a group given nothing
  leaves it silent. Only the long press gives it back its share by weight. A step with a duration of its own takes
  it first, whatever `VARIATION`; the steps left share the rest of the
  group by weight, absorbed when nothing is left; when the durations given
  overrun the group, they share it in proportion, so the group still ends
  on the clock. A draw (`CHANGE`, `REROLL`) leaves a duration given;
  `UNEDIT` takes them all off.
* A short click on the right encoder sets an edit over the step's draw,
  round three states from what the step plays now: `NORMAL` (it plays,
  not accented), `ACCENT` (it plays, accented), `SILENCE` (it rests);
  once round, back at what the draw plays, the next click takes the edit
  off and gives the step back as drawn, its draw kept under the edit all
  along; the step's frame blinks three times to show it. A step made to play plays from any `DENSITY` above 0 %, a
  silenced one rests even at 100 %; an accent given holds at any
  `ACCENTS`, 0 % too, and a step made `NORMAL` is never accented, even at
  100 %. The other voices read the draw, swayed by the edit (*The other
  voices*). A draw (`CHANGE`, `REROLL`, the long press) takes the edit
  off, as it redraws the step's rhythm.
* A long press on the right encoder draws the step's beat anew, and gives
  it back its share by weight.
* Another left click leaves.

With `CHANGE` above 0 %, an edited step may be redrawn when the clock reaches
it; set `CHANGE 0%` to keep edits.

## CV inputs

Nine settings take an input: `LENGTH` (4 steps a volt, `SET` 1 at 0 V),
`CHANGE`, `DENSITY`, `VARIATION` and `ACCENTS` (20 % a volt, `SET` 0 % at
0 V), `FLOW` (20 % a volt both ways, `SET` 0 % at 0 V: ±5 V sweeps it
whole), `FACTOR 2` to `FACTOR 4` (3 a volt, `SET` 0 at 0 V). A right click on one opens its input submenu, shared with the other
apps (README, *Assigning an input*). `LENGTH` and `CHANGE` read their input
as each step starts, `VARIATION` and `FLOW` at the clock that starts a group,
`DENSITY` and `ACCENTS` at once, the factors at the clock that starts a
group.
No setting has an input at start.

## The screen

* **Title bar**: `WEAVE` (or `EDIT`), the step reached last (or edited) out
  of the loop's length (`06/16`; `--/16` while armed), and at the right the
  clock's tempo, as `RATCHET` shows it (`120 BPM`; `--- BPM` until two
  clocks give it); in the editor, the edited step's duration in its place.
* **Four rows of settings**, the selected one highlighted; at the right of
  a row, its input (`+CV1`), or a small ring for a setting that can take one
  and has none.
* **The steps**, at the bottom: one column per step of the loop, as wide as
  the step lasts the next time round, a pixel at least; a bar at full
  height when the step is accented, at half height when it is not, filled
  when it plays; a dotted line at the bars' foot when it rests or is
  absorbed, as in `CATALYST`;
  a tied step's bar joined to the one before; a short line in the gap
  between two groups, above a plain bar's top, so that the bars beside it
  stay apart; a small playhead in inverse video at the top of the
  step reached last; a dot at the top of a step edited, its play or its
  duration, in inverse video too, so that it shows over the playhead and
  an accented bar; in the editor, the step edited framed.
* **The other voices**, under the steps, a row each, voice 2 at the top:
  each of its steps that plays a line from where it starts to where the
  next starts, on the first voice's time, three pixels high when accented,
  one when plain; a rest left dark. They show the groups as the settings
  derive them now, which the next group plays.

## Through the probe

The parameters are those of the table above, by name, but `REROLL` and
`UNEDIT`. `STEP` (from 1) can be read; `REROLL`, `RESET` and `UNEDIT` are
actions.

```sh
cargo probe app weave
cargo probe set weave variation 60
cargo probe act weave reroll
```

The beats (accents included) and the durations given are not parameters; `cargo probe save`
writes them to a patch file as bytes and `cargo probe load` brings them back (journal/D-050).
A patch saved before the accents brings its beats back with accents drawn:
none at `ACCENTS 0%`, as such a patch sets it, more as `ACCENTS` rises.
