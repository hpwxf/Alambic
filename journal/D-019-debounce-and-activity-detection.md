# D-019 — Debounce for the buttons, trigger edges captured by hardware; activity by peak-to-peak, no cable presence

| | |
|---|---|
| **Identifier** | D-019 |
| **Date** | 2026-12-06 (last revision, [R4](#r4)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `555f492` (`debounce.rs`, `signal.rs`), `ec140ed` (`is_patched` always true on the firmware), `a839a03` (`ButtonReader` debounces the buttons for every applet); revisions: `3cf09e9` ([R1](#r1)), `c87b305` ([R2](#r2)), `c771353` and `2f3d188` ([R3](#r3)) |
| **Relations** | D-024 derives an input's presence from the signal, and keeps this entry's rule that no backend reports a cable; the 1 kHz loop of D-008 and its option C+ (D-023); the pad hysteresis of D-007; the trigger delay of D-053 |

## 1. Context

The module has two families of digital inputs:

* the **buttons and encoder switches**, mechanical, which bounce;
* the **trigger inputs**, electronic, which receive Eurorack pulses, often 1 to 10 ms wide, sometimes less.

Besides, the Ornament & Crime's jacks have no detection contact: the firmware cannot know whether a cable is plugged
in, while the diagnostic screen wanted to show it.

A measurement then showed that sampling the triggers once per tick loses short pulses, even without a time filter
([R3](#r3)).

## 2. Options considered

**Debouncing the digital inputs:**

* **A** — one debouncer for every input: a level is accepted only after `N` identical consecutive samples (`N = 3`,
  3 ms at 1 kHz).
* **B** — a debouncer for the mechanical contacts only; for the triggers, **edge** detection without a time filter
  ([R1](#r1)).

**Catching a trigger shorter than a tick** ([R3](#r3)):

* sampling the level once per tick;
* a GPIO interrupt on each edge, as the reference firmware does;
* sampling at a signal-rate interrupt (D-023, option A);
* the GPIO **edge detector** read and cleared once per tick, its interrupt line left closed.

**Showing whether an input carries a signal:**

* **C** — `AnalogIn::is_patched` in the platform trait, filled in by each backend as it can.
* **D** — **activity** detection by peak-to-peak excursion over blocks of samples, computed in `oc-core` from the
  levels read alone.

## 3. Decision

**Mechanical contacts:** debounced over `DEFAULT_STABLE_SAMPLES` = 3 samples (3 ms at 1 kHz), by `ButtonReader` for
every applet.

**Triggers** ([R1](#r1), [R3](#r3)):

* No time filter: `TRIGGER_STABLE_SAMPLES` = 1, a level is accepted on its first sample.
* On the module, the RT1062's GPIO edge detector watches, for each trigger, the edge where the gate rises at the jack
  (the pin's falling edge, behind the inverting buffer). Its status bit holds until the loop reads and clears it, once
  per tick. No interrupt is taken: the NVIC line stays closed.
* The configuration lives in `oc-board` (`TriggerPin`, from `TRIGGER_POLARITY`); `imxrt-hal` provides it without
  `unsafe` ([R4](#r4)).
* `oc-drivers` reads "high now, **or** risen since the previous read" (`EdgeCapture`, `Triggers::sample_capturing`).
  A pulse shorter than a tick is seen during one tick, so counted once; a long pulse is not counted twice.
* VCV Rack applies the same rule between two ticks, on the levels Rack gives at its sample rate (`oc-vcv-ffi`). The
  simulator provides levels per tick and has nothing to do.
* The contract: `DigitalIn::trigger_state` may report a pulse that has already fallen, for a backend that captures
  edges. The core, the one-sample edge detection and the applets do not change.

**Signal presence** ([R2](#r2)):

* **D alone**: `SignalDetector`, peak-to-peak over `DEFAULT_WINDOW` = 256 samples (about 0.25 s at 1 kHz), threshold
  `DEFAULT_ACTIVITY_THRESHOLD_MV` = 40 mV, identical on the three backends.
* No backend reports whether a cable is plugged in: the platform trait has no such field, and VCV Rack's
  `isConnected()` is not passed on.

## 4. Why

* **B rather than A for the triggers** ([R1](#r1)). An electronic edge does not bounce, and 1 ms is a common trigger
  width in Eurorack. The filter protected from nothing and lost real triggers.
* **A for the mechanical contacts.** They bounce. At 1 kHz, three samples reject bounce shorter than 3 ms and add at
  most 3 ms of latency, inaudible for gate timing (comment of `debounce.rs`).
* **The edge detector rather than sampling alone** ([R3](#r3)). Sampled once per tick, 39 % of 0.94 ms triggers were
  lost on the module. Removing the filter was necessary, not sufficient.
* **The edge detector rather than an interrupt.** No interrupt is taken, so the cooperative loop of D-008 holds; the
  bit only waits for the next tick.
* **D rather than C** ([R2](#r2)). The hardware cannot answer: any value is either a constant lie (`true` on the
  module) or information only one backend has (Rack). Both break D-002: the same applet drew different screens on
  each backend.

## 5. What would change our mind

* A module that misses triggers on a real patch, now that edges shorter than a tick are captured.
* Two triggers less than a tick apart that must be told apart: the edge detector counts them as one ([R3](#r3)).
* An applet that comes to depend on a cable's presence from a backend: it would behave differently in Rack and on the
  module. D-024 derives presence from the signal instead.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision (retrospective, taken on 2026-08-01)

* A for both families: three identical samples for buttons and triggers alike. The reference scenario
  `trigger_burst.scn` counted 10 ms pulses on TR1 and treated 1 ms pulses on TR2 as bounce.
* C and D together: `AnalogIn::is_patched` in the platform trait, answered `true` by the firmware ("the honest
  answer is always connected"), and `SignalDetector` beside it.
* The review of 2026-11-16 raised two points, settled the same day by [R1](#r1) and [R2](#r2): triggers shorter than
  3 ms lost by construction, and `is_patched` diverging between backends.

<a id="r1"></a>

### R1 — 2026-11-16, lot 3a: triggers without a time filter

* B replaces A for the triggers: `TRIGGER_STABLE_SAMPLES = 1`; `DEFAULT_STABLE_SAMPLES = 3` stays for the mechanical
  contacts. `EdgeCounter::default()` takes the trigger configuration.
* `trigger_burst` now carries three 1 ms triggers on TR2, all counted.
* Left open: a pulse shorter than a tick, or one that falls in the long OLED tick (D-008), can still slip between two
  samples. Only an interrupt or a faster capture catches it ([R3](#r3)).
* Price accepted: a one-sample glitch counts as a trigger, and a push button patched into a trigger input counts its
  bounces (`TESTING.md`, level 9.3).

<a id="r2"></a>

### R2 — 2026-11-16, lot 3a: no cable presence

* D alone replaces C + D. `AnalogIn::is_patched` leaves the platform trait, with everything that carried it: the
  snapshot's field, the diagnostic screen's `P` / `.` column, the mock's setters, the scenarios' `patch` event, the
  simulator's key and indicator, and the last parameter of `oc_engine_set_cv_in`.
* Price accepted: Rack loses exact information. An input plugged in but static and an unplugged one cannot be told
  apart, as on the module. The C ABI changed without compatibility: nothing was distributed.
* An applet that wants a cable's presence derives it from the signal (D-024, the same day).

<a id="r3"></a>

### R3 — 2026-11-17, lot 3c1: trigger edges captured by hardware

* Measured in lot 3b (32 Hz pulses, D-023): sampled once per tick, 39 % of 0.94 ms triggers lost, 3.9 % at 1.56 ms,
  0.7 % at 2.5 ms.
* The GPIO edge detector, read and cleared once per tick, the NVIC line closed; `EdgeCapture` and
  `Triggers::sample_capturing` in `oc-drivers`; the same rule in VCV Rack, between two ticks.
* Two edges within one tick make one: accepted, with no musical use under 1 ms apart. A glitch of a few µs that
  sampling missed is now seen; the pads' hysteresis (D-007) is on.
* Checked on the TLM module (32 Hz, 30 s): 960 / 960 at 0.94 ms (588 before), 960 / 960 at 15.6 ms, none at rest with
  a cable plugged in. Detail: `docs/plan/avancement/etape-3.md`.
* This settles the review's remaining point, capture by interrupt to be decided with D-023: D-023's option C+ took
  the edge detector instead (D-023, revision of 2026-11-17).

<a id="r4"></a>

### R4 — 2026-12-06: recorded on consolidation

* `TriggerPin` and the trigger polarity moved from the firmware's `board.rs` to the `oc-board` crate with the rest of
  the pinout (D-007, revision of 2026-11-26). The text in force names the crate.
