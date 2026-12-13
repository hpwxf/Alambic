# D-018 — Release profile: LTO, `overflow-checks` on; a panic stops the module (SOS)

| | |
|---|---|
| **Identifier** | D-018 |
| **Date** | 2026-12-13 (last revision, [R-new-silent-panic](#r-new-silent-panic)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `1524760` (`[profile.release]`), `ec140ed` (`teensy4-panic`), `3f50a42` (`teensy4-panic` 0.3 and `log`); revisions: see [R1](#r1); the panic's message no longer formatted, refused by `cargo xtask size` ([R-new-silent-panic](#r-new-silent-panic)) |
| **Relations** | the optimisation level per crate is D-038's (revision of 2026-11-26); the USB log, D-029 (revision of 2026-11-17); a panic in the audio interrupt, D-033; a panic caught in VCV Rack, D-015; `cargo xtask size`'s rows, D-038 |

## 1. Context

The firmware runs without an operating system: a panic has nowhere to go. Two things had to be chosen: what the module
does on an arithmetic error, and the profile it is built with (size, speed, debug information).

Two needs appeared later:

* the optimisation level became a question of memory, the ITCM the code runs from, settled by D-038 ([R1](#r1));
* the audio interrupt (D-033) is a second context in which a panic can happen;
* what the panic handler keeps in the image: formatting a message that never leaves the module costs memory and
  writes the build machine's paths into every image ([R-new-silent-panic](#r-new-silent-panic)).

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

**What the panic handler does with the message** ([R-new-silent-panic](#r-new-silent-panic)):

* **L** — format it into the USB log's queue (`teensy4-panic`'s `log` feature), then blink the SOS;
* **S** — blink the SOS only, the message left unread;
* **P** — keep it across a reboot and send it at the next start (issue #64).

## 3. Decision

**B**, with this profile:

* `overflow-checks = true` in `[profile.release]`. The profile is shared by the whole workspace: the firmware, `xtask`
  and VCV Rack's `staticlib` alike.
* A panic runs `teensy4-panic` without its `log` feature: the LED blinks an SOS forever, and the message is not
  formatted (**S**, [R-new-silent-panic](#r-new-silent-panic)).
* `cargo xtask size` refuses an image whose panic handler formats its message (`panic-formatting`) or that holds a
  path of the build machine (`host-paths`), in `xtask::panic_check` ([R-new-silent-panic](#r-new-silent-panic)).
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
* **S rather than L** ([R-new-silent-panic](#r-new-silent-panic)). Nothing serves the USB after a panic, so L's
  message never left the module ([R1](#r1)); formatting it kept every panic site's text, its `Location` and `core`'s
  `Debug` code in the image, about 12.6 KiB of ITCM and 20.6 KiB of constants, with the absolute paths of the
  dependencies' sources on the machine that built it.
* **S rather than P, for now.** P needs a record that survives the reset, a crash-loop guard and a reading at start-up;
  it is prepared, not decided (issue #64). It would format the message again, and revise this entry and the
  `panic-formatting` row first.
* **Two rows rather than one.** `panic-formatting` names the cause; `host-paths` names the symptom whatever brings it
  in, and its prefixes are the build machine's own directories (home, workspace, toolchain), not a guessed list.

## 5. What would change our mind

* Applets meant for playing, not for diagnostics: a module that freezes in the middle of a patch, its outputs held at
  an arbitrary voltage (up to +6 V), is worse for the user than a counter that wraps. Such applets exist since
  `RATCHET` (2026-11-17); see the open points.
* A panic in the audio interrupt (D-033): the SOS stops the loop too, so the screen says nothing.
* A panic on the module that cannot be diagnosed without its message: keep the message across a reboot, as prepared in
  issue #64 (P), recorded as a revision of this entry before any code; the SOS alone gives no file, line or text.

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

<a id="r-new-silent-panic"></a>

### R-new-silent-panic — 2026-12-13: the panic's message no longer formatted

* A review of the image's symbols and strings found the panic machinery formatted for nothing: `teensy4-panic`'s `log`
  feature formats `PanicInfo` into the USB log's queue, which nothing sends after a panic ([R1](#r1)). It kept
  `<&PanicInfo as Display>::fmt`, `core::fmt`'s `Debug` builders, the `Debug` of every error passed to `expect`
  (`PinPortIncompatibleError`, `UsbError`, `sequential-storage`'s `PageState`), every panic message, and every panic
  site's `Location`: 109 source paths, 35 of them absolute under the builder's home directory (Cargo's registry,
  rustup's toolchain). It also kept `i32::clamp` out of line with its `min > max` message, from `NOTES`' choice list.
* The feature is dropped (option S). Against `master` (`9c5bcee`): `.text` 259 848 → 246 920 B (−12 928), `.rodata`
  69 660 → 48 576 B (−21 084), free ITCM 66.2 → 78.9 KiB; stack estimate unchanged (main 11 424 B, interrupt 520 B).
  A panic still stops the module with the SOS; the USB log's messages are unchanged.
* `cargo xtask size` gains two rows (`xtask::panic_check`): `panic-formatting` fails when `PanicInfo` or its message
  has a formatter in the image; `host-paths` fails when the loaded sections hold the workspace's path, the sysroot's,
  the home directory's (`HOME`, `USERPROFILE`, `CARGO_HOME`) or `/rustc/`. Run on `master`'s image, both fail; on this
  one, both pass.
* A panic's message no longer brings `core`'s float formatting either (D-038's `float-formatting`): an `f32` put in a
  `panic!` message for the trial left that row passing and `.text` +40 B.
* The SOS itself is unchanged (`teensy4_panic::sos`, the feature only logged before it). No panic can be triggered on
  demand on the module; TESTING.md 9.1's SOS reading is the check when one happens.
* Reviewed by a fresh context (2026-12-13): nothing blocking; the path cut at its `.rs`, a prefix inside a path found,
  prefixes under 3 bytes ignored and a formatted `Location` refused, each pinned by a test; `float-formatting`'s stated
  cause corrected.
* L and P are now listed in field 2; P stays issue #64's.

