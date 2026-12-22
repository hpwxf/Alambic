# Testing protocols

How Alambic is verified, in two parts. [Part 1](#part-1--automated) is
what a command checks by itself: it passes or fails, and nobody judges the
result. [Part 2](#part-2--needs-a-person) is what needs a person: eyes on the
panel, ears, hands on the controls, a multimeter or a scope, or a judgement.
A step a test already covers is not repeated in Part 2; a line points to the
test instead.

This document describes procedures, not results: what a run on the module
measured goes in the step's progress file (`docs/plan/avancement/etape-N.md`,
French), and what is still unverified in the reserves of
`docs/plan/roadmap.md` and in [What is not tested yet](#what-is-not-tested-yet).

| # | Level | Part | Command |
|---|-------|------|---------|
| 0 | Static checks | 1 | `cargo fmt`, `cargo xtask adr check`, `cargo clippy` (host, ARM, wasm32) |
| 0b | Dependency policy | 1 | `cargo xtask deps`; by day: `cargo xtask deps --dates`, `cargo deny check advisories` |
| 1 | Behaviour: `oc-core` and `oc-dsp` | 1 | `cargo test -p oc-core`, `cargo test -p oc-dsp` |
| 2 | Protocols: drivers, probe, bootloader, browser probe | 1 | `cargo test -p oc-drivers -p oc-protocol -p oc-probe -p oc-halfkay -p oc-web` |
| — | VCV Rack ABI robustness | 1 | `cargo test -p oc-vcv-ffi` |
| 3 | Performance guard rails | 1 (compiles); timings read by a person | `cargo bench --no-run`; `cargo bench -p oc-core` |
| 4 | Simulator scenarios | 1 | `cargo test -p oc-sim --test scenarios` |
| 5 | Terminal simulator | 1, and [by hand](#level-5-and-5b-by-hand) | `cargo test -p oc-sim`; `cargo run -p oc-sim` |
| 5b | Browser simulator | 1, and [by hand](#level-5-and-5b-by-hand) | `cargo test -p oc-websim`, `cargo xtask web` |
| 6 | Pre-flash image gate, repository rules | 1 | `cargo test -p xtask -p oc-image` |
| 7 | Firmware build and footprint | 1 | `cargo xtask build`, `cargo xtask size`, `cargo xtask hex` |
| 8 | Dry-run flash | 1 | `cargo xtask flash --dry-run` |
| — | Checks the probe runs on a module | 1, on the module | `cargo probe slot check` |
| 9 | Hardware validation | 2 | [checklist](#level-9--manual-hardware-validation) |

## Part 1 — Automated

### Continuous integration

`cargo xtask ci` runs the definition of done (`AGENTS.md`) in order and
stops at the first failure: `cargo fmt --all -- --check`, `cargo xtask deps`,
`cargo xtask adr check`, the three `cargo clippy` of Level 0,
`cargo test --all-features` (Levels 1, 2, 4, 5, 5b, 6 and the ABI),
`cargo test --package oc-core --no-default-features` and its `clippy`,
`cargo xtask build`, `size`, `hex`, `flash --dry-run` (Levels 7 and 8),
`cargo bench --no-run` (Level 3). The list is `xtask::ci::STEPS`
(`xtask/src/ci.rs`); `.github/workflows/ci.yml` runs the same, on Ubuntu, on
every push to `master` and every pull request, and `xtask/tests/ci_steps.rs` fails when the two, or
`AGENTS.md`'s copy, differ (journal/D-017). `ci.yml` also uploads
`dist/oc-firmware.hex` as an artefact, and runs the tests on macOS only on
demand (*Run workflow*, "macos" ticked).

Other workflows: `advisories.yml` runs `cargo deny check advisories` and
`cargo xtask deps --dates` on the same events and every Monday (Level 0b); `pages.yml`, at a version tag or by hand, runs
`cargo test -p oc-web -p oc-websim --locked` and `cargo xtask web`, then
publishes the page; `release.yml`, at a version tag, builds, measures and
dry-runs the default image, and writes and dry-runs the SSD1306 and SSD1309
HEX files. No workflow runs `cargo xtask web` on a branch push or a pull
request, the benchmarks' timings, the VCV
plugin's C++ (it needs a Rack SDK), the `settings-stress` and
`formats-0.8` firmware builds, or Part 2.

### Level 0 — Static checks

```sh
cargo fmt --all -- --check
cargo xtask adr check
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --package oc-firmware --package oc-board --package oc-realtime --target thumbv7em-none-eabihf -- -D warnings
cargo clippy --package oc-websim --target wasm32-unknown-unknown -- -D warnings
cargo clippy --package oc-core --all-targets --no-default-features -- -D warnings
```

The lints are the workspace's (`AGENTS.md`, "Code style and lints"). The
firmware crates are linted on their target, being outside
`default-members`; `oc-websim` on wasm32, where `oc-sim` builds without its
`tui` feature (journal/D-064). `adr check` refuses a gap or a repeat in the
journal's numbers and a provisional identifier bound for `master`.
**Proves:** clean code, the project's style, the journal's numbering.
**Does not prove:** any behaviour.

### Level 0b — Dependency policy

```sh
cargo xtask deps                  # a step of the definition of done
cargo xtask deps --dates          # by day; CI: advisories.yml
cargo deny check advisories       # by day, needs the network and cargo-deny@0.20.2; CI: advisories.yml
```

`cargo xtask deps` (journal/D-065) reads only the workspace, so an old
commit replays the same. It fails, listing every breach, on a licence
outside `xtask/src/deps.rs`'s allow-list, a package from elsewhere than
crates.io, a publishable crate with an unversioned path dependency, or a
`deny.toml` exception without `[revisit YYYY-MM-DD]`
(`xtask/tests/deps_colour.rs`: whatever colour the environment forces).
`--dates` fails on a revisit date past or more than a year ahead. When an
advisory hits: `cargo update -p <crate>` if a fixed version is compatible;
otherwise read whether anything reaches the functions it names (`cargo tree
-i <crate>@<version> --target all`, then the dependents' sources), and only
if nothing does, add an exception with its reason and a revisit date (three
months ahead by default, never more than a year).
**Proves:** every package built has an allowed licence and comes from
crates.io; the exceptions are justified, and on the day in date and clear
of known advisories. **Does not prove:** the absence of unreported defects,
or that a declared licence is the one the files carry.

### Level 1 — Behaviour: `oc-core` and `oc-dsp`

```sh
cargo test -p oc-core
cargo test --package oc-core --no-default-features   # without the older releases' formats (journal/D-077)
cargo test -p oc-dsp
```

What the four backends share, tested once through `Engine::tick` with the
mocks of `oc_core::testing` (`mock_engine`; `Standalone` for one applet).
`crates/oc-core/tests/` holds a file per applet (`ratchet.rs`, `melody.rs`,
`contour.rs`…), per page or gesture (`menu.rs`, `system.rs`, `version.rs`,
`screensaver.rs`, `encoder_switches.rs`, `encoder_chord.rs`,
`input_page.rs`…), per mechanism (`internal_routing.rs`,
`shared_clock.rs`, `shared_cells.rs`, `trigger_delay.rs`, `patch.rs`…), and
`conversions.rs`'s `proptest` round-trips of the converters and the
counters' invariants. The modules' own tests cover debouncing and chords
(`buttons.rs`), the settings and patch stores, many saves wrapping round the
sectors included (`settings.rs`, `patches.rs`), the wizard (`wizard.rs`) and
every applet's internals; `oc-dsp`'s, the generators (pitch, levels within
full scale, filter stability, approximations within their bounds). Some
outputs are pinned: fonts (`UPDATE_FONTS=1 cargo test -p oc-core --test
fonts`), `CATALYST`'s catalogue (`UPDATE_PATTERNS=1`, `--test
catalyst_patterns`), `CONTOUR`'s previews, `WEAVE`'s frames, the voices'
samples.
**Proves:** behaviour, screens and the stores' logic, deterministically,
free of any register or OS. **Does not prove:** what depends on real
timing, voltages, flash, display or a listener.

### Level 2 — Protocols: drivers, probe, bootloader, browser probe

```sh
cargo test -p oc-drivers -p oc-protocol -p oc-probe -p oc-halfkay -p oc-web
```

`oc-drivers`: each driver (`dac8565`, `ssd130x`, `triggers`, `panel`,
`shared_bus`) against a recording `embedded-hal` mock bus, asserting its
bytes on the wire; the MPU's regions (`tests/mpu.rs`, journal/D-067); a
save's bounded wait (`wait.rs`). `oc-protocol` and `oc-probe`: framing, a
damaged stream costing one frame (`tests/frames.rs`); the module's server
over a mock engine (`tests/server.rs`, `apps.rs`, `slots.rs`); the bytes
every protocol version keeps (`tests/stable.rs`); the host's client against
that server, every command (`oc-probe/tests/client.rs`), patch files
(`tests/patch.rs`), patch slots (`tests/slots.rs`); the ports opened
without `--port`, only those with the module's USB identifiers and only
while one device has them (`tests/port.rs`). `oc-halfkay`: the bootloader's
reports; `oc-web`: the browser probe's core (journal/D-031).
**Proves:** the bytes each peripheral gets are the data sheet's, and the
probe's two ends agree. **Does not prove:** the wiring, the peripherals'
response, or a real USB port (Level 9).

### VCV Rack ABI robustness

```sh
cargo test -p oc-vcv-ffi
```

`crates/oc-vcv-ffi/tests/abi.rs` and the crate's unit tests: every export
tolerates a null engine or an out-of-range index, never panicking; engines
stay independent; `oc_engine_audio` plays `TONE` at the rate given
(journal/D-033); the engine is `Send + Sync`, and one thread ticking while
another reads the patches, settings and frame sees each whole (journal/D-015,
R4); the frame copy refuses a short buffer; patches images load and save as
the simulators' (R5). Behaviour is Level 1's.
**Proves:** no input a C++ caller could plausibly send crashes the ABI.
**Does not prove:** that the C++ shim calls it right, or the module in a
running Rack ([What is not tested yet](#what-is-not-tested-yet)).

### Level 3 — Performance guard rails (criterion)

```sh
cargo bench --no-run   # CI: the benchmarks still compile
cargo bench -p oc-core # timings, read by a person; report in target/criterion/report/index.html
```

`crates/oc-core/benches/engine.rs` times the tick, applets' updates and
renders, the menu, the conversions, and a sample of each generator with its
setup (journal/D-033); `benches/graphics.rs` compares `oc_core::text` and
`oc_core::gfx` with `embedded-graphics`. Only the compilation is automated:
host timings are not the module's, and a change in relative cost is a
person's call. **Does not prove:** the module's real-time margin
(`cargo probe stats`, Level 9).

### Level 4 — Simulator scenarios

```sh
cargo test -p oc-sim --test scenarios
UPDATE_SCREENS=1 cargo test -p oc-sim --test scenarios   # after an intentional render change; diff before committing
```

Each `crates/oc-sim/tests/scenarios/*.scn` is an input sequence replayed on
the real engine, checked by `scenarios.rs`'s assertions and against its
`.screen` snapshot byte for byte (braille, whatever the `octant`
feature says). `every_scenario_replays_identically_twice` checks determinism,
`every_scenario_file_has_a_test_and_a_snapshot` that no `.scn` lacks either.
Never hand-edit a `.screen`: regeneration trusts the code. A bug found by
hand becomes a scenario with `cargo run -p oc-sim -- run --record bug.scn`
and `cargo run -p oc-sim -- replay bug.scn`; a recording replays from a
module freshly powered on (journal/D-013, R4), so start recording first, or
press `o` to restart.
**Proves:** behaviour and rendering, bit for bit, for a known sequence.
**Does not prove:** the TUI's input handling (Level 5) or the module.

### Level 5 — Terminal simulator

`cargo test -p oc-sim`: `crates/oc-sim/src/tui.rs`'s tests drive the key
handling (both keyboard layouts, `m` and `Shift`+`up`/`down` opening the
menu, `u` the page the encoders' chord opens, `SCOPE` launched from the
keyboard, the help panel); `simulator.rs`, `scenario.rs` and `clock.rs` the
backend, recordings and virtual clock. By hand:
[Level 5 and 5b, by hand](#level-5-and-5b-by-hand).

### Level 5b — Browser simulator

```sh
cargo test -p oc-websim
cargo xtask web          # dist/web/ and dist/web/sim/; fails if the module imports anything
```

`oc-websim`'s tests (journal/D-064): 1 000 ticks of samples a second at
22.05 to 96 kHz; `TONE` at 440 Hz on `A`; the screen equal to the terminal
simulator's; clicks, holds and long presses; the inputs' shapes and the
scopes; flash images kept across a restart; a session through the exports;
a recording replaying what the page played; the CV range, frame count, inbox
cap and status as the scripts read them; the patch map of a patch loaded,
drawn without a tick (`map.rs`), each source's rises counted until read and
placed in the bar (`signals.rs`), a patch file loaded, what the module
lacks said, a text that is no patch refused (`patch_file.rs`), and `oc-probe`'s map of the demos
(`crates/oc-probe/tests/map.rs`). `cargo test -p xtask` renders every
applet's guide for the page (`xtask/src/guides.rs`), loads every demo
through the probe server over the simulator and builds its image
(`demos.rs`), and checks the page's URLs are stamped (`web.rs`,
`websim.rs`). The page's JavaScript has no test harness:
[by hand](#level-5-and-5b-by-hand).

### Level 6 — Pre-flash image gate and repository rules

`cargo test -p xtask -p oc-image`, on synthetic bytes and captured tool
output, no firmware build needed:

| Test | Checks |
|------|--------|
| `xtask/tests/validate_image.rs` | the gate refuses an x86-64, 64-bit, big-endian, truncated, empty or non-ELF file, one over 1984 KiB, one without a FlexSPI Configuration Block, one reaching the reserved top 64 KiB (`a_segment_reaching_the_reserved_flash_is_rejected`), all problems at once; the SHA-256 pinned; `real_firmware_elf_passes_when_present` |
| `crates/oc-image/tests/flash_image.rs`, `hex_image.rs` | an ELF's and an Intel HEX's flash contents (segments, gaps, records, checksums, boot header); `elf_and_hex` refuses what the plain gate lets through, and a HEX that differs from its ELF |
| `xtask/tests/hex_gate.rs` | `cargo xtask hex` and `flash` write the HEX through that gate |
| `xtask/tests/pin_rule.rs`, `unsafe_rule.rs` | only `crates/oc-board/src/lib.rs` names a pad (journal/D-007); `unsafe` only where `AGENTS.md` lists it |
| `xtask/tests/applet_guides.rs` | every `AppId` is a directory with `mod.rs` and `README.md` (journal/D-063) |
| `xtask/tests/ci_steps.rs`, `rustflags.rs`, `versions.rs` | one list of CI steps; `RUSTFLAGS` refused; the VCV plugin's version |
| `xtask/tests/stack_depth.rs`, `dtcm_map.rs`, `float_formatting.rs`, `debug_formatting.rs`, `panic_check.rs`, `applet_size.rs`; `xtask::size_check`'s unit tests | Level 7's checks, on fixtures |

**Proves:** the flashing tool refuses the images it is meant to catch, all
problems in one pass, and the repository's rules hold. **Does not prove:**
that a validated image boots.

### Level 7 — Firmware build and footprint

```sh
cargo xtask build      # cross-compile for thumbv7em-none-eabihf
cargo xtask size       # runtime sections + layout checklist; fails on a broken invariant
cargo xtask hex        # dist/oc-firmware.hex, through the whole pre-flash gate
cargo xtask hex -F ssd1309   # build, size, hex and flash forward --features/-F
```

The only supported way to build `oc-firmware`. `cargo xtask size` fails on:
a required section missing (`.boot`, `.stack`, `.vector_table`, `.text`);
`.boot` off `0x6000_0000`; `.stack` outside the DTCM or not strictly below
`.vector_table` (the overflow guard, `crates/oc-firmware/MEMORY.md`);
`.text` outside the ITCM banks (a warning under 16 KiB free) or a DTCM
section outside the DTCM banks, from the image's `FlexRAM` split;
`bss-order`, `stack-depth`, `float-formatting`, `debug-formatting`,
`panic-formatting`, `host-paths` (journal/D-018, D-038). It maps the DTCM
too (`dtcm-banks`).
**Proves:** the firmware links and is placed as `MEMORY.md` requires.
**Does not prove:** that it boots or works.

### Level 8 — Dry-run flash

`cargo xtask flash --dry-run` runs the whole gate (`oc_image::flash::elf_and_hex`)
on the built ELF and the HEX written from it, found to hold the same flash
contents (a refused HEX is removed from `dist/`), and prints the loadable
size, entry, initial SP, reset handler and the SHA-256s, without invoking
`teensy_loader_cli`. The gate only finds the reset vector and the stack
pointer plausible and does not check the entry point, so read the facts
before a real flash: entry and reset handler in FlexSPI flash
(`0x6000_0000..0x6800_0000`) or ITCM, the initial SP in DTCM
(`0x2000_0000..0x2008_0000`), no warning (`MEMORY.md`); if not, stop. `cargo xtask flash` then asks before uploading (`--yes`
skips it); no image can brick the module (README, *Flashing*).
**Proves:** the real image passes every safety check, and which digest
would be written. **Does not prove:** that the module works.

### Checks the probe runs on a module

With a module running and plugged in:

```sh
cargo probe slot check --rounds 20   # slot 8 unless --slot; refused if the slot holds a patch
```

Each round saves the patch playing into the slot, lists the slots, loads it
and compares it with what was saved, renames, deletes and lists again; it
stops at the first step that reads back something else, and otherwise
prints `every step read back what it wrote`, the module playing what it
played (journal/D-060, D-067); the patch the module loads at power-up is
forgotten, as a delete on the page does. `cargo probe settings-save` and `cargo probe
slot save|load|rename|delete` fail when the module reports the store
failed; `cargo probe triggers` prints `INEXACT` when the host lost samples.
**Proves:** flash writes and the caches round-trip, from the host.
**Does not prove:** the same through the panel (9.3o, step 8).

## Part 2 — Needs a person

### Level 5 and 5b, by hand

**Terminal simulator** (`cargo run -p oc-sim`; keys on screen and in
`docs/simulator.md`): for exploring, not checking. Whether it reads well in
a terminal is a person's judgement; turn any finding into a Level 4
scenario.

**Benchmarks** (Level 3): whether a change in relative cost in
`cargo bench -p oc-core` is a regression is a person's reading.

**Browser simulator**: `cargo xtask web`,
`python3 -m http.server -d dist/web 8000`, then
`http://localhost:8000/sim/`.

1. *Power on*: the splash, then the empty slot `-`; no error in the console.
   `m` opens the menu; launch `TONE` (left encoder to `SOUND`, right *push*)
   and **listen**: A4 on the left (sine) and the right (triangle); the four
   scopes show the four shapes.
2. Grabbing an encoder's cap without moving presses nothing. A clock on TR1
   lights its LED every beat; an LFO on CV1 moves its reading; CV1's slider
   at either end reads its hint's range (−3.33 V, +6.67 V).
3. *long* on `DOWN` opens `GLOBAL`; a patch saved, the page reloaded, *Power
   on*: the patch is listed. *Record*, then *Forget them*: `session.scn`
   downloads, and the button reads *Record* again.
4. `↑` held while switching to another window and back: `UP` is released.
   *Load patches…* with a file over 64 KiB: the banner says it is not a
   patches image, the module runs on. Over plain http to the machine's
   network address: the banner asks for https or localhost, *Power on*
   disabled.
5. An iPhone, through the tunnel of `docs/agents/tools.md`, silent mode on,
   no headphones: `TONE` on the speaker, in Safari and Chrome.
6. The guide panel: the list before *Power on*; then *Guide: DIAGNOSTIC*,
   the list while the menu is open, the applet launched after, the browser's
   back button not stepping through them. A link to another guide (`NOTES`
   to `MELODY`) opens it in the panel, `m` still opening the menu. Browsing
   the panel leaves `history.length` unchanged; its *Back* walks back to the
   list, where it is disabled; *open in a new tab* follows the page shown.
7. The demos, **listened to**. `sim/?demo=ambient`, *Power on: Ambient*,
   inputs at `hand`: no beat, a low pad on both sides and a high one in the
   middle, each swelling over seconds and fading before it changes note,
   never together for long, over a breath of noise that never stops; reload:
   the patches kept before are still listed. `?demo=electro`: a kick on
   every eighth, louder where `CATALYST`'s fourth rhythm accents it, no hat;
   `ACIDITY`'s line on the sixteenths, ducking under the first rhythm.
   `?demo=groove`: kick, backbeat snare and hats, the same every bar,
   accented hits louder, some hats open.
8. The patch map. `?demo=electro`, *Power on*, *Draw the patch*: the four
   applets, the clock at 120 BPM, the cells `G1` to `G5`, and the jacks `A`,
   `B`, `C`; `G2`'s five red assignments to `MORTAR`, `CATALYST`'s `TRG2`
   clocking `NOTES`; the sound uninterrupted. *Live*: `G3`'s `GATE` and
   `CATALYST`'s triggers flash in time, `G1` and `G2` glow on each strike,
   `CLK` on each beat, the jacks `A`, `B`, `C` with their outputs; *Live*
   off: the drawing at rest. *Follow the rhythms*: rows `CLK /4`, `CLK x2`,
   `CLK x4`, `@1 ACC2`, `@1 TRG1`, `@1 TRG2`, `@1 TRG4`, `G3`, and no row
   for `G4` and `G5`'s `SYNC`; `CLK x4` and `G3` on every sixteenth, `TRG1` ten hits in a bar of 16 steps, the playhead
   sweeping, the bar before faint ahead of it. *Copy as Mermaid* pasted on
   mermaid.live draws the same. With the network off, a reload, *Power on*:
   the module plays, *Draw the patch* says Mermaid could not be loaded; the
   network back, it draws.
9. *Load patches…* with `web/sim/demos/groove.toml`: the note says *patch
   file loaded*, `WEAVE` and three `MORTAR` play, the patches kept are
   still listed on the patch page. A `.toml` naming an applet the module
   lacks: loaded, the note lists it. A text file that is no patch: the
   banner refuses it, the module plays on. A patches image still loads as
   one. A map drawn and a grid followed redraw on the patch loaded. (A
   demo's file leaves the outputs' routes as they were: *Play the demo*
   sets them, not the file.)

**Does not prove:** that the module sounds the same: it plays at 47 619 Hz
through its analog stages, the page at the sound card's rate through a
high-pass filter.

### Level 9 — Manual hardware validation

The only check, on a given module, of what no host test sees: the wiring
and channel order, the converters and their calibration, the OLED controller
(SH1106 on stock builds, SSD1306 or SSD1309 elsewhere), the flash, the
timing of the loop and the audio interrupt, the sound; and of what is still
taken from the reference firmware's source, `Calibration::FACTORY`
(`crates/oc-core/src/calibration.rs`) and the OLED controller
(`crates/oc-board/src/lib.rs`). Follow it in order; each step assumes the
previous one passed. Record the results in the step's progress file.

`cargo probe stats` (`--fresh N`: over the next N seconds) gives each
stage's mean and longest time: the loop's `tick`, `acquire`, `update`,
`render`, `present`, `page`, `sample`, `publish`, `usb`; the audio
interrupt's `audio`, `voice`, `voice_params`, `audio_period`, `frame`; then
the period and the jitter. The loop's period is 1 000 µs, the interrupt's
21 µs. A cost step reads them and records them.

#### 9.0 — Before touching anything

* HalfKay is in ROM: no firmware can brick the module, PROGRAM always
  recovers it (README, *Flashing*). The risk is electrical.
* Keep `crates/oc-board/src/lib.rs` open: its table says which pins are
  inputs. Never drive one (`CV1`–`CV4`, the triggers, the encoder and button
  lines) from a probe, jumper or generator.
* Nothing on the jacks yet.

#### 9.1 — First power-up, LED breadcrumbs, USB log, screen legibility

0. **Before plugging USB into a module the case powers**, check its build:
   the Teensy's `VUSB` and `VIN` kept apart (the pad cut, or a diode), or
   the computer's 5 V and the module's meet (README, *Before the first
   flash*; `docs/hardware.md` §4.6). Checked on the TLM Audio build; check
   any other.
1. `cargo xtask flash --dry-run`, then `cargo xtask flash`, the USB cable
   left on.
2. **The Teensy's LED** in the first second: 1 flash, `main` reached; 2,
   ADC inputs mapped; 3, triggers mapped (then SPI takes the pad). **9
   flashes (SOS), pause, repeat**: a panic; its message is not kept
   (journal/D-018), the log's last lines say how far the boot got.
3. **The USB log**, the first of the two serial ports
   (`cat /dev/cu.usbmodem*1` on macOS; the ports: `docs/developing.md`,
   "The boot log"). Never set 134 baud in a monitor: it restarts the module
   into its bootloader. The log waits for a reader, newer lines dropped once
   about 4 KiB are waiting. In order:

   ```text
   oc-firmware X.Y.Z starting (oled=SH1106|SSD1306|SSD1309)
   caches: MPU 7 regions (ctrl 0x1), icache true, dcache true   # journal/D-067
   usb cdc up
   adc ok
   triggers ok
   spi ok
   dac reset released
   oled init ok (…)   # or: oled init failed: Bus|Pin
   panel ok
   settings: Loaded            # or Empty, Failed(…); a warning if the flash is unavailable
   patch 3 loaded              # the patch loaded or saved last; or: patch: none to load
   settings and patch loaded in N us, 0 sector erases   # before the audio path starts (9.5d)
   audio at 47619 Hz, DAC by DMA, …      # the audio path's boot check (9.3e)
   boot done, entering 1 kHz loop; this log now shows events only, live data: cargo probe (stats, stream, inputs)
   ```

   Then events only (a save, a restart into the bootloader, the
   `settings-stress` lines); a panic writes nothing.
4. **The OLED**: the splash for about 1.5 s, `O&C Alambic vX.Y.Z` centred,
   the build identifier under it (`git rev-parse --short HEAD` of the build,
   `-dirty` if the tree differed), a one-pixel border tracing itself
   clockwise round the edge; then the patch loaded last, or `EMPTY SLOT`,
   `HOLD UP+DOWN: APPS`. The outputs stay at 0 V meanwhile. Pick
   `DIAGNOSTIC` in the app menu for the rest of this checklist.
5. **A blank screen** with `oled init ok` or `failed`: a controller mismatch
   or a bus fault. Try `cargo xtask flash --features ssd1306` (or `-F
   ssd1309`), and make the one that works `OLED_CONTROLLER`'s default in
   `crates/oc-board/src/lib.rs`. Still blank with `oled init ok`: the
   wiring (`OLED_CS`/`OLED_DC`/`OLED_RST`, pins 8/6/7) or the panel's power.
   No USB and no LED: the image is not running.
6. `TICKS` advances steadily, the tick well under 1 000 µs (or
   `cargo probe stats`); if not, fix the loop before going on.

#### 9.1b — Live probe

With the module running (journal/D-029). What each command prints is tested
on the host (Level 2); here, that the module answers and its panel agrees:

1. `cargo probe info`: the port and `oc-firmware X.Y.Z (build)`, as the
   splash.
2. `cargo probe stats --fresh 5`: a row per stage and the jitter
   histogram; one `page` per frame drawn.
3. `cargo probe screen` reads as the panel, rotation included (`--png
   file.png` for an image).
4. `cargo probe stream --count 5`: five samples, 100 ms apart.
5. `cargo probe out A 1000`: a multimeter on A reads 1 V until Enter;
   closing or killing the tool releases it.
6. `cargo probe select ratchet`, `cargo probe set ratchet prob 50`: the
   panel shows `PROB 50%` at once.
7. `cargo xtask flash` with the module running restarts it into its
   bootloader (134 baud) and uploads with no PROGRAM press, whatever the
   protocol of the firmware running; `cargo probe reboot` against another
   protocol says so, then restarts it. Another Teensyduino board plugged in
   beside it keeps running. A second module, or another Rust Teensy 4
   firmware logging over USB (`imxrt-log`, identifiers `5824:27dd`), beside
   it: `cargo xtask flash` restarts neither and asks for `--port`; with
   `--port`, only the module restarts. In the browser (9.1c), against
   another protocol, *Connect* says "the module speaks protocol N" and
   *Install* restarts it and installs.

#### 9.1c — Browser probe and flasher (journal/D-031)

`cargo xtask web`, `dist/web/` served on `localhost`, in Chrome.

1. *Connect*, the probe port: the firmware and build. Capture the screen (as
   the panel), read the profile, start a stream, hold output A at 1000 mV (a
   multimeter) and release it.
2. Load `target/thumbv7em-none-eabihf/release/oc-firmware` from another
   commit than the running one: its fingerprint is the dry run's ELF
   SHA-256. Install: the module restarts into its bootloader by itself, the
   page lists HalfKay, the bar fills, the module boots with the new build
   identifier. Again from `dist/oc-firmware.hex`: *Intel HEX*, the dry run's
   `hex sha256`, the module boots.
3. *Apps* (journal/D-043): *List* fills the chooser, the running app picked,
   its settings as its screen shows them. `RATCHET`, *Run on the module*:
   the module switches. `50` in `PROB`: `set: 50%`, and on the module's
   screen. `5000` in `FIRST`: `2000`, *narrowed by another setting*; under
   `MODE SPAN`, kept, the row reading `SPAN`. `steep` in `SHAPE`: nothing
   sent, the row says what a value looks like. `GATE` on then off: `COUNT`
   follows (32), saying it moved with `GATE`; `4` and Enter in `COUNT` is
   sent though the field showed it. `SYNC OFF` greys `DIVISION`, `SYNC ON`
   the time row; a greyed row still takes a value. *BURST* sends a burst on
   B; *Read what it plays* reads `RATE` (`--` until two edges on `TR1`) and
   `SENT`.
4. CV inputs (journal/D-045), on `SUPERSAW`: every button `CV ▸`, `STEREO`
   none. `DETUNE`'s opened (`▾`, no column moves): `INPUT --`, `MODE SET`,
   `OP1` to `OP4` at `--`. `CV2`: `=CV2` on the button and at once on the
   module; `mult 0.5` in `OP1`: `set`, `MULT 0.50`; `mult 3` in `OP2`:
   `error`, the field back. The module's submenu shows the same fields;
   closing the panel keeps `=CV2`. The same on a setting of `RATCHET` and of
   `TONE`.

#### 9.2 — CV inputs

For each CV jack:

1. Unpatched: `.` (absent), near 0 V. `cargo probe inputs --seconds 20`:
   extremes, mean, peak to peak and codes of the four inputs from every tick
   (the factory 0 V code is 2730). Record the worst offset and noise: they
   size the presence threshold (journal/D-024). An unpatched `P` is over its
   50 mV: record it, it decides whether the threshold or the calibration
   moves.
2. A known static voltage from a calibrated source, **within the input
   range** (about −3.3 V to +6.7 V with the factory calibration; ±1 V when
   unsure): the reading follows, `P` at once; unplugged, `.` within about
   half a second.
3. A steady level for a second: `~` (active) off.
4. Swept slowly or wiggled: `~` on while it moves.
5. Note the reading against the voltage, for 9.4.
6. **Channel order**: `CV1` to `CV4` on screen are the jacks in the panel's
   order (the pins are not, internally; no host test sees a swap).

#### 9.3 — Trigger inputs

For each of the four trigger jacks. `cargo probe triggers --seconds N`
counts every input's rising edges from a
sample of every tick, with the intervals and each pulse's width on the
module's clock, and prints `INEXACT` when the host lost samples (run it
again). Reset the counters before each step (left encoder held a second).

1. Unpatched: the gate low, the counter still.
2. Clean pulses from an electronic Eurorack-level source, never a
   low-impedance source outside Eurorack levels (no debounce,
   journal/D-019: a mechanical button counts its bounces): one count each,
   1 ms triggers included.
3. The left encoder held a second resets all four counters.
4. **Exact count**: 16 or 32 triggers of 1 ms at 120 BPM sixteenths or
   faster: the count sent. Again at 5 and 10 ms.
5. **Slow edges**: an LFO (±5 V, 0.2 to 1 Hz) for ten cycles: ten. More
   means chatter on the slow edge.
6. **Idle noise**: a cable undriven, or at 0 V, a minute beside busy
   modules: zero.
7. **Short pulses** (edges captured by the GPIO, journal/D-019): 120 BPM
   ×16 (31.25 ms), `--seconds 30`: 960 edges (±1) at every width the source
   has, the longest interval about one period (two: a pulse lost); at the
   widest, none counted twice.
8. **A CV that comes with its clock** (issue #42, journal/D-055): `MELODY`
   clocked from TR1, `TRANSPOSE` on CV1 (`SET`), both from one sequencer
   whose pitch alternates a few semitones every step. At the default
   `TRIG DELAY` `1.0ms`, no step plays the previous step's transposition
   over a minute; at `0.0ms`, some may. Without a sequencer: a VCO in LFO
   range, square on TR1, saw on CV1 jumping on a square's edge;
   `cargo probe stream --every 1 --count 60000`, and for each such edge,
   whether CV1 one tick later is past the jump.
9. **The trigger delay** (journal/D-053): `TRIG DELAY` `20.0ms`, point 8's
   patch: on a scope, `MELODY`'s `GATE` 20 ms after `TR1`, once per clock,
   at 120 BPM sixteenths too; `SAVE` keeps it across a power cycle. (The
   logic: `crates/oc-core/tests/trigger_delay.rs`.)
10. **The CV inputs converted by the hardware** (journal/D-055): the boot
    log's `adc chain: Hardware, N us a chain, every M us (k of n chains
    seen), codes at most A us old`, no warning after it (`Software` or
    `Failed`: PIT, XBAR or ADC_ETC do not run the chain). `cargo probe
    stats`: `sample` a few microseconds, `adc_age` within `codes at most`.
    `cargo probe inputs` and `sweep` read as before; an earlier calibration
    still holds.

A failure in 4 to 6 calls for a re-trigger hold-off of about 2 ms after each
rising edge, recorded in journal/D-019 before the code changes.

#### 9.3b — Outputs into inputs (loopback)

Output A into CV1 with a short cable, `cargo probe sweep --out A --in 1`
(−3 V to +6 V in 1 V steps): each row is a level held on A, CV1's mean over
200 ms after 50 ms to settle (`--average-ms`, `--settle-ms`), their
difference (both paths' error) and the code. Record it; repeat for B, C, D
into CV2 to CV4 (`--out B --in 2`…), which checks the outputs' order too.
Nothing stays held after the command.

#### 9.3c — Ratchet (trigger bursts)

`RATCHET` (journal/D-032), A into `TR2`, B into `TR3`, a clock into `TR1`,
`cargo probe triggers --seconds 10`. Its settings, timeline and input page
are tested on the host (`crates/oc-core/tests/ratchet.rs`,
`input_page.rs`, `modulation.rs`, scenarios `ratchet*.scn`); here, the
jacks:

1. Defaults, a trigger a second: `TR2` one edge per trigger, `TR3` five,
   100 ms apart to a tick. `SHAPE -1.0`: gaps of about 100, 80, 63, 50 ms;
   `+1.0`: 100, 126, 159, 200. `PASSTHRU OFF`: four on `TR3`.
2. `MODE SPAN`, `SYNC ON`: both modes compared by ear. A steady clock,
   `SYNC ON`, `FIRST` at `/4`: the repeats a quarter of the clock's period
   apart from the second trigger on.
3. The input page on the module's screen (a right click on `FIRST`, `CV2`
   in `ADD`), an LFO on `CV2`: do its traces and levels read at a glance,
   does a steady level's line tremble or jump? The inputs clip at about
   −3.3 V and +6.7 V.
4. If `TR2` and `TR3` count nothing, the 5 V triggers do not cross the
   inputs' threshold: record it.

#### 9.3d — Fast DAC and shared bus (journal/D-033, lot 7a)

DAC (on the controller's own chip select, PCS0) and OLED at 22 MHz;
`cargo xtask flash --features oled-spi-8mhz` puts the OLED at 8 MHz. With
each:

1. Every applet draws cleanly, after a minute of turning the encoders too.
2. 9.3b on the four outputs, and `cargo probe out` at −3, 0 and +5 V on a
   multimeter: a shift or a jump means the DAC took the OLED's bytes.
3. `SCOPE`, an LFO on `CV1`, `cargo probe stats`: record `audio`.

All three pass: keep the default; otherwise record which failed and keep
`oled-spi-8mhz`.

#### 9.3e — Audio path (journal/D-033, lots 7c and 7e)

The DAC is written by DMA at 47 619 Hz; an interrupt computes the samples
and sends the screen.

0. The boot log's `audio at 47619 Hz, DAC by DMA` line, a 50 ms check:
   about 47 600 interrupts and bursts a second, the interrupt's mean and
   longest duration, the periods, the NVIC line, the DMA's error status (no
   burst: the DMA is not triggered; no interrupt: its line or handler). At
   tick 3 000 a second line counts interrupts, bursts, chunks, releases and
   frames; chunks without releases: LPSPI4's frame-complete interrupt does
   not run.
1. The splash and every applet draw cleanly, `TONE` included.
2. `cargo probe stats` on `DIAGNOSTIC`, then `TONE`: `audio_period` mean
   21.0 µs, max under twice that; `audio`'s mean and max recorded; `frame`
   well under 20 ms; `period` 1 000 µs on average, `tick` + `sample` +
   `usb` well under it.
3. The levels: 9.3d step 2.
4. `SETUP` → `SAVE` saves; `TONE` plays on, cut a few milliseconds at most.
5. `TONE` by ear, then a tuner on A: C1 to C8 each at its pitch; inputs
   unplugged, a clean sine; `NOTE` given `CV1` (`ADD`): a volt, an octave.

With `oled-spi-8mhz`, repeat 1 and 2.

#### 9.3f — Supersaw (journal/D-037, lot 8c)

`SUPERSAW`, A (and B) into a mixer or headphone amplifier:

1. `cargo probe stats` after a restart, at A2 and at C8 with `DETUNE`
   100 %: `audio` well under 21 µs.
2. By ear, C1 to C8 at `DETUNE` 0, 50, 100 %: no click, no tone that does
   not follow the note (aliasing).
3. `STEREO ON`: A and B differ, the field widens. `SHAPE` 0 to 100 %: saw
   to hollow square, about as loud, no click; at 100 %, `WIDTH` 50 down to
   5 %: a thin, nasal pulse, about as loud.
4. Inputs unplugged, `DETUNE` 100 %: the pitch still. `NOTE` given `CV1`
   (`ADD`): a volt, an octave; a tenth, 120 cents. An envelope on `CV4`
   given to `LEVEL` (`MULT`): A follows it.

Beforehand, `cargo run -p oc-core --example aliasing --release -- <dir>`
gives the folding, the clipping, the difference from an ideal supersaw, and
WAVs (journal/D-037).

#### 9.3g — Supersaw's cost on the module (journal/D-039)

1. `scripts/profile-supersaw.sh` (or `cargo probe stats`) after a restart:
   **A**, A2, `DETUNE` 0 %, `NOTE` without input; **B**, C8, `DETUNE`
   100 % (the worst case); **C**, as B with a fast LFO or noise on `NOTE`
   (`ADD`). Read `voice`, `voice_params` (C) and `publish`
   (journal/D-040), not `audio` (it waits on the DAC's burst); compare on
   the same page, `render` depending on it.
2. By ear, C1 to C8, `SHAPE` and `WIDTH` across their course: no zipper
   noise under a moving CV, no pitch drift low down.

#### 9.3h — Output noise floor against the millivolt (journal/D-041)

Whether the outputs need a unit finer than the millivolt: the module's noise
floor against the rounding (about 0.29 mV RMS, 68 dB under a 1 V peak sine,
0 to 23.8 kHz).

1. `TONE`, A (sine), into an audio interface whose floor is at least 15 dB
   lower than what is measured (attenuated if it cannot take ±1 V), recorded
   at 48 kHz or more, a few seconds per case.
2. A5 (880 Hz) at 1 V, then 100 mV, the interface's gain unchanged.
3. The spectrum of each, all but the fundamental over 0 to 23.8 kHz,
   against the 1 V fundamental (0.707 V RMS).

A floor about 68 dB under, the same in volts at 100 mV, is the rounding: B
or C of D-041 would gain up to about 17 dB. Clearly higher, it is the analog
stage's: the millivolt is enough.

#### 9.3i — Melody (journal/D-047)

`MELODY` clocked on `TR1`; A into a tuner, B and C into a multimeter, D into
an envelope's gate. Scales, chance, window, rhythm and editor are tested on
the host (`crates/oc-core/tests/melody.rs`, `apps/melody/`'s unit tests,
scenarios `melody*.scn`); here, the voltages and what an envelope hears:

1. `SCALE CHROMATIC`, `CHANGE 0%`, `LENGTH 4`: each note in tune with the
   title's within a cent (journal/D-041); `SCALE FREE`: the tuner agrees
   with the title's note and cents.
2. `CHORD TRIAD` on C: B and C about +333 and +583 mV above A.
3. `GATE 50%`, a clock every 500 ms: D high 250 ms a step, at 5 V.
4. `TRANSPOSE` given `CV1` (`ADD`), +1 V: A an octave up from the next
   clock.
5. `LEGATO 100%`: D high across the clocks; at 0 %, the envelope
   retriggers on the 1 ms drop before each gate.

#### 9.3j — Internal routing (journal/D-048)

Tested on the host: `crates/oc-core/tests/internal_routing.rs`,
`contour.rs` (`a_contour_gated_by_its_own_eoc_starts_again_at_each_end`),
`shared_clock.rs`, scenarios `internal_routing*.scn`, `routing*.scn`,
`port_shaped.scn`; the probe's `assign` and `route`, Level 2. By eye only,
on the browser page (its JavaScript has no tests): with `MELODY` in slot 1
and `SUPERSAW` in slot 2, `SUPERSAW`'s input list offers `1:NOTE` to
`1:GATE`; the routing table draws each port's pictogram as the
module's routing page does (a sine for a sound, a staircase for a level, a
pulse for a trigger).

#### 9.3k — The right encoder's long press (journal/D-049)

Tested on the host: `crates/oc-core/tests/right_encoder.rs`; the switch
itself, 9.5.

#### 9.3l — Patch file (journal/D-050)

Tested on the host: `crates/oc-probe/tests/patch.rs` (saved, written as
TOML, read back, loaded, saved again the same) and
`crates/oc-core/tests/patch.rs` (`an_unknown_setting_is_passed_over_and_counted`);
the USB session, 9.1b.

#### 9.3m — Acidity (journal/D-051)

`ACIDITY`, A into a mixer or headphone amplifier, B into a scope; a gate
sequencer on `TR1`, or `MELODY` in the first slot playing it.

1. Cost: `scripts/profile-acidity.sh` (or `cargo probe stats`) after a
   restart, `RESO` 90 %, `DRIVE` 50 %, notes every 125 ms: `voice` with
   one, then four (each on its own jack), a slide under way on top; under
   2.5 µs a voice, the interrupt well under half its period with four.
   `publish` too, a CV moving a setting.
2. By ear: silent without a gate; a note decays as `DECAY` says, faster
   accented; `ACCENT` 100 % with accents close together: the sweep climbs.
   `RESO` 0 to 100 %: the bass thins, the peak sharpens, at the top the
   filter sings by itself, never past a few volts, never stuck once `RESO`
   comes down.
3. `MELODY` at `LEGATO` 50 %: tied steps glide over `SLIDE`'s time, the
   others jump; `SLIDE` high on `TR3`: every note glides.
4. `ENV` on B: up to 4 V at each note's top, 5 V under a full accent.
   `SUPERSAW` in another slot, `LEVEL` on `ACIDITY`'s `ENV`: it swells and
   falls with each note. `SHAPE` 100 %, `WIDTH` swept by an LFO: PWM
   without clicks.

#### 9.3n — Rhythm and Notes (journal/D-058)

Tested on the host: `crates/oc-core/tests/notes_weave.rs`,
`weave_frames.rs`, `apps/weave/` and `apps/notes/`'s unit tests, scenarios
`weave*.scn`, `notes*.scn`. On the module, `WEAVE` in slot 1 clocked on
`TR1`, `NOTES` in slot 2 on `1:TRG1`/`1:GAT1`:

1. `NOTES`'s `NOTE` into an external sample and hold clocked by its `GATE`:
   no wrong note at the attack, up to a 200 Hz clock; the same into a
   quantiser or a digital voice that samples on the gate.
2. On a scope: under a 50 % clock, `TRG1` as wide as the clock's pulses,
   falling before the next step, `VARIATION 100%`'s short steps included;
   under a 1 ms trigger clock, 1 ms wide.
3. The heaviest load (journal/D-073, R13): four `WEAVE` on one clock,
   aligned by loading their patch, each `LENGTH 32`, `GROUP 32`,
   `GRID 1/64T`, `FLOW 60%`, `MODIFY CONTRAST`, `CHANGE 100%`;
   `cargo probe stats --fresh 90`: `render` at most about 150 µs, no tick
   past 1 000 µs. Again under `cargo probe screensaver`: no tick past
   1 000 µs, `present` 1 800 in 90 s. Again with an LFO on one `FLOW`: the
   slowest tick read and compared (a reserve, `docs/plan/roadmap.md`).

#### 9.3o — Patches on the module (journal/D-060)

The pages and their gestures are tested on the host
(`crates/oc-core/tests/patch.rs`, `system.rs`, `encoder_switches.rs`,
`page_close.rs`, scenarios `global_page.scn`, `patch_page.scn`,
`patch_rename.scn`); here, the flash:

1. *(Host: the global page and the patch page.)*
2. A patch set by hand (two applets routed into each other, a CV
   assignment, steps edited); hold `down`, `PATCH SAVE/LOAD` with a right
   click, `SAVE` on slot 1: `PATCH SAVED`, the outputs
   resting a few milliseconds, the log `patch saved`.
3. Everything changed, then `LOAD`: the screens, routing pages, steps and
   sound as before.
4. *(Host: `SURE?` before a save over a patch, `DELETE`.)*
5. *(Host: the name editor.)*
6. Power-cycle: `patch 1 loaded`, the patch last loaded or saved playing;
   with every slot deleted, every slot empty.
7. `PATCH RESET`, then a power cycle: the last patch loads again.
8. **Under the data cache** (journal/D-067), through the panel: save, then
   at once load and list; rename, delete, save again in the same session:
   every line reads what was last written (a stale cache line shows the old
   name or patch). Then power-cycle and load. The same with the settings
   (`SAVE`, 9.5b).
9. Saves over a full bank (eight patches, many saves), listened to: the
   outputs rest at each, `audio` in `cargo probe stats` as before.
10. From the host: [`cargo probe slot check`](#checks-the-probe-runs-on-a-module);
    `cargo probe settings-save`, then a power cycle keeps the settings.

#### 9.3p — Entropic (journal/D-061)

`ENTROPIC`, A into a mixer or headphone amplifier and a scope. Settings,
picture and lanes are tested on the host
(`crates/oc-core/src/apps/entropic/tests.rs`, `oc-dsp`'s
`entropic/tests.rs`, scenarios `entropic*.scn`).

1. Cost: `cargo probe stats` after a restart, the default patch, then a CV
   moving on `CV2`: `voice` with one, then four (each on its own jack),
   `METAL` through a resonant `BP`, crushed; `publish` under the CV;
   `update`. Under 1 µs an instance, the interrupt well under half its
   period with four; `OUT` routed `OFF` lowers `voice`.
2. By ear, each algorithm, `SHAPE` 0 to 100 %: `CLUSTER` and `SAWS` a tone
   to a beating cloud, `PRIMES` thickening, `RING` and `XMOD` metallic,
   `FM` brightening, `S&H` steps to glides, `WALK` wider, `LFSR` buzz to
   hiss, `DUST` clicks to pings, `GRIT` thickening with `DENSITY`; `BAND`
   in tune under a V/oct sequence on `FREQ` (`ADD`), `METAL` at `SUSTAIN`
   100 % never blowing up, `CHAOS` two levels to noise, `VELVET` smooth,
   `BYTE` near 8 kHz its eight formulas; `DIST` `GAUSS` softer, `BINARY`
   buzzing. No click as a setting moves.
3. `LP`, `BP`, `HP` swept by `CV1` on `CUTOFF` (`ADD`, a volt an octave),
   `RESO` 0 to 100 %: the peak to a whistle, never blowing up or sticking; a
   noise's level about even.
4. `COLOR`, `FILTER OFF`: `SLOPE` `BROWN` to `VIOLET`, darkest to brightest
   at similar loudness, no click under an LFO; `RATE` down from `OFF`:
   grainier, then pitched steps.
5. A clock on `TR1`, `DECAY` 64 ms: a hat or a snare, no click at the
   strike.

#### 9.3q — Recorder (journal/D-062)

Tested on the host: `crates/oc-core/tests/recorder.rs`, scenario
`recorder.scn`. On the module: a 30-second take at 1 kHz, then
`cargo probe stats`: no tick longer than without it, the overview rebuilt
after `STOP` included.

#### 9.3r — Contour (journal/D-066)

Models, modes, outputs, chaining and the VCA are tested on the host
(`crates/oc-core/tests/contour.rs`, `contour_preview.rs`, `apps/contour/`'s
unit tests, scenarios `contour*.scn`). A gate on `TR1`:

1. `SUPERSAW` or `TONE` in slot 2, its `LEVEL` on `1:ENV` (`SET`): across
   short (under 5 ms) and long `ATTACK`/`DECAY`, record any audible
   stepping at 1 kHz.
2. `VACTROL` under `GATE`, a long gate: judge the held excitation and the
   two-time-constant decay (`DECAY` + `RING`) musically; record whether
   purely percussive triggering would feel better (D-066 § 5).
3. Cost (D-038 R16): `cargo probe stats --fresh 6`, one `CONTOUR`, then
   four active: `update` + `render` well under 1 ms, `audio` at 21 µs, no
   click, no DMA error.

#### 9.3s — Catalyst (journal/D-068)

Tested on the host: `crates/oc-core/tests/catalyst.rs`,
`catalyst_patterns.rs`, `apps/catalyst/`'s unit tests, scenario
`catalyst.scn`. On the module, a clock on `TR1`, A to D into drum voices:
`cargo probe stats --fresh 6` with one `CATALYST` and three other
instances, `update` + `render` well under 1 ms, `audio` unchanged; the
groove heard in time with the clock.

#### 9.3t — Screensaver (journal/D-070)

A patch of several applets playing (outputs on a scope, clocks on the
trigger inputs), the screensaver over it.

1. Started from the global page: the still's gourd, liquid and fire moving
   smoothly at 20 frames a second, no tearing, no band out of step; the
   outputs on the scope unchanged.
2. *(Host: anything on the panel stops it and does nothing else,
   `crates/oc-core/tests/screensaver.rs`.)*
3. Cost: `cargo probe stats` over 30 s with it, and the same patch under the
   applet's screen: `tick`'s max under 1 000 µs, `period`'s max near it. Four
   `SUPERSAW` (`INSTANCES=4 scripts/profile-supersaw.sh`, noise into CV1
   and CV2) or the heaviest patch at hand, `cargo probe screensaver`,
   `cargo probe stats --fresh 60`: `tick`'s max under half the period,
   `period`'s max as without it, no audible glitch.
4. `SETUP`'s rotation on, then the screensaver: upside down, whole, never
   garbled; the same with a column shift.
5. *(Host: `cargo probe screensaver` refused over `SETUP`,
   `the_host_starts_it_unless_the_settings_are_open`.)*
6. **Started by itself** (journal/D-070; what counts as a touch, the pages it
   waits behind and the notice are tested on the host,
   `crates/oc-core/tests/screensaver.rs`): `SETUP`'s `SCR SAVER` reads `OFF`
   on a module updated from v0.8.0 or an earlier build; set to `1 MIN` and
   saved, the panel left alone on an applet's screen, clocks and CVs
   patched: it starts a minute later by the watch, not before, the outputs
   on the scope unchanged as it starts. Power-cycled: still `1 MIN`, a
   minute from the end of the splash. Back to `OFF` and saved: ten minutes
   untouched, it never starts.

#### 9.3u — Mortar (journal/D-072)

`MORTAR`, A into a mixer or headphone amplifier, triggers on `TR1`, accents
on `TR2`. The models' signals and the picture are tested on the host
(`oc-dsp`'s `mortar/tests.rs`, `crates/oc-core/src/apps/mortar/tests.rs`,
scenario `mortar.scn`); here, by ear and by the probe:

1. Defaults (`808`, G1, `DECAY` 0.8 s): a round kick per trigger, no click
   on a retrigger, silence between hits.
2. `909`, `SWEEP` 30 ST, `BEND` 10 ms: a hard attack, a noise click. `TONE`
   0 to 100 %: `FM` round to metallic, `808` (`CLICK` 50 %) a thump to a
   tick, `LAYER` the punch climbing from one octave to four above the sub.
   At `TONE` 100 %: `ACOUSTIC` a skin's ring dying into the body, `HARD`
   buzzing and folded, `SIMMONS` (`CLICK` 50 %) a falling "pew". `BASS`, `DECAY` 2 s, `NOTE` moved by a
   sequencer's CV (`ADD`): each hit glides from the last pitch. `RESONANT`,
   `DECAY` 2 s, 16 Hz triggers: the hits swell, never past `LEVEL`.
3. `DECAY` and `SWEEP` turned: the picture redraws within a few dozen
   milliseconds.
4. `ACCENT` 100 %, an accent every other hit: the plain ones half as loud.
5. Cost: `cargo probe stats --fresh 6`, one `MORTAR` then four, on
   `SIMMONS` then `HARD`: `voice` under 2 µs each. The four with an LFO on
   `TONE`: `update` + `render` under 1 ms, every picture completing; under
   `cargo probe screensaver`, `tick`'s max under 1 ms, no audible glitch.
6. A patch with `MORTAR` loaded again after a few hits: no kick at the load.
   `LEVEL` under a fast LFO (`MULT`) during a long hit: no 1 kHz buzz.

#### 9.3v — Shared sources (journal/D-074)

The clock, the cells, their pages, patches and the probe's `clock` and
`cells` are tested on the host (`crates/oc-core/tests/shared_clock.rs`,
`shared_cells.rs`, `shared_patches.rs`, `encoder_switches.rs`, `patch.rs`;
Level 2; scenarios `shared*.scn`, `clock_cells_page.scn`,
`routing_clock.scn`, `internal_clock.scn`). With real signals:

1. **An external clock**: `RATCHET`'s `CLOCK` on `CLKx4`, `BRST` on A into
   a scope; a 2 Hz square on `TR1`, the clock's `SOURCE` on `TR1`, `PPB` 1:
   four bursts a period, the first on the edge. Unplugged, A stops within
   four periods; plugged back, it starts on an edge; the rate moved slowly
   between 1 and 4 Hz for a minute, still four a period.
2. **No pulse lost**: 24 pulses a beat at 120 BPM (48 Hz) on `TR1`, `PPB`
   24, `MELODY` of 16 steps on `CLKx4` beside the source's own sixteenths on
   a scope: in phase after ten minutes.
3. **A CV held**: `ACIDITY`'s `GATE` on `TR2`, a sequencer's CV on CV1 and
   its clock on TR2; `NOTE` on `G4`, an `S&H` of `CV1` by `TR2`,
   `TRIG DELAY` 1 ms: the same notes as with `NOTE` on `CV1`, none from the
   step before over 200 steps. Then `G5` an `ENV` on `TR2`, `G6` a `FREE`
   `LFO` at 8 Hz, `G7` a `VCA` of `G6` by `G5`, `CUTOFF` on `G7` (`ADD`):
   the wobble comes and goes with each step.
4. **The web page**'s *Clock and cells*: the module's values; one changed
   there heard at once, its `KIND` changing the settings beside it.
5. **Cost**: `MELODY`, `WEAVE`, `ACIDITY`, `CONTOUR` playing on the jacks (a
   clock on TR1, eight settings on the CV inputs), `cargo probe stats`; then
   on the shared sources (`CLKx4`, those settings on `G1` to `G8`, all
   twelve cells busy, an `LFO` on `CLK`, an `ENV`, an `S&H`, a `VCA`),
   again. The longest tick under 1 ms, none late, no dropout; record the
   difference.
6. **The last cells on the real screen**: on `CLOCK & CELLS`, one detent
   back from `CLK` lands on `G12`, one forward from `G12` on `CLK`. `G12`
   set to `VOLT`, `DETUNE`'s `SRC` on it: its submenu reads `G12:VOLT`, the
   arrow clear of `SRC`; the routing page's row reads `G12:VOLT`, whole.

#### 9.3w — Version and older formats (journal/D-076)

The notice, the page `VERSION`, the migrations and their refusals are tested
on the host (`crates/oc-core/tests/version.rs`, `patch.rs`, `settings.rs`'s
unit tests, scenario `version_page.scn`); here, with what v0.8.0 really left
in the flash:

Steps 1 to 6 and 8 flash this firmware built with `formats-0.8`
(`cargo xtask flash --features formats-0.8`), which v0.9.0 leaves off by
default (journal/D-077); step 7, the default one.

1. Settings saved by v0.8.0 (format 5), this firmware flashed: after the
   splash, the notice `OLDER FORMAT`, `SETTINGS` `5` and `7` in inverse
   video, the applet playing behind it.
2. *(Host: the notice's left click.)*
3. The right click: `VERSION`, its version and `USB PROTOCOL` as
   `cargo probe info` reports, `COMMIT` as the splash shows it.
4. The right click again: `SETTINGS SAVED`; at the next start,
   `settings: Loaded`, the calibration kept, no notice unless a patch is
   older.
5. *(Host: `VERSION` from the global page.)*
6. A patch of format 1 or 2 in slot 1 (from v0.8.0), this firmware flashed:
   listed by name, `MIGRATE` first; `MIGRATE`, `SURE?`, `PATCH SAVED`, the
   patch playing unchanged; `LOAD` plays it as v0.8.0 did, but for the names
   README ("Patches") lists. A file v0.8.0's `cargo probe save` made loads
   with this `cargo probe load`, renamed as README says.
7. **Formats too old** (journal/D-077): v0.8.0's settings and a format-1
   patch as in step 1, then the default image (`cargo xtask flash`): the
   notice, then `VERSION` with `TOO OLD: SAVE IN SETUP`; the right click does
   nothing, the module runs on the defaults, the slot reads `????`. The
   firmware with `formats-0.8` flashed again, without saving: the settings and
   the patch come back; once both migrated (steps 4 and 6), the default
   image loads them.
8. **Format 6** (journal/D-077), on a module last saved by a build of
   `master` before format 7, its calibration done: this firmware flashed,
   the notice shows `SETTINGS` `6` / `7`; the calibration and the other
   settings kept (`ENC CHORD` as set), `SCR SAVER` at `OFF`; steps 3 and 4
   migrate it.

#### 9.4 — Calibration

How far the module is from the factory calibration, then the wizard
(README, *Calibration wizard*; journal/D-026, D-027). The red lead on the
tip, COM on the sleeve, so the sign reads directly.

1. `DIAGNOSTIC` in **ZERO** (left taps until the mode row reads it): the
   four outputs near 0 V; record each offset.
2. **OFFS**: a few offsets set with the right encoder (−3, 0, +3, +6 V),
   each measured: the gain, not just the offset.
3. The inputs likewise, from 9.2 step 5.
4. Record each channel's offset and gain error, then the wizard
   (`CALIBRATE` on the global page, or the left encoder held at power-up):
   each output at −3 V and +5 V, inputs unplugged for the zero, an output
   into `CV1` for the gain. Repeat 1 to 3: within a few millivolts.
   Power-cycle: still in force (`settings: Loaded`). Never edit
   `Calibration::FACTORY` for one module.

#### 9.5 — Encoders and buttons

`DIAGNOSTIC`, the controls by hand (their logic: `crates/oc-core/tests/diagnostic.rs`):

1. The left encoder moves `>` across the four channels, wrapping.
2. The right encoder: 100 mV a detent, saturating at the output limits.
3. A right click: the offset back to exactly 0 V, at the release.
4. A left tap cycles `OFFS → RAMP → ZERO`; held a second, it resets the
   trigger counters. `up`/`down` are counted, the mode unchanged.
5. **RAMP** on a scope: four saws about a quarter-period apart.
6. *(Host: each switch's role on every page, journal/D-075,
   `crates/oc-core/tests/encoder_switches.rs`, `page_close.rs`.)*
7. *(Host: the encoders' chord, either switch first,
   `crates/oc-core/tests/encoder_chord.rs`.)*

#### 9.5b — System settings

The global page, `SETUP` and their effect are tested on the host
(`crates/oc-core/tests/system.rs`, `encoder_switches.rs`, scenarios
`global_page.scn`, `setup_menu.scn`); here, the panel, the flash and the
power-up:

1. `SETUP` → `SAVE`: the outputs cut a few milliseconds at most, the app
   playing behind.
2. `CONTRAST`: the panel brightens and dims at once. `SCR ROTATE`: upside
   down; `SCR SHIFT`: a column sideways a detent.
3. `ENC LEFT` reversed and saved: `DIAGNOSTIC`'s left encoder the other
   way, `SETTINGS SAVED`, the log `settings saved`. Power-cycle: still
   reversed, `settings: Loaded`.
4. Power-cycle holding the left encoder switch until the splash ends: the
   wizard. Holding `up` + `down`: `SAFE MODE`, upright, the encoders as
   wired, the app menu shut.
5. A module never set up starts with `TRIG DELAY` at `1.0ms` (journal/D-055;
   the firmware's default, which no host test reaches). Older settings:
   9.3w.
6. **Encoder acceleration** (journal/D-059), by feel: in `TONE`, a quick
   spin crosses `NOTE` in a turn or two, a slow turn moves a semitone a
   detent, slowing mid-spin gives single steps at once; `LEVEL` and lists
   of names one value a detent however fast; `ENC ACCEL` `4` faster than
   `1`, `OFF` never accelerating (logic: `tests/acceleration.rs`).
7. Sector rotation and power cuts during a save: 9.5c.

#### 9.5c — Settings flash under stress (test firmware)

The store rotates over four 4 KiB sectors, and a power cut matters only
within a write or an erase: a test firmware reaches both.

1. Calibrate and save first (9.4).
2. `cargo xtask flash --features settings-stress`: at power-up it saves 300
   times, the contrast alternating a step off, reads each back, shows
   `STRESS OK 120/300 9 ERASES`, restores the settings last, and rests the
   outputs for each batch of ten.
3. The result for 3 s, then `SETTINGS SAVED` (or `SAVE FAILED!`); the log
   ends `STRESS OK 300/300 n ERASES`. Pass: `OK`, `300/300`, `n` above a
   dozen.
4. Power cut at any moment of a run, then up again: the run finishes and
   passes, its first load having found the settings. Repeat at other
   moments.
5. **Reflash the normal firmware** (`cargo xtask flash`): the stress build
   rewrites the sectors at every power-up. Step 1's calibration is in force
   (`settings: Loaded`; the contrast may be a step off).

#### 9.5d — Flash work beside the audio path (journal/D-033, issue #81)

The boot ROM's flash driver masks the interrupts, and a read finding a save
cut by a power loss repairs it, erasing. The start-up loads the settings and
the last patch before the audio path starts; a save rests the outputs and
pauses the DAC's DMA first, within a millisecond (`oc_drivers::wait`, tested
on the host).

1. A normal start-up: `settings and patch loaded in N us, 0 sector erases`
   **before** the `audio at` line, N a few milliseconds (record it); about
   47 619 interrupts and as many bursts a second, `DMA error false`.
2. **The start-up window**: a scope on A, single shot on the power-up: the
   level A holds until the first DAC write, and how long (the DAC's
   power-on value, zero scale, about +6 V after the inverting stage by the
   boot's own comment, is not measured yet).
3. **A boot that repairs**: `settings-stress` (9.5c), the power cut while it
   counts, up again: the same line before `audio at`, `n` at least 1
   (repeat the cut until it is), N tens of milliseconds; as many bursts as
   interrupts, `DMA error false`.
4. During that stress run: each progress line clean, no stray pixels; the
   outputs at 0 V.
5. Once the loop runs: `TONE` on A, a low square on a scope, `SAVE` on the
   settings screen: the square stops at 0 V within about 0.1 ms, stays flat
   for the save, plays on; `audio_period` at 21 µs afterwards. Reflash the
   normal firmware (9.5c, point 5) and repeat the `SAVE`.
6. The log never prints `outputs paused without the audio interrupt` (the
   timeout's bound is tested on the host only).

#### 9.6 — Sign-off

Record pass or fail per section, the calibration measured and the OLED
controller found in the step's progress file, and what belongs to this
module in `docs/hardware.md`. Only after this checklist is the module fit
for more than bench testing, and only after 9.4 is the factory calibration
more than a starting guess for it.

**Proves:** the whole chain (analog front end, GPIO, SPI peripherals, OLED,
flash, audio) works on the module, and yields its calibration. **Does not
prove:** long-term reliability, temperature drift, behaviour under Eurorack
power-supply noise; none is in scope.

### What is not tested yet

* **Parts of Level 9.** The DAC8565's simultaneous update has no step. Not
  run on the module: 9.3 point 9, and point 8 by ear (it was measured);
  9.3h (journal/D-041); 9.3r (journal/D-066); 9.5d; `ENV` read by another
  app (9.3m point 4); the screensaver rotated or shifted (9.3t step 4) or
  started by itself (9.3t step 6); a module of settings format 6 updated
  (9.3w step 8); the browser page's routing pictograms (9.3j). The other
  sections have been run on the TLM module, their results in the progress
  files.
* **9.3o step 8 through the panel** (journal/D-067): run from the probe
  (`cargo probe slot check`, 200 rounds; a patch and the settings saved,
  then read back after a power cycle), not through the patch page, which
  takes the same path in the engine and the firmware.
* **A screensaver step put off on a loaded tick** (journal/D-070): on the
  host only; no patch at hand loads a tick that much.
* **The VCV Rack 2 module in a running Rack.** The ABI is tested, and the
  plugin builds against a real Rack SDK and loads, but nobody has recorded
  patching cables to it: the panel layout, the knob-as-encoder interaction,
  the "Open app menu" entry of `Alambic.cpp`, and `TONE` through
  `oc_engine_audio` (journal/D-033) are unverified. The C++ is built in no
  CI: its side of Rack's two threads (journal/D-015, R4: the atomic chord
  counter, the screen drawing a copied frame) and *Load patches…* / *Save
  patches…* (R5: the file dialogs, a browser demo loaded through them,
  Rack's undo after a load) were only compiled; an autosave while audio
  applets play has not been listened to.
* **Renode boot smoke test**: dropped as first specified, since the
  firmware drives no UART (`crates/oc-firmware/src/main.rs`); journal/D-012
  records the alternatives (USB CDC banner, semihosting, SPI writes), none
  implemented.
* **The `settings-stress` build** (9.5c, 9.5d): no CI step compiles it.
  After a change to the firmware's boot or `stress.rs`:
  `cargo clippy -p oc-firmware --target thumbv7em-none-eabihf --features settings-stress -- -D warnings`.
* **The firmware with `formats-0.8`** (9.3w steps 1 to 6 and 8), the only
  way across from v0.8.0 since v0.9.0 left it off by default: no CI step
  compiles it, nor a release ships it; its core is tested (`cargo test
  --all-features`). After a change to `oc_core::formats`, the stores or the
  firmware's features:
  `cargo clippy -p oc-firmware --target thumbv7em-none-eabihf --features formats-0.8 -- -D warnings`.
  (`--no-default-features` builds the same firmware as the default while
  `formats-0.9` is empty.)
* **The module's port on Windows.** `serialport` 4.10.1 reports a port
  without USB identifiers there for a COM port known only from the registry
  and for a composite device's interface (`MI_xx`) whose parent it cannot
  read; the module is composite, so `cargo xtask flash` and `cargo probe`
  may need `--port` (journal/D-016). Not tried.
* **The browser simulator's worklet paths no gesture reaches**
  (journal/D-064, R2): the gestures dropped after a trap and the greyed
  panel (a trap needs a panic, which no gesture is known to cause), a block
  longer than `MAX_FRAMES` rendered in parts (browsers render 128 frames a
  quantum), the exports called before `memory.buffer` is read (no export
  grows the memory today). Checked by reading; the exports by `oc-websim`'s
  tests.
* **The browser simulator's files in the terminal simulator**
  (journal/D-064): a demo's patches image starts `cargo sim run --patches`
  on its patch; a file downloaded from the page (*Download patches*,
  *Download settings*) has not been given to `cargo sim run`, nor any
  settings image.
* **Records the module did not write** (issue #77): a patch slot shown
  `????` (journal/D-060), a stored calibration replaced by the factory one,
  the wizard's `REFUSED: CHECK DAC` (journal/D-006). This firmware writes
  neither such a patch nor such a calibration, so no Level 9 step makes one;
  the host tests (`oc-core`'s `patches`, `settings`, `wizard`,
  `tests/patch.rs`) are the only check. The wizard's refusal could be
  reached on the module by turning a −3 V point past the +5 V one, which
  nobody has done.
