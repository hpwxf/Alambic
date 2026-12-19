# D-035 — CV input assignment submenu: scale, shift, bounds, effect

| | |
|---|---|
| **Identifier** | D-035 |
| **Date** | 2026-12-19 (last revision, [R-new-set-first](#r-new-set-first)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `6b10169` (this entry, plan, implementation in `RATCHET`); [R1](#r1) `0b5a9ee`; [R-new-ports-too](#r-new-ports-too): branch `shared-sources`, step 28; [R-new-submenu-left](#r-new-submenu-left): branch `shared-sources`, with D-new-encoder-switches; [R-new-no-center](#r-new-no-center), [R-new-set-first](#r-new-set-first): same branch, step 28 |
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

* **`SET` / `ADD` / `MUL`**: D-032's following kept, multiplication added;
* `ADD` / `MUL` only.

**The effect an input starts with** ([R-new-set-first](#r-new-set-first)):

* `ADD`, so that the panel's value still counts;
* the source's own: `SET` for a port or a number, `ADD` for a jack or a level;
* **`SET`, whatever the source**.

**Bounds:**

* the minimum and maximum seen on the input, read only;
* settable bounds that clamp the signal;
* **both**.

**Scope of scale and shift:**

* **per setting**, each its own;
* per CV input, shared by the settings that read it.

**What the signal bar shows:**

* the raw signal received;
* **the shaped signal**, what the setting receives.

**The range seen on the input:**

* everything since the submenu opened;
* **a sliding window** of the last seconds.

**How the scale and shift are found** ([R-new-no-center](#r-new-no-center)):

* a function, `CENTER`, fits them to the range seen, so that the signal sweeps the setting end to end;
* **by hand**, from the range the bar shows.

**How the submenu closes** ([R2](#r2), [R-new-submenu-left](#r-new-submenu-left)):

* `down` or the right encoder's click;
* the right encoder's click only;
* **the left encoder's click**.

## 3. Decision

**The signal chain** (`crates/oc-core/src/modulation/mod.rs`): `s = clamp(cv × SCALE + SHIFT, MIN, MAX)`, in integer
millivolts, then the effect:

* `SET`: the setting follows `s`, with D-032's mappings and its value at 0 V;
* `ADD`: `s` is added to the panel's value;
* `MUL`: the panel's value is multiplied by `s / 5 V`, then bounded like any value. 5 V leaves it unchanged, 0 V
  makes it zero.

**The fields**, per setting that takes an input: `INPUT`, `SCALE` (−200 % to +200 %, negative inverts), `SHIFT`
(±10 V), `MIN` and `MAX` (±10 V, `MIN` never above `MAX`), `EFFECT`. With no input, the shaping is neutral (100 %,
0 V, ±10 V) and the effect `SET`. Steps and drawing are in `modulation`.

**The input** is a CV jack or, since D-048, an instance's port, shaped the same way
([R-new-ports-too](#r-new-ports-too)). Whatever it is, it starts with `SET`, and an effect picked by hand stays from one
source to the next ([R-new-set-first](#r-new-set-first)).

**The submenu** is a frame over the applet's screen, one page:

* its top edge names the setting and the value a burst started now would take;
* the input, scale and shift read as a formula, the bounds on one line, the effect on the third;
* a `CV` bar shows the shaped signal, the raw signal and the range seen; a `VAL` bar shows the setting's
  modulation over its whole range;
* the left encoder picks a field, the right one turns it; the left encoder's click closes it
  ([R-new-submenu-left](#r-new-submenu-left));
* the right encoder's click opens the page of the module's cell the input reads, from any field
  ([R-new-no-center](#r-new-no-center)), which the left one closes, back to the submenu; a jack or a port has no page. For a cell that gives a
  number, the submenu has `INPUT`, `SCALE` and `EFFECT` alone (D-new-shared-sources).

**On the main screen**, a setting's input reads as an operation on the panel's value: `+CVn`, `*CVn`, or `=CVn` alone
when the panel's value no longer counts.

**The range seen** is the minimum and maximum over two slices of 2 s, the current and the previous one; it is reset
when the submenu opens and when the input changes.

**The assignments** live in the host's pool (D-056) and are saved with the patch (D-050), no longer with the applet
([R2](#r2)).

Usage: the root `README.md` (*Assigning an input*) and `crates/oc-core/src/apps/ratchet/README.md` (*CV inputs*).

## 4. Why

* **`SET` / `ADD` / `MUL` rather than `ADD` / `MUL` alone.** `SET` keeps D-032's following (`CVn=`).
* **`SET` at start rather than `ADD` or the source's own** ([R-new-set-first](#r-new-set-first)). Asked for on use. One
  rule for every source, where the effect changed under the player's hand as the list was walked or a cell changed its
  kind; nothing is lost on the way, an effect picked by hand no longer being taken for a default.
* **5 V for unity under `MUL` rather than another reference.** A unipolar envelope or LFO from 0 to 5 V then
  attenuates; `SCALE` changes the reference when needed.
* **Both kinds of bounds rather than one.** Not recorded at the time.
* **Per setting rather than per input.** Two settings reading the same input with different scales is the use case:
  an LFO that speeds the burst up and lowers its count.
* **The shaped signal rather than the raw one on the bar.** A first version showed the raw signal: a `SCALE` of 0.5
  changed nothing on it.
* **A sliding window rather than everything since opening.** A first version kept everything: after an LFO went from
  a sine to a narrower square on the same input, the range stayed the sine's. A slice of 2 s holds a whole cycle of an
  LFO down to 0.25 Hz.
* **By hand rather than by `CENTER`** ([R-new-no-center](#r-new-no-center)). Asked for on use, the reason not
  recorded. What it took goes with it: a field of the submenu, the right click there, a message of the probe and a
  collection of readings on the web page.
* **A frame over the screen rather than a page of its own.** It shows that the submenu is an overlay of the
  applet's screen.
* **The left encoder's click rather than the right one's, or `down`** ([R-new-submenu-left](#r-new-submenu-left)). `up`
  and `down` belong to the panel since D-046 ([R2](#r2)); the right one's opened the submenu and closed it, where every
  page now has one switch for the way in and the other for the way out (D-new-encoder-switches).

## 5. What would change our mind

* `MUL` with 5 V for unity unsuited in practice (8 V envelopes, bipolar LFOs): change the reference, or make it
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
