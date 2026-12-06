# D-014 — Test strategy: everything on the host, no tests in the firmware, recording buses, a manual Level 9

| | |
|---|---|
| **Identifier** | D-014 |
| **Date** | 2026-12-06 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `555f492` (84 `oc-core` tests, proptest, criterion), `ec140ed` (`oc-drivers`' recording buses, `xtask/tests`), `40e8c3f` (`TESTING.md`, ABI tests); revision: `63a6608` ([R1](#r1)) |
| **Relations** | tests the core of D-002 and the crates of D-003; the gate of D-016, moved by D-031; the simulator of D-013; Renode's smoke test never done (D-012); timing measured through the probe of D-029 |

## 1. Context

Three things need testing:

* the behaviour (D-002);
* the peripheral protocols (D-003);
* the tooling that touches the module: the validation before flashing (D-016).

The board's wiring, for its part, runs only on the target.

A need appeared later: the audio interrupt and its DMA (D-023, D-033) are timing, which no host test sees
([R1](#r1)).

## 2. Options considered

* **A** — tests on the target (`defmt-test`, `embedded-test`), for the firmware too. They test the real binary, but
  need a module plugged in and a debug probe, so they stay out of CI.
* **B** — the whole load on the host:
  * `oc-core` through `oc_core::testing::mock_engine`, by way of `Engine::tick`;
  * `oc-drivers` against `embedded-hal` buses that **record** the bytes written;
  * the pre-flash gate as a pure function over bytes, tested on synthetic ELFs;
  * **no** tests in `oc-firmware`;
  * a manual checklist ("Level 9") for the real module.

## 3. Decision

**B**, in the levels of `TESTING.md` (0 to 9):

* A behaviour is tested **once**, in `oc-core`, never per backend.
* `oc-drivers` is tested against recording buses. The DAC8565's words are checked byte for byte against the
  reference firmware (`0x10 | channel << 1`).
* `oc-firmware` holds no tests: it is wired to tested abstractions. Neither do `oc-board` and `oc-realtime`, which
  build for the target only; the pin rule is checked from `xtask` (`xtask/tests/pin_rule.rs`, D-007) ([R1](#r1)).
* Tool crates keep their seams. The pre-flash gate is a pure function over bytes, `validate_image(&[u8])`, in
  `oc-image` (D-031), reached as `xtask::validate` ([R1](#r1)).
* `proptest` covers the conversion round trips over their whole range.
* `criterion` is a regression guard, compiled in CI and timed locally; it is not a hardware measurement.
* The simulator's scenarios are tests (D-013).
* The real module is checked by hand, `TESTING.md` Level 9. Its timing steps read their figures through the probe
  (D-029) and give the values to expect ([R1](#r1)).

## 4. Why

* **B rather than A.** On-target tests need a module and a debug probe: they cannot run in CI.
* **Once in `oc-core` rather than per backend.** The behaviour lives in `oc-core` alone (D-002), so one test covers
  every backend.
* **No tests in the firmware.** The foundation plan gave its coverage to `oc-core` and to the Renode smoke test. The
  latter was never done (D-012): the module itself covers the binary.
* **A gate pure over bytes.** Tests build synthetic ELFs in memory and assert on every rejection, with no file system
  and no device.
* **`criterion` compiled, not timed, in CI.** CI time stays bounded, and a benchmark that no longer compiles is still
  caught.

## 5. What would change our mind

* A defect that lives only in `oc-firmware` and comes back (initialisation order, pad configuration as in
  `a8f3560`): a minimal on-target test, or more of the wiring moved into testable types.

## Open points (review of 2026-11-16)

* The DAC8565's simultaneous update mode is "inferred from the data sheet" and marked as to be checked since
  `ec140ed`; no level of `TESTING.md` exercises it. The firmware does not use it: the DMA writes each channel with an
  immediate update (`oc_drivers::dac8565::channel_word`, D-033).

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (retrospective, recorded on 2026-11-16)

* **B**: the foundation plan's § Testing, four levels from the cheapest to the costliest, and "no unit test in
  `oc-firmware`: its coverage comes from `oc-core` and the Renode smoke test". `TESTING.md` (`40e8c3f`) details nine
  levels.
* The gate was `xtask::validate`, exposed by `xtask/src/lib.rs`.
* State on 2026-11-16: about 290 host tests, all green **without** features; D-013 records the failure with
  `--all-features`.
* What would have changed our mind: the real time of D-023 (interrupt duration, overruns, SPI contention), which the
  host does not test, calling for a level "measured on the module" with figures, not only a checklist.

<a id="r1"></a>

### R1 — 2026-12-06: the gate in `oc-image`, timing measured through the probe (recorded on consolidation)

* **The gate moved to `oc-image`** (D-031, 2026-11-17, `63a6608`) so that the browser flasher runs the same checks.
  `xtask::validate` re-exports it for the command line and the tests; it is still pure over bytes.
* **Timing is measured on the module through the probe** (D-029). `TESTING.md` 9.1b reads the profile of the loop
  and of the audio interrupt, and 9.3e gives the values to expect (`audio_period` at 21.0 µs on average, its maximum
  under twice that). This answers R0's signal about D-023 with figures in the checklist rather than a new level.
* `oc-board` and `oc-realtime`, split from the firmware (D-007, D-033), build for the target only and hold no tests,
  like `oc-firmware`.
