# Decision journal — `Alambic`

A journal of ADRs (*Architecture Decision Records*): one file per architectural trade-off, with the options
rejected and what would change our mind. The format started from `~/haveneer/make_sound/journal` and
`~/haveneer/slidekit/journal`.

## What goes here

What **the hardware and the goal do not settle**. The Ornament & Crime module (Teensy 4.0, DAC8565, OLED, 4 CV in /
4 trigger in / 4 CV out, 2 encoders, 2 buttons) imposes its pins, its converters and its analog stages. The goal (a
verifiable engineering foundation: firmware, simulator, VCV Rack module, safe flashing) says what must work.
Neither says how to split the crates, the signal unit, the execution model (loop, interrupts, DMA), the test
strategy, the shape of the C ABI or the tooling policy. That is this journal's scope.

A property of the hardware is not a decision. "The input and output stages invert" is a fact read in the reference
firmware. Encoding it as a **negative slope** in the calibration, rather than as an inversion in the code, is a
decision (D-006). A measurement (a tick's duration, an OLED frame's cost) goes in the step's progress file, not here.

## Format

One file per decision, `D-NNN-english-slug.md`, written in English. An entry reads in two parts:

* **the text in force** (header and fields 1 to 5): what holds today, revisions included. It is enough to
  understand or judge the current code;
* **the revisions**, at the end of the file: the history. Read them only to learn when and why a point changed.
  To read the text in force alone: `sed '/^## Revisions/q' D-NNN-*.md`.

**Header**: identifier; date of the last revision, with a link to it (`2026-12-05 (last revision, [R7](#r7))`);
author; status (`proposed` / `adopted` / `adopted, revised` / `abandoned`); commits; relations.

**Five fields**, all required:

1. **Context** — the question that arose, and the needs that appeared since, each with its link (`[R2](#r2)`);
2. **Options considered** — by axis of choice, at least two options per axis, with what tells them apart; options
   rejected in a revision are listed too;
3. **Decision** — what is chosen, as it stands. A point that comes from a revision carries its link;
4. **Why** — one point per choice, in the form "X rather than Y", with the reason to reject Y;
5. **What would change our mind** — the signals still valid; those made obsolete go in the revision that made them
   so.

**Revisions**: a `## Revisions` section, then one subsection per revision, in date order:

* `R0` sums up the initial decision and its date;
* `R1`, `R2`…: the date, the lot if any, what changes, why, the measurements that prompted it;
* each subsection is preceded by an explicit anchor, `<a id="r1"></a>`, that the text's links point to;
* a revision summarises; the detail of the changes stays in `git log`. Exception: reasoning still used elsewhere
  (another entry relies on it) stays complete until that entry takes it over.

An entry does not say who proposed what. An option defended then rejected, whatever its origin, goes in field 2,
and the reason to reject it in field 4. A reason absent from the record is not invented: write "rejected at review"
rather than reconstruct an argument.

**Style**:

* one idea per sentence;
* lists for procedures, sets of rules and options;
* code names as they are today (a renaming is a revision);
* field 3 says what was chosen among options; usage details (a table of settings, controls, the screen) are left to
  the applet's guide or the code, which field 3 points to;
* the terms of the glossary, [`docs/GLOSSARY.md`](../docs/GLOSSARY.md).

A `proposed` decision has fields 1 and 2 filled in; field 3 says what is left to settle and how (a measurement, a
trial on the module, a question to the user). It becomes `adopted` in the commit that settles it.

An entry may carry, after field 5 and before the revisions, a section **"Open points (review of YYYY-MM-DD)"**: a
doubt found on review, not settled yet. It does not change the status; the decision that comes out of it, if it
differs, is recorded as a revision.

**History**: entries written before 2026-12-06 were in French and in a former format (field 3 "Ce que
l'assistant a proposé", revisions as dated sections after the initial text). All were consolidated and translated on
2026-12-06 (D-001, [R3](D-001-repository-conventions.md#r3)): the former text became `R0`, each dated section an `Rn`.
`git log` keeps the French text; the glossary's French column reads it.

## Retrospective entries: D-002 to D-023

The journal opened on 2026-11-16, after 24 commits (from 2026-08-01 to 2026-09-05). Entries **D-002 to D-023 are
rebuilt** from `git log`, the foundation plan `.junie/plans/oc-rust-firmware-foundation.md` ("Key Decisions",
recorded deviations), `crates/oc-firmware/MEMORY.md`, `AGENTS.md`, `TESTING.md` and the code. They carry the status
`adopted (retrospective)` (D-023: `proposed` at the time). Two consequences, owned rather than hidden:

* what was proposed, and by whom, is **partly unknowable**. The first six commits are co-signed by the Junie
  assistant, which wrote the foundation plan; several September commits are co-signed by Claude and argued in their
  message. Where the record says nothing, the entry says "not recorded at the time" rather than reconstruct a
  plausible dialogue;
* `git log --diff-filter=A -- journal/` shows these entries added **in a single commit**. That is the truth: the
  journal starts there. The gradual progression this command checks holds only from D-024 on.

D-042 is retrospective too: it formalises, with no code, the coupling of audio computation and DMA that D-033 left
implicit (2026-11-20).

## Precedence rule

From D-024 on, an entry is committed **before or with** the code it describes, as the first file of that commit.

```bash
git log --diff-filter=A -- journal/
```

If the implementation makes a recorded decision deviate, the entry is **revised** rather than a new one opened:
status `adopted, revised`, a dated `Rn` subsection under `## Revisions`, the text in force (fields 1 to 5) and the
header date updated in the same commit. Numbers are never reassigned.

Numbers are given on landing (D-001, R8). On a parallel line, a new entry is `D-new-<slug>.md`, its
identifier `D-new-<slug>`; a new revision of an entry already on `master` is `R-new-<word>`, anchored
`<a id="r-new-<word>"></a>`, the word unique in the tree; a slug or a word is lowercase ASCII letters, digits and
`-`. A commit message never cites one: it is not rewritten, so it names the entry in words. `cargo xtask adr land`
numbers them on the rebased line, before it lands: entries after the last on `master`, in the order of this index;
revisions after their entry's last. A new entry's own revisions, taken while the line lived, are dropped then with
their citations: it lands as one decision, its `R0` kept true to it (D-001, R9). Numbers on `master` run
from D-001 without gap.

## Index

Each line describes the decision in force, not its history.

| ID | Decision | Status |
|---|---|---|
| [D-001](D-001-repository-conventions.md) | repository conventions: `PLAN.md` as a slim index (one line per step, pending lots only, no decisions table: this index is the list), progress files per step, step plans removed at the step's close, the journal (text in force first, in English), language, no state in `AGENTS.md`, definition of done with acceptance tests written first and a fresh review per lot, parallel lines read from the repository, not recorded on `master`; entries and revisions named provisionally on a line and numbered on landing by `cargo xtask adr land`, which drops a new entry's own revisions | adopted, revised |
| [D-002](D-002-single-behavioural-core.md) | a single behavioural core, `oc-core` (`no_std`, six platform traits, `Engine::tick`); raw codes at the boundary; the engine renders no voice, each backend plays `oc-core`'s; the DSP in `oc-dsp` | adopted (retrospective), revised |
| [D-003](D-003-crate-split.md) | crate split: drivers in `oc-drivers`, DSP in `oc-dsp`, board and real-time path in `oc-board` / `oc-realtime`, probe and browser tools in their own crates; the target-only crates outside `default-members`; `unsafe` confined to six modules | adopted (retrospective), revised |
| [D-004](D-004-cross-compilation-toolchain.md) | cross toolchain: `t4link.x` generated by `imxrt-rt` from `oc-firmware`'s `build.rs`, `.bss` sorted by alignment in it, neither `memory.x` nor `flip-link`, the sysroot's LLVM, `RUSTFLAGS` forbidden; the toolchain version pinned (D-017) | adopted (retrospective), revised |
| [D-005](D-005-millivolt-signal-unit.md) | internal signal unit: `i32` millivolts; floating point at the VCV boundary and inside DSP blocks, millivolts at their edges | adopted (retrospective), revised |
| [D-006](D-006-signed-slope-calibration.md) | inverting stages expressed as data: a negative input slope and a decreasing output table, checked at compile time, on what is read back (the factory calibration in place of one that fails) and before the wizard saves; the model and its values in D-027 | adopted (retrospective), revised |
| [D-007](D-007-pinout-in-board-rs.md) | the pinout in one place, the `oc-board` crate, derived from the reference firmware and enforced by a test | adopted (retrospective), revised |
| [D-008](D-008-cooperative-1khz-loop.md) | a cooperative 1 kHz loop on a fixed schedule, no RTOS; drawing one tick in 20; the audio path in an interrupt beside it (D-033) | adopted (retrospective), revised |
| [D-009](D-009-display-framebuffer-and-oled-driver.md) | the screen: a 1 bpp framebuffer in the controller's order, an own driver, SH1106 by default; text drawn column by column in a font per applet, a list's labels and the titles proportional; the frame sent in chunks by the audio interrupt | adopted (retrospective), revised |
| [D-010](D-010-shared-spi-bus.md) | DAC8565 and OLED on LPSPI4, told apart by their chip selects (DAC: hardware PCS0; OLED: GPIO, transactions on PCS3); 22 MHz for both, OLED at 8 MHz with `oled-spi-8mhz`; `SharedBus` only for the OLED's blocking initialisation; then the bus owned by the real-time path (DAC by DMA, the screen in chunks between DAC bursts) | adopted (retrospective), revised |
| [D-011](D-011-no-uart-usb-cdc-diagnostics.md) | no UART; polled USB CDC on two ports (a text log of the boot and events, sent once the port is open; the binary probe); boot LED flashes before the SPI controller takes its pad | adopted (retrospective), revised |
| [D-012](D-012-native-simulation-over-renode.md) | native simulator as the main harness; the Renode smoke test not done and not replaced | adopted (retrospective) |
| [D-013](D-013-simulator-tui-and-scenarios.md) | simulator: ratatui terminal interface (behind the default feature `tui`), deterministic virtual clock, text scenarios of inputs only (a recording opens on the inputs in force) and reference screens always in braille; one tick per virtual millisecond, the voice played once per tick; a tick without playing (`advance`) and flash images kept by the host, for the browser (D-064) | adopted (retrospective), revised |
| [D-014](D-014-host-only-test-strategy.md) | test strategy: everything on the host, no tests in the target-only crates, recording buses, the pre-flash gate pure over bytes in `oc-image`, proptest, criterion compiled in CI, manual level 9 with timing read through the probe | adopted (retrospective), revised |
| [D-015](D-015-vcv-rack-shim-over-c-abi.md) | VCV Rack 2 module: a C++ shell over a `staticlib`, a defensive C ABI (`catch_unwind`, `cbindgen`), the tick decimated to 1 kHz, the voice played at Rack's rate, no cable state, endless encoders, module `Alambic`; callable from any thread, the engine behind a lock; the patches to and from a file, as the simulators' flash image | adopted (retrospective), revised |
| [D-016](D-016-safe-flash-and-xtask.md) | `cargo xtask` as the single entry point; flashing = the whole gate on the ELF and the HEX written (in `oc-image`, shared with the browser flasher; `hex` too), a restart into the bootloader at 134 baud on the module's identified ports only, then `teensy_loader_cli`, no USB detection; the gate in CI by `flash --dry-run` | adopted (retrospective), revised |
| [D-017](D-017-ci-and-lint-policy.md) | GitHub Actions CI, `clippy::pedantic` on the host and on ARM (three target-only crates), toolchain pinned (1.100.0, equal to the MSRV), macOS tests on demand, the gate by `flash --dry-run`, VCV plugin out of CI; the commands in one list (`cargo xtask ci`), the core tested without its features too, the dependency policy (D-065) and the journal's numbers (`cargo xtask adr check`) among them, checked against the workflow and `AGENTS.md`; lints for the rules in prose (`#[expect(…, reason)]`, `unwrap_used`, `undocumented_unsafe_blocks`, `missing_docs`), `unsafe` files listed by a test; the rule tests reading code through `proc-macro2`'s lexer | adopted (retrospective), revised |
| [D-018](D-018-release-profile-and-panic.md) | release profile: fat LTO, `overflow-checks` on, `opt-level = "s"` by default (D-038); a panic stops the module (SOS), its message not formatted, which `xtask size` checks with the build machine's paths | adopted (retrospective), revised |
| [D-019](D-019-debounce-and-activity-detection.md) | 3-sample debounce for buttons, trigger edges captured by hardware; activity by peak-to-peak, no cable presence | adopted (retrospective), revised |
| [D-020](D-020-boot-splash.md) | boot screen: 1.5 s, outputs at rest, drawn and sent whole every tick; the build identifier and power-up gestures on it | adopted (retrospective), revised |
| [D-021](D-021-app-host-and-menu-chord.md) | the menu on the `up` + `down` chord, an overlay replacing the focused slot's applet (D-046); `up` / `down` on release (short: neighbouring slot; long: routing or global settings); two columns by category, `-` first, right click launches, left one closes, the highlighted app's summary on the bottom row; the click that closes a page never reaches the applet | adopted (retrospective), revised |
| [D-022](D-022-license.md) | `MIT OR Apache-2.0` licence, never written down as a decision; the dependencies held to it by D-065 | adopted (retrospective), revised |
| [D-023](D-023-dual-rate-signal-isr.md) | option C+: the control loop at 1 kHz without gaps (trigger edges captured by hardware, no screen transaction longer than a period); beyond it, option B as the audio path (D-033) and the ADC chain (D-055) | adopted, revised |
| [D-024](D-024-derived-input-presence.md) | an input's presence derived from the signal in `oc-core`: recent activity with hold, a closed set (CV, trigger latch, trigger clock), never from a backend | adopted, revised |
| [D-025](D-025-build-identifier.md) | build identifier (short hash + `-dirty`) on the boot screen of the three backends, on the page `VERSION` and in the probe's identity; crate `oc-buildinfo` on vergen-gix | adopted, revised |
| [D-026](D-026-system-settings-screen.md) | the system screen in `oc-core`, power-up gestures and wizard after Phazerville; reached from the global settings page, `SCR SAVER`, `ENC ACCEL`, `ENC CHORD` and `TRIG DELAY` rows, `SAVE` on the right switch, the left one leaving, applets playing behind it; no start applet (the last patch instead); the wizard outside it | adopted, revised |
| [D-027](D-027-calibration-in-core.md) | calibration in `oc-core` (raw codes at the boundary; Rack and the browser play their outputs in millivolts, uncalibrated), one shared factory calibration; Phazerville's model: a DAC table of a point per octave set on two points, an ADC zero per channel, one gain on CV1; the wizard opened on the settings in force, left by the left click, asked twice once something was measured | adopted, revised |
| [D-028](D-028-settings-persistence.md) | persistence: `postcard` + `sequential-storage` on `embedded-storage-async`, the Teensy 4.0's flash through the ROM API, a file (sim), the patch JSON (Rack); `Settings` format 7, formats 6 and 5 read behind `formats-0.8`, off by default on the firmware; a second region for the patches | adopted, revised |
| [D-029](D-029-live-probe.md) | live probe: profiling in `oc-core`, a second, binary USB CDC port (`postcard` COBS), crates `oc-protocol` and `oc-probe` | adopted, revised |
| [D-030](D-030-graphics-primitives-and-demo.md) | graphics primitives `oc_core::gfx` (byte-based, controls, curves, patterns, pictograms) and a demo applet in the menu; `embedded-graphics` as a test dependency | adopted, revised |
| [D-031](D-031-browser-host-tools.md) | host tools in the browser: probe over Web Serial, flashing over WebHID (HalfKay) from an ELF or a HEX (reduced checks), the I/O-free core in WebAssembly, crates `oc-image`, `oc-halfkay`, `oc-web`; a module on another protocol restarted at 134 baud | adopted, revised |
| [D-032](D-032-ratchet-applet.md) | Ratchet applet: `THRU` copies the clock (`CLOCK`), `BRST` a burst (count or gate, signed `SHAPE`, `FIRST` / `SPAN` placement, probability, sync on the clock), 5 ms triggers on the DAC, CV inputs through the assignment submenu | adopted, revised |
| [D-033](D-033-audio-path.md) | audio path: the DAC written by DMA at 47 619 Hz (PIT, DMAMUX), hardware chip select (PCS0), the sample computed in the DMA's interrupt, the bus lent to the OLED in chunks, the voice prepared in the loop, one clock of 22 MHz; the flash read before the audio path starts, the outputs at rest with a bounded wait around a flash operation; the real-time path in `oc-realtime`; `TONE` applet | adopted, revised |
| [D-034](D-034-release-and-pages.md) | release: on each `v*` tag, a GitHub release with the firmware images (SH1106 ELF and HEX, SSD1306 and SSD1309 HEX, SHA-256) and the web page deployed on GitHub Pages | adopted |
| [D-035](D-035-ratchet-cv-assignment.md) | CV input assignment submenu per setting: input (a jack or an instance's port), effect (`MODE`) `SET` (at start) / `ADD` / `MULT` (5 V for unity), then up to four operations in the player's order, `ADD`, `MULT`, `MIN`, `MAX`; a page of the whole screen that traces the signal before and after them, its levels written; opened by the right click, closed by the left one; mechanics shared by D-036 | adopted, revised |
| [D-036](D-036-cv-modulation-module.md) | shared module `oc_core::modulation`: `Assign`, `Effect`, the operations (`ops`), `Source`, `Rate`, the signal of the last seconds (`trace`), the reusable editor, slots by rank (D-045) and the host's pool (D-056); the applet keeps the meaning of its parameters and its `AssignMenu`, the host draws its page | adopted, revised |
| [D-037](D-037-supersaw-applet.md) | Supersaw applet: seven PolyBLEP sawtooths in `f32` (Szabo's detune and mix, high-pass on the fundamental), one bank per instance shared by the ports `L`, `R` (mono or stereo) and `SUB`; `SHAPE` from sawtooth to pulse, `WIDTH`; no ×4 (aliasing measured); inputs through `oc_core::modulation`; falling sawtooths against clipping, `LEVEL` up to 3 V | adopted, revised |
| [D-038](D-038-memory-budget-and-placement.md) | memory budget: code in ITCM, FlexRAM banks 10 / 6 (320 + 192 KiB) configured by `oc-firmware`'s `build.rs`; an applet's cost measured by build difference; the arena in OCRAM (256 KiB, single lease), the patch buffers beside it, the OCRAM cached (D-067); what DMA or the audio interrupt touches in DTCM; `xtask size` reads the split, warns under 16 KiB of free ITCM, maps the DTCM and the banks it needs, estimates stack depth (`dyn App` calls bounded) and refuses `core`'s float formatting and a formatted panic (D-018); the engine and stores in `static`s; release at `opt-level = "s"`, `3` for `oc-dsp`, `oc-realtime`, `oc-vcv-ffi`, `oc-websim` | adopted, revised |
| [D-039](D-039-supersaw-float-trial.md) | the Supersaw in `f32`, adopted on measurement against integer; integer phases, comparisons without floating point, levels held on their bits; preparation in integers; later DSP in `f32` | adopted, revised |
| [D-040](D-040-voice-setup-in-the-loop.md) | the voice prepared in the loop: `Setup::new`, a pure function outside the critical section; the audio interrupt only copies (`Voice::apply`); the patch numbers its changes per slot; the engine renders no voice, each backend plays its own (`Follower`, `Player`, made concrete in `oc_core::playback`) | adopted, revised |
| [D-041](D-041-output-unit-below-the-millivolt.md) | output unit below the millivolt: `i32` microvolts everywhere (B) or `f32` volts for the audio path only (C), against D-005's millivolt (A); to settle by the output's noise floor measured under `TONE` | proposed |
| [D-042](D-042-per-sample-audio-rendering.md) | audio rendered sample by sample in the DMA's end-of-copy interrupt (a ring of 8, two ahead), not in blocks; blocks if `voice` nears half the period, a block API in `oc-core` at the first block backend | adopted (retrospective), revised |
| [D-043](D-043-app-trait-and-parameter-model.md) | an `App` trait reached as `&dyn App`: a registry without per-app accessors, a model of parameters, observables and actions (one `set` for probe and patch), apps persisted by name, each app's own screen and navigation | adopted, revised |
| [D-044](D-044-audio-generators.md) | generators for the audio output: trait `Generator` (`Params`, `Setup`, `State`, `START`, `next`), a hand-written, statically dispatched enum (`Basic`, `Supersaw`, `Acidity`, `Entropic`); `audio` names no applet; what backends play in `oc_core::playback`; each generator's DSP in `oc-dsp` | adopted, revised |
| [D-045](D-045-cv-assignment-by-the-trait.md) | CV assignment through the `App` trait: slot by rank among the assignable settings, `GetAssign` / `SetAssign` on the probe; one web subpanel; assignments in the host's pool (D-056), an input from a jack or an instance's port (D-048) | adopted, revised |
| [D-046](D-046-simultaneous-applets-and-routing.md) | several applets at once: four slots always occupied (`-`), up to twelve output ports an applet, routed to jacks without overlap or off, an input map per instance, a `Voice` and a `Setup` per instance; focus by a short press on `up` / `down`, routing page on a long press on `up`, global settings on a long press on `down`; each port declares its starting source and what it reads when off; a trigger input reads the module's clock at a ratio; a signal pictogram per routing row | adopted, revised |
| [D-047](D-047-melody-applet.md) | Melody applet: a looping sequence of places in a live window (`SPREAD` / `CENTER` / `BIAS`) quantised to a scale (`FREE` to the cent), redrawn with `CHANGE`, `JUMP` walks; a rhythm drawn apart (`DENSITY`, `LEGATO`, `R CHANGE`); a two-tone diatonic chord; ports `NOTE`, `CH1`, `CH2`, `GATE`, `CLOCK`, armed `RESET`; one step per clock (durations in `RHYTHM`, D-058) | adopted, revised |
| [D-048](D-048-internal-routing.md) | internal routing: an assignment reads a jack or any CV port of an instance, with or without a jack (`Source`), named `1:NOTE`, its own included a tick late, shaped as a jack's; input ports (clock, CV) read internal ports too, a trigger high from 1 V, or `OFF`; slots updated in link order, a cycle cut on an assignment first; replacing an applet with links opens a page listing them, to keep them, unplug them or cancel | adopted, revised |
| [D-049](D-049-panel-freeze.md) | no freeze: the panel edits the app that plays, for the memory a copy of it took; what stays, the right click on release and the right long press that draws a step anew in the step editors | abandoned |
| [D-050](D-050-patch-file.md) | the module's patch in a TOML file by names (`cargo probe save` / `load`): apps, routes, settings, assignments, each app's own state (`App::save_state` / `load_state`); loading replaces everything but the calibration, skips what the module refuses, stops when the port fails, refuses a slot named twice; the module's clock and cells with it; `format = 3`, 2 and 1 still read; saving on the module in D-060 | adopted, revised |
| [D-051](D-051-acid-applet.md) | `ACIDITY` applet, a TB-303-style voice: PolyBLEP saw and PWM, ZDF diode ladder with `tanh`, filter envelope, VCA, accent, slide by `SLIDE` or legato, tie by a held gate, `DRIVE`; ports `OUT` and `ENV`, a CV other instances read; `SHAPE` and `WIDTH` shared with `SUPERSAW`; separate `GATE` and `STRIKE` inputs, `VCA DECAY` up to `HOLD`, inactive and the VCA open when nothing can strike; the envelope traced on screen | adopted, revised |
| [D-052](D-052-common-settings.md) | settings shared by applets in `apps/common` (`note`, `level`, `amount`, `shape`, `marks`, `steps`): spec, `Rate`, display; a settings row and the title bar's step and tempo drawn there once (`row`, `title`); `ParamSpec::turned`; `xtask size` counts as shared every module with no type implementing `App` | adopted, revised |
| [D-053](D-053-trigger-input-delay.md) | a CV read on a trigger: triggers read before the CVs; one global delay in `SETUP`, in time (0–31 ms, one tick a step; D-055), on every trigger input port, jack or internal, and on a cell that samples a CV | adopted, revised |
| [D-054](D-054-global-settings-page.md) | the global settings page on a long press on `down` (`CLOCK & CELLS`, `PATCH SAVE/LOAD`, `PATCH RESET`, `SETUP`, `CALIBRATE`, `SCREENSAVER`, `VERSION`); the right switch does a line, the left one leaves; `SETUP` outside the menu; `NOTHING` becomes `-`, first in the menu, untitled | adopted, revised |
| [D-055](D-055-non-blocking-adc.md) | CV inputs converted continuously: PIT → XBAR → ADC_ETC, the CV1–CV4 chain read by the loop without waiting, its duration measured at power-up, a software fallback; trigger delay held in µs (set in ms), stepped by one tick, 1 ms on the module | adopted, revised |
| [D-056](D-056-assign-pool.md) | CV assignments in a pool shared by the host (`AssignPool`, 24 entries, one per assignment other than `NONE`, sorted by owner then slot), outside the applets' state; views passed to `update`, `render`, `observe`, `act`, each indexing its slots; the submenu alone in the applet (`AssignMenu`); a full pool refuses (`Refused::Full`) | adopted, revised |
| [D-057](D-057-fresh-applet-token.md) | a fresh applet: its constant (`blank`, an `Unstarted`) written in place as a whole-enum constant then started (`App::start`), only through `apps::fresh`, which holds the `Blank` token; `Unstarted` by value, in place written through a nested function then started, by `write_fresh`, which hands nothing out; `Blank` neither `Clone`, `Copy` nor `Default`, checked by doctests; neither `unsafe` nor `MaybeUninit` | adopted, revised |
| [D-058](D-058-notes-and-rhythm.md) | pitches and rhythm apart: `NOTES` (`MELODY`'s pitches, the gate echoing its `GATE` input) and `WEAVE` (durations redistributed over groups, contrast in octaves, down to `1/64T`, an own duration per step; a port per signal (D-073), a rest sending nothing, an accent or none by `ACCENTS`), linked by internal routing; `MELODY` kept to compare | adopted, revised |
| [D-059](D-059-encoder-acceleration.md) | right encoder acceleration: speed measured in `Engine::tick` (`Pace`), a gain passed to applets in a `Turn`, capped at `values / 16`, numbers only; `ENC ACCEL` in `SETUP` | adopted, revised |
| [D-060](D-060-patch-slots-on-the-module.md) | patches saved on the module: eight slots in 11 flash sectors, keyed by the name's hash, a `postcard` value stream (format 3, and v0.8.0's behind `formats-0.8`, off by default on the firmware, converted and written again by `MIGRATE`; an older patch is brought over through the probe's file), the module's clock and cells after the slots; `PATCHES` page (`LOAD` first, `SAVE`, `DELETE`, `RENAME`, `SURE?`, `????` for a record that does not read); the last patch reloaded at power-up; `PATCH RESET`; the slots and the settings save driven by the probe (protocol 15), the reply held until the backend has served the request | adopted, revised |
| [D-061](D-061-entropic-noise-applet.md) | `ENTROPIC` applet, Noise Plethora-style noises: one generator (D-044), DSP in `oc_dsp::entropic` in `f32` with integer phases, per-voice data as enums; one voice, an `ALGO` selector among seventeen with its own settings, a TPT filter (`OFF` first), a continuous colour (`SLOPE`) sampled by `RATE`; distortion, crush, trigger and decay, loop; a `RAND` port; a measured spectrum and histogram on screen; no input assigned at start | adopted, revised |
| [D-062](D-062-cv-recorder-applet.md) | `RECORDER` applet: up to two CV or gate voices recorded in the arena (D-038), `VOICES` and `RATE` for the duration, `APPEND` / `OVERWRITE`; `REC`, `PLAY`, `RESET`, `CLOCK` gates; free speed or following the recorded tempo (`RATIO`), `LOOP` / `ONCE`; the useful range edited on screen; outside the patch | adopted, revised |
| [D-063](D-063-one-directory-and-guide-per-applet.md) | one directory per applet (`apps/<name>/`, `mod.rs` and `README.md`), `-` and the development tools included; a user guide per applet in a fixed section order, the journal keeping the choices; guide updated with the behaviour, a presence test in `xtask` over `AppId::ALL`; the glossary shared in `docs/GLOSSARY.md` | adopted, revised |
| [D-064](D-064-browser-simulator-with-audio.md) | browser simulator: `oc-websim` over `oc-sim`'s `Simulator` (its terminal interface behind the feature `tui`), the engine in an `AudioWorklet` ticked by the audio clock, the outputs played at the context's rate; an import-free module with a raw ABI, the core's values it needs exported rather than copied; input generators and an output monitor; `localStorage`; the page `web/sim/` published with the probe; demos built by `cargo xtask web` from a patch file, a module's or one composed for the page, kept in the tool's current format, through the probe server over the simulator; the guide of the applet with the focus in a panel (their list while the app menu is open), the guides rendered to HTML by `cargo xtask web`, with their companion pages (`PATTERNS.md`); the panel's own Back, which never steps the page's history; the patch map, a Mermaid flowchart written by `oc_probe::map` from the patch read off the simulator, Mermaid loaded from a CDN on demand, lit live by each source's level and rises; the rhythm grid, each rise of a source a trigger input reads placed in the bar; a patch file loaded by *Load patches…*, read by the probe's reader | adopted, revised |
| [D-065](D-065-dependency-policy-cargo-deny.md) | dependency policy: licences (a permissive allow-list, MPL-2.0 for two host tools), sources (crates.io or the workspace), path dependencies of publishable crates and a revisit date on every exception checked by `cargo xtask deps`, a step of the definition of done that never depends on the day; what does (RustSec advisories by `cargo deny`, unsound across the whole graph; the exceptions' dates, at most a year ahead, by `cargo xtask deps --dates`) in `advisories.yml`, on push, pull requests and weekly; the lock updated before any exception; a compatible version refused for its cost bounded in `Cargo.toml` (`postcard` below 1.2) | adopted, revised |
| [D-066](D-066-contour-envelope-applet.md) | `CONTOUR` applet: multi-model envelope generator and two-quadrant CV modulator in a new `MODULATION` category; nine models (`ADSR`, `AD`, `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`, `DOUBLE`) in `oc_core::apps::contour` (`f32` via `oc_dsp::approx`, integer edges, `-Os`), `MODE` `GATE` / `SPAN` / `SYNC` (held, or triggered for a free or clock-synced length), times absolute or relative to that length (`TIME ABS` / `REL`), `RETRIG`, continuous `SHAPE`, 0–5 V `LEVEL`; four CV ports (`ENV`, `INV`, `MOD`, `EOC`), three inputs (`GATE`, `CLOCK`, `IN`), live silhouette with highlighted segment on screen | adopted, revised |
| [D-067](D-067-caches.md) | the caches on: `oc_drivers::mpu`'s regions written first (Teensyduino's, a background with no access, the TCMs not cached, the OCRAM and the flash write-back, the flash read-only), then the instruction and data caches, in `caches.rs`; the flash's lines dropped after each erase or program; DMA buffers kept in the DTCM | adopted |
| [D-068](D-068-catalyst-applet.md) | `CATALYST` applet, in `TRIGGERS`, deterministic: one `PRIME` pattern from a bank (`NUMERIC`, generated from the Numeric Repetitor's published criteria; `MOTHER`, thirty traditional patterns of 4 to 16 steps; `EUCLID`), four lanes derived by their `FACTOR` (`SHIFT`, `MULT`, `MASK` with the Numeric Repetitor's masks, `SWAP`), each on its pattern's length; accents from the coincidence with the next or previous lane, never twice in a row, as triggers of the accented hits; nine ports, a lane, its accents or `LOOP` each; signals high for the clock's high time | adopted, revised |
| [D-069](D-069-left-encoder-ends.md) | the left encoder over a list stops at either end of a list shown a page at a time (every applet's settings past one page) and goes round a list on one screen, scrolling or not (`SETUP`, `GLOBAL`, `PATCHES` and its name editor, the routing page, the menu, the submenus); one type, `oc_core::walk::Walk`; out of it, `GFX DEMO`'s pages (round) and `REPLACE`'s view (stopping, `Walk::stopping`); a list of names the right encoder steps through stops (`ENC CHORD`, `SCR SAVER`, `REPLACE`'s choice, `PATCHES`' action, the submenu's input and effect) | adopted, revised |
| [D-070](D-070-screensaver.md) | a screensaver, a screen of the engine started from the global page (`SCREENSAVER`), the probe (protocol 16) or, over an applet's screen or the boot's notice, by itself once the panel has gone untouched for `SETUP`'s `SCR SAVER` delay (`OFF` by default), and stopped by any button going down or a turn of an encoder, the press or the turn doing nothing else; the prototype's close-up of the still in integers, a frame the pure function of its rank in a 24 s loop at 20 frames a second; drawn a step a tick, 49 a frame (a preparation, sixteen bands of four rows, each stamped over two ticks and drawn in a third), the fire's field by blocks of 2 × 2 pixels, a step put off when the tick has used half its period, the frame sent whole; at the size profile; 8 bytes of state in `Screen`, what the steps hand on in the render cache; hosts show the frame last presented; no pixel lit all the loop | adopted, revised |
| [D-071](D-071-render-cache.md) | a render cache of 2 KiB in the engine for the drawing of the screen in front (`oc_core::render_cache`), an enum of its users' parts, taken over by whichever asks, reset when another's; a user reuses its own part only where it knows it valid (constant, or marked and checked); first user the screensaver; the applet in front one too, `App::render` receiving it, its frame prepared a step a tick through `App::prepare`, and the submenu of its inputs, for their signal | adopted, revised |
| [D-072](D-072-mortar-applet.md) | `MORTAR` applet, in `SOUND`: one percussion voice per instance, an instrument picked by `INSTR` (`KICK` for now); the kick in nine models (`808`, `909`, `FM`, `ACOUSTIC`, `HARD`, `BASS`, `LAYER`, `SIMMONS`, `RESONANT`, R1) reading one set of settings (`SWEEP` and `BEND` for the pitch, `DECAY`, `TONE`, `CLICK`, `DRIVE`, `ACCENT`); a strike resets the phase and fades the old output in a millisecond; port `OUT`, inputs `TRIG` and `ACC`; DSP in `oc_dsp::mortar` (`f32`, integer phases); the hit drawn by a copy of the voice at 12 kHz | adopted, revised |
| [D-073](D-073-weave.md) | `WEAVE`, `MELODY`'s rhythm in four voices: the first drawn and edited, voices 2 to 4 derived from its group by `MODIFY` (`SHIFT`, `MERGE`, `INVERT`, `CONTRAST`, `FILL`) and a `FACTOR` each, each reading the ranks its own way, with durations of their own realigned every group, no ties; a port for the trigger, the gate and the accent of each voice (`TRG1`, `GAT1`, `ACC1`…), each trigger as wide as the clock's pulses; renamed `WEAVE`, in `TRIGGERS` | adopted, revised |
| [D-074](D-074-shared-sources.md) | shared sources (`oc_core::shared`): a global clock `CLK`, internal or fed by a trigger, read at any ratio from `/64` to `x24` off one position, and its reset; twelve cells `G1`–`G12` (`NUM`, `VOLT`, `LFO`, `ENV`, `S&H`, `VCA`), read by any assignment or input port, an exact number in a setting's own unit, its operations too; computed before the slots; one page, `CLOCK & CELLS`, opened from `GLOBAL` and by a right click from wherever a source is read, a cell made on the spot; saved in the patch | adopted, revised |
| [D-075](D-075-encoder-switches.md) | one role per encoder, on every page and in every applet: the right one turned changes the value, clicked enters what is picked or does it (a page, the assignment submenu, `SAVE`); the left one turned picks, clicked leaves to where the page was opened from, the one way out of a page (no long press, no menu chord), no page listing an `EXIT`, and on an applet's own screen opens its editor, an applet acting on the release; both switches together on an applet's screen open the page `SETUP` names; a click goes from an operation to its value and back; the calibration wizard asks before dropping a measurement; the ratio of a routing row on a line of its own | adopted, revised |
| [D-076](D-076-version-page.md) | the page `VERSION` of the global page: the firmware's name and version in its frame, its commit, the probe's protocol, a table of the formats saved (the settings, the oldest of the patches) beside this firmware's, an older one in inverse video, a bottom line saying what to do, the right click saving older settings again; a notice after the splash while anything stored is older, its right click opening the page | adopted |
| [D-077](D-077-format-support.md) | the stored formats of a release read behind a feature of its own (`formats-0.8`: settings 5 and 6, patches 1 and 2; `formats-0.9`, empty until the next format), converted to the current ones before anything restores them, one dispatch for every release; the firmware reads the current release's and the one before's by default, but v0.9.0 its own alone (`formats-0.8` on demand, no image of it in the release), the other backends every release's (`all-formats`); a format older than all those read told on the page `VERSION`; the formats by firmware in `README.md` | adopted, revised |
