# D-023 — The loop's rate: option C+, a 1 kHz loop without gaps; beyond it, the audio path and the ADC chain

| | |
|---|---|
| **Identifier** | D-023 |
| **Date** | 2026-12-06 (last revision, [R4](#r4)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | study: `83be36f`, `c8b3039` (`docs/audio/`); plan A: `git show a84bd00:docs/plan/etape-3-plan-a-isr-16khz.md` (removed with the finished steps' plans, D-001 [R5](D-001-repository-conventions.md#r5)); revisions: `ea716cc` ([R1](#r1)), `c2c6121`, `c771353`, `f4299a6`, `c21a765`, `7af0c64` ([R2](#r2)), `59faa2c` ([R3](#r3)) |
| **Relations** | keeps the 1 kHz loop of D-008; revised D-019 (edges captured) and D-009 / D-010 (the screen by pages); its option B became the audio path of D-033; its third ADC lead became D-055; the probe of D-029 measured it |

## 1. Context

D-008 runs the whole firmware in a cooperative loop at 1 kHz. Two documents wanted to leave it, for two different
reasons:

* plan A, `docs/plan/etape-3-plan-a-isr-16khz.md` (2026-08-02, long kept outside git, since removed: see **Commits**), aims at the reference
  firmware's **control rate**: the signal path in an interrupt at 16 666 Hz (60 µs: ADC, applet, DAC), the UI in the
  main loop at about 1 kHz (panel, OLED render at about 50 Hz, USB);
* the study `docs/audio/synthese-audio-sur-ornament-and-crime.md` (§ 12–13) aims at **audio**: output at 48 kHz,
  internal ×4 oversampling, the DAC fed by **double-buffered DMA**, the audio interrupt at the highest NVIC priority,
  CV decimated from it, the OLED frame cut up.

A common constraint: the DAC and the OLED share the SPI bus (D-010). A whole OLED frame costs about 1.05 ms, a page
about 131 µs, more than a 60 µs period.

The measurements of lot 3b then showed what the 1 kHz loop actually lost: short triggers, and a 2 ms gap whenever the
screen was sent ([R2](#r2)).

## 2. Options considered

**The loop's rate:**

* **A** — *the 16 666 Hz plan*: `Engine::tick` split into `signal_tick` / `ui_tick` (`tick()` composing them, for the
  simulator and Rack); GPT2 as a periodic interrupt, GPT1 as a free-running clock; UI parameters passed to the signal
  path by atomics; the OLED sent from the UI loop **with the GPT2 interrupt masked** during the transaction; no RTIC.
  Cost the plan accepted: about 16 missed deadlines per OLED frame, about 50 bursts a second, an `overdue` counter.
* **B** — *the study's audio architecture*: an interrupt at 48 kHz, the DAC fed by timer-triggered DMA on a double
  buffer, the OLED frame split between periods, NVIC priorities, DMA buffers outside the data cache.
* **C** — keep D-008, and raise the rate only for an applet that asks for it.
* **C+** — C, completed by what C needed anyway: trigger edges captured independently, and no screen transaction that
  holds the signal path back more than a period ([R1](#r1), [R2](#r2)).

**Sending the screen** ([R1](#r1)):

* whole, under a masked interrupt (A as written);
* page by page between two deadlines, as the reference firmware does in its interrupt.

**The shape in `oc-core`:** `signal_tick` / `ui_tick` now, or once A is designed ([R2](#r2)).

## 3. Decision

**Option C+** ([R2](#r2)):

* The control loop stays at 1 kHz (D-008).
* Trigger edges are captured by the GPIO edge detector, read and cleared once per tick, with no interrupt (D-019).
* No screen transaction holds the loop back more than a period. In lot 3c2 the loop sent one page per tick after the
  drawing. Since D-033 the module hands the frame to the audio interrupt, which sends it in chunks between DAC
  writes; the loop's paging stays in `oc-core` (`Display::page_count`), used by no backend today ([R4](#r4)).
* The `signal_tick` / `ui_tick` split is not made; it is the first lot of option A, if A comes.
* Plan A stays recorded as written, not adopted.

**Beyond C+** ([R3](#r3), [R4](#r4)):

* The audio path is option B, taken by D-033: the DAC fed by DMA at 47 619 Hz, a clock per peripheral, the bus owned
  by the audio interrupt.
* The CV inputs are converted by hardware, PIT → XBAR → ADC_ETC, and read without waiting by the loop (D-055).
* Option A remains the path for a control rate above 1 kHz.

## 4. Why

* **C+ rather than A or B for the loop** ([R2](#r2)). A and B both first need non-blocking sampling (about 72 µs per
  channel when blocking, more than a 60 µs period) and an OLED sent by DMA or in chunks under the period: two projects
  of their own, not details of A. No audio applet was planned before the audio path step; the next applets lived at
  1 kHz. The defects seen, short triggers lost and a 2 ms gap, could be fixed at 1 kHz.
* **Pages rather than a masked interrupt** ([R1](#r1)). A as written leaves gaps of about 1 ms every 20 ms in the
  signal path, which the audio study calls unacceptable ("not an architecture"). Sending page by page is the only
  variant of A that remains a step towards B; Squares-and-Circles plays audio without ticks on the same bus.
* **The split deferred** ([R2](#r2)). C+ runs without it, and its right shape depends on what A would share between
  the interrupt and the loop (atomics, parameters, applet state), which is not designed.
* **B for audio.** See D-033.

## 5. What would change our mind

* An applet that needs a control rate above 1 kHz: envelopes of the order of a millisecond, triggers timed better than
  a tick. That leads to A, the tick's split first; the non-blocking sampling it needed exists since D-055
  ([R4](#r4)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: recorded as proposed (a plan of 2026-08-02, a study of 2026-08-23 and 2026-09-03)

* Options A, B and C. The local plan proposed A ("Key Decisions" 1 to 6: exactly 16 666 Hz, GPT2, no RTIC, the split
  in `oc-core`, the OLED under a masked interrupt, the simulator and Rack unchanged). The audio study, written later,
  recommended B for any audio path.
* Nothing decided. To settle, in order: the next applet's goal (control or audio), the bus sharing (measure a frame,
  and what Squares-and-Circles does on the same bus), the shape in `oc-core`.
* Signals then: a paged frame fitting between two samples at 16 666 Hz would make A without masking acceptable; no
  audio applet in the medium term would make C the cheapest, provided trigger capture was fixed (D-019). Replaced by
  [R2](#r2).
* The review of 2026-11-16 raised three points: the plan lived in a file excluded from git ([R1](#r1)); A and B are
  incompatible as written ([R1](#r1), [R2](#r2)); A's side effects on D-010, D-018, D-019 and D-020 ([R4](#r4)).

<a id="r1"></a>

### R1 — 2026-11-16, lot 3a: the plan tracked by git, the screen by pages proposed

* Plan A is tracked under `docs/plan/etape-3-plan-a-isr-16khz.md`, with a banner listing what later revisions made
  obsolete (trigger debouncing, `patched`) and its conflict with the audio study.
* Proposed for lot 3c: whatever the option, no OLED transaction masks the signal path more than a period; the frame
  goes page by page (about 131 µs, or half a page) between two deadlines, as the reference firmware does. To be
  confirmed by lot 3b's measurement before adoption.

<a id="r2"></a>

### R2 — 2026-11-17, lot 3c: option C+ adopted on lot 3b's measurements

* Measured with the probe (D-029) on the TLM module, indicative: an OLED page about 145 µs, a frame about 1.16 ms,
  drawing the diagnostic screen about 0.63 ms, blocking sampling of the four CVs about 0.29 ms; a render tick about
  2.1 ms, hence about 947 ticks a second; 39 % of 0.94 ms triggers lost. The planned GPIO and oscilloscope protocol was
  not needed.
* C+ adopted: edge capture (D-019), the screen by pages, the boot screen keeping whole frames (D-009, D-010, D-020),
  the tick's split in `oc-core`, plan A kept as written. Plan: `git show bbc914f:docs/plan/etape-3c-cadence.md`.
* New signals, replacing those of [R0](#r0): a control rate above 1 kHz leads to A, after non-blocking sampling; an
  audio path leads to B. C+ is the first step of both.
* Checked on the module (lots 3c1 and 3c2): 960 / 960 triggers of 0.94 ms (588 before); 1 000 ticks a second (about
  947 before), every period within 4 µs of its target.
* Lot 3c3, the `signal_tick` / `ui_tick` split, deferred to option A.

<a id="r3"></a>

### R3 — 2026-11-17: leads beyond C+, the ADC on hold, the DAC first

* Blocking sampling was the largest cost of a tick (about 288 µs, about 29 %). The ADC is put on hold: the Teensy 4.0
  limits its ambitions, and the DAC is what matters for sound.
* Three ADC leads, from the cheapest: a faster ADC clock, still blocking; conversions started by the loop and finished
  while it waits for the tick's end; a hardware chain, timer → ADC_ETC → DMA.
* Four DAC leads for audio, which add up: a clock per peripheral (the DAC fast, the OLED at 8 MHz), revising D-010;
  timer-triggered double-buffered DMA; the audio interrupt at the highest priority, DMA buffers outside the cache; the
  OLED sent between two DAC writes (D-009).

<a id="r4"></a>

### R4 — 2026-12-06: recorded on consolidation

What other decisions did to this one, never recorded here:

* **The audio path took option B** (D-033, 2026-11-17 and 2026-11-18): an interrupt at 47 619 Hz, a clock per
  peripheral, then the DAC by DMA; the per-sample rendering of D-042. The signal "an audio path leads to B" has been
  acted on.
* **The screen left the loop on the module** (D-033, revision of 2026-11-17, lot 7c): `present` copies the frame for
  the audio interrupt, which sends it in chunks. The loop's paging from lot 3c2 stays in the core but no backend uses
  it.
* **The ADC went beyond the leads** (D-055, 2026-12-04): a hardware chain PIT → XBAR → ADC_ETC, read without waiting by
  the loop. The non-blocking sampling that option A needed first exists.
* **The review's third point is settled**: D-010 was revised by D-033 (the bus owned by the interrupt), D-019 by the
  edge capture, and D-020 needs nothing, no signal-rate interrupt having come. D-018 keeps its own signal, a panic in
  the audio interrupt.
