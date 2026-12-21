# D-069 — The left encoder over a list: round on one screen, stopping at the ends across pages

| | |
|---|---|
| **Identifier** | D-069 |
| **Date** | 2026-12-21 (last revision, [R-new-saver-list](#r-new-saver-list)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `left-ends`: this entry, the tests and the code in one commit; `Walk::stopping` for `REPLACE` in a later one; [R1](#r1): branch `shared-sources`, step 28; [R2](#r2): branch `panel-fixes`; [R-new-saver-list](#r-new-saver-list): branch `screensaver-auto` |
| **Relations** | revises D-054 (the global page stopped at its ends, [R5](D-054-global-settings-page.md#r5)); keeps D-046's routing page going round, and D-026's `SETUP`; holds for every applet's settings (D-032, D-033, D-037, D-047, D-051, D-058, D-061, D-062, D-066, D-068) |

## 1. Context

The left encoder picks a line in a list: an applet's settings, a page of the engine, a submenu. What it did past
either end was each list's own choice:

* `RATCHET`, `MELODY`, `NOTES`, `RHYTHM`, `RECORDER` and `CATALYST` went round their settings, shown a page at a
  time: a detent past the last page showed the first;
* `SUPERSAW`, `ACIDITY`, `ENTROPIC` and `CONTOUR`, paged too, stopped at either end, and `TONE`, on one page, too;
* `SETUP` and the routing page, one list scrolling on one screen, went round; so did `DIAGNOSTIC`'s channels, the
  menu's columns and the assignment submenu, on one screen;
* `GLOBAL`, on one screen, stopped; so did `PATCHES`, scrolling on one screen, and its name editor.

Each wrote its own arithmetic: six copies of a function going round, seven clamps written in place.

The request (2026-12-16): a list shown a page at a time does not go round; a list on one screen may, scrolling or
not, and `SETUP` goes on doing so, since it finds its last line one detent back from the first: `EXIT` then, `SAVE`
since ([R1](#r1)).

## 2. Options considered

**A list shown a page at a time:**

* round, as six applets did;
* **stopping at either end**, as four did.

**A list on one screen, scrolling or not:**

* stopping at either end;
* **round**;
* each list's own choice.

**Where the rule lives:**

* in each list, a comment saying which;
* **one type, `oc_core::walk::Walk`**, made from the list's length and, for a paged one, its pages.

## 3. Decision

* **Paged: stopping.** A list the screen shows a page at a time stops at its first and its last line. Every
  applet's settings are such a list as soon as they take more than one page.
* **One screen: round.** A list on one screen goes round, whether all its lines show at once (`TONE`, `GLOBAL`,
  `DIAGNOSTIC`'s channels, the name editor, the assignment submenu, the menu's columns) or it scrolls under a fixed
  title (`SETUP`, `PATCHES`, the routing page).
* **One type.** `Walk::paged(len, pages)` goes round for one page and stops for more; `Walk::round(len)` goes round;
  `Walk::stopping(len)` stops, for a view the left encoder scrolls (`REPLACE`, below).
  `Walk::moved(at, detents)` is the line `detents` from `at`. Every list the left encoder picks a line in takes one,
  and so does `common::steps::wrapped`, for what goes round by nature (below). `ENTROPIC` and `CONTOUR`, whose rows
  depend on a setting, always fill their three pages.
* Out of the rule:
  * what goes round by nature: a step of a loop in the sequence editors, a value of the right encoder such as
    `ROOT`;
  * a list of names the right encoder steps through, which stops at its ends through `Walk::stopping`
    ([R2](#r2)): `REPLACE`'s choice, `PATCHES`' action, the input and the effect of the assignment
    submenu, `SETUP`'s `ENC CHORD` and `SCR SAVER` ([R-new-saver-list](#r-new-saver-list));
  * `GFX DEMO`, whose left encoder turns its five pages themselves, round;
  * `REPLACE`, whose left encoder scrolls a view of the links and picks no line: it stops at the ends, through
    `Walk::stopping`.

## 4. Why

* **A list of names the right encoder steps through stopping rather than going round**
  ([R2](#r2)). Its value is set, not picked by a highlight that stays in view: past the last, the
  first would come back unannounced, and a fast turn lands at the end it went to. Three such lists stopped already,
  each by a copy of its own; `ENC CHORD` went round.
* **Stopping rather than round across pages.** A detent past the last page showing the first changes the whole
  screen: the eye loses the line it was on, and a fast turn lands anywhere. Stopping keeps a fast turn at the end it
  went to.
* **Round rather than stopping on one screen.** The whole list stays in view, so going round loses nothing, and the
  last line, `SAVE` in `SETUP`, is one detent back from the first.
* **One type rather than a rule in each list.** The choice is made once from what the list is, so a new applet or
  page that takes it cannot drift from it (`AGENTS.md` says to), and the copies going round go.
* **`GFX DEMO` round rather than stopping.** Its pages are the list itself, not settings spread over pages: there is
  no line to lose, and the demo of the primitives is a tool for whoever writes an applet, who turns through it.
* **`REPLACE` stopping rather than round.** Its left encoder moves a view, not a highlight: going round would swap the
  rows in view for the first ones with no highlight to follow, and a fast turn would land anywhere.

## 5. What would change our mind

* A paged list long enough that reaching its last line takes too many detents: a click to jump to it, rather than
  going round.
* Use showing a stop at the end of a paged list read as a frozen encoder: a mark on the screen at either end.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-16: initial decision

* Paged lists stop at either end; lists on one screen go round, `GLOBAL` included; one type, `Walk`.

<a id="r1"></a>

### R1 — 2026-12-19: the last line of `SETUP` is `SAVE`

* `EXIT` goes from every page (D-075). The rule stands; what a detent back from the first line finds is
  now `SAVE` in `SETUP`, and the last slot in `PATCHES`.

<a id="r2"></a>

### R2 — 2026-12-21: a list of names the right encoder steps through stops

* `SETUP`'s `ENC CHORD`, which went round, stops at `ROUTING` and `PATCHES`. `REPLACE`'s choice, `PATCHES`' action and
  the assignment submenu's input and effect, which stopped each through a copy of its own, take `Walk::stopping`.
* Asked for after an audit of the pages.
* Test: `setup_walks_the_pages_the_chord_may_open` (`crates/oc-core/tests/encoder_chord.rs`).

<a id="r-new-saver-list"></a>

### R-new-saver-list — 2026-12-21: `SCR SAVER` stops too

* `SETUP`'s new line, the screensaver's delay (D-026,
  [R-new-saver-line](D-026-system-settings-screen.md#r-new-saver-line)), is a list of names the right encoder steps
  through: it stops at `OFF` and `60 MIN`, through `Walk::stopping`.
* Test: `the_screensaver_s_delay_follows_the_screen_s_lines_and_stops_at_either_end` (`oc_core::system`).
