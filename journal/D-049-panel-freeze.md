# D-049 — Freeze: edit an app without publishing, then apply everything at once

| | |
|---|---|
| **Identifier** | D-049 |
| **Date** | 2026-12-16 (last revision, [R-new-notes-long](#r-new-notes-long)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | ADR and implementation in one commit; [R1](#r1) and [R2](#r2) on branch `melody-timing` (issue #43); [R3](#r3) recorded on consolidation; [R-new-notes-long](#r-new-notes-long) on branch `rhythm-trig` |
| **Relations** | a gesture on the panel of the app with the focus (D-046); takes the right encoder's long press from the options page planned by D-047; applies through D-043's parameter model; assignments kept by the host's pool since D-056; `MELODY`'s step editor (D-047) keeps its long press; held draws implemented by `NOTES` and `WEAVE` (D-058) |

## 1. Context

The request (2026-11-27): a long press on the right encoder enters a **freeze**. The settings can then be browsed and
changed without being published. They are all published on the release of the next long press on the right
encoder. The aim: change several settings at once on a sound that plays, without hearing the intermediate states.

Two constraints of the panel:

* the right encoder acted **on press** (input submenu, `REROLL`): a long press would first fire the click;
* the right long press was reserved for an options page (lot 14q), and serves, in `MELODY`'s step editor, to draw a
  new note.

A need appeared the same day ([R1](#r1)): the frozen app kept drawing at random, so the sequence changed while the
gesture promised a fixed sound.

## 2. Options considered

**Scope:**

* the app with the focus;
* the whole module, the four apps frozen together, navigation between them allowed.

**Mechanism:**

* a copy of the app (its `Instance`) that the panel edits while the original plays, its changes carried over on
  release;
* pending settings in each app beside the settings played, written app by app;
* the engine holding back the panel's `set`s: impossible, the panel acts inside the app, not through the parameter
  model.

**What is held back:** setting values, CV assignments, `MELODY`'s edited steps, actions.

**The right click:** on the release of a short press, or always on press with the long press added.

**Random draws during a freeze** ([R1](#r1)):

* the frozen app keeps drawing, as an app without the focus;
* it draws nothing, playing on what it had drawn.

**How draws are held** ([R1](#r1)):

* a state set at the start of the freeze and cleared at its end;
* a call every tick, `true` for the frozen slot only.

## 3. Decision

The behaviour on the panel is in the root `README.md` and the applets' guides; this field keeps the choices.

**Gesture:**

* the right long press (1 s) enters the freeze as soon as it fires; the release of the **next** right long press
  applies and leaves;
* not in a step editor (`MELODY`'s, `NOTES`', `WEAVE`'s), where the long press draws the step anew
  (`App::takes_long_right`, [R-new-notes-long](#r-new-notes-long)).

**Right click on release** of a short press (`ButtonEvents::tapped`) in the apps and the input submenu. The menu,
`SETUP` and the wizard, without freeze, keep the click on press.

**An edit copy:**

* `AppHost` keeps a copy of the instance with the focus (`Instance`, the size of a slot);
* the original keeps playing without the panel, as an app without the focus;
* the copy receives the panel and the CVs, but neither trigger nor time;
* the screen shows the copy, its title bar in inverse video.

**Applying on release** (`AppHost::apply_freeze`):

* each parameter whose value differs is set on the original through `App::set`, in order, twice round for the
  bounds one setting moves for another;
* the assignments the panel changed are published from the host's pool, cell by cell ([R3](#r3), D-056);
* `App::adopt` carries over what only the app knows: the selection, the submenu, and its drawn steps (`MELODY`'s
  places and rhythm, `NOTES`'s places, `WEAVE`'s beats). The original's position and draws stay its own.

**Actions** are done on the copy and count only by what they change there: a `REROLL` draws the copy's steps,
published with them; a manual burst of `RATCHET` reaches no output.

**During the freeze:**

* short `up` / `down`, their long presses, the menu chord: no effect (no menu, no other app, no routing page, no
  global settings page);
* the probe acts on the original. A setting it changes that the copy changed too takes the copy's value on release.

**Held draws** ([R1](#r1), [R2](#r2)): `App::hold_draws(held)`, a no-op by default, called by `AppHost` every tick
on every slot before its `update`, `true` for the frozen slot only. `NOTES` and `WEAVE` implement it: their
`CHANGE` counts as 0 %; the clock, the reset, the window and the CVs keep acting. Requested draws (`REROLL`, the
editor's long press) stay allowed, on the copy. `MELODY`, back as on `master`, keeps drawing ([R2](#r2)).

## 4. Why

* **A copy rather than pending settings in each app.** It asks nothing of the apps to freeze, and reuses the
  probe's path, already tested, to apply. Only `adopt` is specific to each app.
* **The app with the focus rather than the whole module.** One app, one copy: the memory of one more slot.
* **The click on release rather than on press.** Otherwise the long press would first fire the click.
* **Nothing drawn during a freeze rather than draws continuing** ([R1](#r1)). The gesture promises a fixed sound;
  draws made on the original would be lost anyway, `adopt` taking the copy's steps.
* **A call every tick rather than a state set and cleared** ([R1](#r1)). A freeze that ends otherwise (the app
  replaced) leaves nothing held.
* **The assignments in the host's pool rather than copied with the app** ([R3](#r3)). Since D-056 an applet keeps
  no assignment; the copy reads the instance's and its changes go into an overlay.

## 5. What would change our mind

* A need to freeze several apps together (settings matched between `MELODY` and `SUPERSAW`): a copy per slot,
  navigation allowed.
* An action expected immediately during the freeze (a manual burst): pass it to the original.
* The stack or DTCM (`cargo xtask size`): the copy built in place rather than cloned on the stack.
* The click on release felt as slow: a shorter long press, or another gesture for the freeze.
* A need to hear the sequence drift while preparing a change ([R1](#r1)): a setting to choose, or a freeze holding
  the panel only.
* A freeze of `NOTES` surprising because `WEAVE` keeps drawing ([R2](#r2)): hold every instance (D-058).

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

<a id="r-new-notes-long"></a>

### R-new-notes-long — 2026-12-16: every step editor takes the long press

* Tried in the simulator: in `NOTES`' step editor the long press froze, where `MELODY`'s and `WEAVE`'s draw the step
  anew. `NOTES` takes it too, to draw the step anew, as its click already does: a long press in any step editor
  is the editor's. `RHYTHM`, renamed `WEAVE` (D-058), is named so in the fields above.
