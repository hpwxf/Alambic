# D-042 — Audio rendered sample by sample, triggered by the DMA, rather than in blocks

| | |
|---|---|
| **Identifier** | D-042 |
| **Date** | 2026-12-06 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `c87f977` (this entry, no code); it formalises `7993063` (the voice, lot 7b), `27211a5` (the DAC by DMA, lot 7e) and `d8b0970` (D-040) |
| **Relations** | makes precise D-033 (which listed the double buffer among the DAC's writing methods and block computation in its field 5, without settling the computation's granularity for itself); relies on D-040 (the voice prepared in the loop); measured by D-029 (steps `audio`, `voice`, `voice_params`); one `Voice` per instance since D-046 |

## 1. Context

How is the computation of samples coupled to the DMA that writes the DAC? The computation can fill whole buffers at
its own pace (a double buffer) that the DMA empties, or be triggered by the DMA itself, as it consumes. No entry said
so as a choice: D-033 settled the rate, the DMA and the bus sharing, and this coupling came out of them without
discussion. This entry states the situation, the options and what would change it, after the fact.

What runs (`crates/oc-realtime/src/lib.rs`, `dac.rs`, `irq.rs`; [R1](#r1)):

* PIT channel 0 (47 619 Hz) triggers, each period, a DMA copy of one **slot** of a ring of 8 into LPSPI4. A slot is
  8 32-bit words: four times `TCR` then a lane's word. The ring takes 256 bytes in DTCM, walked by the source address
  modulo. The DAC's write instant depends on no software.
* The end of that copy raises the DMA interrupt, **once a period**. It counts bursts by their echo (which says where
  the DMA is), takes the `Setup` the loop left (D-040), computes **one** sample of the four lanes while the burst goes
  out, and writes it **two slots ahead** (a latency of 2 to 3 periods, ≈ 60 µs). It then waits for the burst's echo
  and starts a piece of the screen if the period allows; LPSPI4's frame-complete interrupt raises the OLED's chip
  select after it.
* The 1 kHz loop produces no sample: it publishes parameters (`Params`, then `Setup`).
* `oc-core` offers per-sample rendering only: `Voice::next_sample`, and `Voices::next_sample` over the instances
  (D-046). The engine renders no voice; each backend plays at its own rate (D-040, [R1](#r1)): the simulator once a
  tick through a `Player`, Rack once per `process()` (`oc_engine_audio`), the module in the interrupt.

Readings of 2026-11-19 on the module (lot 9b; the Supersaw, seven saws and the sub-octave): `voice` 1.1 to 1.2 µs a
sample, `voice_params` 0.30 µs, `audio` 4.0 µs on average and 5.0 µs at most, out of 21 µs. `audio` is dominated by
the wait for the burst (≈ 5.5 µs of bus): a computation shorter than the burst hides in it.

## 2. Options considered

* **A — one sample a period, in the DMA's end-of-copy interrupt**: a short ring, two slots ahead.
* **B — in blocks**: a ring of 2 × N slots, the DMA interrupting at the half and at the end of the ring, N samples
  computed at once in the free half. The DAC is still written each period by the DMA (the DAC8565 has no FIFO: one
  burst a period, blocks or not).
* **C — a block API in `oc-core` only** (`Voice::render(&mut [Frame])`), the firmware's scheduling unchanged;
  orthogonal to A and B.

What tells them apart:

| | A | B |
|---|---|---|
| voice computation | a call, a dispatch (`Bank`, shape) and the state loaded every sample | state in registers, dispatch outside the loop, the M7's DSP instructions usable; gain not measured, estimated at 1.5 to 2 times on `voice` |
| interrupt entry and exit | every period | once a block; a few tens of cycles a period saved, negligible |
| screen | the OLED piece goes out in the same interrupt, after the burst | another way to fit the OLED in each period is needed (bytes and D/C by DMA, or an interrupt a period that stays): most of the work |
| latency | 2 to 3 periods (≈ 60 µs) | ≈ 2 N periods: 0.7 ms for N = 16, 2 ms for N = 48 |
| held levels, triggers (`RATCHET`) | a change takes effect at the next period | at a block's boundary, unless changes are timestamped in the `Setup` |
| portability | `next_sample` serves every backend; a block host loops over it | the same on the firmware side; the block API stays C's |

## 3. Decision

**A**, observed and kept.

* **C** is not done: no backend renders in blocks.
* **B** would be considered only if `voice` nears half the period.
* Before B, the busy wait for the burst's echo is the thing to attack: it weighs more than a gain on the
  computation.

## 4. Why

* **A rather than B: the interrupt a period exists anyway.** Fitting the OLED in each period needs the processor (D/C
  on a GPIO, chip select, a piece sized to the room left). Computing the sample in that interrupt costs nothing more
  while the computation fits in the burst it waits for.
* **A rather than B: the budget is wide.** 1.2 µs of voice out of 21, about 16 µs free a period.
* **A rather than B: latency.** About 60 µs, and a change of level or trigger goes out to the period.
* **A rather than B: `oc-core` stays simple.** A voice without a buffer, called by each backend at its own rate. A
  block API follows from it without changing anything.
* **C not yet.** Rack calls once a sample; no backend needs blocks.
* **The echo wait before blocks.** In the readings, `audio` is dominated by the wait, not by `voice`.

## 5. What would change our mind

* **`voice` above about 10 µs** (half the period), or `audio` close to the period: polyphony, filters, reverb. Then B,
  in small blocks (8 to 16 samples, latency under a millisecond), the DAC's writing still timed by the hardware.
* **A process that wants blocks** by nature (convolution, FFT, oversampling by blocks, SIMD over several samples): B
  for that process.
* **A host backend in blocks** (a CLAP or VST plugin, cpal, JACK): C, first a loop over `next_sample`, then a
  specialised version if the profile justifies it.
* **The OLED taken off the processor each period** (bytes and D/C by DMA, or the screen on another bus): A's main
  argument falls, B becomes much cheaper.
* **The wait for the burst's echo becoming the bottleneck**: first an interrupt on the end of the transfer (noted in
  lot 7c of D-033), not blocks.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-20: initial decision (retrospective)

* A as it ran since lot 7e, kept on the readings of 2026-11-19.
* At D-033's time the order was the interrupt and the FIFO first, the DMA only if measurement asked, block
  computation as a fallback if the interrupt could not hold its period with a real voice. The DMA came in lot 7e to
  fix the DAC's write instant, not to compute in blocks: the ring is just deep enough for two slots ahead.
* C left for a second, block-based consumer; B only if `voice` nears half the period.
* The path then lived in `crates/oc-firmware/src/audio.rs` and `audio_irq.rs`; the engine still rendered its own
  voice at 1 kHz, alongside Rack's and the interrupt's.

<a id="r1"></a>

### R1 — 2026-12-06: the context brought up to date (recorded on consolidation)

Changes made by other decisions without a revision of this entry; the decision does not change:

* D-040 (2026-11-22): the engine renders no voice; each backend plays through a `Follower` (the simulator and Rack
  through a `Player`, the firmware in the interrupt).
* D-046 (2026-11-24): one `Voice` per instance; the interrupt renders `Voices::next_sample`.
* D-033 and D-038 (2026-11-25, `38fd01d`): the real-time path moves to the `oc-realtime` crate, compiled at
  `opt-level = 3` (`lib.rs`, `dac.rs`, `irq.rs`, `screen.rs`).
