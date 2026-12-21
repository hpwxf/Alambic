# D-026 — System settings: a screen in `oc-core`, access modelled on Phazerville

| | |
|---|---|
| **Identifier** | D-026 |
| **Date** | 2026-12-21 (last revision, [R-new-saver-line](#r-new-saver-line)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | ADR in the initial commit; implemented in lot 4c of step 4; [R3](#r3) to [R6](#r6) with D-053, D-054 and D-060; [R7](#r7) recorded on consolidation; [R8](#r8): the entry `4660d6e`, the code `b276d2f` (branch `left-switch`); [R9](#r9): branch `shared-sources`, with D-075; [R10](#r10): branch `panel-fixes`, with D-075; [R11](#r11): branch `panel-fixes`; [R-new-saver-line](#r-new-saver-line): branch `screensaver-auto`, with D-070 |
| **Relations** | **extends** D-021 (the menu, then the global settings page of D-054) and D-020 (power-up gestures); serves D-002 (the same screen on the three backends); relies on D-027 (calibration) and D-028 (persistence); hosts `TRIG DELAY` (D-053, D-055), `ENC ACCEL` (D-059) and the screensaver's delay (D-070); the start applet replaced by the last patch (D-060) |

## 1. Context

On the module, the firmware had no adjustable setting: the calibration was fixed in `board.rs` (D-006), the start
applet was always the diagnostic, the screen and encoders had one configuration. The request: a system settings
menu, usable on the hardware in particular, with a calibration function, and persistence so that the settings
serve. Target: **Teensy 4.0-based O&C only** (the 4.1 later).

Content asked for the first version: **calibration** (outputs and inputs, D-027), a **start applet** (the last one
chosen), the **screen** (contrast, 180° rotation), the **direction of each encoder**. Access asked: **a menu and a
power-up gesture**, the latter as a fallback. Constraint: no exotic scheme; stay close to Phazerville so that the
module remains familiar to its users.

What the reference firmwares do (read on 2026-11-16):

* **Phazerville** (`ebabdaa`, `OC_ui.cpp::Splashscreen`, `apps/SETTINGS.h`, `OC_calibration.h`):
  * during the boot screen, the **left encoder** button held opens the calibration; the right encoder, the main
    menu; **`up` + `down`** resets the applets' settings. The screen says so (`[L] => Calibrate`);
  * the calibration is a step wizard, which also holds the screen's horizontal shift and the screensaver;
  * screen flip, encoder direction and start choice are flags of the same `CalibrationData` structure;
  * saving is explicit, blocking, confirmed on screen.
* **Squares-and-Circles** (README only, its core is not published): `LEFT` held at power-up opens a setup procedure
  (screen rotation and brightness, encoder direction, DAC then ADC calibration, I/O test).

Needs that appeared since:

* `SETUP` moved out of the applet menu to the global settings page, and gained the trigger delay ([R3](#r3));
* the trigger delay is set by ear, so the applets must keep playing behind `SETUP` ([R4](#r4));
* the module reloads its last patch at power-up, which makes a start applet pointless ([R5](#r5));
* `CALIBRATE` moved to the global settings page ([R6](#r6));
* the screensaver starts by itself after a delay, set here ([R-new-saver-line](#r-new-saver-line), D-070).

## 2. Options considered

**Where the settings live:**

* **A** — an applet like the others (`AppId::System`) in `AppHost`, as Phazerville does;
* **B** — a screen apart, at the level of `Splash`, `App` and `Menu` in the `Engine` (`Screen::System`), module
  `oc_core::system`; Phazerville's interaction, another internal structure;
* **C** — settings outside the module (a host tool over USB CDC).

**Encoders on the settings screen:**

* read as wired, whatever their inversion;
* inverted, except the setting being edited.

**The start applet** ([R1](#r1), [R5](#r5)):

* the last one chosen, stored at each launch from the menu;
* an explicit line, `START APP`;
* none: the last patch reloaded (D-060).

**Outputs while `SETUP` is open** ([R4](#r4)):

* the applet paused and the outputs at 0 V;
* the applets playing behind the screen.

**Where `SETUP` and `CALIBRATE` are reached** ([R3](#r3), [R6](#r6)):

* items of the applet menu, `CALIBRATE` a line of `SETUP`;
* lines of the global settings page (D-054).

## 3. Decision

**B**, a screen apart, with Phazerville's interaction where it exists. The lines and controls are in the root
`README.md` (*System settings*).

**Access:**

* from the global settings page (long press on `down`), its `SETUP` line ([R3](#r3), D-054);
* **power-up gestures**, read on the debounced buttons at the end of the boot screen and recalled on it
  (`L:CALIB  UP+DN:SAFE`):
  * the **left** encoder button held opens the calibration wizard ([R2](#r2));
  * **`up` + `down`** held opens `SETUP` in safe mode, **without** the display's settings (contrast, rotation,
    shift) and the encoders' (direction, acceleration) loaded, the others (`SCR SAVER`, `ENC CHORD`, `TRIG DELAY`)
    as stored ([R-new-saver-line](#r-new-saver-line)); nothing is erased until the user saves. The chord held at power-up does not open the menu.

**Content** ([R5](#r5), [R6](#r6), [R7](#r7), [R8](#r8)): contrast, 180° rotation, horizontal shift, `SCR SAVER`,
the delay without a touch of the panel after which the screensaver starts (D-070,
[R-new-saver-line](#r-new-saver-line)), the direction of each encoder, `ENC ACCEL` (D-059), `ENC CHORD`, the page the encoders' chord opens (D-075,
[R10](#r10)), `TRIG DELAY` (D-053; shown and set in milliseconds, to a tenth, held in
microseconds since D-055), then `SAVE`, run by the right encoder's click; the left one's leaves from any
line (D-075, [R9](#r9)). No start applet: the last patch is reloaded (D-060). The wizard is reached
from the global settings page (D-054, D-027).

**A draft** ([R1](#r1)):

* the screen edits a copy of the `Settings`, which the `Engine` applies while it is open (immediate preview);
* `SAVE` keeps the draft and raises a save request (`Engine::take_save_request`), served by the backend's
  `SettingsStore` (D-028);
* the left encoder's click restores the settings in force on entry, the one way to leave without keeping
  ([R11](#r11)). No exit confirmation;
* the left click goes back to the global settings page when `SETUP` was opened from it, to the applet after the
  power-up gesture; `SAVE` always goes to the applet ([R9](#r9)).

**Encoders** ([R1](#r1)): the screen always reads them as wired, whatever their inversion.

**The applets play behind `SETUP`** ([R4](#r4)): it takes the panel as the menu and the routing page do; none of its
lines touches the outputs. Only the calibration wizard drives the outputs.

**The display** ([R1](#r1)): rotation (`FrameBuffer::rotate_half_turn`) then shift (`FrameBuffer::shift_columns`,
±8 columns) applied to the pixels in the core before `present`, on every screen, boot included; contrast through
`Display::set_contrast` (empty by default, command `0x81` on SSD130x), sent only when it changes.

## 4. Why

* **B rather than A.** An applet stays resident and could be stored as the start applet; the calibration must take
  over the outputs.
* **B rather than C.** The request aims at use on the hardware.
* **Phazerville's gestures rather than a scheme of our own.** The module stays familiar to its users.
* **A draft applied at once, with no exit confirmation** ([R1](#r1)). Contrast, rotation and shift are seen
  immediately; leaving loses nothing that was saved.
* **Encoders read as wired rather than inverted** ([R1](#r1)). Simpler, and the screen that repairs a setting can
  never be made unusable by it.
* **An explicit start line rather than the last applet stored at each launch** ([R1](#r1)). A flash write per change
  of applet would be wear without an explicit request.
* **The last patch rather than a start applet** ([R5](#r5)). Reloading the last patch loaded or saved (D-060) makes
  a start applet pointless.
* **Applets playing behind `SETUP` rather than outputs at 0 V** ([R4](#r4)). `TRIG DELAY` is set by ear. Accepted
  consequence: `SAVE` writes the flash with interrupts masked; erasing a sector, a few tens of milliseconds,
  interrupts the samples, so a short dropout is possible at that moment.
* **`SCR SAVER` rather than `SCREENSAVER`** ([R-new-saver-line](#r-new-saver-line)). A label ends before the
  value column, ten characters at most: `SCREENSAVER` does not fit. `SCR` groups it with the screen's lines; the
  value of `ENC CHORD`, `SCREENSAVER`, names the global page's line it opens, a page, not a setting.
* **`SETUP` and `CALIBRATE` on the global settings page rather than in the applet menu** ([R3](#r3), [R6](#r6)).
  Decided with D-054, whose entry gives the reasons; `CALIBRATE` was moved at the user's request.

## 5. What would change our mind

* A power-up gesture that conflicts with an applet's use: move to another Phazerville gesture.
* An applet that needs persistent settings of its own: generalise the screen into pages (system, then one per
  applet) rather than duplicate it.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision

* **B**, Phazerville's interaction: the left encoder held at power-up for the calibration, `up` + `down` for a safe
  mode; a `SETUP` item at the end of the applet menu, holding "Calibrate".
* The wizard's navigation as Phazerville's; explicit, blocking saving with the outputs at rest; outputs at 0 V on
  the system screen.
* Version 1 settings: start applet, contrast, rotation, horizontal shift ("Center Display", useful on the SH1106),
  encoder directions. Rotation in `oc-core`; contrast and shift as two more `Display` capabilities, no-ops in Rack
  and the simulator.

<a id="r1"></a>

### R1 — 2026-11-16, lot 4c: what the implementation settled

* The menu item is `SETUP`, last, below a blank line.
* A draft applied while open; `SAVE` raises a save request; `EXIT` or the chord restores; no exit confirmation.
* Encoders read as wired.
* An explicit `START APP` line rather than the last applet chosen.
* The gestures read at the end of the boot screen; the hint `L:CALIB  UP+DN:SAFE`.
* The applet paused and the outputs at 0 V while the screen is open.
* Rotation and shift in the core, contrast by `Display::set_contrast`.
* `CALIBRATE` present but inert until lot 4d.

<a id="r2"></a>

### R2 — 2026-11-16, lot 4d: the left-encoder gesture opens the wizard

In lot 4c, with no wizard, the gesture opened the system screen on `CALIBRATE`. From 4d it opens the calibration
wizard directly, as Phazerville's `[L] => Calibrate`; the `CALIBRATE` line opens it too (D-027).

<a id="r3"></a>

### R3 — 2026-12-04: `SETUP` reached from the global settings page; the trigger delay

* `SETUP` leaves the applet menu: the global settings page, opened by a long press on `down`, opens it from its line
  (D-054). The safe-mode gesture is unchanged.
* A `TRIG DLY` line (0 to 31 ms, D-053) between `ENC RIGHT` and `CALIBRATE`, in the draft like the others.
* `START APP` now walks every applet but `-`: it took indices 0 to 7, offering the empty slot and never `ACIDITY`.

<a id="r4"></a>

### R4 — 2026-12-04: the applets play behind `SETUP`

* `SETUP` carries the trigger delay, set by ear; there is no reason left to pause the applet.
* The applets play while `SETUP` is open; it takes the panel; its draft is heard at once. Only the wizard keeps the
  outputs. In safe mode, the start applet plays behind the screen.
* Accepted consequence: a possible dropout while `SAVE` erases a flash sector (2026-12-04).

<a id="r5"></a>

### R5 — 2026-12-05: `START APP` removed

* The module reloads the last patch loaded or saved at power-up (D-060), which makes the start applet pointless.
* `START APP` leaves `SETUP` and `startup_app` leaves `Settings` (format 5, D-028). With no patch, the module starts
  on `DIAGNOSTIC`. `SETUP` opens on `CONTRAST`, in safe mode too.

<a id="r6"></a>

### R6 — 2026-12-05 (bis): `CALIBRATE` out of `SETUP`

* `CALIBRATE` moves to the global settings page (D-054, revision of the same day); the power-up gesture that opens
  the wizard stays.
* `SETUP` keeps nine lines: contrast, rotation, shift, the two encoder directions, acceleration, trigger delay,
  `SAVE`, `EXIT`.

<a id="r7"></a>

### R7 — 2026-12-06: `ENC ACCEL` and a delay held in microseconds (recorded on consolidation)

* `ENC ACCEL` joined `SETUP` with D-059 (2026-12-05), with no revision of this entry; [R6](#r6) already counted it.
* Since D-055 (2026-12-04), `TRIG DLY` is held in microseconds (`trigger_delay_micros`, at most 31 000 µs), no
  longer in milliseconds; `SETUP` still shows and sets it in milliseconds, to a tenth (`1.0ms`).

<a id="r8"></a>

### R8 — 2026-12-06: `SAVE` and `EXIT` on the left switch; `TRIG DELAY`

* `SAVE` and `EXIT` are run by the left encoder's click, the right one's no longer acting there (D-054, revision of
  2026-12-06, which gives the rule and its reasons). The right encoder still sets the values.
* The trigger delay line reads `TRIG DELAY`, no longer `TRIG DLY`; ten characters fit before the value column, as
  `SCR ROTATE` does.

<a id="r9"></a>

### R9 — 2026-12-19: `SAVE` back on the right switch, the left one leaves, no `EXIT`

* Reverses [R8](#r8)'s first point with the rule it followed (D-054): the right switch does the line picked, the left
  one leaves from any line, the draft dropped (D-075). A left click on `SAVE`, which kept the draft,
  now drops it.
* The line `EXIT` goes, the left click doing as it did: eight lines, `SAVE` the last, a detent back from the first.
* Left without saving, `SETUP` goes back to `GLOBAL` when it was opened from it, and no longer to the applet.

<a id="r10"></a>

### R10 — 2026-12-20: `ENC CHORD`

* A line after `ENC ACCEL`: the page both encoder switches open on an applet's screen, the right encoder stepping
  through them and stopping at either end (D-075, D-069).

<a id="r11"></a>

### R11 — 2026-12-21: the left click alone leaves

* The `up` + `down` chord no longer leaves the screen: the left click alone does, restoring what was in force, as on
  every page (D-075, R5).

<a id="r-new-saver-line"></a>

### R-new-saver-line — 2026-12-21: `SCR SAVER`

* A line after `SCR SHIFT`, with the screen's other lines: `OFF` (the default), 1, 2, 5, 10, 30 or 60 minutes
  without a touch of the panel before the screensaver starts by itself (D-070,
  [R-new-idle-start](D-070-screensaver.md#r-new-idle-start)); the right encoder steps through them and stops at
  either end (D-069). Ten lines, `SAVE` the last.
* Safe mode leaves it as stored: it cannot make the module hard to use. Field 3 now names what safe mode resets.
* `SCR SAVER` rather than `SCREENSAVER`, which runs into the value column.
