# D-062 — Applet `RECORDER`: a CV recorder, the arena in OCRAM

| | |
|---|---|
| **Identifier** | D-062 |
| **Date** | 2026-12-10 (last revision, [R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `recorder`: the entry `224f54e`, then the code `94de2a2`; revision: `1c174cd`, `bf843f8`, `44ef1e8` ([R1](#r1)), and the fix of issue #76, `9148114` and its review ([R2](#r2)) |
| **Relations** | carries out the arena of D-038 (option I, a single lease; its revision of 2026-12-06); resident applets of D-021; the `App` trait of D-043; routed input ports of D-046; the patch of D-050 and D-060 (the take stays out of it); the shared tempo (`oc_core::tempo`) of D-032 and D-058; editing with the left encoder as `RHYTHM` (D-058) |

## 1. Context

On 2026-12-06 an applet was asked for that records CVs, triggers and gates included, and plays them back:

* the recording in OCRAM, its longest duration to estimate, kept out of the patch (too large);
* a gate input for the recording window, another for playback (the input routing can join them, separate them or
  cut them), and a `RESET` input that restarts playback;
* a `CLOCK` input giving a tempo, used again to synchronise playback;
* on the panel, a `REC` / `PLAY` control on the right encoder, and an `APPEND` / `OVERWRITE` option;
* at playback, sampling in the manner of a sample-and-hold triggered by `CLOCK`, or free; a playback speed with one
  value following `CLOCK`, with a divider or multiplier;
* `LOOP` / `ONCE`;
* the screen shows the take's shape; the left encoder enters an editing mode to pick the range that plays.

The samples fit neither in the applet nor in a patch. Every slot of `Instance` has the size of the largest applet, a
few hundred bytes, and building an applet goes through the stack (D-038). A patch's own state holds 256 bytes at most
(`STATE_MAX`, D-050). D-038 (option I) had kept for this first use an arena in OCRAM, "a single lease with an
explicit refusal".

A need appeared since: room on the screen, which four voices and two setting rows per page left short of
([R1](#r1)).

## 2. Options considered

**Voices:**

* four CVs and two fixed gates (`TR3`, `TR4`) in every frame;
* four voices, each set to `CV` or `GATE`, all of them always recorded or a number set by `VOICES`;
* two CVs and two gates;
* **at most two voices, each `CV` or `GATE`, `VOICES` 1 or 2** ([R1](#r1)).

**Type of a `GATE` voice:** a trigger port (the `TR` jacks only); **a CV port read against a threshold** (the CV jacks
and internal ports).

**Budget:** **256 KiB with an adjustable resolution (`RATE`)**; 384 KiB; 256 KiB at a fixed 1 kHz.

**Sharing between instances:** **a single lease** (one instance takes the whole arena, another is refused); fixed
shares per slot (each four times shorter).

**Where the arena lives:**

* a generic parameter of the `Engine` (`M: DerefMut<Target = [i16]>`), which changes the signature of every generic
  function over the `Engine` (probe, patches, firmware);
* a `'static` reference (a buffer leaked per module in Rack);
* **beside the `Engine`, lent on each tick**, as `PatchStore` is (D-060).

**The take's overview:**

* computed at every render over the whole take (up to 131 072 reads a frame);
* kept in the applet (1 KiB more in every `Instance`);
* **kept in the arena, rebuilt in chunks**;
* none, the render having no access to the arena.

**Speed against `CLOCK`:** `RATCHET`'s table (`DIVISIONS`, fractions of the period, mostly divisions down to `/32`)
moved to `apps/common` and shared; **a table of ratios of its own**.

**Playback against `GATE`:** a loop that `GATE` plays no part in; **gates `REC` and `PLAY`**, and `RESET`.

**Moving the range's start during playback** ([R1](#r1)): the playback jumps to the new start at every change;
**the playback goes on where it is while the range contains it**.

**Title** ([R1](#r1)): a word of state (`REC`, `PLAY`, `STOP`, `EDIT`); **the applet's name and a symbol**.

## 3. Decision

**Ports.** Trigger inputs `CLOCK` (`TR1`), `REC` (`TR2`), `PLAY` (`TR3`), `RESET` (`TR4`); CV inputs `IN1` and `IN2`
(`CV1`, `CV2`); outputs `A` and `B`, one per voice ([R1](#r1)). A `GATE` voice is a CV port read high from 1 V, as a
trigger read on an internal port (D-048), and played back as 0 or 5 V.

**Recording:**

* `VOICES` voices (1 or 2, always the first) recorded together ([R1](#r1)): a frame of `VOICES` `i16`, in
  millivolts, at `RATE` (1 kHz, 500, 250, 100 Hz), measured in time (`elapsed_micros`), not in ticks;
* a CV voice keeps its last value of the period, a `GATE` voice the OR of its ticks: no pulse is lost;
* 256 KiB less the overview (1 KiB): about 65 s with two voices at 1 kHz, about 21 min 45 s with one at 100 Hz;
* `OVERWRITE` fixes `VOICES`, `RATE` and the voices' kinds, and clears the range; `APPEND` goes on at the end with
  those of the take;
* a full arena stops the recording (`FULL`);
* while recording, the outputs carry what the voices recorded read, a `GATE` voice as 0 or 5 V; an output past the
  take's voices stays at 0 V, as in playback ([R2](#r2));
* `CLOCK`'s period at the end of the recording is kept with it.

**Transport.** A rising `REC` records, a falling one stops. `PLAY` high plays, low pauses. `RESET` takes the
playback to the start of the range. The `TRANSPORT` row picks `REC` or `PLAY` with the right encoder, its click
starts or stops; the probe has the actions `REC`, `PLAY`, `STOP`. The last event wins.

**Playback:**

* a position in frames, in 16.16 fixed point; its increment in integers from the elapsed time, `RATE` and the speed
  factor, computed in 128 bits, what is left below the last bit carried to the next step at that step's speed
  ([R2](#r2));
* `SPEED` is `CLOCK` or a ratio (`/4` … `X4`); with `CLOCK`, the factor is the recorded period over the current
  one, times `RATIO` (the same table), `RATIO` alone while either is missing;
* `SAMPLE FREE` interpolates the CV voices linearly; `SAMPLE CLOCK` holds them from one edge of `CLOCK` to the next;
  a `GATE` voice is neither interpolated nor held;
* `LOOP` loops within the range; `ONCE` stops at its end, the last value held.

**Range and overview:**

* a press of the left encoder enters and leaves editing; the left encoder moves the start, the right one the end, a
  column of the screen a detent (a frame at least); the range is not destructive;
* while editing, the right encoder's click plays or stops ([R1](#r1));
* the playback goes on where it is while the range contains it, and goes to its start otherwise ([R1](#r1));
* the overview (min / max per voice over 128 columns) lives at the end of the arena. While recording it is updated
  at every frame, at the scale of the whole arena; then rebuilt at the take's scale in chunks of 2 048 frames a tick.
  The screen shows the whole take, the range marked.

**Title** ([R1](#r1)): `RECORDER`, then a symbol of the state (a disc recording, a triangle playing, a square stopped
with a take); what prevents recording (`FULL`, `MEM BUSY`, `NO MEMORY`) takes the place of the time at the right.

**The arena.** `oc_core::arena::ARENA_WORDS` (131 072 `i16`, 256 KiB), the same on the three backends:

* it lives beside the `Engine`, as `PatchStore` does: `Engine::tick_with(&mut [i16])` lends it for the tick (update
  and render), and `Engine::tick` is `tick_with(&mut [])`. One signature changes; no generic is added;
* the firmware keeps it in a `static` in `.uninit` (OCRAM, not loaded), zeroed at start in a module of its own
  allowed `unsafe` (`arena.rs`); the simulator and Rack in a `Box<[i16]>`;
* `AppHost` holds the lease: the first instance whose `App::uses_memory` is true takes it (`Memory::Granted`),
  another gets `Memory::Busy` (`MEM BUSY` on screen); it is given back when the instance is replaced, and the take
  with it;
* the render reads the arena (`App::render_with_memory`) for the instance that holds the lease. The copy of a frozen
  applet (D-049) has no access to it: it sets, it does not record.

**Patch.** The settings go in; neither the take, nor the range, nor the transport.

**Applet number.** `AppId::Recorder` takes index 12, after `Entropic` (D-061), merged first ([R1](#r1)).

The settings, the screen and the probe's names are in the guide,
[`crates/oc-core/src/apps/recorder/README.md`](../crates/oc-core/src/apps/recorder/README.md).

## 4. Why

* **Voices set to `CV` or `GATE` rather than fixed kinds.** Chosen at review; the reason is not recorded.
* **Two voices at most rather than four** ([R1](#r1)). Room on the screen: four setting rows a page and two bands of
  overview under them.
* **Gates `REC` and `PLAY` rather than a loop that `GATE` plays no part in.** The request asked for a gate for the
  recording window and another for playback.
* **A thresholded CV port rather than a trigger port for a `GATE` voice.** A port does not change type, and a voice
  can then read another instance's port.
* **256 KiB and `RATE` rather than 384 KiB or a fixed 1 kHz.** Chosen at review; the reason is not recorded.
* **A single lease rather than fixed shares.** Chosen at review; each share would be four times shorter. Field 5 says
  when shares would be needed.
* **The arena lent on each tick rather than a generic parameter or a `'static` reference.** A generic changes the
  signature of every generic function over the `Engine`; lent on the tick, one signature changes and no generic is
  added. A `'static` reference leaks a buffer per module in Rack.
* **The overview in the arena, rebuilt in chunks, rather than at every render or in the applet.** At every render it
  is up to 131 072 reads a frame; in the applet it adds 1 KiB to every `Instance`. Chunks of 2 048 frames keep a tick
  short.
* **A table of ratios of its own rather than `RATCHET`'s.** `RATCHET`'s divides a period down to `/32`; a speed wants
  ratios symmetric around `X1`.
* **The playback left in place rather than jumping to each new start** ([R1](#r1)). Jumping to the start at every
  change, in both directions, was tried: in `PLAY`, the jump at every detent got in the way more than it helped.
* **The name and a symbol in the title rather than a word of state** ([R1](#r1)). Chosen after the trial in the
  simulator; the reason is not recorded.

## 5. What would change our mind

* **Two recorders useful at once**, or another large use (a capture, a delay line) that must coexist: fixed shares
  (D-038, field 5).
* **A take to keep** across a change of applet or a power-off: a lease kept outside the instance, or saving to flash
  (D-028).
* **The overview's rebuild visible in the profile** (`cargo probe stats`): smaller chunks.
* **Gates too coarse at 100 Hz**: timed events rather than frames for `GATE` voices.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-06: initial decision

* Four voices, each `CV` or `GATE`, `VOICES` 1 to 4; inputs `IN1` to `IN4`, outputs `A` to `D`; two setting rows a
  page.
* 256 KiB and `RATE`, a single lease, gates `REC` and `PLAY` and a `RESET`, `LOOP` / `ONCE`; then the overview and
  the range editing.
* Four CVs and two fixed gates, a loop without `GATE`, the arena as a generic of the `Engine`, `RATCHET`'s table
  moved to `apps/common` and no overview were considered first. Reading the code changed two points: the arena lent
  on the tick, a table of ratios of its own.
* The overview took 2 KiB at the end of the arena: about 32 s with four voices at 1 kHz, about 21 min 40 s with one
  at 100 Hz.
* `AppId::Recorder` at index 11 on `master`, as `Entropic` (D-061) on its branch: the branch merged second takes the
  next.

<a id="r1"></a>

### R1 — 2026-12-06: two voices, four setting rows, the title

* After a trial in the simulator, to make room on the screen: **two voices at most** (`VOICES` 1 or 2, `IN1` and
  `IN2`, `A` and `B`, `1 KIND` and `2 KIND`) and **four setting rows a page** rather than two (three pages). The
  overview keeps two bands of eleven pixels under the settings; its 2 KiB become 1 KiB. Durations double for two
  voices: about 65 s at 1 kHz, about 10 min 50 s at 100 Hz.
* Moving the start back while editing did not move the playback back until it passed the start. Bringing the
  playback to the new start at every change, both ways, was tried, then reverted: the playback goes on where it is
  while the range contains it.
* The title keeps `RECORDER`, the state a symbol after it; what prevents recording replaces the time at the right.
* While editing, the right encoder's click plays or stops, to hear the range without leaving editing.
* `ENTROPIC` (D-061) merged first: `AppId::Recorder` takes index 12, and its section of `TESTING.md` becomes 9.3q.

<a id="r2"></a>

### R2 — 2026-12-10: the playhead's step, the outputs while recording (issue #76)

* The step's product (elapsed time, rate, ratio, recorded period) wrapped once shifted by the 16 bits of fraction: a
  1 kHz take, a 1.9 s clock, `RATIO X4` and a 40 ms tick moved 11 frames instead of 160. It is computed in 128 bits,
  exact for any input; the ratio's terms are 8 bits, so the remainder carried stays within 64. The cost measured at
  review: inlined, about 1 000 to 2 000 cycles a tick while playing.
* At review, the remainder carried was found reused at a new speed as it was: from `RATIO /4` against a 2 s clock to
  `X4`, the next tick jumped about 121 frames. It is brought to the new speed's scale.
* With `VOICES 1`, output B carried `IN2` while recording, and nothing in playback. It stays at 0 V in both; a take
  appended to keeps its own voice count.
