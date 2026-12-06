# D-012 — The native simulator as the main harness; Renode limited to a smoke test, not done

| | |
|---|---|
| **Identifier** | D-012 |
| **Date** | 2026-11-16 (retrospective; decided on 2026-08-01, [R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective) |
| **Commits** | `84f9d86` (simulator), `d173510` (Renode recorded as not done) |
| **Relations** | runs the core of D-002; the simulator of D-013; the test strategy of D-014; the smoke test lost its UART with D-011 |

## 1. Context

The firmware cannot be tested without hardware. Two ways bring the tests closer to the target:

* emulate the microcontroller: Renode has an i.MX RT1064 platform and a GPT model;
* run the behaviour on the host, behind the platform traits of D-002.

## 2. Options considered

**The harness:**

* **A** — Renode as the main harness, with C# models of the ADC, LPSPI, the DAC8565 and the OLED. It tests the real
  ARM binary, but the foundation plan put these models at "1 to 2 weeks".
* **B** — the native simulation of `oc-core` as the everyday harness, Renode reduced to a **smoke test**: "the real
  ARM ELF boots and logs its banner on LPUART".
* **C** — no emulator; the real module as the only test of the binary.

**The smoke test once the UART was gone** (D-011, `d173510`):

* a banner over USB CDC;
* semihosting;
* observing the SPI writes;
* none of them, the item left open.

## 3. Decision

**B** for the harness: the simulator (D-013) is the everyday harness.

The Renode smoke test, as written, cannot be done, since the firmware drives no UART (D-011). It **has not been
replaced**: none of its alternatives is implemented.

In practice **C** covers the binary: bringing up the module (D-011) found in a day defects that a boot smoke test
would not have seen (the OLED's addressing mode, missing pull-ups). The manual checklist is `TESTING.md` Level 9.

## 4. Why

* **B rather than A.** Models of four peripherals were out of proportion at that stage.
* **B rather than C alone.** The simulator lets one play with the module without hardware, and turn a defect found by
  hand into a committed test (D-013).
* **The smoke test left open rather than dropped in silence** (`d173510`). Its alternatives are written down; why
  none was taken up was not recorded at the time.

## 5. What would change our mind

* A boot defect (FCB, IVT, clock initialisation) that shows only on the module and costs several flash-and-try
  cycles: a Renode smoke test that "reaches `main` and writes on the SPI bus" would pay for itself.
* Timing is tested neither by the simulator nor by Renode without faithful models: the audio interrupt and the DMA
  of D-033 are judged by measurement on the module alone, through the probe's profile since D-029.

## Open points (review of 2026-11-16)

* The smoke test has been "open" since 2026-08-01, with no deadline; `AGENTS.md` ("Not done yet") and `TESTING.md`
  still list it. Either abandon it formally (`abandoned` for that point, and its removal from the lists of gaps), or
  restate it as a dated task: an ELF that reaches `main` and writes the first DAC word, observed in Renode. Left
  open for ever, it dilutes the list of real gaps.

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (retrospective, recorded on 2026-11-16)

* **B**: the foundation plan's Key Decision 3, marked as validated.
* When D-011 removed the UART, the item was not deleted in silence (`d173510`): "The item is left open with the
  alternatives spelled out rather than quietly dropped".
