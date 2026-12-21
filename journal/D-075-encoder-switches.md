# D-075 — One role per encoder: the right one changes and enters, the left one picks and leaves

| | |
|---|---|
| **Identifier** | D-075 |
| **Date** | 2026-12-21 (last revision, [R-new-left-only](#r-new-left-only)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `shared-sources`, step 28: this entry, its revisions of the others, the tests and the code in one commit; [R1](#r1) to [R3](#r3) and the fixes of each review in commits of their own; [R-new-chord](#r-new-chord): branch `panel-fixes`, the entry, the tests and the code in one commit; [R-new-left-only](#r-new-left-only): branch `panel-fixes` |
| **Relations** | reverses D-054's "the left switch acts where the left encoder picks" ([R8](D-054-global-settings-page.md#r8)); revises D-021 (the menu), D-026 (`SETUP`), D-027 (the calibration wizard), D-035 (the assignment submenu), D-046 (the routing page), D-048 (`REPLACE`), D-060 (`PATCHES` and its name editor) and D-074; completes D-069, which says where the left encoder stops; keeps the click on release of D-049; the encoders' chord ([R-new-chord](#r-new-chord)) opens D-070's screensaver among its pages, its setting kept by D-028 |

## 1. Context

What an encoder's switch did was each page's own choice:

* the submenu of an assignment was opened by the right click and closed by the right click;
* `GLOBAL` was acted on by the left click, the right one doing nothing (D-054, since 2026-12-06); so were `SAVE` and
  `EXIT` of `SETUP`, `EXIT` of `PATCHES` and the actions of its name editor; a slot's action and a letter took the
  right one;
* the menu launched on the right click, the left one doing nothing;
* a shared source was opened by the left click and closed by the right one;
* on the routing page, the right click gave the right encoder to a ratio, and gave it back;
* `MELODY`, `NOTES`, `WEAVE` and `RECORDER` opened their editor with the left click, acted in it with the right one
  and left it with the left one.

No gesture left a page everywhere, and the same click entered here and left there.

The request (2026-12-19): one rule for every page and every applet.

Once the left click left from any line, a line `EXIT` did nothing it did not ([R1](#r1)).

The request (2026-12-20, [R-new-chord](#r-new-chord)): both switches pressed together, on an applet's screen, open a
page set in `SETUP`: the routing page, `GLOBAL`, the shared sources, the screensaver or `PATCHES`. The switch pressed
first must then do nothing until the chord can no longer form.

## 2. Options considered

**Which switch enters, which one leaves:**

* the left one enters and the right one leaves, the hand that picked a line clicking it, as `GLOBAL` did (the first
  form of the request, the same day);
* **the right one enters and the left one leaves**, as the menu, the submenu's opening and the applets' editors did;
* either enters, a line `EXIT` leaves.

**The lines that only leave** ([R1](#r1)): kept, for whoever reads the page; **`EXIT` removed, `CANCEL` kept**; both
removed.

**A row that reads the clock, on the routing page,** whose right click turned the ratio:

* the right click still goes to the ratio, the clock's page opened otherwise;
* the ratio is a place of its own for the left encoder, a detent after the row's source: taken first;
* **a line more for each ratio**, under the row ([R3](#r3)).

**Leaving the calibration wizard,** which the left switch had never done:

* at once, as `SETUP`, whatever was measured;
* **at once while nothing was measured, on a second press otherwise**;
* not at all.

**Where `SETUP` and the wizard are left for:** the applet, as before; **the page they were opened from**.

**The encoders' chord** ([R-new-chord](#r-new-chord)):

* where it works: everywhere but `SETUP` and the wizard; **on an applet's screen alone**;
* what it opens: one page, fixed; **a page set in `SETUP`** (`ENC CHORD`);
* how the switch pressed first waits: a delay, after which it acts alone; **the applet acts on its release**, as `up`
  and `down` do for the menu chord, the engine's pages still on its press.

## 3. Decision

| | turned | clicked |
|---|---|---|
| **right encoder** | changes the value picked | enters what is picked, or does it |
| **left encoder** | picks | leaves, to where the page was opened from; on an applet's own screen, opens its editor |

**On the engine's pages:**

* the menu (D-021): the right click launches the app highlighted, the left one closes the menu;
* `REPLACE` (D-048): the right click does the choice picked, the left one leaves as `CANCEL` does;
* the routing page (D-046): the right click opens the page of the clock or of the cell the row reads, the left one
  goes back to the applet. The ratio of a row that reads the clock has a line of its own under it ([R3](#r3));
* `GLOBAL` (D-054), `CLOCK & PARAMETERS` and the page of a source (D-074), `PATCHES` (D-060): the right
  click does the line; the left one leaves from any line;
* the name editor of `PATCHES`: the right click writes the letter or does the action, the left one leaves as `CANCEL`
  does;
* `SETUP` (D-026): the right click does `SAVE`; the left one leaves from any line, the draft dropped;
* the wizard (D-027): the right click as before; the left one leaves and puts back what was in force. Once a point was
  adjusted, a reading taken or a fresh start asked for, it asks first, `PUSH L AGAIN TO LEAVE`: another left click leaves, anything else stays.

**In every applet:**

* the right click on a setting opens the submenu of its input (D-035), or does the action the setting is (`REROLL`);
  in the submenu it opens, on the source, the page of the cell it reads, and does nothing on a jack or a port, which has
  none; on an operation it goes to its value, and the left click comes back ([R2](#r2)); elsewhere the left click closes
  the submenu;
* the left click on the applet's screen opens its editor, if it has one (`MELODY`, `NOTES`, `WEAVE`, `RECORDER`),
  and closes it. An applet without one may give it a gesture of its own: `RATCHET`'s burst, `CONTOUR`'s gate,
  `DIAGNOSTIC`'s mode, the focus among `GFX DEMO`'s knobs. An applet acts on either click at its release, the tap,
  never on its press ([R-new-chord](#r-new-chord)); `CONTOUR`'s gate, which follows the switch held, is the one
  exception.

**The encoders' chord** ([R-new-chord](#r-new-chord)). Both switches held together on an applet's screen open the page
`SETUP`'s `ENC CHORD` names (`oc_core::settings::ChordPage`): the routing page, `GLOBAL` (by default), the shared
sources' list, the screensaver or `PATCHES`. The left click leaves that page for the applet. The chord fires on the
press that completes it, whichever switch came first, and takes both switches: neither fires a tap or a long press
after it, and the applet sees neither. A switch already spent, by a long press or by a page it closed, makes no chord.
On the engine's pages the switches keep acting on their press and the chord opens nothing: a page that took one
switch takes the other with it, so that the chord made again to leave a page acts there as its left click alone. The
right click of `PATCHES` acts on its release, so that a chord begun with it loads or saves nothing (D-060).

**Where it leaves to.** The page it was opened from, on the line it was opened by. `SETUP` and the wizard, opened
from `GLOBAL`, go back to it when left without keeping anything; `SAVE` still goes back to the applet, and so does
either after a power-up gesture.

**The left click alone closes a page** ([R-new-left-only](#r-new-left-only)): the menu, `REPLACE`, the routing page,
`GLOBAL` and every page it opens, `SETUP`, the wizard, `VERSION` and its notice. A long `up` or `down` and the menu
chord open their page from an applet's screen and do nothing on a page; the screensaver alone still wakes on any
button. What stays is the long press that draws a step anew in an editor.

**Where turning differs.** The clicks follow the rule everywhere; the turns do not on four pages, whose two encoders
both pick or both set: the menu (the left one the category, the right one the app), `REPLACE` (the left one scrolls the
links, the right one picks the choice), the range editor of `RECORDER` (an end each), and the wizard, whose steps are
walked by `up` and `down`.

**No line `EXIT`** ([R1](#r1)): a page lists what it does, and the left click leaves it. `CANCEL` stays, on `REPLACE`
and in the name editor, where it answers a question.

**The click that leaves stays the page's.** A switch whose press closed a page reads as not held until it is released,
besides firing no tap (D-021): `CONTOUR`'s gate by hand, which follows the switch, would otherwise open under it. The
submenu, which is the applet's, is closed on the release.

## 4. Why

* **The left click alone rather than the gestures that opened a page too** ([R-new-left-only](#r-new-left-only)). A
  long `down` closed four pages but not the two that hold a draft, a long `up` the routing page alone, and the chord
  every page but went straight to the applet: three ways out, each with its exceptions. One switch leaves every page,
  back to where it was opened from.
* **The right switch to enter rather than the left one.** It is the rule the applets already had: the submenu is
  opened from a setting by the encoder that turns it, and the editors by the left one. The other way round, every
  applet's main gesture changed, and the left click of `MELODY`, `RATCHET` or `CONTOUR` had to find another place.
* **One rule rather than the switch of the encoder that picked the line** (D-054). It spared the hand a move on
  `GLOBAL`, at the price of a page where the click that acts elsewhere did nothing. Entering with one hand and leaving
  with the other, the way in and the way out no longer depend on the page.
* **The left switch leaves from any line rather than from `EXIT` alone.** `EXIT` is to be found; the click is not.
* **`EXIT` removed rather than kept beside the click** ([R1](#r1)). It said on four pages what the rule says everywhere,
  and the pages without one (the routing page, a source's) are left the same way. The lists are a line shorter.
* **`CANCEL` kept rather than removed with it** ([R1](#r1)). `REPLACE` asks what to do with the links of the applet that
  goes, and opens on `CANCEL` so that a click by habit changes nothing; in the name editor it stands beside `RENAME`.
* **The ratio on a line rather than a mode of the right click.** The right click opens what a row reads, the clock
  included.
* **A line of its own rather than a second place on the row** ([R3](#r3)). Tried first, the second place did not show
  how the ratio is turned, and the left encoder seemed to jump rather than go to the next line.
* **The wizard asks rather than leaves at once.** A measurement takes a meter or a cable and minutes; a click by habit
  must not drop it. `SETUP` does not ask: its draft is a few detents, and D-026 chose to have no confirmation there.
* **Back to the page it was opened from rather than to the applet.** Leaving goes up one level everywhere, so two
  clicks always undo two clicks; a long `down`, or the chord, goes straight to the applet.
* **The chord on an applet's screen alone rather than on every page** ([R-new-chord](#r-new-chord)). On a page the left
  press leaves at once; making it wait for its release would change every page for a shortcut to another.
* **A page set in `SETUP` rather than a fixed one** ([R-new-chord](#r-new-chord)). Which page is used most depends on
  the player; the setting costs one line and one byte of the settings.
* **The applet on the release rather than a delay** ([R-new-chord](#r-new-chord)). The release is what `up` and `down`
  already wait for, with no time to tune; the right switch of every applet but `DIAGNOSTIC` already acted on it.

## 5. What would change our mind

* `SETUP` left by a left click that meant `SAVE`, as it did until then: ask before dropping a draft that changed.
* An applet that needs both an editor and a gesture by hand on the left switch: a long press for one of them.
* A page its user cannot find the way out of: a mark in its title saying which click leaves.
* The right click of a jack in the submenu, which does nothing, read as a fault: have it close the submenu, or tell
  why nothing opens.
* A left click on an applet felt late, or the chord fired by a hand that meant two clicks: a delay instead of the
  release, or the chord on a long press of both.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-19: initial decision

* The text above. The request first gave the left switch the entering and the right one the leaving, then the reverse,
  closer to what was there, before any code.
* Tests: `crates/oc-core/tests/encoder_switches.rs`.

<a id="r1"></a>

### R1 — 2026-12-19: the lines `EXIT` go

* Asked for on use, the same day: the left click leaves, so `EXIT` goes from `GLOBAL`, `SHARED PARAMETERS`, `PATCHES` and
  `SETUP`. [R0](#r0) had kept it, for whoever reads the page rather than knows the rule.
* A detent back from the first line is now the last thing a page does: `SCREENSAVER`, `G8`, the eighth slot, `SAVE`
  (`no_page_ends_on_a_line_that_only_leaves`).

<a id="r2"></a>

### R2 — 2026-12-19: one level more in the submenu

Follows D-035's revision of the same day. An operation has a kind and a value on one line: the right click goes from the
first to the second, the left one comes back, then closes the submenu. The rule is the same, two clicks undo two clicks.

<a id="r3"></a>

### R3 — 2026-12-20: a detent of the left encoder is a line, ratios included

Follows D-046's revision of the same day ([R19](D-046-simultaneous-applets-and-routing.md#r19)):
on the routing page, a ratio was a second place on its row, the only one the left encoder found on a line already
picked. It has a line of its own.

<a id="r-new-chord"></a>

### R-new-chord — 2026-12-20: the encoders' chord

* Asked for: both switches together, on an applet's screen, open the page `SETUP`'s new line `ENC CHORD` names
  (`ROUTING`, `GLOBAL`, `PARAMS`, `SCR SAVER`, `PATCHES`). `ButtonEvents::encoder_chord`; the page left goes back to
  the applet (`shared::page::Origin::App`, the patch page by `opened_from`).
* The applets' left click moves from the press to the tap (`MELODY`, `NOTES`, `WEAVE`, `RECORDER`, `RATCHET`,
  `GFX DEMO`), and `DIAGNOSTIC`'s right click with it.
* The simulator forms the chord in one keystroke (`u`), Rack from its context menu.
* At review: the chord made again on the page it opened leaked its second switch to the applet, and its right press
  loaded or saved on `PATCHES`. A page that takes one switch now takes both; `PATCHES` acts on the right release.

<a id="r-new-left-only"></a>

### R-new-left-only — 2026-12-21: the left click alone closes a page

* A long `down` no longer closes `GLOBAL`, `SHARED PARAMETERS`, `PATCHES` and `VERSION`, nor a long `up` the routing
  page, nor the menu chord any page, the menu included; a long `down` on the routing page no longer opens `GLOBAL`.
  Each opens its page from an applet's screen only. The left click closes every page, back to where it was opened
  from; the wizard still asks before it drops what it measured.
* Asked for after an audit of the pages: three ways to leave, each with its own exceptions (D-021, D-046, D-054).
* Tests: `no_gesture_but_the_left_switch_closes_a_page` (`crates/oc-core/tests/encoder_switches.rs`); the tests of
  the menu, the routing page, `REPLACE`, the shared sources, `PATCHES`, `SETUP` and the wizard that left by a gesture
  now leave by the left click.
