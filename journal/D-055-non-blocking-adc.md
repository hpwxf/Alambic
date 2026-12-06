# D-055 — CV inputs converted continuously by the hardware; the trigger delay in time, with no wait

| | |
|---|---|
| **Identifier** | D-055 |
| **Date** | 2026-12-04 (last revision, [R4](#r4)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | the entry alone: `e656ff4`; implementation `a9472a5` (issue #42, step 3); revisions: see [R1](#r1) to [R4](#r4) |
| **Relations** | settles D-023's "waiting ADC" track (tracks beyond C+); revises D-053 (delay counted in ticks) and D-028 (settings format); the cooperative loop of D-008; the PIT of D-033; the `unsafe` rule of `AGENTS.md` |

## 1. Context

Each tick of the control loop (D-008) converted the four CV inputs one after the other on ADC1 (channels 5, 6, 15
and 11; 12 bits, `Avg4`, `Medium` speed), waiting for each conversion. That took about 72 µs per channel and 288 µs
per tick: the largest stage of the tick (`docs/plan/avancement/etape-5.md`), close to 29 % of the time at 1 kHz.
The wait also fixed the choice of the loop's rate: at 2 kHz it would take 58 % of the time (issue #42).

Since D-053, the triggers are read before the ADC, so that a reported edge goes with a CV converted after it. A
global delay (`TRIG DLY`) holds back every trigger input, jack or internal port, to let the source settle. That
delay counted in ticks: changing the rate would change the meaning of every stored setting.

The criterion: the difference between an internal route and a cable must be inaudible, and the loop's rate must be
free to change without revisiting the inputs.

At implementation, the ADC's asynchronous clock turned out to vary from chip to chip, and the hardware chain needed a
fallback for a module where it does not run ([R1](#r1)). On the module, the chain at first did not run ([R2](#r2)).

## 2. Options considered

**The mechanism** (D-023's tracks, from the cheapest to the costliest):

1. a faster ADC clock, still waiting: 20 to 40 µs for the four channels, its noise to check;
2. conversions started by the loop and read on the next tick: the wait leaves the tick, the CVs are one tick late,
   the conversion rate is tied to the loop's;
3. an end-of-conversion interrupt that moves from one channel to the next: simple, but one more interrupt beside the
   audio path;
4. **PIT → XBAR → `ADC_ETC`**: the hardware periodically restarts a **chain** of four conversions (CV1 to CV4, back
   to back), whose results stay in `ADC_ETC`'s registers; the loop reads the latest values there, with no wait, no
   interrupt and no DMA;
5. the same chain, its results copied by DMA into a ring, to average in software.

**Pairing an edge with its CV**, once conversions run continuously (the value read has an age, up to one period of
the chain plus one conversion):

* at delay 0, wait for a chain started after the triggers were read (restart it by software): the order is
  guaranteed, the source's settling is not, and the loop still waits up to one chain;
* **rely on the trigger delay**, as squares-and-circles (`TRIG-In-Delay`) and Phazerville (`HEMISPHERE_ADC_LAG`) do:
  no wait, exact as soon as the delay exceeds a conversion's age plus the source's settling;
* accept the gap: a CV latched on an edge may keep the previous value for a whole step (the wrong note of issue #42),
  and only through a cable, an internal route always bringing trigger and CV together.

**The chain's period:**

* computed from the configured conversion time (speed, averaging, resolution);
* **measured at power-up**, a chain started by software and timed ([R1](#r1)).

**The delay's unit:** ticks, or **a time converted to ticks** at the loop's period.

**The delay's default:**

* the maximum age of a conversion, computed from the chain's configuration and rounded up to the next setting step;
* **a fixed value per backend**: none in the core, 1 ms on the module, checked at power-up ([R1](#r1)).

**The delay's setting step:** 0.5 ms; **one tick** ([R3](#r3)).

**A conversion's age:** a period plus a whole chain; **the oldest of the four codes**, a period plus one conversion
([R4](#r4)).

## 3. Decision

**The chain** (`crates/oc-firmware/src/adc_chain.rs`):

* Channel 1 of the PIT triggers, through XBAR1, `ADC_ETC`'s trigger 0. Its chain converts CV1 to CV4 on ADC1, back
  to back. Channel 0 paces the DAC (D-033).
* The loop reads the four latest results in `ADC_ETC`'s registers where it used to read the ADC, after the
  triggers: a few register accesses, no wait.
* Resolution, averaging and conversion speed are unchanged. The raw codes, the calibration (D-027) and all of
  `oc-core` are unchanged, as are the simulator and Rack.
* The chain's length is measured at power-up: four chains started by software, timed on the cycle counter. The
  longest plus a quarter gives the PIT's period, so that a trigger never arrives while a chain runs ([R1](#r1)).
* A power-up check counts the chains the hardware completes in 10 ms. If the PIT, XBAR or `ADC_ETC` do not run
  them, the inputs fall back to a chain started by software and waited for on every tick. If the ADC completes no
  chain, the codes stay at 0. The USB log says which ([R1](#r1)).
* Channel 1 of the PIT is configured and started before the PIT is handed to `oc-realtime`, which touches only
  channel 0: the PIT's ownership does not change ([R1](#r1)).
* `ADC_ETC` is released from reset before its trigger is enabled, in two separate writes ([R2](#r2)).
* `unsafe` code takes the register blocks the BSP does not hand out (CCM, ADC1, `ADC_ETC`, XBAR1) in a module of its
  own, `#![allow(unsafe_code)]` with a `SAFETY:` comment on each block. The pins stay claimed by `oc-board` (D-007).

**No wait in the loop.** The trigger delay pairs an edge with its CV.

**The trigger delay in time** (revises D-053):

* Kept in microseconds in `Settings` (`trigger_delay_micros`), at most 31 ms. Counted in ticks of the period
  `Engine::set_tick_period_micros` gives, rounded up, never shorter than asked ([R1](#r1)).
* The per-channel trigger register is 64 bits wide, at most 63 ticks: 31 ms still fits at 2 kHz.
* `SETUP` steps it by one tick and shows the value applied ([R3](#r3)). At 0 it shows a warning sign next to the
  value ([R1](#r1)).
* The settings format changed (revises D-028).

**The default delay per backend** ([R1](#r1)):

* `Settings::DEFAULT` keeps 0: the simulator and Rack read triggers and CVs at the same instant.
* The firmware starts at `MODULE_TRIGGER_DELAY_MICROS` (1 ms) when it finds no settings. It warns at power-up if the
  maximum age measured exceeds it.

**A conversion's age** is that of the oldest of the four codes, counted from the start of its conversion: at most
one period plus one conversion ([R4](#r4)). `cargo probe stats` shows it as `adc_age`, read on the counter of the
PIT's channel 1. That age grows with elapsed time when no chain completes, which shows a stopped chain ([R3](#r3)).

**A faster ADC clock** (track 1) is not adopted. It would shorten the chain, hence the conversions' age; it is to be
measured on the module (`cargo probe inputs`, `sweep`, calibration) first.

## 4. Why

* **The hardware chain rather than a faster clock, conversions started by the loop, or an interrupt.** The loop no
  longer depends on the ADC, neither in time nor in rate, and no interrupt is added beside the audio path.
* **The trigger delay rather than a wait at delay 0, or an accepted gap.** The delay, already there for the source's
  settling, also holds the pairing. An edge and its CV go together through a cable as through an internal route.
* **A time rather than ticks.** The delay keeps its meaning if the loop's rate changes.
* **A measured period rather than a computed one.** The ADC's asynchronous clock (ADACK) varies from chip to chip; no
  constant is set on the one module ([R1](#r1)).
* **A fallback rather than codes at 0.** A chain that does not run in hardware still gives correct, if blocking,
  readings ([R1](#r1)).
* **A fixed default per backend rather than one computed from the chain.** The simulator and Rack have no age to
  cover. On the module, a checked constant is simpler than a computation, and the power-up warning catches a chip
  where it falls short ([R1](#r1)).
* **A step of one tick rather than 0.5 ms.** At 1 kHz a 0.5 ms step showed a value that was not the one in force, and
  0.5 ms would not cover the conversions' age even at 2 kHz ([R3](#r3)).
* **An age read on the PIT rather than a count of chains per second.** `ADC_ETC` does not count its chains; a count
  would need an interrupt, which this decision rejects ([R3](#r3)).
* **The oldest code rather than a whole chain.** `ADC_ETC` updates each result at the end of its own segment, so a
  read during a chain already holds the codes of the finished segments ([R4](#r4)).

## 5. What would change our mind

* Higher noise in continuous conversion (the ADC runs during the audio DMA and the screen): `cargo probe inputs` and
  `sweep` would say so; average in software through DMA (mechanism 5).
* A default delay found too audible (everything the applets play late by as much): a shorter chain (faster clock), or
  the wait at delay 0 as an option.
* An applet that needs CVs fresher than the chain (CV tracking per sample): a faster chain or a DMA ring.
* A conflict over the PIT or `ADC_ETC` with the audio path: another trigger source (GPT, QTimer).

## Revisions

<a id="r0"></a>

### R0 — 2026-12-04: initial decision

The hardware chain PIT → XBAR → `ADC_ETC` (mechanism 4), read by the loop with no wait. The pairing held by the
trigger delay, counted in time: set in milliseconds in `SETUP`, kept in microseconds, converted to ticks rounded up,
on a 64-bit register. The chain's period deduced from the configured conversion time. A default delay computed as
the maximum age of a conversion, rounded up to the next setting step. A faster ADC clock left to a measurement.

<a id="r1"></a>

### R1 — 2026-12-04: at implementation, a measured length, a fallback, a default per backend

* The chain's length is measured at power-up rather than computed: the ADC's asynchronous clock (ADACK) varies from
  chip to chip. The longest of four timed chains, plus a quarter, gives the PIT's period.
* A power-up check counts the chains completed in 10 ms; without them, a software chain waited for on every tick.
* Channel 1 of the PIT is set up before the PIT goes to `oc-realtime`.
* The default delay is 0 in `Settings::DEFAULT` and `MODULE_TRIGGER_DELAY_MICROS` (1 ms) in the firmware, with a
  power-up warning if the measured age exceeds it. The computed default of R0 is not kept.
* A warning sign next to `TRIG DLY` at 0.
* The delay in microseconds (`trigger_delay_micros`), a 0.5 ms step in `SETUP`, converted at the period
  `Engine::set_tick_period_micros` gives; 63 ticks at most. Settings format 3; formats 2 (delay in 1 ms ticks) and 1
  still read.

<a id="r2"></a>

### R2 — 2026-12-04: on the module

* At first the chain did not run in hardware, and reading fell back to the software chain.
* The power-up diagnosis read `ADC_ETC CTRL` with `TRIG_ENABLE` at 0: written in the same access as the release of
  `SOFTRST`, it was not taken. Written in two steps, the chain runs (`aeebd16`, measurements in
  `docs/plan/avancement/entrees-issue-42.md`).
* The same trial revealed the screen freezing after a `SAVE` (the audio interrupt's phase shifted by the DMA's
  restart), fixed in `oc-realtime`.
* Settings formats 1 and 2 are no longer read.

<a id="r3"></a>

### R3 — 2026-12-04: a step of one tick, the conversions' age

* `SETUP` steps the delay by one tick (the period given to the engine, 1 ms today) and shows the value applied,
  rounded up to the tick. A 0.5 ms step at 1 kHz showed a value that was not in force.
* `cargo probe stats` shows `adc_age`, read on the counter of the PIT's channel 1, which reloads at each chain's
  start. Protocol 13 (one more stage in the profile).

<a id="r4"></a>

### R4 — 2026-12-04: the age counted code by code

`ADC_ETC` updates each result at the end of its own segment. The age (`adc_age`, and the power-up log's "codes at
most") is that of the oldest of the four codes, from the start of its conversion: at most one period plus one
conversion (about 430 µs on the module), not one period plus one chain (643 µs) as first counted.
