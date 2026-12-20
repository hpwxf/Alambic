# D-049 — Freeze: edit an app without publishing, then apply everything at once (abandoned)

| | |
|---|---|
| **Identifier** | D-049 |
| **Date** | 2026-12-20 (last revision, [R-new-freeze-withdrawn](#r-new-freeze-withdrawn)) |
| **Author** | Pascal Havé |
| **Status** | abandoned |
| **Commits** | ADR and implementation in one commit; [R1](#r1) and [R2](#r2) on branch `melody-timing` (issue #43); [R3](#r3) recorded on consolidation; [R4](#r4) on branch `rhythm-trig`; taken out by [R-new-freeze-withdrawn](#r-new-freeze-withdrawn) on branch `shared-sources`, step 28 |
| **Relations** | what it left in place: the right click on release and the step editors' long press (D-047, D-058), which D-new-encoder-switches relies on; its overlay is gone from the host's pool (D-056); weighed against the memory budget of D-038 |

## 1. Context

The request (2026-11-27): a long press on the right encoder enters a **freeze**. The settings can then be browsed and
changed without being published. They are all published on the release of the next long press on the right
encoder. The aim: change several settings at once on a sound that plays, without hearing the intermediate states.

Two constraints of the panel:

* the right encoder acted **on press** (input submenu, `REROLL`): a long press would first fire the click;
* the right long press draws a new note in `MELODY`'s step editor, and since a step anew in those of `NOTES` and `WEAVE`
  ([R4](#r4)).

It was adopted, tried on the module and kept for three weeks. Its withdrawal was then asked for as a trial, to be judged
on the memory it gives back ([R-new-freeze-withdrawn](#r-new-freeze-withdrawn)). At that point 17,020 bytes of the ITCM
were free, 636 above the level where `cargo xtask size` warns.

## 2. Options considered

**Whether to have a freeze** ([R-new-freeze-withdrawn](#r-new-freeze-withdrawn)):

* keep it, as [R0](#r0) to [R4](#r4) made it;
* **take it out**, and the memory it holds back.

**How to make one**, weighed when it was adopted:

* a copy of the app with the focus that the panel edits while the original plays, its changes carried over on release
  (what was made), or of the four apps together;
* pending settings in each app beside the settings played, written app by app;
* the engine holding back the panel's `set`s: impossible, the panel acts inside the app, not through the parameter
  model.

**The right click:** on the release of a short press, or always on press with the long press added.

## 3. Decision

**There is no freeze** ([R-new-freeze-withdrawn](#r-new-freeze-withdrawn)). The panel edits the app that plays, and
every change is heard as it is made.

**What stays of it:**

* the **right click acts on the release** of a short press (`ButtonEvents::tapped`) in the apps and the input submenu;
* the right long press (1 s) draws the step anew in a step editor, `MELODY`'s, `NOTES`' or `WEAVE`'s
  ([R4](#r4)). On an app's other screens it does nothing. Two things act on the press instead, however long: the pages,
  and `DIAGNOSTIC`, which shows the switch itself.

The freeze as it was is read with `git show 8e5a2c2:journal/D-049-panel-freeze.md`, its code in the same commit.

## 4. Why

* **No freeze rather than the freeze.** Judged on its cost, measured by taking it out: 11.2 KiB of the ITCM, 880 bytes
  of the stack's deepest path and the copy's 616 bytes of the DTCM
  ([R-new-freeze-withdrawn](#r-new-freeze-withdrawn)).
* **The click on release rather than on press.** Otherwise the long press in a step editor would first fire the click.

## 5. What would change our mind

* Several changes to prepare unheard, missed in play: the cost above is what a copy of the app takes; a mechanism that
  holds back less would be weighed against it.
* The click on release felt as slow: a shorter long press, or another gesture for the step editors.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-27: initial decision

* The app with the focus, an edit copy, applied by the parameter model, the assignments copied, then `App::adopt`.
* The click on release; the freeze outside `MELODY`'s step editor; the options page (lot 14q) to open from a long
  press on `down` alone.
* Navigation blocked during the freeze; the probe on the original.

<a id="r1"></a>

### R1 — 2026-11-27: the freeze holds chance back too

* During a freeze, `MELODY`'s original kept redrawing its steps (`PROB`, `R PROB`, since named `CHANGE`,
  `R CHANGE`): the sequence changed while the gesture promised a fixed sound.
* `App::hold_draws(held)`, called every tick; `MELODY` counts its probabilities as 0 % while held.
* Requested draws stay allowed. `RATCHET` has nothing to hold: its chance per repeat is drawn at each burst.

<a id="r2"></a>

### R2 — 2026-12-05: `MELODY` back to `master`, draws held by `NOTES` and `RHYTHM`

* Issue #43 splits `MELODY`'s pitches and rhythm into two applets (D-058); `MELODY` goes back to its `master` state,
  without `hold_draws`.
* The mechanism stays; `NOTES` and `RHYTHM` implement it as `MELODY` did. A frozen `MELODY` keeps drawing.
* Freezing `NOTES` lets `RHYTHM` draw: holding every instance is left to decide in use.

<a id="r3"></a>

### R3 — 2026-12-06: the assignments in the pool, no options page on `down` (recorded on consolidation)

* Since D-056 (2026-12-05), the host keeps the assignments: the copy carries none, reads the instance's, and its
  changes go into an overlay of the pool, published cell by cell on release. The text in force said they were
  copied.
* Since D-046, `up` and `down` belong to the panel, and a long press on `down` opens the global settings page
  (D-054); the options page planned on `down` has no gesture left (D-047, [R8](D-047-melody-applet.md#r8)). During
  a freeze these presses do nothing.

<a id="r4"></a>

### R4 — 2026-12-16: every step editor takes the long press

* Tried in the simulator: in `NOTES`' step editor the long press froze, where `MELODY`'s and `WEAVE`'s draw the step
  anew. `NOTES` takes it too, to draw the step anew, as its click already does: a long press in any step editor
  is the editor's. `RHYTHM`, renamed `WEAVE` (D-058), is named so in the fields above.

<a id="r-new-freeze-withdrawn"></a>

### R-new-freeze-withdrawn — 2026-12-20: the freeze goes

* Asked for as a trial, to be judged on the memory it gives back, then kept. Measured on the same tree, with and without:
  `.text` 310,660 to 299,168 bytes, so 28,512 free in the ITCM instead of 17,020; the deepest path from `main` 11,960 to
  11,080 bytes; the DTCM 57,816 to 57,200; `.rodata` 58,504 to 57,712. Part of the first figure comes from what the
  compiler inlines in the loop, and may move.
* Gone with it: the copy in `AppHost`, its overlay in the pool (D-056), `App::adopt`, `App::hold_draws` and
  `App::takes_long_right`, the title bar in inverse video. The app menu and the pages open at any time again (D-021, D-054).
* The signals field 5 gave for changing the freeze go with it: several apps frozen together, an action expected at once, a
  sequence heard to drift, `WEAVE` drawing on while `NOTES` is frozen.
* Tests: `a_long_press_outside_an_editor_changes_nothing`, `a_long_press_in_a_step_editor_draws_the_step_anew`,
  `a_short_right_click_acts_on_its_release_and_a_long_one_does_not` (`crates/oc-core/tests/right_encoder.rs`).
