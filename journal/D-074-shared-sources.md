# D-074 — Shared sources: a global clock, and twelve cells any input can read

| | |
|---|---|
| **Identifier** | D-074 |
| **Date** | 2026-12-22 (last revision, [R-new-no-global-name](#r-new-no-global-name)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `shared-sources`, step 28; [R11](#r11): branch `panel-fixes`; [R12](#r12): branch `readme-v0.9`; [R13](#r13): branch `twelve-cells`; [R-new-no-global-name](#r-new-no-global-name): branch `cells-only` |
| **Relations** | read through D-048's `Source` and `InputSource`, and D-035's `Assign`; the assignment submenu's state in the applet, its request to open a cell in the host's pool (D-056); the trigger delay applied once, at the reader's input (D-053), but for `S&H`, which pairs an edge with a CV converted after it (D-055); the page from `GLOBAL` (D-054); kept in the patch (D-060) and its file (D-050); the left encoder's lists (D-069); the switch that enters and the one that leaves (D-075) |

## 1. Context

Internal routing (D-048) lets an input or a setting read another applet's output. On 2026-12-19 a wider need was
written down:

* values shared by several applets, set in one place: the number of steps of two sequencers, a modulation;
* a clock for the whole module, internal or fed by a trigger input, that can feed any trigger input;
* the trigger inputs of the routing page reading that clock with a factor, faster or slower;
* gates driven by envelopes, themselves started by any trigger, the module's clock included;
* another applet's output shaped (scale, shift, bounds) as a CV input is, and simple functions (an envelope, an LFO)
  without giving a slot to `CONTOUR`;
* CVs driven by a trigger or a gate: an envelope that follows a gate, a CV sampled or tracked, a CV opened by a gate;
* an applet's output feeding an input or a setting of the same applet.

*squares-and-circles* answers most of these with a popup on each parameter (a source, an amount, and that source's
own settings). It shows the variety wanted; its way of using it was not wanted.

Constraints:

* the settings of a source are reached where the source is read, without going through the global page;
* four slots stay free for applets: none of this takes one;
* about 4 KiB of stack and 34 KiB of ITCM are free (D-038).

Own ports and shaped ports are a revision of D-048. This entry is about what belongs to no applet.

## 2. Options considered

**Where a function (an envelope, an LFO) lives:**

* in each assignment, as the *squares-and-circles* popup has it;
* in an applet, a slot each, as `CONTOUR` is;
* **in a few cells of the module, which any input or assignment reads**.

**What a shared constant is:**

* a voltage, read through each setting's own scale;
* **an exact number, applied in the setting's unit**, beside a voltage for modulation.

**How the clock and its factors are kept:**

* a divider or a multiplier per input, each with its own state from the clock's edges;
* **one position, common to every factor, each input reading a level off it**.

**How a multiplied external clock takes an edge that comes early or late:**

* the position jumps to the edge, pulses lost or doubled;
* **a pulse count per reader, which gives every pulse of the beat, once**.

**How an envelope drives a gate:**

* a gate port that reads a continuous level, the applets changed;
* **a threshold, as every internal trigger (1 V): the envelope's `HOLD` sets the gate's length**.

**What drives a CV by a trigger or a gate:**

* a trigger input in each assignment;
* **kinds of cells: `ENV`, `S&H`, `VCA`**.

**Where a cell is set:**

* on the global page only;
* a copy of its settings in each submenu that reads it;
* **on one page, opened from `GLOBAL` and from wherever a cell is read, which goes back where it came from**.

**When a cell is computed:**

* with the slots, in the order of their links;
* **before every slot, reading applets' ports as of the previous tick**.

**Where it is kept:**

* in the system settings;
* **in the patch**.

**How many cells** ([R13](#r13)):

* eight, the first count;
* **twelve**;
* sixteen or more.

## 3. Decision

**A shared source** belongs to the module, not to an applet: the clock `CLK`, its reset `RST`, and twelve cells `G1` to
`G12` (`oc_core::shared`, [R13](#r13)). An assignment reads a cell (`Source::Cell`); an input port reads the clock at a ratio, its
reset, or a cell (`InputSource::Clock`, `ClockReset`, `Cell`).

**The clock** (`shared::clock`):

* `SOURCE` is `INT` or anything a trigger input reads; `BPM`, 30 to 300, sets the internal one; `PPB` (1, 2, 4, 8,
  24) says how many pulses of an external clock make a beat; `RUN` starts and stops it; `RESET` reads a trigger, or
  nothing;
* a beat is a quarter note, so `CLKx4` is a sixteenth; the ratios go from `/64` to `x24`: `/64 /32 /16 /8 /6 /4 /3
  /2 x1 x2 x3 x4 x6 x8 x12 x16 x24` ([R1](#r1));
* the position is an integer, without drift, common to every ratio, so they share their phase;
* an external clock gives the period (`Tempo`), and each edge sets the position right; `BPM` is the guess until two
  edges have come. The position waits short of the next edge until it comes; after four periods without one the
  clock is taken as stopped, the period kept, and the next edge starts it again; the edge after that one gives the
  period, however late, so that a clock many times slower than expected is measured too ([R1](#r1));
* a reset puts the position at the start of a beat: at once on the internal clock, at the next edge on an external
  one, which then plays the first pulse, as an armed reset does in the sequencers. `RST` is high for 5 ms from it
  ([R1](#r1));
* a reader is high for half of its period; it counts its own pulses, so a beat gives exactly the pulses its ratio
  asks for, whatever the jitter: those an early edge leaves due come one every other tick. A reader asked for more than
  that gives (`PPB` left at 1 for a source of 24) drops whole beats rather than owe two ([R1](#r1));
* the clock cannot be read by a CV port, nor be its own source (`Refused::NoSuch`). A port it reads is kept when its
  applet goes (`KEEP`, D-048), its other settings still turning ([R1](#r1)).

**A cell** (`shared::cell`) is one of:

| Kind | Gives | Settings |
|---|---|---|
| `OFF` | nothing: free | |
| `NUM` | a number, −9999 to 9999 | `VALUE` |
| `VOLT` | a level, ±10 V | `LEVEL` |
| `LFO` | 0 to 5 V, or ±5 V | `SHAPE` (`SIN`, `TRI`, `SAW`, `SQR`, `RND`), `SPAN`, `SYNC`, `RATE` (0.01 to 100 Hz, or a ratio of `CLK`), `RESET` when free |
| `ENV` | 0 to 5 V | `IN`; `MODE TRIG`: attack, hold, decay, from an edge; `MODE GATE`: attack, decay, sustain, release, while the gate is high |
| `S&H` | its `SOURCE`, held | `SOURCE`, `IN`; `MODE SAMPLE`: taken on an edge; `MODE TRACK`: followed while `IN` is high, then held |
| `VCA` | its `SOURCE` times `IN`, within ±10 V | `SOURCE`, `IN`: a trigger or the clock opens or shuts it (0 V shut), the level of a port or a cell scales it, 5 V being one, 10 V two, 0 V and under none ([R3](#r3)) |

* `IN` reads what a trigger input reads: a jack, the clock, its reset, a port, a cell. `SOURCE` reads a CV jack,
  a port, or another cell that gives a level. The clock itself may follow a cell. A link to a port that is gone stays
  until it is unplugged, as the clock's does ([R2](#r2)).
* A setting that reads the clock is followed by a line of its own for the ratio, `RATIO` ([R2](#r2)), set in and tied to
  it by an elbow ([R10](#r10)).
* `NUM` is applied in the setting's unit: the host converts it into the millivolts that give that number
  through the setting's sweep and bounds (`App::assign_sweep`, `App::number_bounds`, whose default is the
  `ParamSpec`'s), so no applet computes it: the very number the panel gives, and a note's pitch within half a cent of
  the panel's, the millivolt being whole. It is offered to settings that are whole numbers only, with
  operations in the setting's unit, the result rounded to a whole one ([R7](#r7)): `G1` through `MULT x0.50` gives 8
  steps where the other sequencer has 16, through `ADD +1` 17. It is not offered to one a
  voltage does not move in proportion (`RATCHET`'s `FIRST`), nor to an input port; read there all the same, it is 0 V
  ([R2](#r2)).
* Under `SET` the number is the setting's value; under `ADD` it is added, in the setting's unit; `MULT` multiplies by
  it. Every cell sets at first, as every input (D-035, [R6](#r6)), and an assignment stays as it is when its cell changes
  its kind. A setting that takes no number reads 0 V ([R2](#r2)).
* `S&H` in `MODE SAMPLE` takes the trigger delay on its `IN`, to pair an edge with a CV converted after it, on the tick
  an applet hears the same edge: for a port or a later cell, which it reads a tick late, the delay is that tick shorter,
  and a delay of 0 leaves it a tick behind. `MODE TRACK` follows and holds at once, so that a CV that falls with its gate
  is held as it was; but a gate read off a port or a later cell comes that tick late, and the CV held is the one of
  after its fall. The other kinds answer at once: read as a gate, they are delayed once, at the reader's input; an
  `S&H` read as a trigger is therefore delayed twice ([R3](#r3)).
* What an `S&H` holds stays until it takes another level, whatever changes but its kind ([R3](#r3)).
* Times go from 0 to 10 s, in milliseconds, and are turned by a millisecond up to 100, by about a tenth past it, always
  onto a round value ([R2](#r2)). With `ATTACK` and `DECAY` at 0, a gate read off an envelope lasts exactly `HOLD`.
* An envelope started again rises from where it is. Its falls slow down, squared, as a capacitor's do. One started
  again before it has fallen under a trigger's 1 V reads low for that tick to an input that reads it as a trigger, so
  that every start is heard, a tick late; its level does not dip, so a `VCA` it opens does not either, and whoever reads
  that `VCA` as a trigger hears the first start only ([R2](#r2)).
* A synced LFO reads its phase off the clock's position, so it stays where the beat is whatever the tempo does, and
  stops with it. A cell whose kind, mode or trigger changes starts afresh; any other setting bends it as it plays.
* The settings of every kind are kept side by side: turning `KIND` past one loses nothing of it. It turns from `NUM`
  through `OFF` to the kinds that give a level, so that a setting being given an LFO is not set to a number on the way
  ([R2](#r2)).

**Order within a tick:** the clock, then `G1` to `G12`, then the slots in the order of their links (D-048). The clock
and the cells reach the applets within the tick. A cell reads an applet's port as of the previous tick, a cell before
it on this tick, itself and those after it on the previous one.

**On the panel:**

* the global page opens `CLOCK & CELLS`, the page named as its first line ([R11](#r11), [R12](#r12)): a line for the clock and one per cell, thirteen that scroll ([R13](#r13)). The left encoder
  picks, the right one turns the main value (`BPM`, a number, a level, an LFO's rate, an envelope's `HOLD`, or
  its `RELEASE` under a gate, the `SOURCE` of `S&H` and `VCA`); a free cell has none ([R2](#r2));
* the **right click opens the source read** ([R5](#r5)), wherever `CLK` or a cell is named: in the assignment submenu, on
  its source (D-035, [R7](#r7)), on a row of the routing page, on a cell's `IN` or `SOURCE`, on `CLOCK & CELLS`. The
  left click closes it and goes back to the very place it was opened from, the submenu still open on its setting. A source opened from another goes back to it; one
  already on that way is gone back to rather than opened again, so two cells that read each other do not pile up
  ([R2](#r2));
* an input is offered the jacks, the clock and its reset for a trigger, the cells in use it can read, the ports, then
  the first free cell, `G3:NEW`, so that a cell is made from where it is needed. The submenu offers them in the same
  order ([R2](#r2));
* the submenu names what a cell does, `G1:LFO`; for a number it writes the number the cell gives and the one the
  operations make of it, in place of the signal ([R2](#r2), [R7](#r7), [R8](#r8));
* the submenu is the applet's, so it asks through the host's pool (`AssignPool`), which the engine reads after the
  update. The left click no longer fires `RATCHET`'s burst while its submenu is open;
* on the routing page, the ratio of a `CLK` row is a line of its own under it, as on a cell's page ([R9](#r9)). The page
  the right click opened comes back to the same line (D-046);
* a clock that reads a slot's port is a link of that slot, listed by `REPLACE` before the slot's applet is replaced
  (D-048) ([R1](#r1)).

**In a patch:** the clock and the cells are saved with it, each with its length, so that a kind or a setting a
firmware does not know is passed over and counted, and one that is missing takes its default (D-060); in its file, as
`[clock]` and `[[cells]]` (D-050, R9). `PATCH RESET` gives `INT`, 120 BPM and every cell `OFF`. A cell is listed by its
number, and only if it is not free ([R13](#r13)): a patch of eight cells reads with `G9` to `G12`
free, and a cell past the last of the firmware that reads the patch is passed over and counted, as an unknown kind is;
neither asks for a new format of the patch or of its file.

**From the host** ([R4](#r4)), protocol 18: `ListShared` answers the clock with the tempo it goes at, then each cell with
what it gives, twelve from protocol 24 ([R13](#r13)); `SetClock` and `SetCell` set all the settings of one at a time, within what the page allows, and answer
it as it now is. `cargo probe clock` and `cells` ([R12](#r12), [R-new-no-global-name](#r-new-no-global-name)) take its settings under the names of its page, in any order; the web
page shows them all, each list offering what the module takes.

## 4. Why

* **Cells rather than a popup per parameter.** A value two applets share must have one place; a function set in an
  assignment could be read by that setting only, and would be set again for the next one. A cell also costs its state
  once, where the pool has 24 assignments.
* **Cells rather than a slot of `CONTOUR`.** Four slots are for applets; an envelope that shapes one setting should
  not take one. `CONTOUR` stays for what a cell does not do: its models, its display, its ports on jacks.
* **An exact number rather than a voltage.** "16 steps" is what is meant; as a voltage, it would depend on each
  setting's volts per step, and two applets would need two scales.
* **One position rather than a divider per input.** `CLKx4` and `CLK/4` of two applets stay in phase whenever they
  were plugged in, and a reset puts every ratio right at once.
* **A pulse count rather than a jump.** A sequencer clocked by `CLKx4` that missed a pulse would be a step late for
  good.
* **A threshold rather than a continuous gate.** The applets read gates as two levels; what was asked for is a gate
  whose length is set, which `HOLD` gives.
* **`S&H` and `VCA` as cells rather than a trigger input in each assignment.** The submenu is full with its source, its
  mode and four operations;
  and a CV sampled once is wanted by several settings, the same value for each.
* **The page opened from where a cell is read rather than from `GLOBAL` alone.** Setting a modulation goes back and
  forth between its depth, in the submenu, and its source. A copy of the settings in each submenu would be the popup
  again.
* **The right click rather than the left one** ([R5](#r5)). The right switch enters on every page, the left one leaves
  (D-075); the first version had it the other way round, the right click closing the submenu then.
* **Cells before the slots rather than among them.** A link order per cell would add twelve nodes to the graph for a
  tick saved on a modulation; the clock and an envelope started by a jack reach the applets on the tick as it is.
* **In the patch rather than in the system settings.** A patch that reads `G1` means nothing without it.
* **Twelve cells rather than eight or sixteen** ([R13](#r13)). Twelve were asked for; sixteen were
  not. Each cell costs its state in the engine, its reading in each `InputSnapshot` and, once set, its share of a
  tick (measured in `docs/plan/avancement/douze-cellules.md`). The page holds the count by scrolling, as it did nine
  lines.
* **The count raises the protocol rather than leaving it** ([R13](#r13)). No message changes its
  encoding, but a tool of protocol 23 would name `G9` to `G12` `?`, and its web page refuse the list as incomplete;
  a raised protocol says to update the tool, as it did for the ports past the fourth (D-046).

## 5. What would change our mind

* Twelve cells running short: more of them, each its state in the engine and its reading in every `InputSnapshot`, or a
  function of its own in the assignment for the simplest (a slew).
* A modulation through an applet's port heard late by its tick: cells in the link order.
* The stack or the ITCM running short (`cargo xtask size`): the shared levels passed by reference rather than in each
  applet's `InputSnapshot`.
* A clock at 24 pulses a beat that gives a ratio the wrong pulses on the module: a phase-locked position rather than
  one set right at each edge.
* The need to send `CLK` or a cell to a jack: a route of the module's own, beside the applets' (`Patch::hold` already
  puts a level on an output).
* Wanted kinds: a slew, a random value or a sequence drawn at each trigger, a probability on a trigger; a swing on the
  clock. Each is a kind or a setting more, not another mechanism.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-19: initial decision

The text above. The whole step's plan was settled before its first line of code; what the implementation changes will
be recorded here.

<a id="r1"></a>

### R1 — 2026-12-19: what the clock's implementation settled

* The list of ratios, the triplets' among them; a ratio is kept as its own number (a division negative), not as its
  rank, so that one added later does not move those a patch holds.
* A position set right by each edge alone let a late edge give a pulse before it: the position now waits short of the
  next edge. A fast ratio then gives its last pulses on time and holds, rather than running into the next beat.
* Silence: four periods, then the clock is stopped, the period kept for the next start. A first version took every late
  edge for a start, so a clock more than four times slower than the last period, or than `BPM` had it guess, was never
  measured: only one start in a row is now.
* A reader gives a pulse every other tick at most. One asked for more owed ever more, and played at full speed for
  seconds once the clock was put right.
* The tempo shown is timed over a whole beat past four pulses a beat: four intervals of a clock at 24 read 119 and 120
  by turns, the ticks being a millisecond long.
* A reset of an external clock waits for the next edge: at once, it would have given a first pulse of its own, then
  another at the edge.
* `RST` is a pulse of 5 ms, `CONTOUR`'s `EOC`, rather than a level as long as the trigger that asked for it.
* The clock reads an applet's port as an input does, so it can keep a slot's port alive: `REPLACE` lists it, and
  `UNPLUG` puts `SOURCE` or `RESET` back to `INT` or `OFF`.
* `SHARED PARAMETERS` ends with `EXIT`, as every page of the global page's does (D-054).
* The exchanged types change with `InputSource`: the protocol was already at 18 for this step (D-050).

<a id="r2"></a>

### R2 — 2026-12-19: what the first kinds of cells settled

* **Times of their own rather than `CONTOUR`'s scale.** The entry moved that scale to `apps::common`. It counts in
  octaves, for a CV to bend a time by ratios, and reads `12.4 ms` where a gate's length is wanted round; a cell's times
  take no CV. `CONTOUR` keeps its scale, and nothing moves.
* **`App::number_bounds`**, with a default every applet takes but two. The `ParamSpec`'s bounds are the panel's, and a
  sweep does not always start there: `RATCHET`'s `PROB` goes from 0 under an input, `CATALYST`'s `PRIME` to the end of
  its bank. `FIRST` moves by octaves, so no voltage gives "100 ms more".
* **−9999 to 9999 rather than ±999.** `MORTAR`'s `DECAY` goes to 4000 ms. The right encoder turns a number as fast as it
  is large, so that one near 16 is not thrown into the hundreds.
* **The effect follows the kind** while nothing else was set. A cell is made from a submenu that reads it already, before
  anything says whether it gives a number; added by default, `LENGTH` at 8 would have read 24 once `G1` was turned to
  16. The host does it for every reader at once (`AssignPool::recount`): a first version left it to the open submenu,
  so a second sequencer put on the same free cell stayed at 24.
* **`NUM` apart from the levels.** Between `OFF` and `VOLT`, it set to 0, for the time of a detent, any setting about to
  be given an LFO: `NOTE` fell five octaves and came back.
* **An envelope heard each time it starts.** An `ENV` as it comes, on `CLKx4`, never falls under 1 V between two
  triggers: an input that waits for an edge heard the first and no other. Low for a tick to such an input, as the
  clock's readers already are, it gives every one, and `HOLD` past the period gives a gate that is renewed rather than
  one that never ends.
* **The free cell comes last**, after the ports: it is the rarest wanted, and in the middle it would have moved each
  port by one as a cell is made.
* **No page opens twice on the way back**, for two cells may read each other.
* **The clock follows a cell** as it follows a port: an envelope shapes a noisy trigger, and the loop it allows
  (`CLK` from a cell that reads `CLK`) is cut by the order of the tick.
* `IN` and `RESET` read the clock at a ratio, for which the right click of the routing page was taken by "back": the
  ratio has a line.

<a id="r3"></a>

### R3 — 2026-12-19: `S&H` and `VCA`

* **A level scales, a trigger opens.** `IN` reads one list of sources for both, and what a source is tells which it
  does: a jack `TR` and the clock are high or low, a port and a cell have a level. An `ENV` shapes the `SOURCE`, a
  port's 5 V gate opens it whole, and no mode is needed.
* **0 V and under shut it.** A bipolar LFO on `IN` opens it half of its cycle rather than turn the `SOURCE` over.
* **Within ±10 V**, what `VOLT` gives at most, so that a cell read through several others stays within the range every
  reader takes.
* **The delay of `S&H` is the applets'**, by the same function on the same bits: a note taken by a cell and a step
  taken by an applet, off one clock, are of one tick. Off a port it was first a tick behind, and a sequencer clocked by
  that port transposed each step by the CV of the step before.
* **`TRACK` does not wait.** Delayed, the fall of its gate left it following a CV already gone to the next step, which it
  then held. A gate is there for the CV to settle in; a short trigger is `SAMPLE`'s.
* **A level held is not a function that plays**: turning the `RATIO` of its `IN` used to drop it to 0 V, for half a
  minute on a slow clock.
* Held by two cells on one trigger, `G1` reading `G2` takes what `G2` held before it: a shift register, which the order
  of the cells gives for nothing. An applet's port taken on the trigger that steps the applet gives the step before, for
  the same reason; on the applet's own gate, the step that has just come, both being of one tick.

<a id="r4"></a>

### R4 — 2026-12-19: saved, and reached from the host

* **One written form for the patch and the protocol.** Each had its own at first, the same structure through two
  serialisers and two readers: 7.3 KiB of code for the lot, which left the ITCM under its warning (D-038). A record, its
  fields in order after their length, written and read in one place (`patch::record`), costs 4. Kinds and shapes are held
  by a number given in the code, which moving them in a list does not change. A patch written before a setting was added
  still reads; the protocol's version is raised all the same for a longer record, for a host that does not know the new
  setting would send the others back without it, and the module put it back to its default.
* **Whole settings rather than one field a request.** A cell's fields bound each other (a kind, its mode, its source);
  the host reads them, changes what is asked and sends them back, and the module takes all or nothing. It reads them just
  before: the web page first sent back what it had listed, and undid what the panel had changed since.
* **Texts of their own rather than the page's.** The page rounds a time to a tenth of a second and a rate to two digits;
  a file that did would not give back what it was saved from.
* **`RATIO` is not a field there.** A source names its own ratio, `CLKx4`, as an input's does; on the page it is a line
  because an encoder turns one value at a time. `rate=x4` likewise says `SYNC CLK` by itself; with a `SYNC` that says
  otherwise it is an error, for the one read last would win, and a file sorts them by name.
* **`S&H` is taken as `sh` too**, for a shell would split it.
* **A setting the kind does not have is an error**, rather than set out of sight: a file or a command that names `HOLD` on
  an LFO is mistaken about the cell.
* An input put on a cell from the host starts with the effect its kind calls for, as from the submenu: the tool reads the
  cells first.

<a id="r5"></a>

### R5 — 2026-12-19: opened by the right click, left by the left one

* The two clicks swap, with the rule every page and applet now follows (D-075). In the submenu, `CENTER`
  stays the right click's: picked, it is applied, and the cell's page opens from any other field.
* The ratio of a `CLK` row, which took the right click, is reached by the left encoder.
* `SHARED PARAMETERS` no longer ends with `EXIT` ([R1](#r1)): the left click leaves it.

<a id="r6"></a>

### R6 — 2026-12-19: a cell starts with `SET`, whatever it gives

Follows D-035's revision of the same day. An assignment no longer changes its effect with its cell's kind ([R2](#r2)), nor
does the host read the cells to know it ([R4](#r4)).

<a id="r7"></a>

### R7 — 2026-12-19: a number goes through the same operations

Follows D-035's revision of the same day. A number had `SCALE` alone, for a shift in volts meant nothing to it; an
operation counts in the setting's unit, so all four serve. The cell's page opens from the source's line only, where
[R5](#r5) had it open from any field but `CENTER`: on an operation, the right click goes to its value.

<a id="r8"></a>

### R8 — 2026-12-20: a number before and after its operations

Follows D-035's revision of the same day: `IN 16` and `OUT 8`, where a level has its traces; `=8` alone until then.

<a id="r9"></a>

### R9 — 2026-12-20: `RATIO` on the routing page too

Follows D-046's revision of the same day: a row of the routing page that reads the clock has the line `RATIO` a cell's
setting has, in place of a second place on the row.

<a id="r10"></a>

### R10 — 2026-12-20: `RATIO` tied to its setting

Follows D-046's revision of the same day. Reported in use on `G3`: between `IN` and `ATTACK`, `RATIO` read as one more
setting of the cell. An elbow now ties it to the line over it, and its name is set in from the others.

<a id="r11"></a>

### R11 — 2026-12-21: the page takes the name of the line that opens it

* The page `SHARED PARAMETERS` is titled `CLOCK & PARAMETERS`, as the line of `GLOBAL` that opens it (D-054), so
  that one name leads to one page. In `SETUP`'s `ENC CHORD` it reads `CLOCK&PARAMS`, the most of it the value column
  holds, and the screensaver `SCREENSAVER` rather than `SCR SAVER`.
* Asked for after an audit of the pages' names.

<a id="r12"></a>

### R12 — 2026-12-21: the page named by its cells

* The page is titled `CLOCK & CELLS`, as the line of `GLOBAL` that opens it (D-054, R13), and
  `SETUP`'s `ENC CHORD` names it `CLOCK&CELLS`: a cell is what the code, the guides and the web page call `G1` to
  `G8`, where a parameter is an applet's setting, and a cell gives an LFO or an envelope as well as a number.
* `cargo probe global` becomes `cargo probe cells`, `global` kept as another name for it; a patch file's tables
  become `[[cells]]`, `[[global]]` still read (D-050, R9). In the code, the variants that
  read a cell are `Source::Cell` and `InputSource::Cell`, no longer `Global`.
* Asked for after a review of the README's terms.

<a id="r13"></a>

### R13 — 2026-12-21: twelve cells

* The module has twelve cells, `G1` to `G12`, where it had eight. Asked for by the user.
* `CLOCK & CELLS` lists thirteen lines, which scroll and go round as the nine did (D-069). `G10` to `G12` take a
  column no wider than `CLK`; the longest source a submenu names, `G12:VOLT`, still leaves the arrow clear of `SRC`
  (D-035).
* A patch lists the cells it sets by their number: one of eight reads with `G9` to `G12` free, and a cell past the
  last of the firmware that reads it is passed over and counted, as an unknown kind is. Patch format 3 and the file's
  format 3 stay; the fullest patch, twelve cells at their fullest, still fits `RECORD_MAX` (D-060).
* No message changes its encoding, but `ListShared` answers twelve cells: protocol 24, so that a tool of 23 is told to
  update rather than name `G9` to `G12` `?`. The web page's codes for the clock's reset and ratios move past the
  twelve cells; they are the page's own, never stored.
* Measured (`cargo xtask size`, host benches; `docs/plan/avancement/douze-cellules.md`): the engine's static
  +368 bytes (four cells of 92), the deepest stack +72 bytes, 4 496 left; `.text` −204 bytes. Not yet measured on the
  module: a tick with twelve cells busy.

<a id="r-new-no-global-name"></a>

### R-new-no-global-name — 2026-12-22: `cells` alone

* `cargo probe global`, the cells' command's first name, kept as another name for `cells` by R12, is gone: the
  probe refuses it as any unknown command. A patch file's `[[global]]` goes with it (D-050,
  R-new-no-global-table). No release documented either name. Asked for by the user.
