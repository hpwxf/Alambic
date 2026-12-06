# D-018 — Release profile: LTO, `overflow-checks` on; a panic stops the module (SOS)

| | |
|---|---|
| **Identifier** | D-018 |
| **Date** | 2026-12-06 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `1524760` (`[profile.release]`), `ec140ed` (`teensy4-panic`), `3f50a42` (`teensy4-panic` 0.3 and `log`); revisions: see [R1](#r1) |
| **Relations** | the optimisation level per crate is D-038's (revision of 2026-11-26); the USB log, D-029 (revision of 2026-11-17); a panic in the audio interrupt, D-033; a panic caught in VCV Rack, D-015 |

## 1. Context

The firmware runs without an operating system: a panic has nowhere to go. Two things had to be chosen: what the module
does on an arithmetic error, and the profile it is built with (size, speed, debug information).

Two needs appeared later:

* the optimisation level became a question of memory, the ITCM the code runs from, settled by D-038 ([R1](#r1));
* the audio interrupt (D-033) is a second context in which a panic can happen.

## 2. Options considered

**On an arithmetic overflow in release:**

* **A** — `overflow-checks = false`: wrapping arithmetic, silent on overflow. The module goes on, with a wrong value.
* **B** — `overflow-checks = true`: every overflow panics; `teensy4-panic` blinks an SOS on the LED. The module stops.
* **C** — `overflow-checks = false`, with explicitly saturating arithmetic (`saturating_*`) in the signal path, and
  overflows hunted in tests (the `dev` and `test` profiles, `proptest`).

**The rest of the profile:**

* the optimisation level: `3` for the whole workspace, or `"s"` by default and `3` for the crates that justify it
  ([R1](#r1));
* fat LTO and a single codegen unit, or Cargo's defaults;
* `debug = 2`, or no debug information.

## 3. Decision

**B**, with this profile:

* `overflow-checks = true` in `[profile.release]`. The profile is shared by the whole workspace: the firmware, `xtask`
  and VCV Rack's `staticlib` alike.
* A panic runs `teensy4-panic` with its `log` feature: the message goes into the USB log's queue, then the LED blinks
  an SOS forever. Nothing serves the USB after a panic, so the message never leaves the module ([R1](#r1)).
* `lto = "fat"`, `codegen-units = 1`.
* `debug = 2`: it costs nothing in flash and `cargo xtask size` needs it.
* The optimisation level is D-038's: `"s"` by default, `3` only for a crate whose reason is written next to it in the
  root `Cargo.toml` ([R1](#r1)).
* Where a counter or a duration could overflow, `oc-core` saturates or clamps (`clamp_duration`, the profile's
  statistics).

## 4. Why

* **B rather than A or C.** Not recorded at the time: the setting appears in the first commit without comment. The
  reconstruction of 2026-11-16 read it as a bring-up choice, a visible stop being better than a silently wrong voltage;
  that reading is not in the record.
* **`debug = 2`.** It costs nothing in flash (debug information is not loaded onto the target), and `cargo xtask size`
  reads it.
* **Fat LTO and one codegen unit.** Not recorded at the time.
* **The optimisation level.** See D-038, revision of 2026-11-26 ([R1](#r1)).

## 5. What would change our mind

* Applets meant for playing, not for diagnostics: a module that freezes in the middle of a patch, its outputs held at
  an arbitrary voltage (up to +6 V), is worse for the user than a counter that wraps. Such applets exist since
  `RATCHET` (2026-11-17); see the open points.
* A panic in the audio interrupt (D-033): the SOS stops the loop too, so the screen says nothing.
* A panic on the module that cannot be diagnosed without its message: keep the message across a reboot, as prepared in
  `docs/plan/panique-persistante.md`, recorded as a revision of this entry before any code.

## Open points (review of 2026-11-16)

* The decision is to be confirmed explicitly, with an exit criterion: for example, `overflow-checks` in release while
  the module runs only diagnostic applets, then C, with a visible error counter rather than a stop. The module has run
  applets meant for playing since `RATCHET` (2026-11-17); the profile has not changed, and no decision is recorded.
* The profile is shared by the whole workspace. It applies to `xtask` and to VCV Rack's `staticlib` too, where a panic
  caught by `catch_unwind` leaves a stale engine (D-015).

## Open points (review of 2026-12-06)

* Since D-033 the DAC is written by DMA, which cycles through a ring of eight slots that the audio interrupt fills
  ahead of it (D-042). What the outputs do after a panic, the last code held or the ring replayed, is not recorded.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision (retrospective, taken on 2026-08-01)

* B: `overflow-checks = true` in release; a panic logs its message through `teensy4-panic`'s `log` feature, then
  blinks an SOS. The text said the DAC keeps its last code.
* The rest of the profile: `debug = 2`, `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`.
* What was proposed, and why B was taken, was not recorded at the time.

<a id="r1"></a>

### R1 — 2026-12-06: recorded on consolidation

Two drifts between the text and the code, each caused by another decision:

* **The optimisation level.** The release profile is at `opt-level = "s"` by default since D-038 (revisions of
  2026-11-22, the cold code at `"s"`, and of 2026-11-26, `"s"` by default and `3` where justified): today `oc-dsp`,
  `oc-realtime` and `oc-vcv-ffi`. `3` for the whole workspace is gone.
* **The panic message.** The USB log sends only once a terminal has opened the port, and nothing serves the USB after
  a panic (D-029, revision of 2026-11-17): the message is queued and never sent. Only the SOS is seen.

The signal "a panic in an ISR (D-023)" now reads "a panic in the audio interrupt (D-033)": the interrupt exists since
the audio path. An open point is added on what the outputs do after a panic, since the DAC is fed by DMA.
