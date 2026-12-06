# D-020 — Boot screen: 1.5 s, outputs at rest, rendered every tick

| | |
|---|---|
| **Identifier** | D-020 |
| **Date** | 2026-12-06 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `0c2cc90` (`splash.rs`, `Engine::tick_splash`, `Engine::reset`, ABI), `ed69cbc` (the `O&C Alambic` banner); revisions: see [R1](#r1) |
| **Relations** | the build identifier under the banner, D-025; the power-up gestures read at its end, D-026; the profile restarted after it, D-029; the frame handed to the audio interrupt, D-033; the loop's paged screen it does not use, D-023 |

## 1. Context

At power-up, nothing said which firmware was running, nor that the module had finished starting. In VCV Rack, the
"Initialize" action had to behave like a power cycle. A related question: what should the CV outputs do meanwhile?

Later, the boot screen also became where the module shows its build ([R1](#r1), D-025) and where it reads the
power-up gestures (D-026).

## 2. Options considered

**Whether to show a boot screen:**

* **A** — no boot screen; the applet starts on the first tick.
* **B** — a boot screen of fixed duration, during which the applets see no input and **the outputs stay at 0 V**;
  `Engine::reset` replays it (Rack's `onReset`); `skip_splash` for tests and hosts that do not want it.

**How it is drawn:**

* on the loop's render interval, like the applets;
* on every tick.

**How its frame is sent** ([R1](#r1)):

* one page per tick, like the applets' frames on a paged display (D-023);
* whole, on every tick.

## 3. Decision

**B**:

* The boot screen lasts 1.5 s (`splash::DURATION_MICROS`). It shows the banner (`O&C Alambic v<version>`), the build
  identifier under it (D-025), the power-up gestures at the bottom (`L:CALIB  UP+DN:SAFE`, D-026), and a one-pixel
  border that traces itself clockwise around the screen.
* While it plays, no applet sees any input, and the outputs stay at rest, 0 V.
* The panel's events are drained, so that they are not replayed in one lump afterwards. The buttons held when it ends
  choose the next screen (D-026): `up` + `down` the system screen in safe mode, the left encoder the calibration
  wizard, otherwise the applets.
* It is drawn **on every tick**, whatever the render interval, and its frame is sent whole, never by pages
  ([R1](#r1)).
* `Engine::reset` plays it again, which is what Rack's "Initialize" calls; `Engine::skip_splash` jumps past it.
* The profile of D-029 restarts when it ends: its ticks do not describe the module running.

## 4. Why

* **B rather than A.** The module shows which firmware runs and that it has finished starting, after a power cycle as
  after Rack's "Initialize". The outputs stay at rest so that "nothing downstream can react to a signal before the
  module has visibly finished starting up" (the code's comment). What else was weighed was not recorded at the time.
* **1.5 s.** Long enough to read the banner and watch the border; short enough not to feel like a delay at every
  start or reset (the code's comment).
* **Every tick rather than the render interval.** The border traces smoothly.
* **The inputs drained rather than ignored.** They are not replayed in one lump once the applets take over.
* **A whole frame rather than pages** ([R1](#r1)). The boot screen keeps the outputs at rest, so its long ticks hold
  nothing back.

## 5. What would change our mind

* A module expected to work at once at power-up, such as a rack switched on in the middle of a patch: 1.5 s of
  outputs at 0 V would then be a defect.

## Open points (review of 2026-11-16)

* "0 V" at the outputs assumes a DAC already out of reset and a correct calibration. With the inverting stages
  (D-006), a DAC still in reset gives about +6 V. The firmware releases the DAC's reset before its first write, but
  nothing tests it: `TESTING.md` (level 9.1) states the expectation, and no measurement of the outputs at power-up is
  recorded.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision (retrospective, taken on 2026-08-02)

* B, 1.5 s; the animation drawn on every tick; the control inputs read and dropped; the outputs at 0 V.
* What was proposed was not recorded at the time: the commit is one line long.
* The review of 2026-11-16 raised two points: drawing every tick overruns every tick of the boot screen (a SH1106
  frame takes about 1.05 ms at 8 MHz), which D-023's option A would forbid; and the "0 V" assumption, still open.

<a id="r1"></a>

### R1 — 2026-12-06: recorded on consolidation

Changes made by other decisions, never recorded here:

* **2026-11-16, D-025.** The build identifier is drawn under the banner; since 2026-11-22 the engine holds it and
  passes it to each render.
* **2026-11-16, D-026.** The buttons are no longer simply dropped: those held at the end choose the next screen, and a
  line recalls the gestures.
* **2026-11-16, D-029.** The profile is cleared when the boot screen ends.
* **2026-11-17, lot 3c2 (D-023, option C+).** The loop sends the applets' frames one page per tick; the boot screen
  keeps sending whole frames, its long ticks holding nothing back (`f4299a6`).
* **2026-11-17, D-033 (lot 7c).** On the module, `present` only copies the frame for the audio interrupt, which sends
  it between two DAC writes. A whole frame no longer makes a long tick there.

This settles the review's first point: D-023 took option C+, not the signal-rate interrupt of option A, and since
D-033 a boot-screen tick costs a copy of the frame on the module.
