# D-054 — Global settings page on a long press of `down`; `SETUP` out of the menu; `NOTHING` becomes `-`

| | |
|---|---|
| **Identifier** | D-054 |
| **Date** | 2026-12-21 (last revision, [R-new-cells-line](#r-new-cells-line)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | entry and implementation `5dd01b9` (branch `trigger-delay`); revisions: `1c7e63b` ([R1](#r1)), `4d52b0a` ([R2](#r2)); [R4](#r4): the entry `4660d6e`, the code `b276d2f` (branch `left-switch`); [R5](#r5): branch `left-ends`, with D-069; [R6](#r6): branch `screensaver`, with D-070; [R7](#r7): branch `shared-sources`, step 28; [R8](#r8): branch `shared-sources`, with D-075; [R9](#r9): branch `shared-sources`, with the end of the freeze (D-049); [R10](#r10): same branch, step 28; [R11](#r11): branch `panel-fixes`, with D-076; [R12](#r12): branch `panel-fixes`; [R-new-cells-line](#r-new-cells-line): branch `readme-v0.9` |
| **Relations** | revises D-046 (the long press of `down`, reserved since its revision of 2026-11-26 for an applet's options page), D-026 (`SETUP` an entry of the menu) and D-021 (the two-column menu, category `SYSTEM`); the global trigger delay of D-053 (revision of 2026-12-04) is a line of `SETUP`; the page opens the patches of D-060 and the calibration wizard of D-027; and the module's shared sources (D-074) |

## 1. Context

The delay of the trigger inputs (D-053) becomes a setting of the module, as squares-and-circles' `TRIG-In-Delay` is.
On 2026-12-04 a page of **global settings** was asked for, opened by a long press of `down`. It was to carry, later,
saving and loading a patch, and the way into `SETUP`, which therefore leaves the app menu. In the same change, the
empty applet `NOTHING` leaves the `SYSTEM` category, heads the menu as `-`, and its screen loses its title.

Needs that appeared since:

* saving and loading patches on the module arrived (D-060), and needed a way in ([R1](#r1));
* the calibration wizard, reached from `SETUP`, carried a draft of `SETUP` that was not saved ([R2](#r2));
* leaving the page took a long press of `down`, slower than a click; and the right encoder's click acted on lines
  the left encoder had picked, with nothing for the right encoder to choose ([R4](#r4));
* every page and applet got one rule for the two switches (D-075), which is not the one
  [R4](#r4) had chosen here ([R8](#r8));
* the left encoder over a list got one rule (D-069): a list on one screen goes round ([R5](#r5));
* a screensaver arrived (D-070), started by hand from the page ([R6](#r6));
* the module got a clock of its own, which belongs to no applet (D-074)
  ([R7](#r7)).

## 2. Options considered

**The gesture:**

* **a long press of `down`**, reserved since D-046 for an options page of the focused applet (`MELODY`'s rhythm);
* one more entry in the app menu;
* one more line in `SETUP`.

**`SETUP`:**

* left in the app menu;
* **reached from the global page only**, the power-up gesture `up` + `down` kept (D-026).

**Where the trigger delay is set:**

* a line of the global page, written to flash when the page closes if it changed;
* **a line of `SETUP`**, in its draft, under its `SAVE`.

**Where global settings are kept:** **written to flash with the system settings (`Settings`)**; part of the patch.

**`NOTHING`'s name:**

* `NOTHING` kept for the probe and the files, `-` in the menu only;
* **`-` everywhere**.

**`-` in the menu:**

* **a category of the left column with a single entry**, its right column empty;
* an entry of another category.

**The calibration wizard** ([R2](#r2)): a line of `SETUP`; **a line of the global page**.

**The left encoder at the ends of the page** ([R5](#r5)): stopping; **round**.

**Leaving the page:** a long `down` alone; a line `EXIT` too ([R4](#r4)); **the left click from any line, with no line for
it** ([R8](#r8)).

**Which switch acts on a line** ([R4](#r4), [R8](#r8)):

* **the right encoder's, everywhere**, the left one's leaving the page;
* the left encoder's where the left encoder picks a line that has no value for the right encoder to choose, the
  right one's then doing nothing;
* either.

## 3. Decision

**The gesture.** A long press of `down` opens the global settings page from an applet's screen; the left click alone
closes it, as every page ([R12](#r12), D-075). It opens at any time ([R9](#r9)). An applet's options page will need another gesture.

**The page** (`GlobalPage`, `Screen::Global`), titled `GLOBAL`:

* one line per entry, top to bottom: `CLOCK & CELLS` ([R10](#r10), [R-new-cells-line](#r-new-cells-line)),
  `PATCH SAVE/LOAD` ([R1](#r1)), `PATCH RESET` (D-060, revision of 2026-12-05), `SETUP`, `CALIBRATE`
  ([R2](#r2), [R3](#r3)), `SCREENSAVER` ([R6](#r6)), `VERSION` ([R11](#r11),
  D-076); seven lines, without scrolling;
* the left encoder picks a line, going round, as on every list on one screen (D-069,
  [R5](#r5)); a click of the right encoder acts on it, the left one's leaves the page
  ([R8](#r8));
* the left click goes back to the applet, from any line;
* `PATCH SAVE/LOAD` opens the page `PATCHES`, whose left click comes back here ([R1](#r1));
* `CLOCK & CELLS` opens the page of the same name (D-074), whose left click comes back
  here (D-074) ([R7](#r7));
* `SETUP` opens the system settings, whose `SAVE` goes back to the applet, and whose left click here
  ([R8](#r8));
* `CALIBRATE` opens the calibration wizard on the settings in force, which aborting restores and `SAVE` saves, as
  from the power-up gesture ([R2](#r2)); left without saving, it comes back here too;
* `SCREENSAVER` starts the screensaver, which any button stops, back to the applet (D-070,
  [R6](#r6));
* short presses of `up` and `down` do nothing there;
* the applets play on behind it.

**The trigger delay** is a line of `SETUP`, `TRIG DELAY`, up to 31 ms (D-053, D-055). It is in the screen's draft,
applied at once, kept and written to flash by `SAVE`, dropped by the left click.

**The switches** follow D-075, as on every page: the right one does the line, the left one leaves
([R8](#r8)).

**`SETUP` leaves the app menu** (`MenuEntry::Setup` and `MenuOutcome::OpenSetup` removed). The power-up gesture
`up` + `down` (safe mode) still opens it.

**`NOTHING` becomes `-` everywhere**: its name (`AppId::name`), hence the menu, the probe (`cargo probe select -`) and
the patch file (`app = "-"`). A file written before, with `app = "NOTHING"`, no longer loads that slot: the app is
reported unknown and skipped, which comes to the same, since a slot missing from the file takes `-`. Its screen has
no title.

**In the menu**, `-` is the first line of the left column (`Category::Empty`, in place of `SYSTEM`, which goes with
`SETUP`). Its right column is empty; a click of the right encoder empties the slot.

## 4. Why

* **A page of its own on a long press of `down` rather than an entry of the menu or of `SETUP`.** A global setting
  belongs to no applet, nor to the menu that picks them. The gesture was free, and mirrors the routing page's long
  press of `up`: it reaches the page without leaving the applet. An applet's options page will find another gesture.
* **The trigger delay in `SETUP` rather than on the global page.** It then has `SETUP`'s saving mechanism, a
  draft that `SAVE` keeps and the left click drops.
* **`-` everywhere rather than in the menu only.** `-` says the slot is empty without naming it as an app. A file
  that still says `NOTHING` loads as if the slot were missing, which gives the same result.
* **The right switch rather than the left one where the left encoder picks** ([R8](#r8)).
  [R4](#r4) had chosen the left one, which spares the hand a move to the other encoder. It made this page and three
  others act by the switch that enters nothing elsewhere; one rule everywhere is worth that move.
* **The left click rather than the long `down` alone, or a line `EXIT`** ([R8](#r8)). A click
  is quicker than a one-second press, which is why [R4](#r4) had added the line; from any line, it is quicker still.
* **Round rather than stopping at the ends** ([R5](#r5)). The page fits on one screen, so going
  round loses nothing; D-069 gives the rule.
* **The shared sources first rather than the patches** ([R7](#r7)). The clock and the
  cells are set while playing: a long `down` and a click reach them.
* **`CALIBRATE` on the page rather than in `SETUP`** ([R2](#r2)). The wizard then starts from the settings in force,
  and no longer carries an unsaved draft of `SETUP`.

## 5. What would change our mind

* The need for an applet's options page on the same gesture: one more gesture (a long press of an encoder), or a line
  of the global page that opens the focused applet's.
* A global page longer than the screen (more patch lines, MIDI): scrolling, as on the routing page.
* Old patch files to reload as they are: accept `NOTHING` as an alias of `-` when reading.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-04: initial decision

* A page of its own, opened and closed by a long press of `down`, one line per setting, `SETUP` its only line.
* A delay line on that page, written to `Settings` and to flash when the page closes, was considered; the delay went
  to `SETUP` instead, under its `SAVE` / `EXIT`.
* `NOTHING` kept for the probe and the files was considered; `-` everywhere was chosen.
* `SETUP` leaves the menu, `SYSTEM` goes with it, `-` heads the menu as `Category::Empty`.

<a id="r1"></a>

### R1 — 2026-12-05: `PATCH SAVE/LOAD` first on the page

* Saving and loading patches on the module arrive (D-060). The line `PATCH SAVE/LOAD` heads the page, `SETUP` below.
* A click opens the page `PATCHES`, whose `EXIT` comes back here; a long `down` and the menu chord close it.

<a id="r2"></a>

### R2 — 2026-12-05 (bis): `CALIBRATE` on the page

* `CALIBRATE` leaves `SETUP` for a line of the page, under `SETUP`.
* A click opens the wizard on the settings in force; aborting restores them, `SAVE` saves them, as from the power-up
  gesture (left encoder held). The wizard no longer carries an unsaved draft of `SETUP`.
* The text said three lines then.

<a id="r3"></a>

### R3 — 2026-12-06: four lines (recorded on consolidation)

* D-060's revision of 2026-12-05 added `PATCH RESET` under `PATCH SAVE/LOAD`. The page has four lines:
  `PATCH SAVE/LOAD`, `PATCH RESET`, `SETUP`, `CALIBRATE`. `CALIBRATE` is the fourth, not the third, and four lines
  still fit without scrolling (`crates/oc-core/src/global.rs`).

<a id="r4"></a>

### R4 — 2026-12-06: `EXIT` on the page; the left switch acts where the left encoder picks

* An `EXIT` line under `CALIBRATE` goes back to the applet, quicker than a long `down`; five lines.
* The lines of this page, `SAVE` and `EXIT` of `SETUP` (D-026), `EXIT` of `PATCHES` and the name editor's actions
  (D-060) take the left encoder's click, the right one's no longer acting there. The text said a click of the right
  encoder acted on a line of this page.
* `SETUP`'s trigger delay line reads `TRIG DELAY`, no longer `TRIG DLY`.

<a id="r5"></a>

### R5 — 2026-12-16: the left encoder goes round the page

* The left encoder over a list got one rule (D-069): stopping at the ends of a list shown a page at
  a time, round on one screen. This page fits on one screen: it goes round, `EXIT` one detent back from the first
  line. The text said the left encoder stopped at either end.

<a id="r6"></a>

### R6 — 2026-12-17: `SCREENSAVER` on the page

* A `SCREENSAVER` line above `EXIT` starts the screensaver (D-070); six lines still fit without
  scrolling. Its click, the left encoder's, leaves the page for the screensaver, which any button stops, back to the
  applet rather than to this page.

<a id="r7"></a>

### R7 — 2026-12-19: `CLOCK & SHARED PARAMETERS` heads the page

* A `CLOCK & SHARED PARAMETERS` line opens the shared sources' page, `SHARED PARAMETERS` (D-074). It is
  the first, above `PATCH SAVE/LOAD`, which [R1](#r1) had put there: the clock and the cells are set while playing, and
  a long `down` and a click reach them. What is saved with the patch still sits together, above what belongs to the module.
* Its name is the longest the page can show: the names start a pixel nearer the scroll track than on the
  engine's other pages.
* Seven lines: one more would need the page to scroll, a signal field 5 already names.
* It is not the only way to that page: a left click opens it from the routing page, on a row that reads the clock or a
  cell, and from the submenu of an assignment that reads a cell.

<a id="r8"></a>

### R8 — 2026-12-19: the right switch acts, the left one leaves

* Reverses [R4](#r4), whose rule this entry carried for `SETUP`, `PATCHES` and its name editor too. D-075
  now gives one for every page and applet, and says why.
* The left click leaves the page from any line, back to the applet, as a long `down` does. The line `EXIT` of
  [R4](#r4) has no use left and goes: six lines.
* `SETUP` and the wizard left without saving come back to this page, the line they were opened by still picked.
* Field 5's signal about the right switch's click missed goes: it acts again.

<a id="r9"></a>

### R9 — 2026-12-20: the page opens at any time

* The freeze, during which a long `down` did nothing, is gone (D-049).

<a id="r10"></a>

### R10 — 2026-12-20: `CLOCK & PARAMETERS`

* Asked for on use: the line `CLOCK & SHARED PARAMETERS` of [R7](#r7) filled the screen's
  width beside names of five to fifteen letters, and everything on this page is shared already. The page it opens keeps
  its title, `SHARED PARAMETERS`.
* The names start where the engine's other pages start theirs again: the pixel was lent to the longest name.

<a id="r11"></a>

### R11 — 2026-12-21: `VERSION`

* A seventh line, last, opens the page of what runs and what is stored (D-076); its left click comes back
  here.

<a id="r12"></a>

### R12 — 2026-12-21: a long `down` opens the page, and closes it no more

* A long `down` no longer closes the page, nor `SHARED PARAMETERS`, `PATCHES` and `VERSION`, nor opens it from the
  routing page; the menu chord closes none of them. The left click alone leaves (D-075, R5).

<a id="r-new-cells-line"></a>

### R-new-cells-line — 2026-12-21: `CLOCK & CELLS`

* The first line names the page it opens by what the cells are called everywhere else, the code, the guides,
  the probe and the web page (D-074): `CLOCK & CELLS` rather than `CLOCK & PARAMETERS`, a parameter being an
  applet's setting. Asked for after a review of the README's terms.
