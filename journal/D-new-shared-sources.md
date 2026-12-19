# D-new-shared-sources — Shared sources: a global clock, and eight cells any input can read

| | |
|---|---|
| **Identifier** | D-new-shared-sources |
| **Date** | 2026-12-19 |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Commits** | branch `shared-sources`, step 28 |
| **Relations** | read through D-048's `Source` and `InputSource`, and D-035's `Assign`; the assignment submenu's state in the applet, its request to open a cell in the host's pool (D-056); the trigger delay applied once, at the reader's input (D-053), but for `S&H`, which pairs an edge with a CV converted after it (D-055); the page from `GLOBAL` (D-054); kept in the patch (D-060) and its file (D-050); `CONTOUR`'s time scale shared (D-066, D-052); the left encoder's lists (D-069); no page during a freeze (D-049) |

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

## 3. Decision

**A shared source** belongs to the module, not to an applet: the clock `CLK`, its reset `RST`, and eight cells `G1` to
`G8` (`oc_core::shared`). An assignment reads a cell (`Source::Global`); an input port reads the clock at a ratio, its
reset, or a cell (`InputSource::Clock`, `ClockReset`, `Global`).

**The clock** (`shared::clock`):

* `SOURCE` is `INT` or anything a trigger input reads; `BPM`, 30 to 300, sets the internal one; `PPB` (1, 2, 4, 8,
  24) says how many pulses of an external clock make a beat; `RUN` starts and stops it; `RESET` reads a trigger, or
  nothing;
* a beat is a quarter note, so `CLKx4` is a sixteenth; the ratios go from `/64` to `x24`;
* the position is an integer, without drift, common to every ratio, so they share their phase;
* an external clock gives the period (`Tempo`), and each edge sets the position right; without edges the clock
  stops;
* a reader is high for half of its period; it counts its own pulses, so a beat gives exactly the pulses its ratio
  asks for, whatever the jitter.

**A cell** (`shared::cell`) is one of:

| Kind | Gives | Settings |
|---|---|---|
| `OFF` | nothing: not offered | |
| `NUM` | a number, −999 to 999 | |
| `VOLT` | a level, ±10 V | |
| `LFO` | 0 to 5 V, or ±5 V | shape, rate (free or a ratio of `CLK`), `RESET`, polarity |
| `ENV` | 0 to 5 V | `IN`; `MODE TRIG`: attack, hold, decay, from an edge; `MODE GATE`: attack, decay, sustain, release, while the gate is high |
| `S&H` | its `SOURCE`, held | `SOURCE`, `IN`; `MODE SAMPLE`: taken on an edge; `MODE TRACK`: followed while `IN` is high, then held |
| `VCA` | its `SOURCE` times `IN` | `SOURCE`, `IN`: a trigger or the clock opens or shuts it (0 V shut), the level of a port or a cell scales it, 5 V being one |

* `IN` reads what a trigger input reads: a jack, the clock, its reset, a port, another cell. `SOURCE` reads a CV jack,
  a port, or another cell that gives a level.
* `NUM` is applied in the setting's unit: the host converts it through the setting's sweep and bounds
  (`App::assign_sweep`, `ParamSpec`), so no applet changes. It is offered to settings that are whole numbers only,
  with `SCALE` and `EFFECT` alone: `G1 x0.50` gives 8 steps where the other sequencer has 16.
* `S&H` takes the trigger delay on its `IN`, to pair an edge with a CV converted after it. The other kinds answer at
  once: read as a gate, they are delayed once, at the reader's input.
* The time scale is `CONTOUR`'s, moved to `apps::common`.

**Order within a tick:** the clock, then `G1` to `G8`, then the slots in the order of their links (D-048). The clock
and the cells reach the applets within the tick. A cell reads an applet's port as of the previous tick, a cell before
it on this tick, itself and those after it on the previous one.

**On the panel:**

* the global page opens `SHARED`: a line for the clock and one per cell. The left encoder picks, the right one turns
  the main value;
* the **left click opens the source read**, wherever `CLK` or a cell is named: in the assignment submenu, on a row of
  the routing page, on a cell's `IN` or `SOURCE`, on `SHARED`. The right click closes it and goes back to the very
  place it was opened from, the submenu still open on its setting;
* the inputs offered end with the first free cell, `G3:NEW`, so that a cell is made from where it is needed;
* the submenu is the applet's, so it asks through the host's pool (`AssignPool`), which the engine reads after the
  update. The left click no longer fires `RATCHET`'s burst while its submenu is open;
* on the routing page, the right click on a `CLK` row gives the right encoder to the ratio, then back;
* during a freeze the gesture does nothing, as for every other page (D-049).

**In a patch:** the clock and the cells are saved with it, each with its length, so that a kind or a setting a
firmware does not know is passed over and counted, and one that is missing takes its default. `PATCH RESET` gives
`INT`, 120 BPM and every cell `OFF`.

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
* **`S&H` and `VCA` as cells rather than a trigger input in each assignment.** The submenu has seven fields already;
  and a CV sampled once is wanted by several settings, the same value for each.
* **The page opened from where a cell is read rather than from `GLOBAL` alone.** Setting a modulation goes back and
  forth between its depth, in the submenu, and its source. A copy of the settings in each submenu would be the popup
  again.
* **The left click rather than the right one.** The right click closes the submenu, or applies `CENTER`.
* **Cells before the slots rather than among them.** A link order per cell would add eight nodes to the graph for a
  tick saved on a modulation; the clock and an envelope started by a jack reach the applets on the tick as it is.
* **In the patch rather than in the system settings.** A patch that reads `G1` means nothing without it.

## 5. What would change our mind

* Eight cells running short: more of them, or a function of its own in the assignment for the simplest (a slew).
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
