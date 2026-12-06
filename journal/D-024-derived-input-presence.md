# D-024 — An input's presence derived from the signal: one mechanism, a closed set of settings

| | |
|---|---|
| **Identifier** | D-024 |
| **Date** | 2026-12-06 (last revision, [R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `089f888` (this entry), `19a1a59` (`oc_core::presence`); revisions: `f5d02f2` ([R1](#r1)) |
| **Relations** | completes D-019 (its activity detector is one source of evidence) and keeps its rule that no backend reports a cable; serves D-002 (the same behaviour on the three backends); the calibration of D-027 set its threshold; the ports' value at `OFF` of D-046 ([R2](#r2)) |

## 1. Context

D-019 removed `AnalogIn::is_patched`: the module cannot detect a cable (its jacks have no contact wired to the
microcontroller), and the value VCV Rack gave (`isConnected()`) made the backends diverge. The need remains: an applet
wants to know whether an input "carries something", to take a **default value** otherwise (an internal clock without
an external one, a parameter that falls back to its setting).

Constraints:

* the behaviour is **portable** between the module, the simulator and VCV Rack;
* **no hardware change**, not even on a free pin: the TLM module is one example, and the firmware must run on any
  Ornament & Crime.

What the reference firmwares do (code read on 2026-11-16, Phazerville `ebabdaa`, Squares-and-Circles `dbbd707`): none
detects a cable in hardware. Three software idioms:

* **Phazerville, `Calculate.h`**: a Rand channel is "unclocked" until its first clock edge, then stays clocked; channel
  2 takes TR1's clock while it has none of its own (software normalisation);
* **Squares-and-Circles, `hasTrig()` / `hasAccent()`**: an input is "patched" if the user assigned it in the
  I/O-Configuration page (declared, remembered routing);
* **Squares-and-Circles, Rings**: an input counts as patched if its energy exceeded −50 dBFS within the last 100 ms
  ("There are no jacks here"): activity with hold.

## 2. Options considered

* **A** — restore `is_patched` with three states (`Patched` / `Unpatched` / `Unknown`), the module answering `Unknown`.
* **B** — let each applet pick and code its own idiom among the three.
* **C** — **one mechanism in `oc-core`**: *recent activity with hold*. An input is present if it has shown evidence of
  a signal within the last hold period; Phazerville's first edge is the case of an infinite hold. Settings from a
  **closed set**, picked by the applet. Squares-and-Circles' declared routing would later become an **override**
  (force present or absent from a menu), not a third detection.
* **D** — provide nothing: the convention "unplugged = 0 V", each parameter being its setting plus a CV.

## 3. Decision

**C**, in `oc_core::presence`, with D as a companion rule:

* **`CvPresence`**: evidence is activity from `SignalDetector` (peak-to-peak at least 40 mV, D-019) **or** a level
  more than `CV_LEVEL_THRESHOLD_MV` = 50 mV away from 0 V ([R1](#r1)); held `CV_HOLD_MICROS` = 300 ms.
* **`TriggerPresence`**: evidence is a rising edge. Two settings: `latch()`, present from the first edge until
  `reset()` (Phazerville's idiom); `clock()`, held `CLOCK_HOLD_MICROS` = 2 s, so a stopped clock becomes absent again.
* The generic detector (hold, latch) is **private** to the module: an applet takes one of the three settings and
  cannot invent another.
* Time is counted in **elapsed microseconds** (`InputSnapshot::elapsed_micros`), not in ticks.
* Everything is computed in `oc-core` from the levels read alone: the three backends give the same result for the same
  levels. VCV Rack's `isConnected()` stays unused, and no backend can report presence (D-019).
* `DIAGNOSTIC` shows each CV input's presence (`P` / `.`), so the state is visible and checkable at level 9.
* Two companion rules: pick, where possible, a default close to what 0 V would give; show the presence state on the
  screen of the applet that uses it.
* Deferred: the override by declared routing. It would sit on top of the detection without changing its definition.

The known blind spot: an input held at exactly 0 V (within 50 mV) reads as absent.

## 4. Why

* **C rather than A.** A keeps Rack's exact information, but the module, answering `Unknown`, never uses the default:
  the behaviour tested on the host is not the module's.
* **C rather than B.** With an idiom per applet, each applet has its own notion of "plugged in": the user cannot
  predict when a default applies, and each variant is tested on its own.
* **C with D rather than D alone.** D covers additive defaults, not a default that *replaces* the value (an internal
  clock, an internal source). As a companion rule it makes the residual error harmless.
* **A closed set rather than a generic detector.** An applet cannot invent its own notion of presence.
* **A 300 ms hold.** An LFO crossing 0 V does not flicker absent.
* **50 mV** ([R1](#r1)). About three times the worst excursion measured at rest on a calibrated module; about six
  tenths of a semitone at 1 V/oct.
* **Microseconds rather than ticks.** The durations hold if the loop's rate changes (D-023).

## 5. What would change our mind

* Another module, uncalibrated or noisier, that shows `P` on an unplugged input: revise the threshold or wait for its
  calibration, rather than invent another detection ([R1](#r1)).
* A real applet that none of the three settings serves: add a setting to the closed set, as a revision of this entry,
  not a local idiom.
* An Ornament & Crime board whose jack contacts reach the microcontroller: it could give one more piece of evidence,
  provided the other backends have an equivalent; otherwise it would be a divergence (D-002).

## Open points (review of 2026-12-06)

* Whether the deferred override is still to be built, now that an applet's input port declares what it reads when
  routed to `OFF` (D-046, revision of 2026-12-04), and whether `TriggerPresence`, used by no applet, is still needed
  ([R2](#r2)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision

* C with D as a companion rule, no source that only one backend has. `CvPresence` (activity or a level more than
  100 mV from 0 V, held 300 ms), `TriggerPresence` (latch or clock, 2 s), the generic detector private, time in
  microseconds, `P` / `.` on the diagnostic screen.
* 100 mV covered the offset expected from the provisional calibration (D-006) while staying musically negligible, a
  little over a semitone.
* Signal then: an unplugged input read above 100 mV at level 9. Replaced by [R1](#r1).
* The override by declared routing deferred until settings menus and persistence existed.

<a id="r1"></a>

### R1 — 2026-11-16, step 4, lot 4f: the CV threshold measured, 50 mV

* The 100 mV threshold covered the provisional calibration's error (an input zero at mid-scale, wrong: D-027).
* Measured on the calibrated TLM module: unplugged inputs within ±10 mV of 0 V at worst, 17 mV peak-to-peak at worst,
  no activity at rest.
* `CV_LEVEL_THRESHOLD_MV` becomes 50 mV, about three times the worst excursion at rest. The hold is unchanged.

<a id="r2"></a>

### R2 — 2026-12-06: recorded on consolidation

* On 2026-12-06 only `DIAGNOSTIC` uses `oc_core::presence` (`CvPresence`); `TriggerPresence` has no user.
* The defaults this entry was for came another way. Since D-046's revision of 2026-12-04, an applet's input port
  declares what it reads when routed to `OFF`: low, high, or the source of another port, like a normalised jack in
  Eurorack. That is a routing choice, not a detection: an empty jack still reads low, and the rule of D-019 holds.
* No decision relates the two: an open point is added.
