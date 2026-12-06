# D-008 — A cooperative 1 kHz loop, no RTOS; rendering decoupled; the audio path in an interrupt beside it

| | |
|---|---|
| **Identifier** | D-008 |
| **Date** | 2026-12-06 (last revision, [R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `555f492` (`Engine::set_render_interval`, benchmarks), `ec140ed` (the loop in `main.rs`, `TICK_PERIOD_MICROS`, `RENDER_INTERVAL_TICKS`); revisions: see [R1](#r1) and [R2](#r2) |
| **Relations** | the execution model's question in D-023 (option C+ kept this loop); the audio interrupt of D-033 and its per-sample rendering in D-042; the screen in D-009; USB polled per D-011; the CV inputs converted by hardware in D-055 |

## 1. Context

The first applet is an I/O diagnostic: read 4 CVs and 4 triggers, drive 4 outputs, display. The reference O&C
firmware runs on two ISRs (core at 60 µs, UI at 1 ms). The execution model of the first milestone had to be chosen,
and the screen's cost with it: the `criterion` benchmarks show rendering costs about **a thousand times** the state
update, and a full SH1106 frame (8 pages × 131 bytes) takes ≈ 1.05 ms of SPI at 8 MHz.

Needs that appeared later:

* short triggers were lost and the outputs jumped while the screen was sent ([R2](#r2));
* the audio path needs outputs written at tens of kilohertz ([R1](#r1)).

## 2. Options considered

**The control loop:**

* **A** — a `loop` paced by busy-waiting on the microsecond clock, without interrupts, one `tick()` per
  millisecond.
* **B** — RTIC (priorities, shared resources) or Embassy (async).
* **C** — the reference's two ISRs directly (60 µs + 1 ms).

**The screen:**

* redraw on every tick;
* decouple the rendering rate from the control loop.

**Outputs above the kilohertz** ([R1](#r1)):

* a faster loop or a second ISR at a control rate (D-023, options A and B);
* an interrupt beside the loop, alone writing the DAC and sending the screen (D-033).

## 3. Decision

**A** for control, with an audio path beside it ([R1](#r1)):

* A cooperative loop at 1 kHz (`main.rs`), no RTOS and no scheduler. It reads the inputs (latched trigger edges,
  the latest CV conversions, the panel), runs `Engine::tick`, publishes the outputs' parameters to the audio path,
  and serves USB.
* The schedule is fixed: each deadline is one period after the previous one. An overrunning tick re-anchors it and
  the next starts at once, without accumulating debt ([R2](#r2)). USB is served while waiting, as long as the
  longest poll so far still fits (D-011).
* Applets receive the time actually elapsed (`elapsed_micros`), not a nominal step.
* The engine draws one tick in 20 (≈ 50 Hz, `RENDER_INTERVAL_TICKS`); the frame is sent outside the loop (D-009).
* The outputs and the screen belong to the audio path: the DAC written by DMA at 47 619 Hz, the DMA's interrupt
  computing each sample and sending the screen between bursts (D-033, D-042). The loop hands it the outputs'
  parameters and the drawn frame through mailboxes, in short critical sections.
* The trigger edges are captured by the GPIO edge detector and the CV inputs converted by hardware between ticks,
  so the loop neither misses short pulses nor waits on the ADC (D-023, D-055, [R2](#r2)).

## 4. Why

* **A rather than B or C.** The foundation plan, Key Decision 7 (validated): "a cooperative main loop without an
  RTOS at first: `loop` + timer, no scheduler. Concurrent complexity is avoided until it is justified; `rtic`
  remains a documented later option." The loop is trivial to reason about, and D-002 keeps behaviour independent
  of this choice.
* **Decoupled rendering rather than every tick.** Rendering costs three orders of magnitude more than the signal
  path; the benchmarks of `555f492` decoupled it while "the CV outputs are still refreshed on every tick".
* **An interrupt beside the loop rather than a faster loop** ([R1](#r1)). Reasons in D-023 and D-033: the control
  path stays at 1 kHz, and the jitter of the loop no longer reaches the outputs.
* **A fixed schedule rather than a deadline taken after the wait** ([R2](#r2)). Measured, every period was 2.5 µs
  late: the wait's own lateness added up (`28749a1`).

## 5. What would change our mind

* An applet that needs control faster than 1 kHz (envelopes of the order of a millisecond, triggers dated better
  than a tick): D-023's option A, preceded by the non-blocking sampling D-055 brought.

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (recorded on 2026-11-16)

* Option A, with rendering one tick in 20. USB CDC polled in the loop and while waiting.
* What else was weighed at the time was not recorded beyond the foundation plan's Key Decision 7.
* A tick's work measured at ≈ 20 µs without rendering (reported by the ISR plan).
* Signals then: an output rate above the kilohertz (D-023); a troublesome jitter on the outputs, there by
  construction, since one tick in twenty carried the OLED transfer (≈ 1 ms).
* Open points of the review of 2026-11-16: that jitter, never measured, worsened the loss of short triggers
  (D-019), acceptable for a diagnostic, not for the first musical applet; and while D-023 was `proposed`, no applet
  should depend on a rate above 1 kHz.

<a id="r1"></a>

### R1 — 2026-11-17: an interrupt beside the loop (D-033, lot 7c)

* The 1 kHz loop stays the control context (inputs, panel, applets, drawing, USB).
* A timer interrupt at 48 kHz, highest priority, joins it: it alone writes the DAC and sends the screen.
* The loop hands it the outputs' parameters and the drawn frame through `MAILBOX`, under a critical section; the
  loop's jitter no longer touches the outputs.
* The signal "an output rate above the kilohertz" arrived and is answered here.

<a id="r2"></a>

### R2 — 2026-12-06: the loop since the review (recorded on consolidation)

Changes made by other decisions and not recorded here at the time:

* **The fixed schedule** (2026-11-16, `28749a1`): the probe's profile showed every period 2.5 µs late, so deadlines
  follow each other one period apart, re-anchored only after an overrun.
* **Option C+** (D-023, revision of 2026-11-17, lot 3c): trigger edges captured by the GPIO edge detector, and the
  frame sent one page per tick. Measured on the module: 0.94 ms triggers counted 960 / 960, 1,000 ticks per second,
  every period within 4 µs of its target. Both open points of the review of 2026-11-16 are settled: the jitter is
  measured and no longer loses triggers, and D-023 is decided.
* **The DAC by DMA** (D-033, revision of 2026-11-18, lot 7e): the DMA writes the DAC at 47 619 Hz, and its
  interrupt computes the samples and sends the screen; R1's timer interrupt is gone.
* **The CV inputs converted by hardware** (D-055, 2026-12-04): the loop reads the latest conversions instead of
  sampling the four inputs (≈ 0.29 ms per tick before).
