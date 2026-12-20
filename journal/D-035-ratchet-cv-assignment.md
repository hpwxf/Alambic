# D-035 — CV input assignment submenu: a source, a mode, up to four operations

| | |
|---|---|
| **Identifier** | D-035 |
| **Date** | 2026-12-20 (last revision, [R-new-whole-line](#r-new-whole-line)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `6b10169` (this entry, plan, implementation in `RATCHET`); [R1](#r1) `0b5a9ee`; [R-new-ports-too](#r-new-ports-too): branch `shared-sources`, step 28; [R-new-submenu-left](#r-new-submenu-left): branch `shared-sources`, with D-new-encoder-switches; [R-new-no-center](#r-new-no-center), [R-new-set-first](#r-new-set-first): same branch, step 28; [R-new-op-chain](#r-new-op-chain), [R-new-traces](#r-new-traces), [R-new-fitted-scale](#r-new-fitted-scale), [R-new-own-scales](#r-new-own-scales), [R-new-whole-line](#r-new-whole-line): branch `shared-sources`, step 28 |
| **Relations** | replaces D-032's input choice (`--`, `CVn=`, `CVn+` on the right encoder's click) and keeps its mappings; integer computation (D-005); drawn with `gfx` / `text` (D-030); the mechanics moved to `oc_core::modulation` by D-036; later shaped by D-045, D-046, D-048, D-050, D-056 and D-059 ([R2](#r2)) |

## 1. Context

In D-032, a click on the right encoder made it turn through the chosen setting's input: `--`, `CV1=`..`CV4=` (the
setting follows the input), `CV1+`..`CV4+` (the input is added to the panel's value). The signal received was taken
as it came.

The need raised on 2026-11-18: a submenu, opened by that click, where one picks the input, sees its value live and
its bounds, sets a scale and a shift applied to the received signal, and picks its effect on the panel's value:
multiply (scale) or add (shift).

A need appeared while it was built: a signal received from −3.6 to +4.9 V, to be "used centred" on the setting.

## 2. Options considered

**Effects:**

* **`SET` / `ADD` / `MULT`**: D-032's following kept, multiplication added;
* `ADD` / `MULT` only.

**What the signal goes through before its effect** ([R-new-op-chain](#r-new-op-chain)):

* one formula, `clamp(cv × SCALE + SHIFT, MIN, MAX)`, its four fields always there, in that order;
* **up to four operations, `ADD`, `MULT`, `MIN`, `MAX`, in the order the player gives**, none at first.

**The effect an input starts with** ([R-new-set-first](#r-new-set-first)):

* `ADD`, so that the panel's value still counts;
* the source's own: `SET` for a port or a number, `ADD` for a jack or a level;
* **`SET`, whatever the source**.

**Bounds:**

* the minimum and maximum seen on the input, read only;
* settable bounds that clamp the signal;
* **both** (since [R-new-op-chain](#r-new-op-chain), a bound is an operation, `MIN` or `MAX`).

**Scope of what shapes the signal:**

* **per setting**, each its own;
* per CV input, shared by the settings that read it.

**Which signal is shown:**

* the raw signal received;
* the shaped signal, what the setting receives;
* **both** ([R-new-traces](#r-new-traces)).

**The range seen on the input:**

* everything since the submenu opened;
* a window of the last seconds, kept apart from what is drawn;
* **the range of what is drawn**, four seconds ([R-new-traces](#r-new-traces)).

**How the scale and shift are found** ([R-new-no-center](#r-new-no-center)):

* a function, `CENTER`, fits them to the range seen, so that the signal sweeps the setting end to end;
* **by hand**, from the range shown.

**Where the submenu is drawn** ([R-new-op-chain](#r-new-op-chain)):

* a frame over the applet's screen, which shows around it;
* **a frame over the whole screen**.

**How the signal is shown** ([R-new-traces](#r-new-traces)):

* two bars, `CV` and `VAL`, each with its frame and its axis, a line each;
* one gauge beside the source: the upper half of the one over the lower half of the other, an axis between them only
  where the signal has been ([R-new-op-chain](#r-new-op-chain));
* **two traces over the last seconds, before and after the operations**, their lowest and highest level
  written;
* the curve the operations draw, the signal after against the signal before, a point on it for the level now;
* two upright bars, the range before and the range after, joined end to end.

**The scale of the traces** ([R-new-fitted-scale](#r-new-fitted-scale), [R-new-own-scales](#r-new-own-scales)):

* fixed, 0 V in the middle: ±5 V, or ±10 V once the signal goes further;
* fitted to both together;
* as many volts a row for both, each around its own signal;
* **fitted to each signal on its own**, wherever 0 V falls.

**How the cursor shows** ([R-new-whole-line](#r-new-whole-line)):

* the field the right encoder turns, alone in inverse video;
* the line from end to end, then, on an operation's value:
  * the value dark in the lit line, as a ratio on the routing page (D-046);
  * the line framed, its value lit;
  * **the value alone lit**.

**What says that the right click goes on** ([R-new-whole-line](#r-new-whole-line)): nothing; a frame around the value; the
ring of an applet's setting without an input; **an arrow before the value**, which once on the value stays, goes, or
**gives way to one up and one down**.

**How the submenu closes** ([R2](#r2), [R-new-submenu-left](#r-new-submenu-left)):

* `down` or the right encoder's click;
* the right encoder's click only;
* **the left encoder's click**.

## 3. Decision

**The signal chain** (`crates/oc-core/src/modulation/mod.rs`, `modulation/ops.rs`): the signal goes through the
operations from the first to the last, each on what the one before gave, in integer millivolts; what comes out, `s`, is
kept within ±10 V; then the effect, `MODE` on the screen ([R-new-op-chain](#r-new-op-chain)):

* `SET`: the setting follows `s`, with D-032's mappings and its value at 0 V;
* `ADD`: `s` is added to the panel's value;
* `MULT`: the panel's value is multiplied by `s / 5 V`, then bounded like any value. 5 V leaves it unchanged, 0 V
  makes it zero.

**The operations** ([R-new-op-chain](#r-new-op-chain)), four at most per setting:

* `ADD` adds its value (±10 V); `MULT` multiplies by it (±2.00, negative inverts); `MIN` gives no less than it, `MAX` no
  more (±10 V);
* on a cell that gives a number (D-new-shared-sources), the values are in the setting's unit (±9 999, as a cell's) and the
  result is rounded to a whole one, within ±9 999 too;
* a value stays when the input goes from volts to a number or back, `+10.00V` becoming `+10`;
* one just picked changes nothing until its value is turned (`+0.00V`, `x1.00`, the two ends, which only a signal the
  operations before took past them meets); one picked over another starts so too, its value having another meaning.

**The input** is a CV jack or, since D-048, an instance's port, shaped the same way
([R-new-ports-too](#r-new-ports-too)). Whatever it is, it starts with `SET`, and an effect picked by hand stays from one
source to the next ([R-new-set-first](#r-new-set-first)).

**The submenu** is a frame over the whole screen ([R-new-op-chain](#r-new-op-chain)), one page:

* its top edge names the setting and the value a burst started now would take;
* at the left ([R-new-traces](#r-new-traces)), `SRC`, the source; `MODE`; then, under `MODIFIERS:`, a line per operation
  and after the last a blank one, `--`, until there are four. Three of them show at a time, the list scrolling to the one
  picked, its scroll bar always drawn. The values end on one vertical line, beside the signal;
* at the right, the signal over the last four seconds, `IN` as it comes and `OUT` once through the operations, each under
  its lowest and highest level. Each is drawn on its own scale, fitted to it
  ([R-new-fitted-scale](#r-new-fitted-scale), [R-new-own-scales](#r-new-own-scales)): its ends are multiples of 0.5 V, a
  volt apart at least, and 0 V is a dotted line when it falls between them. It follows an operation being turned, and a
  signal that widens, at once; it narrows only once what it made room for is 8 to 16 s old. A column holds the lowest and
  highest reading of 77 ms, so a pulse of a millisecond shows. For a cell that gives a number, the number is written in
  the trace's place, before and after;
* under them, the setting's value over its range, a cursor, and under `ADD` and `MULT` a stroke for the panel's own value;
* the left encoder picks a line, the right one turns it: on a line of operation, which one it is, or `--` for none. A line
  left blank above others is closed up once the encoder leaves it;
* the line picked is in inverse video from end to end ([R-new-whole-line](#r-new-whole-line)). An arrow before its value
  says that the right encoder's click goes on from there; on the other lines, and where the click does nothing, a cell
  during a freeze included (D-049), there is none;
* on an operation, that click goes to its value, then alone in inverse video, an arrow up and one down before it, and the
  left one's comes back to its line;
* on the source, the right encoder's click opens the page of the module's cell it reads, which the left one closes, back
  to the submenu; a jack or a port has no page;
* anywhere else, the left encoder's click closes the submenu ([R-new-submenu-left](#r-new-submenu-left)).

**On the main screen**, a setting's input reads as an operation on the panel's value: `+CVn`, `*CVn`, or `=CVn` alone
when the panel's value no longer counts.

**The range seen** is that of the columns drawn. The trace starts again when the submenu opens and when its source changes,
whoever changed it, the encoder or the probe. Back from another screen it goes on, older by the time spent there: the
columns no drawing saw stay empty. A freeze (D-049) starts it again, for it is the copy's, then holds it: the copy is given
no time, so the newest column takes in every reading.

**The assignments** live in the host's pool (D-056) and are saved with the patch (D-050), no longer with the applet
([R2](#r2)).

Usage: the root `README.md` (*Assigning an input*) and `crates/oc-core/src/apps/ratchet/README.md` (*CV inputs*).

## 4. Why

* **`SET` / `ADD` / `MULT` rather than `ADD` / `MULT` alone.** `SET` keeps D-032's following (`CVn=`).
* **`SET` at start rather than `ADD` or the source's own** ([R-new-set-first](#r-new-set-first)). Asked for on use, the
  reason not recorded. It also makes one rule for every source: the effect no longer changes under the player's hand as
  the list is walked or a cell changes its kind.
* **5 V for unity under `MULT` rather than another reference.** A unipolar envelope or LFO from 0 to 5 V then
  attenuates; an operation `MULT` changes the reference when needed.
* **Operations in the player's order rather than one formula** ([R-new-op-chain](#r-new-op-chain)). Asked for on use. An
  input taken as it comes, the common case, shows one blank line where the formula showed four neutral fields. A signal
  can be bounded before it is scaled as well as after.
* **Four operations.** Asked for; they are also the formula's four fields, so every older assignment still fits.
* **Both kinds of bounds rather than one.** Not recorded at the time.
* **Per setting rather than per input.** Two settings reading the same input with different scales is the use case:
  an LFO that speeds the burst up and lowers its count.
* **Both signals rather than one** ([R-new-traces](#r-new-traces)). Asked for on use, with the levels of each: one beside
  the other, they show what the operations do, a swing halved by its levels or a crest cut by its drawing. A first version
  showed the raw signal alone, on which a `SCALE` of 0.5 changed nothing.
* **The last seconds rather than everything since opening.** A first version kept everything: after an LFO went from
  a sine to a narrower square on the same input, the range stayed the sine's. Four seconds hold a whole cycle of an
  LFO down to 0.25 Hz.
* **By hand rather than by `CENTER`** ([R-new-no-center](#r-new-no-center)). Asked for on use, the reason not
  recorded. What it took goes with it: a field of the submenu, the right click there, a message of the probe and a
  collection of readings on the web page.
* **The whole screen rather than a frame over the applet's** ([R-new-op-chain](#r-new-op-chain)). Asked for on use.
* **Two traces rather than a curve or two upright bars** ([R-new-traces](#r-new-traces)). Asked for on use, on mock-ups
  of the three, for something useful and visual in the right half of the page, which the gauge left empty. The traces
  alone show the rhythm of the signal; the curve says what the operations do to any signal, but not what this one does;
  the bars hold no shape either.
* **`SRC` rather than `SOURCE`.** The longest source, `G8:VOLT`, would touch the label and leave the arrow no room.
* **The whole line lit rather than the field alone** ([R-new-whole-line](#r-new-whole-line)). Asked for on use: the page
  read unlike the applets' lists, whose picked line is lit from end to end.
* **An arrow before the value.** Asked for on use: nothing hinted that a click of the right encoder reaches an operation's
  value. A frame touches the letters, and the ring reads as a letter and already means a setting without an input.
* **The value alone lit once reached.** The cursor is seen to move to the right. Dark at the end of a line otherwise lit, as
  on the routing page, where the line goes on after it, the value reads as what is not picked. A framed line sticks to
  its letters. The arrows up and down, asked for on the mock-ups, say that the right encoder now turns.
* **A fitted scale rather than ±5 V or ±10 V** ([R-new-fitted-scale](#r-new-fitted-scale)). Asked for on use, to see the
  details: the module's inputs read −3.3 to +6.7 V, which ±5 V does not hold, and ±10 V drew on half of the 15 rows.
* **One scale each rather than one for both** ([R-new-own-scales](#r-new-own-scales)). Asked for on use. Each signal fills
  its height whatever the operations make of the other, where a common scale leaves each a part of it once an `ADD` sets
  them far apart, and little to the one a `MULT` makes small. In return, an `ADD` or a `MULT` shows in the levels written
  and in where 0 V is dotted, no longer in the height. As many volts a row for both would have kept a halved swing half as
  high; it was offered, and a scale each was the answer.
* **Steps of 0.5 V, and a volt at least.** An exact fit would move the whole trace with every crest a little higher than
  the last, and draw the noise of a steady level from top to bottom.
* **A scale that narrows late.** Fitted to the four seconds drawn, it follows a slower signal up and down: computed for a
  triangle of 10 s over the inputs' range, 93 changes in 20 s, against about 3, 6 at most.
* **Three operations in sight rather than four** ([R-new-traces](#r-new-traces)). `MODIFIERS:` takes a line, and the
  list scrolls.
* **`MODE` always shown.** The request hides it for a setting that is on or off; none of those takes an input
  (`every_assignable_setting_is_a_number`).
* **The left encoder's click rather than the right one's, or `down`** ([R-new-submenu-left](#r-new-submenu-left)). `up`
  and `down` belong to the panel since D-046 ([R2](#r2)); the right one's opened the submenu and closed it, where every
  page now has one switch for the way in and the other for the way out (D-new-encoder-switches).

## 5. What would change our mind

* `MULT` with 5 V for unity unsuited in practice (8 V envelopes, bipolar LFOs): change the reference, or make it
  settable.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-18: initial decision

* `SET` / `ADD` / `MUL`, both kinds of bounds, scale and shift per setting, a one-page submenu over `RATCHET`'s
  screen; `CENTER` added on request in the same lot.
* Inputs `--`, `CV1`..`CV4`; `down` or the right encoder's click closed the submenu, `up` still fired a burst.
* Not persistent, like `RATCHET`'s other settings (D-032).
* Signals then: encoder steps too coarse or too fine (acceleration, or variable steps); the need to keep
  assignments across power-down (the persistent settings, D-028).

<a id="r1"></a>

### R1 — 2026-11-18: mechanics shared (D-036)

The code moves out of `apps/ratchet` into `oc_core::modulation` (`Assign`, `Effect`, the range seen, `CENTER`, the
editor and its drawing), for other applets. The behaviour does not change.

<a id="r2"></a>

### R2 — 2026-12-06: later decisions applied (recorded on consolidation)

Changes made by other decisions without a revision of this entry:

* D-046 (2026-11-24, `527f0bc`): `up` and `down` go to the panel. The submenu closes on the right encoder's click
  only; `RATCHET` bursts by hand on the left encoder's click.
* D-048 (2026-11-27): the input may be a port of another instance, named `1:NOTE`; it assigns the setting strictly,
  and the scale, shift, bounds and effect act on nothing then.
* D-050 (2026-11-27) and D-056 (2026-12-05): assignments are saved in the patch and kept in the host's pool, out of
  the applet's state. The signal "keep assignments across power-down" is obsolete.
* D-059 (2026-12-05): the right encoder accelerates on the numeric fields. The signal "steps too coarse or too
  fine" is obsolete.

<a id="r-new-ports-too"></a>

### R-new-ports-too — 2026-12-19: the fields act on a port too

Follows D-048's revision of the same day: a port's signal goes through `SCALE`, `SHIFT`, `MIN`, `MAX` and `EFFECT` as a
jack's does, the applet's own ports included. Picked on an input left as it was, a port takes `SET` and a jack `ADD`
(`Assign::plugged`).

<a id="r-new-submenu-left"></a>

### R-new-submenu-left — 2026-12-19: closed by the left click

* The left click closes the submenu, the right one opens what its input reads (D-new-encoder-switches): the two were the
  other way round. `CENTER` stays on the right click, as an action.
* Both act on the release: the right one because a long press is the freeze (D-049), the left one so that the applet
  under the submenu never sees it down (`CONTOUR`'s gate by hand).

<a id="r-new-no-center"></a>

### R-new-no-center — 2026-12-19: `CENTER` goes

* Asked for on use, with the page of operations that takes the submenu's place next. `CENTER` set `SCALE` and `SHIFT` so
  that the range seen swept the setting end to end; it goes from the submenu, `cargo probe assign --center` and the web
  page, with `Assign::center`, `usable_range` and the signal that sweeps a parameter from the probe's `Assign` reply
  (protocol 19).
* 1 596 B of `.text` back, no RAM: the range seen stays, for the bar.
* The right click has one meaning in the submenu: it enters the cell the input reads.

<a id="r-new-set-first"></a>

### R-new-set-first — 2026-12-19: every input starts with `SET`

* Asked for on use, with the page of operations that takes the submenu's place next. A jack and a level started with
  `ADD`, a port and a number with `SET` ([R-new-ports-too](#r-new-ports-too), D-new-shared-sources).
* `Assign::NONE` is `SET`; `Assign::plugged` keeps everything but the source. An input taken away with nothing but its
  effect set goes back to `NONE`, and frees its place in the pool.
* What guessed the effect goes: `AssignPool`'s following of a cell that changes its kind, and the same on the host, which
  read the cells for it. The probe's `Assign` reply no longer says whether a parameter takes a number (protocol 20).
* A patch or a file keeps the effects it was saved with; both write every one of them.

<a id="r-new-op-chain"></a>

### R-new-op-chain — 2026-12-19: a page of its own, up to four operations in the player's order

* Asked for on use. `SCALE`, `SHIFT`, `MIN` and `MAX`, four fields in a fixed order, become operations: `MULT`, `ADD`,
  `MIN`, `MAX`, each as many times as wanted up to four in all, in the order chosen. `EFFECT` reads `MODE`, and its `MUL`
  `MULT`.
* The right click no longer opens a cell's page from any field ([R-new-no-center](#r-new-no-center)) but from the source
  alone: on an operation it goes to the value.
* The values turn as the fields' did, over the same ranges: a factor by 0.05, a shift by 0.05 V, a bound by 0.10 V. Whole
  units are new, ±9 999 as a cell's numbers: ±300 was first tried, and `ACIDITY`'s `VCA DECAY` goes to 3 100 ms; ±4 000
  then left `MAX`, just picked, under a cell's largest numbers. What comes out is held to the same ±9 999: four `MULT x2`
  overflowed `RATCHET`'s `COUNT`, which stopped the module.
* A patch saved before keeps its sound (D-060, [R-new-format-three](D-060-patch-slots-on-the-module.md#r-new-format-three)):
  its formula becomes `MULT`, `ADD`, `MIN`, `MAX`, only those that changed something.
* Tests: `crates/oc-core/tests/modulation.rs`.

<a id="r-new-traces"></a>

### R-new-traces — 2026-12-20: the signal before and after, over the last seconds

* Asked for on use: the source and the operations named as such, the operations in a list that scrolls, and in the right
  half, left empty by the gauge of [R-new-op-chain](#r-new-op-chain), the signal with its lowest and highest level before
  and after the operations. Three drawings were mocked up with the firmware's fonts; the traces were picked.
* The trace is kept in the render cache (D-071, [R-new-page-trace](D-071-render-cache.md#r-new-page-trace)) as the signal
  comes: `OUT` is computed at the drawing, and the whole of it follows an operation being turned.
* The readings go on being taken on every tick, by the submenu in its applet; the window of 2 s apart from the drawing
  goes, and `RATCHET`'s `observed` with it.
* A level is rounded to its nearest row: rounded down, a 0 V read 2 mV under would have moved a row.
* Tests: `crates/oc-core/tests/input_page.rs`, `crates/oc-core/src/modulation/trace.rs`.

<a id="r-new-fitted-scale"></a>

### R-new-fitted-scale — 2026-12-20: the traces fill their height

* Asked for on use: the scale was ±5 V, or ±10 V once either signal went past ±5.25 V, so that an input swinging over the
  whole range of the jacks, −3.3 to +6.7 V, kept half the height. It now takes nearly all of it.
* 0 V is no longer always in sight: a level that never comes near it is drawn without its dotted line, the levels written
  above saying where it is.
* A level up to 50 mV past a step counts as on it, so that a steady 3 V, read a little either side, does not change the
  scale. A signal smaller than a volt is drawn about the middle.
* The trace keeps, beside its columns, what was read in the stretch of 8 s under way and in the one before
  (`Trace::reach`): the scale makes room for both. The levels written stay those of the columns. Reopening the page, or
  changing its source, fits the scale anew.
* Tests: `a_signal_fills_the_height_whatever_its_range`, `both_signals_share_one_scale` (gone with
  [R-new-own-scales](#r-new-own-scales)),
  `a_steady_level_is_a_still_line_in_the_middle`, `a_signal_slower_than_the_page_does_not_shake_the_scale`
  (`crates/oc-core/tests/input_page.rs`).

<a id="r-new-own-scales"></a>

### R-new-own-scales — 2026-12-20: a scale for each trace

* Asked for on use, on reading what the scale common to `IN` and `OUT` cost: the same rules as in
  [R-new-fitted-scale](#r-new-fitted-scale), applied to each signal on its own.
* Test: `each_signal_has_its_own_scale` (`crates/oc-core/tests/input_page.rs`), in place of
  `both_signals_share_one_scale`.

<a id="r-new-whole-line"></a>

### R-new-whole-line — 2026-12-20: the line picked lit whole, an arrow where the click goes on

* Asked for on use, both. Six ways to show them were drawn on the page with the firmware's fonts.
* The arrow stands where the right encoder's click does something, the source included when it is a cell of the module
  (D-new-shared-sources). What the encoders do does not change.
* A bound kept from a number when the input turns to volts is written without decimals from 100 up (`-9999V`): with them it
  ran into the operation's name.
* Tests: `the_cursor_is_the_whole_line_then_the_value_alone`, `an_arrow_shows_where_the_right_click_goes_on`
  (`crates/oc-core/tests/input_page.rs`).
