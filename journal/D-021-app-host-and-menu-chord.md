# D-021 — The app menu on the `up` + `down` chord, `up` / `down` acting on release; a two-column menu by category

| | |
|---|---|
| **Identifier** | D-021 |
| **Date** | 2026-12-20 (last revision, [R-new-chord-always](#r-new-chord-always)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `d97db13` (`up` + `down` resets the offset), `a839a03` (menu, `AppHost`, `ButtonReader`, `ScopeApp`), `0b0fe3b` (`apps/` as a module, shared `InputSnapshot` and `TickContext`); revisions: `e99e4c6`, `527f0bc` ([R1](#r1)), `67e1eab` ([R2](#r2)), `5dd01b9` ([R3](#r3)), and the fix of issue #78 ([R5](#r5)) with its review ([R6](#r6)); branch `panel-fixes` ([R7](#r7)); [R-new-menu-left](#r-new-menu-left): branch `shared-sources`, with D-new-encoder-switches; [R-new-chord-always](#r-new-chord-always): branch `shared-sources`, with the end of the freeze (D-049) |
| **Relations** | revised by D-046 (instances, `up` / `down` to the panel); the global settings page of D-054 (`SETUP`, the long `down`); the debounce of D-019; the Rack menu item of D-015; the pages that hand the panel back as the menu does: `SETUP` and the calibration wizard (D-026, D-027), the patch page (D-060) |

## 1. Context

`oc-core` had a single applet, hard-coded (`DiagnosticApp`, a field of `Engine`), with no identifier and no registry.
The Ornament & Crime is a module of many applets. Its panel has only two buttons and two push encoders, all already
used by the diagnostic applet. A gesture was needed to change applet, and a rule for the state of an applet left
behind.

Needs that appeared since:

* several applets run at once, each in a slot, and `up` / `down` move between them (D-046, [R1](#r1));
* seven applets and `SETUP` outgrew the menu's single list, seven lines under the title ([R2](#r2));
* `SETUP` moved to the global settings page (D-054), and the empty applet became `-` ([R3](#r3)).

## 2. Options considered

**The gesture that opens the menu:**

* a long press on one button, with a duration to tune;
* the **`up` + `down` chord**. Its difficulty: `up` and `down` each have an action already, and a person pressing
  "both together" lands the two presses 20 to 50 ms apart, while the debouncer settles in three samples. The first
  button acts long before the chord can be detected.

**Arbitrating the chord:**

* `up` and `down` **deferred to their release**, and cancelled if the chord formed while they were down;
* a short, bounded chord window.

**The state of an applet left behind:**

* an `enum` of applets, one alive, the others' state lost;
* every applet **resident** in an `AppHost`, only the current one updated;
* a pool of slots that all run, a newly chosen applet starting fresh (D-046, [R1](#r1)).

**How the menu shows:**

* a full screen that suspends the applet;
* an **overlay**, during which the applets keep running and their outputs stay live.

**The menu's layout** ([R2](#r2), [R3](#r3)):

* one list;
* two columns, categories and their apps, one encoder each;
* two columns with one active at a time: the left click enters a category, the right click launches;
* `-` and `SETUP` outside the categories, as fixed lines under them;
* `-` alone as the first line of the left column, the right column empty when it is chosen.

**What the highlighted app does** ([R7](#r7)):

* nothing but its name;
* a summary on the bottom row, the lists a row shorter;
* a summary in place of the title, the title row's other use being the slots' marks and the name `SELECT APP`.

**Which click launches** ([R2](#r2)): either encoder's, or the right one's only. **What the left one does then**
([R-new-menu-left](#r-new-menu-left)): nothing, or closes the menu.

**Which closings swallow the click** ([R5](#r5), [R6](#r6)):

* the menu's alone, each other page leaving its click to the applet shown after it;
* every page's, and every other hand-over of the panel to the applet with a button still held: a host launching an
  applet over the menu, the end of the boot splash.

## 3. Decision

**Applets** ([R1](#r1)):

* `AppHost` holds a pool of four slots, all running (D-046). The menu replaces the applet of the focused slot.
* A newly chosen applet starts fresh; choosing the applet the slot already runs keeps it as it is.
* `-`, the menu's first line, empties the slot ([R3](#r3)).

**The menu:**

* The `up` + `down` chord opens it from an applet's screen, and closes it. The chord also leaves any other page (the
  routing page, the global settings, the patches, `SETUP` without keeping its draft, the calibration wizard without
  applying it). It answers at any time ([R-new-chord-always](#r-new-chord-always)).
* It is an overlay: the applets keep tracking their inputs and driving their jacks; only the panel and the framebuffer
  belong to the menu (`InputSnapshot::silence_controls`).
* Two columns, each with its scroll bar ([R2](#r2)): the categories on the left half of the screen, the apps of the
  highlighted one on the right. `-` is the left column's first line, alone ([R3](#r3)).
* The bottom row says what the highlighted app does, under a rule, in the small font (`AppId::summary`, declared
  with the app); the lists stop above it, six rows ([R7](#r7)).
* A category is a property of the app (`AppId::category`), declared with it; the list is in the code ([R4](#r4)).
  Categories come in a fixed order, each listing its apps in the order of `AppId::ALL`.
* The left encoder changes category and highlights its first app; the right encoder moves within the category; both
  wrap. `up` / `down` step to the previous or next entry across categories. **Only the right click launches**; the left
  one closes the menu and changes nothing, as on every page (D-new-encoder-switches,
  [R-new-menu-left](#r-new-menu-left)).
* The slots' marks stay at the top left, as on an applet's screen, so the menu shows which slot it will replace.
* The click that closes the menu is swallowed: it does not also reach the applet, and its release is not a tap
  ([R1](#r1)). So is the click that closes any other page of the engine for the applet: `SAVE` of
  `SETUP`, the wizard's last step, the left click on the global page, a patch loaded from the patch page ([R5](#r5)). A
  button held when a host launches an applet over the menu, or when the boot splash ends, is swallowed too
  ([R6](#r6)). A switch swallowed reads as not held until it is released ([R-new-menu-left](#r-new-menu-left)).

**Buttons** ([R1](#r1)):

* `up` and `down` act on **release**, only when the press was short and the chord did not form while they were down.
* A short `up` or `down` moves the focus to the neighbouring slot (D-046). A long press (`LONG_PRESS_TICKS`, 1 s of
  ticks): `up` opens the routing page (D-046, revision of 2026-11-26), `down` the global settings page (D-054)
  ([R4](#r4)).
* The encoder switches act on **press** and take no part in the chord. An applet that gives one a long action reads
  its tap, a press released before the threshold.

The simulator presses both buttons in one tick (key `m`); VCV Rack's context menu holds both for a few ticks (D-015).

## 4. Why

* **Release rather than a chord window.** There is no timeout to tune, and the behaviour is identical at any tick rate
  (`a839a03`). Long presses later needed a duration anyway; it is counted in ticks by `ButtonReader`, so the same on
  every backend ([R1](#r1)).
* **The chord rather than a long press on one button.** Not recorded at the time.
* **Encoder switches on press.** They take no part in the chord: there is nothing to arbitrate, and no reason to make
  them feel sluggish.
* **Every page swallows the click that closes it, rather than the menu alone** ([R5](#r5), [R6](#r6)). The pages act on the
  press; an applet reads the release as a tap. Without it, the applet shown after the page took the release for its
  own click: `RATCHET` opened its CV submenu by itself.
* **An overlay rather than a full screen.** Opening the menu never interrupts a patch.
* **A summary on the bottom row rather than the name alone, or in the title** ([R7](#r7)). A
  name like `CATALYST` or `WEAVE` does not say what the app does; a row of the lists is worth less than that, six
  still hold every category and the longest one. The title row keeps the slots' marks, and a summary there would
  leave the screen without a heading. Under a rule and in the small font, it does not read as one more line of the
  lists.
* **Slots that all run rather than resident applets** ([R1](#r1)). Several applets play at once (D-046). The state of
  an applet across a glance elsewhere comes back through the saved patch, not through residence.
* **Two columns rather than one list** ([R2](#r2)). The single list overflowed the screen and grows with each applet.
* **Both columns active rather than one at a time** ([R2](#r2)). One active column doubles the gestures to reach an
  app, while the panel has two encoders for two columns.
* **The right click only** ([R2](#r2)). Each encoder stays with its column; the left one's leaves, the rule of every
  page ([R-new-menu-left](#r-new-menu-left)).
* **The categories' order** ([R2](#r2)). `TOOLS` comes first so that the flattened order stays the single list's: the
  simulator's scenarios and the learned gestures did not change.
* **`-` alone, first** ([R3](#r3)). The empty right column, rejected in [R2](#r2) for `-` and `SETUP`, is admitted
  for this one case: `-` names itself.

## 5. What would change our mind

* Deferring to release proving unpleasant in play (a latency felt on `up` / `down`): a short, bounded chord window
  instead.
* A category with more than six entries: the scroll bar copes, but the right encoder's wrap gets long ([R2](#r2),
  [R7](#r7)).
* An app whose summary a row of the small font cannot hold: a shorter summary, never a second row
  ([R7](#r7)).

## Open points (review of 2026-11-16)

* Deferring `up` / `down` to their release has been tried only in the simulator and in tests. It is to be checked on
  the module (level 9) and in VCV Rack, where the chord goes through a context menu. No such check is recorded since.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision (retrospective, taken on 2026-09-03)

* The day before, `d97db13` had given the chord to resetting the diagnostic applet's offset; `a839a03` gave it to
  the menu and removed that reset, which the right encoder's press already offered.
* `up` / `down` deferred to release; encoder switches on press; every applet resident, only the current one updated
  ("an offset dialled into the diagnostic screen would vanish on a glance elsewhere and back"); the menu as an
  overlay; `ScopeApp`, copying CV1 to the four outputs so that one assertion proves the switch.
* `Engine::app()` became `diagnostic()`; `0b0fe3b` gathered the applets under `apps/` with their shared contract,
  `InputSnapshot` and `TickContext`.
* Signals then: the latency felt on release; resident applets weighing on the RAM (made obsolete by [R1](#r1)); a
  split of the applet contract into a signal part and a UI part with D-023 (made obsolete, [R4](#r4)).

<a id="r1"></a>

### R1 — 2026-11-24: several instances, the long press (D-046, lots 13c and 13d)

* Residence ends: `AppHost` holds a pool of slots that all run; another app chosen in the menu starts fresh.
* `up` and `down` belong to the panel: a short press moves to the slot on the left or right, a long press
  (`LONG_PRESS_TICKS`, 1 s to start with) opens the routing page. Applets stopped using them: `RATCHET` fires by hand
  on the left click, `DIAGNOSTIC` changes mode on a left tap and clears its counters on a long left press, `GFX DEMO`
  steps on the left click, the CV submenu closes on the right click alone.
* The timer-free rule ends: telling short from long needs a duration, counted in ticks.
* The click that closes the menu is swallowed (`ButtonReader::swallow`).

<a id="r2"></a>

### R2 — 2026-11-26: a menu by categories

* With seven apps and `SETUP`, the single list outgrew the screen. The menu becomes two columns, each with its scroll
  bar: the categories on the left, the apps of the highlighted one on the right.
* Categories `TOOLS`, `TRIGGERS`, `SOUND`, `SYSTEM` (`NOTHING`, `SETUP`); a category is a property of the app; `TOOLS`
  first to keep the flattened order. The order first asked for (`SOUND`, `TRIGGERS`, `TOOLS`, `SYSTEM`) would have
  shifted everything for nothing on screen.
* Left encoder: category; right encoder: app; `up` / `down` across categories; only the right click launches.
* The slots' marks stay at the top left.
* Rejected: one active column at a time; `NOTHING` and `SETUP` as fixed lines under the categories.

<a id="r3"></a>

### R3 — 2026-12-04: `-` first, `SETUP` out of the menu

* `SETUP` leaves the menu for the global settings page, opened by a long `down` (D-054).
* `NOTHING`, renamed `-`, leaves `SYSTEM`, which disappears: `-` is the left column's first line (`Category::Empty`),
  alone; the right column stays empty when it is chosen, and the right click empties the slot.

<a id="r4"></a>

### R4 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, each caused by another decision:

* **A category `SEQUENCE`** came with `MELODY` (D-047, 2026-11-26, `ee8914c`); it now holds `MELODY`, `NOTES`,
  `RHYTHM` and `RECORDER`. Field 3 now points to `AppId::category` rather than list the categories.
* **The long presses.** [R1](#r1) gave the routing page to a long `up` or `down`. Since D-046's revision of
  2026-11-26 only a long `up` opens it; a long `down` opens the global settings page since D-054 (2026-12-04).
* **The freeze** (D-049, 2026-11-27): while the panel edits a frozen copy, the chord opens nothing.
* **The signal "split the applet contract into signal and UI parts with D-023"** is obsolete: D-023 took option C+,
  with no signal-rate interrupt, and the audio path split the applets differently, their parameters published to a
  voice per slot (D-033, D-044).

<a id="r5"></a>

### R5 — 2026-12-09: every page swallows the click that closes it (issue #78)

* The rule of [R1](#r1) held for the pages that close within a tick, but not for two of them. The calibration wizard
  was not counted among the pages that hold the panel, so the click on its last step reached the applet on release.
  A patch loaded from the patch page closes it between two ticks (`Engine::report_patch`), where nothing swallowed
  the click.
* The wizard now counts among those pages, and `report_patch` swallows the click itself. A test per page that closes
  on a click (`crates/oc-core/tests/page_close.rs`) drives it as the backends do: the request served after the tick,
  the switch released on a later one.

<a id="r6"></a>

### R6 — 2026-12-09: review of the fix of issue #78

* Two more hand-overs found a button held and gave its release to the applet. A host launching an applet over the open
  menu (`Engine::select_app`, the probe's `SelectApp`) closes it between two ticks, as a patch load does. The boot
  splash hands the panel over whatever is held when it ends. Both now swallow it, each with its test in
  `crates/oc-core/tests/page_close.rs`.

<a id="r7"></a>

### R7 — 2026-12-18: what the highlighted app does, on the bottom row

* A name alone did not say what an app does. The menu's bottom row now gives it, a summary declared with the app
  (`AppId::summary`), in `FONT_4X6` under a rule; the lists stop a row higher, six rows, which still hold the six
  categories and the longest category.
* Tests in `crates/oc-core/src/menu.rs`: the summary of the highlighted app on the bottom row, the lists above it,
  every summary within the row.

<a id="r-new-menu-left"></a>

### R-new-menu-left — 2026-12-19: the left click closes the menu

* D-new-encoder-switches gives the left switch one role on every page, leaving. In the menu it did nothing; it now closes
  it, the slot's applet unchanged.
* The click that closes a page with the left switch is followed by an applet that may read it as **held**: `CONTOUR`'s
  gate by hand. `ButtonReader` gave a swallowed button no tap and no long press, yet still read it as held. It no longer
  does (`the_click_that_leaves_reaches_no_applet`). The line `EXIT` of `GLOBAL`, on the left switch until then, opened that gate.
* Field 5's signal about a left click that launches goes: the left click has a use.

<a id="r-new-chord-always"></a>

### R-new-chord-always — 2026-12-20: the chord answers at any time

* The freeze, during which the chord opened nothing ([R4](#r4)), is gone (D-049).
