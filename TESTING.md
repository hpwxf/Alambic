# Testing protocols

This document maps every verification level to a command, what to look at,
and what it does (or does not) prove. It describes procedures, not results:
what a run on the module measured goes in the step's progress file
(`docs/plan/avancement/etape-N.md`, French), and what is still unverified in
the reserves of `docs/plan/roadmap.md`.

## Quick reference

| # | Level | Command | Runs on |
|---|-------|---------|---------|
| 0 | Static checks | `cargo fmt --all -- --check` / `cargo clippy` on the host, the firmware crates (ARM) and `oc-websim` (wasm32), commands below | host |
| 0b | Dependency policy | `cargo xtask deps`; by day: `cargo xtask deps --dates`, `cargo deny check advisories` | host (advisories: network) |
| 1 | `oc-core` unit & property tests | `cargo test -p oc-core` | host |
| 2 | `oc-drivers` protocol tests | `cargo test -p oc-drivers` | host |
| — | VCV Rack ABI robustness | `cargo test -p oc-vcv-ffi` | host |
| 3 | Performance guard rails | `cargo bench -p oc-core` | host |
| 4 | Simulator scenarios | `cargo test -p oc-sim --test scenarios` | host |
| 5 | Simulator, by hand | `cargo run -p oc-sim` | host |
| 5b | Browser simulator, by hand | `cargo xtask web`, then `dist/web/sim/` in a browser | host, browser |
| 6 | Pre-flash image gate + layout checklist unit tests | `cargo test -p xtask` | host |
| 7 | Firmware build & footprint | `cargo xtask build`, `cargo xtask size`, `cargo xtask hex` | host, cross-compiles ARM |
| 8 | Dry-run flash | `cargo xtask flash --dry-run` | host, needs a built ELF |
| 9 | Hardware validation | see [checklist](#level-9--manual-hardware-validation) | real module |
| — | Everything on the host at once | `cargo test --all-features` | host |

Level 9 is the only one that is not automated, and the only one that can
confirm what is still taken from the reference firmware's source: the factory
calibration (`Calibration::FACTORY` in `crates/oc-core/src/calibration.rs`)
and the OLED controller (`crates/oc-board/src/lib.rs`).

## Level 0 — Static checks

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --package oc-firmware --package oc-board --package oc-realtime --target thumbv7em-none-eabihf -- -D warnings
cargo clippy --package oc-websim --target wasm32-unknown-unknown -- -D warnings
```

The workspace enables `clippy::pedantic`, `missing_debug_implementations`,
`unreachable_pub` and `rust_2018_idioms` (`Cargo.toml`, `[workspace.lints]`).
Nothing else in this document is meaningful if this step fails: the firmware
lints are checked separately because `oc-firmware`, `oc-board` and
`oc-realtime` are excluded from `default-members` (see `AGENTS.md`) and would
otherwise be silently skipped; `oc-websim` is checked again for wasm32, the
target the browser runs, where `oc-sim` builds without its `tui` feature
(journal/D-064).

**Proves:** the code compiles cleanly and follows the project's style.
**Does not prove:** anything about runtime behaviour.

## Level 0b — Dependency policy

```sh
cargo xtask deps                  # a step of the definition of done
cargo xtask deps --dates          # on demand; CI runs it in advisories.yml
cargo deny check advisories       # on demand; CI runs it in advisories.yml
```

`cargo xtask deps` (journal/D-065) needs nothing beyond the toolchain and
reads only the workspace: `cargo tree` over every feature and target (the
packages actually built and their licences), `cargo metadata`,
`Cargo.lock` and `deny.toml`. It fails, listing every breach, on:

* a licence expression no allowed licence satisfies (the list and the
  per-crate MPL-2.0 exceptions are in `xtask/src/deps.rs`), or none;
* a package from elsewhere than crates.io (another registry, git, a path
  outside the workspace);
* a workspace crate that could be published while it depends on a path
  crate without a version, dev-dependencies aside: mark it
  `publish = false`;
* an exception of `deny.toml` whose reason does not end with
  `[revisit YYYY-MM-DD]`, or a list of exceptions that is not a list.

Crates built in several versions are listed as notes, not failures. It
reads nothing that changes with the day, so an old commit replays the
same (`git bisect`). It asks cargo for plain text, whatever colour the
environment forces (`xtask/tests/deps_colour.rs`).

`cargo xtask deps --dates` compares the exceptions' revisit dates with
today, in UTC: it fails on a date past, or more than a year ahead. CI runs
it beside the advisories, for the same reason: its result changes with
the day.

`cargo deny check advisories` checks RustSec: vulnerabilities, unsound and
unmaintained crates, yanked versions, over the targets of `deny.toml`. It
needs cargo-deny at the version CI pins (`cargo install --locked
cargo-deny@0.20.2`) and the network, since it fetches the database: its
result can change from one day to the next with no change to the code. CI
runs it on push, on pull requests and every Monday
(`.github/workflows/advisories.yml`). When it fails:

1. `cargo update -p <crate>` when a fixed version is compatible; rerun.
2. Otherwise read the advisory's functions (`cargo deny check advisories`
   names them, as does the RustSec page) and whether anything in the graph
   reaches them (`cargo tree -i <crate>@<version> --target all`, then the
   dependents' sources).
3. If nothing does, add an exception to `deny.toml` with the reason and a
   revisit date, three months ahead by default and never more than a year;
   if something does, the dependency must change.

**Proves:** every package built is under an allowed licence and comes from
crates.io; each exception was justified and, on the day `--dates` runs,
is within its date; on the day the advisories run, no known advisory hits
the graph unexcused.
**Does not prove:** that a dependency is free of defects nobody has
reported, nor that a licence declared in a manifest is the one its files
carry.

## Level 1 — `oc-core` unit and property tests

```sh
cargo test -p oc-core
```

Covers, from `crates/oc-core/tests/`:

* `conversions.rs` — `proptest` round-trips of ADC code ↔ millivolts and
  millivolts ↔ DAC code, over the whole input domain and both signal
  polarities (the inverting factory calibration and a non-inverting one); any
  input calibration stays within the supply rails; monotonicity of both
  conversions; edge-counter and quadrature-decoder invariants (never counts
  more edges than samples, never drifts by more than one detent per four
  transitions); framebuffer pixel independence.
* `diagnostic.rs` — behavioural tests driven through `Engine::tick` with the
  deterministic mocks in `oc_core::testing`: mode cycling (OFFS/RAMP/ZERO),
  trigger edge counting (single-sample, no time filter: journal/D-019),
  encoder selection and offset dialling with
  saturation at the output limits, signal-presence detection, microsecond
  counter rollover, render-interval decoupling from the signal path, and
  byte-for-byte reproducibility of the rendered screen for a fixed input
  sequence.
* `menu.rs` — behavioural tests of the app menu, likewise through
  `Engine::tick`: the `up`+`down` chord opens it without either button firing
  its own action, and closes nothing, navigation with the buttons (across the
  categories), the left encoder (the category) and the right one (the app in
  it), launching from the right encoder press and closing from the left one, the
  running applet keeping its
  outputs live while the menu is up, menu input never reaching that applet, and
  app state surviving a switch away and back.
* `replace.rs` — the page `REPLACE` through `Engine::tick` (journal/D-048):
  the links a slot has both ways, the page opened by the menu's click on a
  slot with links and on no other, `CANCEL` picked first, `KEEP` leaving the
  others reading the slot, `UNPLUG` setting their inputs to `OFF` and
  freeing their assignments, `CANCEL` and the chord changing nothing.
* `encoder_switches.rs` — one role per encoder switch (journal/
  D-075), through `Engine::tick`: on every page of the engine
  and in the submenu of every applet, the right one enters or does what is
  picked, the left one leaves to where the page was opened from; the click
  that leaves never reaches the applet, not even as a switch held.
* `splash.rs` — the boot animation and the gate that holds the outputs at rest
  until it finishes.
* `audio.rs` — the voice against `f64` (the sine within one step of 2^15, the
  pitch of `TONE` within a tenth of a cent or a millihertz, 440 zero crossings
  a second at 48 kHz), and `TONE` on the engine: the tones it publishes
  (`Engine::params`), a probe holding an output over a tone, every CV applet
  publishing the levels it writes (journal/D-033).

Plus the in-file unit tests of every module, notably `buttons.rs` (debouncing
and chord arbitration), `menu.rs`, `apps/mod.rs` and `apps/scope/mod.rs`.

**Proves:** the behaviour that all four backends (firmware, terminal and
browser simulators, VCV) share is correct, independently of any register or
OS.
**Does not prove:** anything that depends on real timing, real voltages, or a
real display controller.

## Level 2 — `oc-drivers` protocol tests

```sh
cargo test -p oc-drivers
```

Each driver (`dac8565`, `ssd130x`, `triggers`, `panel`, `shared_bus`) is
exercised against a recording `embedded-hal` 1.0 mock bus, asserting the exact
bytes it would put on the wire — the DAC8565 command word layout, the
SH1106/SSD1306/SSD1309 initialisation sequences, chip-select timing around a shared
bus.

**Proves:** the byte sequence sent to each peripheral is the one the datasheet
requires.
**Does not prove:** that the peripheral is wired to the pins the driver
expects, or that it reacts as documented — that is Level 9.

## VCV Rack ABI robustness

```sh
cargo test -p oc-vcv-ffi
```

Covers `crates/oc-vcv-ffi/src/lib.rs`'s own unit tests and
`crates/oc-vcv-ffi/tests/abi.rs`: every exported function tolerates a null
`engine` pointer or an out-of-range channel/index (documented no-op or a
harmless default return, never a panic), two engines created back to back
stay independent, and ticking a freshly created engine before any input is
configured produces a defined, inert result. `oc_engine_audio` reads a held
level back as the tick wrote it at any rate, and plays `TONE` at the rate it
is given between two ticks (journal/D-033). The engine may be called from
two threads at once, as Rack does (journal/D-015, R4): the compiler checks
it is `Send + Sync`, and while one thread ticks and switches the settings back
and forth, another reads the patches, the settings and the frame, each whole
(an ABI without its lock fails this test). The frame is copied out
(`oc_engine_framebuffer_copy`), nothing for a null engine or buffer, or one
too short. The patches go to a file and come back as the simulators' flash
image (`oc_engine_patches_image`, `oc_engine_patches_image_load`, journal/D-015,
R5): an image of a store built as `oc-sim` builds one loads its
last patch and leaves Rack's document the same bank, another module reads
the image written back; an image of another size, or one that does not
read, changes nothing; and patches with none to load, as Rack's undo of a
load can bring back, empty every slot. The
engine wired behind the ABI
is the same `oc_core::testing` mock backend `oc-core`'s own tests and
`oc-sim` use, so the actual signal-path behaviour is already covered by
Level 1; this level is only about the C ABI boundary itself.

Not a numbered level: it sits alongside Level 2 (both are host-side protocol/
boundary tests over mocks) rather than in the main firmware-readiness
sequence, since nothing here depends on, or blocks, hardware flashing.

**Proves:** the C ABI cannot be made to crash or corrupt memory by any input
a C++ caller could plausibly send, including programmer mistakes (null
pointers, stale indices).
**Does not prove:** that `vcv/OrnamentCrimeAlambic`'s C++ actually calls the ABI
correctly, or that the module behaves sensibly inside a running VCV Rack —
see *What is not tested yet*.

## Level 3 — Performance guard rails (criterion)

```sh
cargo bench -p oc-core
```

`crates/oc-core/benches/engine.rs` benchmarks, by group: `engine/` (a tick
idle and busy, and of four applets on the jacks or on the shared sources), `applet/` (`DIAGNOSTIC`'s update and render), `ratchet/`
(`RATCHET`'s screen with and without the submenu), `menu/render`, `conversions/` (an ADC
code to millivolts and millivolts to a DAC code), and `voice/`: one sample of
each generator (`TONE`, `SUPERSAW` routed or not, `ACIDITY`, `ENTROPIC`'s
`METAL`, `COLOR` and `PRIMES`, `MORTAR`'s nine models) turned into DAC codes, what the audio interrupt computes each period
(journal/D-033), with the cost of a generator's setup on a change.
`crates/oc-core/benches/graphics.rs`
compares `oc_core::text` and `oc_core::gfx` with `embedded-graphics`, each
comparison a group of two (`<name>/embedded_graphics`, `<name>/oc_core`),
and times each page of the graphics demonstration (`gfx_demo/<page>`).
Criterion writes an HTML report to `target/criterion/report/index.html`
(`html_reports` feature). The firmware runs `Engine::tick` at
1 kHz on a 600 MHz Cortex-M7, i.e. a one-millisecond budget; host timings are
not that number, but a sudden change in relative cost is a real regression
signal. As found during Step 2, rendering costs roughly three orders of
magnitude more than the state update, which is why the firmware redraws the
screen only every `RENDER_INTERVAL_TICKS` ticks (`crates/oc-board/src/lib.rs`) while still
writing CV outputs every tick.

```sh
cargo bench --no-run   # CI only compiles; timing runs are for local judgement
```

**Proves:** rendering and conversions have not silently become orders of
magnitude slower.
**Does not prove:** the actual real-time margin on hardware, which depends on
compiler codegen for Cortex-M7 and on `-O3`/LTO — only `cargo xtask size` and
Level 9 speak to that.

## Level 4 — Simulator scenarios

```sh
cargo test -p oc-sim --test scenarios
```

`crates/oc-sim/tests/scenarios/*.scn` are committed, hand-editable input
sequences (five today: `cv_passthrough`, `trigger_burst`, `encoder_offset`,
`mode_cycle`, `app_menu`). Each is replayed against the real `oc_core::Engine`
and checked two ways:

1. **Behavioural assertions** in `scenarios.rs` — expected CV outputs,
   trigger counts, offset and mode after the sequence.
2. **Golden screen snapshot** — the rendered framebuffer is compared
   byte-for-byte, as dense terminal glyphs (classic braille by default;
   Unicode octants with `--features octant`), against the matching
   `*.screen` file. Committed snapshots always use the default braille
   renderer — regenerate them without the `octant` feature.

A dedicated test (`every_scenario_replays_identically_twice`) replays each
scenario twice and asserts an identical outcome, and
`every_scenario_file_has_a_test_and_a_snapshot` fails the build if a `.scn`
file is added without a corresponding assertion, catching silent drift.

After an intentional rendering change, regenerate the snapshots rather than
hand-editing them:

```sh
UPDATE_SCREENS=1 cargo test -p oc-sim --test scenarios
```

Always diff the regenerated `.screen` files before committing — this command
trusts the current code by construction, so a real bug would be baked in
silently otherwise.

To turn a bug found by hand into one of these committed scenarios:

```sh
cargo run -p oc-sim -- run --record bug.scn   # interact, then quit
cargo run -p oc-sim -- replay bug.scn         # headless replay, prints final state
```

A recording opens on the input levels in force and replays from a module
freshly powered on: an applet chosen or a patch loaded before it is not in
the file (journal/D-013, R4). Start recording first, or press `o` (restart)
once it runs.

**Proves:** the engine's behaviour and rendering are correct and
bit-for-bit deterministic for a known input sequence.
**Does not prove:** anything about the TUI's own input handling (Level 5) or
about the real hardware (Level 9).

## Level 5 — Simulator, by hand

```sh
cargo run -p oc-sim
```

Useful to explore behaviour interactively before committing it as a scenario,
and to sanity-check the TUI itself, which the scenario tests do not exercise
(they call the simulator's engine directly). Like the firmware and the VCV
Rack module, the simulator boots into the boot splash screen before the
first slot, empty, takes over — confirm the name/version banner and the border
tracing itself around the screen, the same thing 9.1 checks on real hardware.
Then press `m` to open the app menu, launch `SCOPE`, and confirm the outputs
panel follows. The key map is permanently on screen, and in
`docs/simulator.md` ("Keys"); the VCV Rack stand-in for the `up`+`down`
chord is in `README.md` ("The panel").

**Proves:** the module is usable and legible end to end from a human's
perspective.
**Does not prove:** anything by itself — it produces no artefact; turn any
interesting finding into a Level 4 scenario.

## Level 5b — Browser simulator, by hand

```sh
cargo test -p oc-websim                          # automated part
cargo xtask web                                  # fails if the module imports anything
python3 -m http.server -d dist/web 8000          # then http://localhost:8000/sim/
```

`cargo test -p oc-websim` checks what can be checked without a browser
(journal/D-064): exactly 1 000 ticks a second of samples at 22.05, 44.1, 48
and 96 kHz; `TONE` at 440 Hz measured on output `A` at the audio rate; the
screen equal to the terminal simulator's at the same tick; a click shorter
than the debounce still pressing, a long hold lasting, a *long* press past
the long-press threshold doing what a click does not; the generators and
the monitor; the flash images kept by the host surviving a restart; a whole
session through the exported functions; a recording started after a level
was set replaying the outputs the page played; the CV range, a render's
frame count and the inbox's cap as the module exports them; the status
naming the applet with the focus and saying whether the app menu is open,
where the scripts read them.
`cargo test -p xtask` renders every applet's guide (`xtask/src/guides.rs`):
each applet found by its title, a link to another guide pointed at its page,
a companion page beside a guide rendered (`catalyst/patterns.html`), a link
or image the page does not serve refused.

By hand, in the browser: *Power on*, the splash then the empty slot `-`, the
console free of errors; `m` opens the menu; launch `TONE` (left encoder to
`SOUND`, right *push*) and **listen**: A4 on the left (sine) and the right
(triangle); the four scopes show the four shapes. Grabbing an encoder's cap
without moving presses nothing. *long* on `DOWN` opens `GLOBAL`; save a patch, reload the page, power on: the patch is listed.
A clock on TR1 lights its LED on every beat; an LFO on CV1 moves its reading.
CV1's slider at either end reads the range the hint gives (−3.33 V and
+6.67 V). *Record*, then *Forget them*: `session.scn`
downloads and the button reads *Record* again. Hold `↑`, switch to another
window, come back: `UP` is no longer held. *Load patches…* with a file larger
than 64 KiB (any photo): the banner says it is not a patches image, and the
module runs on. Over plain http to the machine's network address, the banner
asks for https or localhost and *Power on* stays disabled. On an iPhone, the
page served through the tunnel in `docs/agents/tools.md`, silent mode on, no
headphones: `TONE` plays on the built-in speaker, in Safari and Chrome.
Before *Power on*, the guide panel lists the guides; once on, it shows
*Guide: DIAGNOSTIC*; *menu* shows the list of guides, and closing the menu
the guide again; then it follows the focus to the applet launched, the
browser's back button not stepping through it. A link to another applet's
guide (`NOTES` to `MELODY`) opens it in the panel; then `m` still opens the
menu, the guide's frame passing its keys on. Browse the panel (the list,
`CATALYST`, its catalogue of patterns, back to its guide): the browser's back
button stays where it was (`history.length` unchanged); the panel's *Back*
walks the pages left, then shows the list of the guides, where it is
disabled; *open in a new tab* follows the page shown.
Open `sim/?demo=ambient` and *Power on: Ambient*, every input left at
`hand`, and **listen**: no beat, a low pad on both sides and a high one in
the middle, each swelling over seconds and fading out before it changes its
note, never together for long, over a breath of noise that never stops;
reload: the patches kept before the demo are still listed.
Open `sim/?demo=electro` and *Power on: Electro*: a kick on every eighth,
louder where `CATALYST`'s fourth rhythm accents it, no hat; `ACIDITY`'s line
on the sixteenths, ducking under the first rhythm.
Open `sim/?demo=groove` and *Power on: Groove*: kick, snare on the backbeat
and hats, the same every bar, accented hits louder, some hats left open.
`cargo test -p xtask` builds every demo through the probe server over the
simulator and checks it comes back from its image, steps redrawn as it plays
included. What a demo plays is heard here, not tested.

**Proves:** the simulator runs and plays in a browser, its inputs, outputs
and storage work end to end.
**Does not prove:** that the module sounds the same: the module plays at
47 619 Hz through its own analog stages, the page at the sound card's rate
through a high-pass filter.

## Level 6 — Pre-flash image gate

```sh
cargo test -p xtask
```

`xtask/tests/validate_image.rs` builds synthetic ELF byte buffers in memory —
no firmware build required — and checks that `xtask::validate::validate_image`
rejects, each with a distinct actionable message: an x86-64 ELF, a 64-bit
ELF, a big-endian ELF, a truncated file, an empty file, a non-ELF file (e.g.
Intel HEX text), an image over the 1984 KiB Teensy 4.0 flash partition, and a
missing FlexSPI Configuration Block. A dedicated test
(`all_failures_are_reported_at_once`) asserts that a fixture with two
independent problems yields two rejections, not one — the whole point of the
gate is to report everything at once rather than stopping at the first
failure. Another test pins the SHA-256 digest against two known vectors so a
future refactor cannot silently change what gets hashed.

`real_firmware_elf_passes_when_present` additionally validates the actual
release ELF at `target/thumbv7em-none-eabihf/release/oc-firmware` when it
exists, and skips (does not fail) when it does not, so CI does not need to
build the firmware first just to run this suite.

`xtask/tests/pin_rule.rs` also runs here: it scans every source of
`oc-firmware`, `oc-board` and `oc-realtime` except `crates/oc-board/src/lib.rs`
and fails if one reaches a pad in its code (comments and literals aside): a
BSP pin token (`P13`, `p13`), a pad's chip name, the IOMUXC or GPIO registers,
`without_pin` with an offset that is not a port offset of the board's file
or a port not named after it, a module named `board` or `oc_board` that is
not oc-board, the `include` macro or a `path` attribute, which keeps the
pin-naming safety rule of `AGENTS.md` true (journal/D-007).

`xtask/tests/applet_guides.rs` runs here too: the applet of every `AppId` of
`AppId::ALL` must be a directory of its own in `oc_core::apps` with `mod.rs`
and a user guide `README.md`, without exception, and every variant of
`AppId` must be in `ALL` (journal/D-063).

The same `cargo test -p xtask` invocation also runs the unit tests for
`xtask::size_check` (parser + layout checklist over fixture `llvm-size` text).
Those do not need a firmware build either; the live checklist on a real ELF is
Level 7 (`cargo xtask size`).

`cargo test -p oc-image` checks the layout of the flash contents an image
describes (segments at their load address, erased gaps, refusal of a
segment outside the flash or overlapping another) and `elf_and_hex`, the
gate `cargo xtask hex` and `cargo xtask flash` run on the real firmware:
synthetic ELFs that `validate_image` alone lets through and the whole gate
refuses (a segment loading at its ITCM address `0x0000_1000`, one over the
FCB, one starting below the flash, one whose bytes lie past the end of the
file), and a HEX that differs from its ELF, is shorter, or fails its own
checks. Its `hex_image` tests read synthetic Intel HEX files (gaps, CRLF,
record types, refusal of a bad checksum, a missing end record, data outside
the flash or written twice) and check the boot header (FCB, IVT, boot data,
a Teensyduino-style header accepted). The real firmware's ELF and HEX are
compared where both exist, by Levels 7 and 8, not here: `cargo test` runs
before the firmware is built.
`cargo test -p oc-probe` also checks which serial ports the tools open
without being told (`tests/port.rs`): only those with the module's USB
identifiers, and only while they belong to one device (those identifiers
are shared with other Rust Teensy 4 firmwares); a port the host lists
without them only when named with `--port`. `cargo test -p xtask` pins
`cargo xtask hex` and `cargo xtask flash` to that gate (`tests/hex_gate.rs`):
both write the HEX through it, and the loader gets a private copy of the
bytes it checked.
`cargo test -p oc-halfkay` checks the bootloader reports cut from it, and
`cargo test -p oc-web` the browser core (journal/D-031).

**Proves:** the flashing tool correctly refuses the classes of corrupt or
wrong-architecture images it is designed to catch, and reports every problem
in one pass; the size-report parser understands SysV `llvm-size` output and
rejects broken layouts in fixtures.
**Does not prove:** that a validated image actually boots — only Level 9 (or,
eventually, a Renode smoke test — see *What is not tested yet*) does that.

## Level 7 — Firmware build and footprint

```sh
cargo xtask build     # cross-compile for thumbv7em-none-eabihf
cargo xtask size      # selective llvm-size table + layout checklist
cargo xtask hex       # dist/oc-firmware.hex, through the whole pre-flash gate

# Optional OLED controller override (stock O&C is SH1106, the default):
cargo xtask build --features ssd1306
cargo xtask hex -F ssd1309
```

`oc-firmware` is excluded from `default-members`, so these are the only
supported ways to produce and inspect it (see `AGENTS.md`); a bare `cargo
build`/`cargo test`/`cargo clippy` never touches ARM code. `build`/`size`/
`hex`/`flash` all accept `--features`/`-F` and forward it to the nested
Cargo invocation (comma-separated or repeated). There is deliberately no
unit test *in* `oc-firmware` — its coverage comes entirely from `oc-core`
and `oc-drivers`, which is why Levels 1 and 2 exist.

`cargo xtask size` does not print a raw `llvm-size` total (that figure mixes
in DWARF and RAM reservations and is not flash size): it runs
`llvm-size --format=sysv --radix=16`, prints only the runtime sections, and
applies an automated layout checklist that **fails the command** if any hard
invariant is broken. Both read in address order: the sections sorted by
address, the checks under a heading per memory (the `FlexRAM` split, ITCM,
DTCM, OCRAM, the flash, then the image as a whole), sizes and budgets in
decimal bytes, addresses in hexadecimal. The checks include, among others:

* required sections present (`.boot`, `.stack`, `.vector_table`, `.text`);
* `.boot` at FlexSPI base `0x6000_0000`;
* `.stack` at DTCM base `0x2000_0000`, entirely in DTCM, and **strictly below**
  `.vector_table` with no overlap (the anti-overflow property that replaces
  `flip-link` — see `crates/oc-firmware/MEMORY.md`);
* the `FlexRAM` bank split read from the image (`__flexram_config`), from
  which the ITCM and DTCM budgets below come;
* `.text` inside the ITCM banks, with a **warning** under 16 KiB free
  (journal/D-038: time to give ITCM more banks); `.data`/`.bss` in DTCM above
  the vector table, and every DTCM section within the DTCM banks;
* `dtcm-banks`: how many banks the DTCM needs and how far it is past the
  boundary below, so how many the ITCM could have; the command then maps
  the DTCM, its largest statics and the gaps alignment leaves
  (`xtask::dtcm_map`, journal/D-038);
* `bss-order`: no gap of 256 B or more inside `.bss`, whose statics the
  linker script sorts by alignment (journal/D-004, D-038);
* `.rodata`/`.heap` in OCRAM when present;
* `stack-depth`: the deepest main path plus every handler, against `.stack`
  (`xtask::stack_check`);
* `float-formatting`: no float formatting from `core` in the image, the
  function that brings it named (`xtask::symbol_check`, journal/D-038);
* `debug-formatting`: no `Debug` formatting in the image, which a `{:?}` in
  a log line brings, the largest functions named (`xtask::symbol_check`);
* `panic-formatting`: the panic handler does not format its message, and
  `host-paths`: no path of the build machine (home, workspace, toolchain) in
  the loaded sections (`xtask::panic_check`, journal/D-018).

The pure parser/checklist logic lives in `xtask::size_check` (and
`xtask::dtcm_map`) and is covered by
`cargo test -p xtask` with fixture text (no firmware build required).

**Proves:** the firmware links, the linker script still places sections where
`MEMORY.md` requires, and the stack overflow fault path is intact.
**Does not prove:** that it boots or does anything correct on silicon, or the
true flash loadable size (use Level 8 / `cargo xtask flash --dry-run` for that).

## Level 8 — Dry-run flash

```sh
cargo xtask build
cargo xtask flash --dry-run
```

Runs every validation from Level 6 against the actual built ELF and the HEX
it writes (`oc_image::flash::elf_and_hex`: the ELF through the whole gate,
the HEX through its own checks, both found to hold the same flash contents;
a refused HEX is removed from `dist/`), and prints what it would do, without
invoking `teensy_loader_cli`. `cargo xtask hex` runs the same gate. Read the
printed facts:

```text
loadable size: 36400 bytes
entry: 0x60001031
initial SP: 0x20004000
reset handler: 0x60001031
elf sha256: 9566627c35083fb8...
```

The reset handler and entry point should land in FlexSPI flash
(`0x6000_0000..0x6800_0000`) or ITCM, and the initial stack pointer in DTCM
(`0x2000_0000..0x2008_0000`) — see `MEMORY.md` for the full map. If any of
these look implausible, stop: something changed in the boot sections and
`cargo xtask flash` (without `--dry-run`) must not be run.

```sh
cargo xtask flash              # validate, show the digest, ask [y/N], then upload
cargo xtask flash --yes        # skip confirmation (CI only)
```

**Proves:** the real firmware image passes every automated safety check, and
shows the exact digest that would be written.
**Does not prove:** the module works — it only gates what reaches it. Only
Level 9 confirms the firmware runs correctly, and note that even a *rejected*
image cannot brick the module — see *Before the first flash* in `README.md`.

## Level 9 — Manual hardware validation

The only way to confirm, on a given module, what no host test can see: the
wiring and channel order, the converters and their calibration, the OLED
controller (SH1106 on stock builds, SSD1306 or SSD1309 elsewhere), the audio
path. Follow it in order; each step assumes the previous one succeeded.
Record the results in the step's progress file, not here.

### 9.0 — Before touching anything

* Re-read *Before the first flash* in `README.md`: the HalfKay bootloader is in ROM
  on a separate chip, so a bad firmware cannot brick the module or block a
  future upload — pressing PROGRAM always recovers it. The residual risk is
  electrical, not "bricking".
* Have `crates/oc-board/src/lib.rs` open. It is the **only** place pin
  numbers are allowed to appear, and its header table states which pins are
  inputs — never configure a probe, jumper or generator to drive an input
  pin (`CV1`–`CV4`, the trigger inputs, the encoder/button lines) as an
  output.
* Do not connect anything to the CV or trigger jacks yet.

### 9.1 — First power-up, LED breadcrumbs, USB log, screen legibility

0. **Before plugging USB into a module the case powers**, check its build:
   the Teensy's `VUSB` and `VIN` kept apart (the pad on its underside cut,
   or a diode), or the computer's 5 V and the module's meet (README,
   *Before the first flash*; `docs/hardware.md` §4.6). Working on the TLM Audio
   build this firmware is developed on; check any other.
1. `cargo xtask flash --dry-run` first, read the printed facts, then
   `cargo xtask flash` for real. Keep the USB cable on the Teensy so the
   CDC log is available immediately after reset.
2. **Onboard LED (before SPI).** Count the flash groups on the Teensy LED
   (pin 13) during the first second of boot:
   - **1 flash** — `main` reached, USB log starting
   - **2 flashes** — ADC inputs mapped
   - **3 flashes** — triggers mapped; SPI is about to claim pin 13
   - **9 flashes (Morse SOS), pause, repeat** — Rust panic (`teensy4-panic`),
     not a boot stage. The panic's message is not kept (journal/D-018):
     the USB log's last lines, if a terminal had the port open, say how far
     the module got; then bisect which `expect`/`panic!` fires.
   After stage 3 the LED pad becomes SPI SCK and must not be read as a
   status light anymore.
3. **USB CDC log.** On the host (macOS example):

   ```sh
   ls /dev/cu.usbmodem*          # two ports: the log, then the probe
   cat /dev/cu.usbmodem*1        # Ctrl-C to stop; add `| tee boot.log` to keep it
   ```

   The module shows as one USB device with **two** serial ports (journal/D-029):
   the first (lower interface number, usually `…1` on macOS) is the text log
   read here, the second (usually `…3`) speaks the binary probe protocol for `oc-probe`
   and shows nothing readable. Baud is conventional only, with one
   exception: **134 baud** on either port restarts the module into its
   bootloader, ready to flash (Teensyduino's convention), so never pick it in
   a monitor. The log is held until a program opens the port, so the boot
   lines come first whenever `cat` is started; once about 4 KiB are
   waiting, newer lines are dropped until then. Prefer `cat` to `screen`,
   which scrolls the first lines out of its own window. Expect, in order:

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
   audio at 47619 Hz, DAC by DMA, …      # the audio path's boot check
   boot done, entering 1 kHz loop; this log now shows events only, live data: cargo probe (stats, stream, inputs)
   ```

   After that the log only carries events: a settings save
   (`settings saved …` / `settings NOT saved …`), a restart into the
   bootloader, and the `settings-stress` lines (9.5c). Nothing is printed
   periodically: whether the loop runs, its profile and the inputs come from
   the probe (9.1b: `cargo probe info`, `stats`, `stream`, `inputs`). A
   panic writes nothing to the log: the handler only blinks the SOS
   (journal/D-018; issue #64).
4. Power the module (Eurorack rail or USB). Expect the OLED to first show the
   boot splash screen for about 1.5 seconds: the name and version
   (`O&C Alambic vX.Y.Z`) centred on screen and, under it, the build
   identifier (short commit hash, `-dirty` if the tree differed; it must match
   `git rev-parse --short HEAD` of the flashed build), with a one-pixel border tracing
   itself clockwise all the way around the edge. Once the border completes
   its loop, the screen switches to the patch loaded or saved last
   (journal/D-060), or, with none (`patch: none to load`), to an empty slot
   (`EMPTY SLOT`, `HOLD UP+DOWN: APPS`). Pick `DIAGNOSTIC` in the app menu
   for the rest of this checklist: a banner row, four channel rows, a mode
   row, an output row, and a tick counter that increments continuously. No input is processed and the outputs stay at
   0 V for the duration of the splash screen (`oc_core::Engine::tick`).
5. **If the screen stays blank** but USB shows `oled init ok` or
   `oled init failed`, this is the expected symptom of an OLED controller
   mismatch or a bus/wiring fault (`README.md`, *Before the first flash*).
   Stock O&C is SH1106 (the firmware default). The `ssd1306` / `ssd1309`
   Cargo features select the other controllers for third-party panels.
   Forward them through the normal xtask gate (build, hex, and flash all
   accept `--features`/`-F`):

   ```sh
   cargo xtask flash --features ssd1306
   # or: cargo xtask flash -F ssd1309
   ```

   If a non-default controller makes the screen legible, update
   `OLED_CONTROLLER`'s default in `crates/oc-board/src/lib.rs` (or the crate default features) so
   the normal `cargo xtask flash` path stays authoritative again; if still blank with `oled init ok` on USB, suspect wiring
   (`OLED_CS`/`OLED_DC`/`OLED_RST` on pins 8/6/7) or panel power before the
   controller choice. If USB never appears and the LED never flashes, the
   image is not running (wrong HEX, not reaching `main`).
6. Confirm the tick counter (`TICKS` row) advances steadily and the reported
   tick duration is well under 1000 µs — a stalled or exploding value points
   at the main loop, not at the analog path, and everything below should
   wait until it is fixed. When the panel is unreadable, `cargo probe stats`
   is the same signal (tick count and period).

### 9.1b — Live probe

With the module running and the USB cable on the Teensy (journal/D-029):

1. `cargo probe info` prints the port it found and `oc-firmware X.Y.Z (build)`,
   the same as the splash screen.
2. `cargo probe stats --fresh 5` prints, after five seconds, one row per stage
   (the loop's `tick`, `acquire`, `update`, `render`, `present`,
   `page`, `sample`, `publish`, `usb`; the audio interrupt's `audio`, `voice`,
   `voice_params`, `audio_period`, `frame`) and the period, then the jitter
   histogram. The module's display takes a frame at once: one `page` per
   frame drawn.
3. `cargo probe screen` prints the screen as text; it reads as the panel does,
   rotation setting included. `--png file.png` writes an image instead.
4. `cargo probe stream --count 5` prints five samples, one every 100 ms.
5. `cargo probe out A 1000` holds output A at 1 V (check it on a multimeter)
   until Enter; closing the tool releases it, `oc-probe` killed included.
6. The applets (journal/D-043): `cargo probe apps` lists them, the running
   one marked; `cargo probe app ratchet` prints its parameters with their
   values and ranges, its observables and its actions. `cargo probe select
   ratchet` hands it the outputs and the screen; `cargo probe set ratchet
   prob 50` prints `PROB 50%` and the panel shows it at once; `cargo probe
   set ratchet first 5000` prints `FIRST 2000 MS`, narrowed by `MODE FIRST`;
   `cargo probe act ratchet burst` sends a burst on B, as the left click does;
   `cargo probe get ratchet rate` reads `--` until `TR1` has had two edges.
   CV inputs (journal/D-045): `cargo probe app supersaw` shows `CV --` on
   `NOTE`, as on every setting but `STEREO`; `cargo probe assign supersaw detune input=cv2 mode=add max=5`
   prints `DETUNE CV CV2 ADD max=+5.00` and the screen shows
   `+CV2` on `DETUNE` at once, and the submenu opened on the panel the same
   fields;
   `cargo probe assign supersaw stereo` says it takes no CV input.
   Slots (journal/D-046, protocol 10): with `SUPERSAW` running,
   `cargo probe add ratchet` prints `@2 RATCHET` (the first empty slot; slots
   count from 1) and its mark appears left of the title; `cargo probe instances` lists the
   four slots, `@1` with `L -> A`, `R -> B`, `SUB -> C`, `@2` with
   `THRU -> D`, `BRST -> OFF`, `CLOCK <- TR1`, `@3` and `@4` `-`; `cargo probe select scope @4`
   fills the last one, which gets no output (`SUPERSAW` and `RATCHET` hold
   them all);
   `cargo probe route @1 sub=off` frees C, `cargo probe route @2 brst=c`
   takes it, `cargo probe route @2 thru=b` is refused (`Taken`);
   `cargo probe set @2 prob 50` reaches the second app alone; `focus @1`
   shows `SUPERSAW` again, `remove @2` puts `-` in its slot and C and
   D fall to 0 V. On the panel: a short `down` shows the next slot, empty
   ones too (`-`'s screen, `EMPTY SLOT` under no title), from the last round
   to the first, `up` the other way; the menu there lists `-` first,
   and one picked fills the slot; the marks left of the title, as wide as a
   list's scroll bar, put the one shown across the column, a dot for each
   slot that runs an app. Hold `down` one second: the routing
   page opens with the same marks; a short `up` or `down` there moves to the
   next app's routes, the page staying open; hold one second to close it.
7. `cargo xtask flash` with the module running: it says it asked the module
   to restart into its bootloader (134 baud) and the upload goes through
   with no PROGRAM press, whatever the probe protocol of the firmware
   running. `cargo probe reboot` against a firmware of another protocol
   says so, then restarts it at 134 baud. With another Teensyduino board
   plugged in beside it, that board keeps running (its port has other USB
   identifiers and is never opened). With a second module, or another Rust
   Teensy 4 firmware logging over USB (`imxrt-log`, which shows the
   module's identifiers `5824:27dd`), plugged in beside it, `cargo xtask
   flash` restarts neither and asks for `--port`; with `--port` naming the
   module's port, only the module restarts. In the browser tool (9.1c), with a
   firmware of another protocol on the module: *Connect* says so ("the module
   speaks protocol N"), then *Install* restarts it at 134 baud and installs.

### 9.1c — Browser probe and flasher (journal/D-031)

`cargo xtask web`, serve `dist/web/` on `localhost`, open it in Chrome.
Connect, pick the probe port: the status shows the firmware and build. Capture
the screen (it matches the panel), read the profile, start a stream, hold
output A at 1000 mV (multimeter) and release it. Then load
`target/thumbv7em-none-eabihf/release/oc-firmware` from a commit other than
the running one, check its fingerprint (the ELF's SHA-256) against
`cargo xtask flash --dry-run`, confirm and install: the module restarts into
the bootloader by itself, the
page lists HalfKay, the progress bar fills, and the module boots with the new
build identifier on its splash. Install once more from `dist/oc-firmware.hex`
(`cargo xtask hex`): the page says *Intel HEX*, the fingerprint is the `hex
sha256` of `cargo xtask flash --dry-run`, and the module boots. Record the
result in the step's progress file; a pass moves D-031 to `adoptée`.

The *Apps* panel (journal/D-043): *List* fills the chooser, the running
app picked, and shows its settings with their values as its screen does.
Pick `RATCHET`, *Run on the module*: the module switches to it and the
chooser marks it running. Type `50` in `PROB`: the row says `set: 50%` and
the module's screen shows it. Type `5000` in `FIRST`: `2000`, *narrowed by
another setting*. Choose `SPAN` in `MODE`, then `5000` again: kept. Type
`steep` in `SHAPE`: the row says what a value looks like, nothing is sent.
Set `GATE` on, then off: `COUNT` follows on the page as on the module (32,
the count past which a detent reaches the gate), its row saying it moved
with `GATE`; type `4` in `COUNT` and press Enter: it is sent even though
the field showed it a moment before. `cargo probe set ratchet gate off`
prints `COUNT 32  (moved with it)` the same way. Choose `SPAN` in `MODE`:
the `FIRST` row now reads `SPAN`, as the module's screen does;
`cargo probe app ratchet` lists it as `SPAN (FIRST)`, and both
`cargo probe set ratchet span 3000` and `… first 3000` set it. With
`SYNC OFF` the `DIVISION` row is greyed; set `SYNC` on: the time row is
greyed instead and `DIVISION` comes back, as the screen swaps them;
`cargo probe app ratchet` marks the greyed one `(inactive)`. A greyed row
still takes a value.
*BURST* sends a burst on B; *Read what it plays* reads `RATE` (`--` until
`TR1` has had two edges) and `SENT`.

CV inputs (journal/D-045): pick `SUPERSAW`. Every button reads `CV ▸`,
`STEREO` has none. Open `DETUNE`'s (its arrow turns to
`▾`, and no column above or below moves): the panel shows
`INPUT --`, `MODE SET` and four operations, `OP1` to `OP4`, at `--`. Choose
`CV2`: the button reads `=CV2` and the module's screen marks `DETUNE` `=CV2`
at once; type `mult 0.5` in `OP1`, Enter: `set`, and `MULT 0.50` there;
`mult 3` in `OP2`, Enter: `error`, refused (the submenu stops at ×2), the
field back at its value. Open the module's own submenu on `DETUNE`: the
same fields. Close the panel with its button: the screen keeps `=CV2`, and
reopening it shows the same fields. Do the same on one of `RATCHET`'s and
one of `TONE`'s settings: the same panel.

### 9.2 — CV inputs

For each of the four front-panel CV jacks in turn:

1. Leave it unpatched. The channel row must show `.` (absent) and a reading
   near 0 V (exact value depends on how far this module is from the factory
   calibration, see 9.4). Read the exact figures with `cargo probe inputs
   --seconds 20`, from every tick: extremes, mean, peak to peak and raw ADC
   codes of all four inputs (the factory 0 V code is 2730). Record the worst
   channel: its offset and peak-to-peak noise size the presence threshold
   (journal/D-024). If an unpatched input reads `P`, its offset exceeds the 50 mV
   presence threshold of journal/D-024: note the reading, it decides whether
   the threshold or the calibration has to move.
2. Patch in a known, static DC voltage from a calibrated source (a battery
   or bench supply through a suitable divider — **never exceed the module's
   input range**; the inputs read about -3.3 V to +6.7 V with the factory
   calibration; when unsure, start with ±1 V). The reading must follow it and the row must show `P`
   immediately. Unplug it: the row must go back to `.` within about half a
   second (activity block plus 300 ms hold). Presence is derived from the
   signal, not from the jack (journal/D-024).
3. After roughly one second of a steady level, the "active signal" indicator
   (`~`) must turn **off** — Level 1's tests already prove a static input is
   never mistaken for an active one; this step confirms the same on real
   hardware.
4. Sweep the source slowly (a few Hz) or wiggle it by hand. The `~` indicator
   must turn **on** while it is moving.
5. Note the reading shown on screen next to the applied voltage for later use
   in 9.4. Do not expect it to be exact yet: the module still runs on the
   factory calibration.
6. Confirm channel order: `CV1`, `CV2`, `CV3`, `CV4` on screen must correspond
   to the jacks in the same visual order as silkscreened on the panel. The
   pinout comment in `crates/oc-board/src/lib.rs` calls out that the pins are *not* in that
   order internally — this step is what would catch a channel-swap bug that
   no host test can see.

### 9.3 — Trigger inputs

For each of the four trigger jacks:

1. Unpatched, the gate indicator must read low and the edge counter must not
   advance on its own.
2. Send a clean gate or trigger pulse from an electronic Eurorack-level
   trigger source — **do not** drive the jack directly from a low-impedance
   source outside Eurorack levels. Trigger inputs are not debounced
   (journal/D-019), so a mechanical push-button would count its bounces. The
   edge counter must increment by exactly one per pulse, including for a
   1 ms trigger, matching the behaviour proven on the host in Level 1.
3. Hold the left encoder one second: all four trigger counters must reset to zero
   (`README.md`, encoder table).

Because trigger inputs accept a level on its first sample (journal/D-019),
also check that nothing counts *too much*. Reset the counter before each
step and compare it with the expected count. `cargo probe triggers
--seconds N` counts the rising edges of all four inputs from a sample of
every tick, independently of the screen's counters, with the time between
edges on the module's clock (a steady clock keeps them within about a
tick's length of each other) and how long each pulse stayed high, to a
tick (which tells the width a source really sends); it says `INEXACT` if the host lost samples,
in which case run it again:

4. **Exact count.** Send a known number of 1 ms triggers (a sequencer or
   burst generator: 16 or 32 pulses, at 120 BPM sixteenths or faster). The
   counter must equal the number sent. Repeat with 5 ms and 10 ms triggers.
5. **Slow edges.** Patch a slow LFO (triangle or sine, ±5 V, 0.2 to 1 Hz)
   into the jack for ten cycles. The counter must read exactly ten. More
   means the input chatters while the slow edge crosses the threshold.
6. **Idle noise.** Leave a cable plugged in but undriven, or driven by a
   steady 0 V, for one minute next to busy modules. The counter must stay
   at zero.
7. **Short pulses.** The firmware captures trigger edges in the GPIO edge
   detector (journal/D-019), so a pulse shorter than a tick must still be
   counted exactly once. A clock source with a known rate and an adjustable
   width does it without counting by hand: at 120 BPM ×16 (31.25 ms), `cargo
   probe triggers --seconds 30` must report 960 rising edges (±1 for the
   window) at every width, down to the shortest the source sends, with a
   longest interval of about one period; twice the period means a lost
   pulse. Before edge capture, 39 % of 0.94 ms pulses were lost that way
   (`docs/plan/avancement/etape-3.md`). Repeat at the widest setting: no edge
   may be counted twice.
8. **A CV that comes with its clock** (issue #42, journal/D-055). The
   hardware converts the CV inputs continuously; the trigger delay, 1 ms
   by default on the module, makes an edge meet a conversion taken after
   it. Put `MELODY` in a slot with its clock on TR1
   and `TRANSPOSE` assigned to CV1 (`SET`), and drive both from one
   external sequencer: a gate on TR1 and, on CV1, a pitch that alternates
   between two values a few semitones apart on every step, changing with
   the gate. Each step must play transposed by the CV sent with it; count
   the steps over a minute that play the previous step's transposition
   (none expected) at the default `1.0ms`. At `0.0ms` (a warning sign
   beside it in `SETUP`), some steps may take the previous value.
   Without a sequencer, a VCO in LFO range does it, measured rather than
   heard: its square on TR1, its sawtooth on CV1, the saw's jump on one of
   the square's edges; `cargo probe stream --every 1 --count 60000`, then
   for each such edge of TR1 the CV1 read at that tick (delay 0) and one
   tick later (1 ms) is before or after the jump. On the module
   (2026-12-04, Dixie II): 125 of 508 edges met the CV from before at 0,
   none at 1 ms (`docs/plan/avancement/entrees-issue-42.md`).
9. **The trigger delay** (journal/D-053). In `SETUP`, `TRIG DELAY` turned to
   `20.0ms`: `MELODY` (point 8's patch) still steps once per clock, each step
   20 ms late (a scope on its `GATE` against `TR1`), at 120 BPM sixteenths
   as well (a delay longer than half the period). The left click leaves
   and puts back what was in force; `SAVE` keeps it across a power cycle. The
   same clock routed
   internally (`RATCHET`'s `THRU` into `MELODY`'s `CLOCK`) is late by as
   much.
10. **The CV inputs converted by the hardware** (journal/D-055). The boot
    log prints `adc chain: Hardware, N us a chain, every M us (k of n
    chains seen), codes at most A us old`, with no warning after it;
    `Software` or `Failed` there means PIT, XBAR or ADC_ETC do not run the
    chain. `cargo probe stats`: the `sample` stage falls from about 288 us
    to a few microseconds, and `adc_age`, the age of the codes read, stays
    within the boot line's `codes at most` (a chain that stalls makes its
    maximum grow). `cargo probe inputs` (noise, inputs unplugged)
    and `cargo probe sweep` read as before, and a calibration made before
    still holds (9.2, 9.4).

A failure in 4 to 6 is a reason to add a short re-trigger hold-off after
each rising edge (accept the edge at once, ignore further rising edges for
about 2 ms), which keeps 1 ms triggers and rejects chatter; record it in
journal/D-019 before changing the code.

### 9.3b — Outputs into inputs (loopback)

Patch output A into CV1 with a short cable, then:

```sh
cargo probe sweep --out A --in 1            # -3 V to +6 V, 1 V steps
```

Each row is a level held on A, the mean reading of CV1 over 200 ms after
50 ms to settle (`--average-ms`, `--settle-ms`), their difference and the raw code. The difference is
the error of both paths together. For indication only, the one module
measured so far showed a few tens of millivolts with the factory
calibration and about ten after the wizard (9.4); record this module's own. Repeat for B,
C and D into their own inputs (`--out B --in 2`, …), which also checks the
channel order of the outputs. Nothing is held once the command ends,
whether it finished or failed.

### 9.3c — Ratchet (trigger bursts)

Open `RATCHET` from the app menu (journal/D-032). Patch output A into `TR2`
and output B into `TR3`, and a clock (or the left encoder's click) into `TR1`:

```sh
cargo probe triggers --seconds 10
```

With the defaults (`MODE FIRST`, 4 repeats, 100 ms, `SHAPE 0.0`, `PROB
100%`, `PASSTHRU ON`) and one trigger every second on `TR1`: `TR2` counts one
edge per trigger, `TR3` five, 100 ms apart (to a tick). With `SHAPE -1.0` the
gaps read about 100, 80, 63, 50 ms, with `+1.0` 100, 126, 159, 200. `MODE
SPAN` with `SYNC ON` and `SPAN ×1`: the repeats sit within each step, evenly
at `0.0`, crowding towards its end below 0, towards its start above; compare
both modes by ear. Then check `GATE` (repeats only while `TR1` stays high),
`PASSTHRU OFF` (four edges on `TR3`), `PROB 50%` (about half the repeats, on
their places), and an input (journal/D-035): click the right encoder on
`FIRST`. The page takes the whole screen, its frame's top edge reading `FIRST`
and the interval. Turn the source to `CV2` and, a line below, `MODE` to
`ADD`, then put a volt on `CV2`: at the right, `IN` and `OUT` rise to +1 V, the
top edge shows the interval halved (and so do the repeats once the page is
closed, by the left encoder's click), and at the bottom the cursor leaves the
stroke that marks the panel's 100 ms. On the line `--`, turn the right encoder to `MULT`
(a new `--` appears below): the line is lit from end to end, an arrow before its
value, which `MODE` and a `CV` do not have. Click it: the value alone is lit, the
arrow now pointing up and down; turn it
to `x0.50`: `IN` still reads +1.0, `OUT` +0.5, the interval about 71 ms. The line
of `OUT` does not come down with it: each has its own scale, fitted to it, and a
steady level that is turned goes one way, then jumps back as its scale moves on.
Click the left encoder: the whole line is lit again, the page still open.
On the next line, `MAX` at +0.50V: still about 71 ms whatever the volt
above. Turn both back to `--`, the lines closing up, and `MODE` to `MULT`
(with 5 V on `CV2` the interval stays 100 ms; with 2.5 V, 50 ms); the main
screen shows `100 MS *CV2`, and with `SET`, `=CV2` alone. Fill the four
operations: no fifth line is offered, the list shows three of them and scrolls
to the fourth, the bar at its left following. Then, none left and back to
`ADD`, put an LFO on `CV2` and reopen the page: its wave enters from the right
and fills the width in 4 s, its lowest and highest level written over it. It
fills the height too: all of it but a row or two for an LFO over the inputs'
whole range, at least half for one that swings over a volt, and so does `OUT`
whatever `MULT` or `ADD` you give it, as long as it swings over a volt itself
(reopen the page after changing the LFO's level: the scale narrows only 8 to
16 s later). Slow the LFO down to a cycle of 6 s: once the first is over, the
scale, which the dotted 0 V line shows, stays put. A steady level is a still line about the middle, up to a
quarter of the height off it: note if it trembles or jumps.
Add `MAX` at +1.00V: the crests of `OUT` are cut flat, its highest level reads
+1.0. Halve the LFO's level (or change its waveform to a narrower one): within
4 s the levels of `IN` follow. With a trigger of a few milliseconds in place of
the LFO, every pulse shows, one column wide, or two when it falls across their
edge. Turn `SRC` to another input: its trace starts alone, at its own level,
with no stroke down to 0 V. On `WEAVE` too the trace fills the
width (its steps share the memory the trace is kept in). Say whether the traces
and their levels read at a glance on the module's screen. Note the readings at the LFO's extremes: the inputs read about
−3.3 V to +6.7 V with the factory calibration, so a wider LFO is clipped
there before any operation. With a
steady clock on `TR1`, the title bar shows its rate (120 BPM for a trigger
every 500 ms); set `SYNC ON` and `FIRST` to `/4`: the repeats on `TR3` come a
quarter of the clock's period apart from the second trigger on. On the
timeline, a dotted line marks where the next trigger is due: with a clock
faster than the burst, the repeats past it are drawn short and are indeed
cut on `TR3`. While a burst runs, the timeline shows it: a playhead
moves above it, the triggers sent turn bold, and with `PROB 50%` the
dropped repeats shrink to a dot. The scroll bar left of the settings shows
which of the two pages is on screen. If `TR2` and `TR3` count nothing, the 5 V triggers do not cross the inputs' threshold: note it, it
decides whether the trigger level has to change.

### 9.3d — Fast DAC and shared bus (journal/D-033, lot 7a)

The DAC's chip select is the SPI controller's own (PCS0) and the DAC runs at
22 MHz; the OLED runs at 22 MHz too, or at 8 MHz with
`cargo xtask flash --features oled-spi-8mhz`. With each firmware:

1. The screen draws normally on every applet (no garbage, no frozen rows),
   including after a minute of turning the encoders.
2. The output levels are right: repeat 9.3b (`cargo probe sweep`) on the
   four outputs, and `cargo probe out` at −3, 0 and +5 V with a multimeter.
   A shift or a jump means the DAC took bytes meant for the OLED.
3. Open `SCOPE` (it copies `CV1` to all four outputs) with an LFO on `CV1`,
   then `cargo probe stats`: the `audio` stage waits for the DAC's burst
   of four words at 22 MHz; record this module's value.

Keep the default if all three pass; otherwise note which failed and keep
`oled-spi-8mhz`.

Results on the TLM module: journal/D-033 (revision of lot 7a) and
`docs/plan/avancement/etape-7.md`.

### 9.3e — Audio path (journal/D-033, lots 7c and 7e)

From this firmware on, the DAC is written by DMA at 47 619 Hz and an
interrupt computes the samples and sends the screen; the 1 kHz loop no
longer touches the bus. `cargo xtask flash`, then:

0. The boot log has `audio at 47619 Hz, DAC by DMA`, then a 50 ms check
   timed on the cycle counter: interrupts and DAC bursts with their rate
   (about 47 600 a second each), screen chunks and releases (none yet: the
   engine has drawn nothing), the interrupt's mean and longest duration, the
   shortest and longest period, the NVIC line and the DMA's error status.
   No burst means the DMA is not triggered; no interrupt, that its line or
   handler is wrong. At tick 3 000 a second line counts what happened since
   the boot: interrupts, bursts, chunks, releases and frames; chunks without
   releases mean LPSPI4's frame-complete interrupt does not run.
1. The splash plays and every applet draws normally, as in 9.3d step 1,
   `TONE` included: it writes the DAC every period, which is what showed
   the OLED taking DAC bits when a transfer's end was misread.
2. `cargo probe stats` on `DIAGNOSTIC`, then on `TONE`:
   * `audio_period`: mean 21.0 µs, max under twice that — it times the
     interrupt's entry, the DAC being written by DMA at the timer's
     instants;
   * `audio`: the interrupt's own time; record mean and max with `TONE`
     (four channels written each period) and with `DIAGNOSTIC` at rest (no
     DAC words);
   * `frame`: well under 20 ms (one frame drawn every 20 ticks);
   * `period` still 1 000 µs on average and `tick` + `sample` + `usb`
     well under a period: the loop keeps its rate with the interrupt
     taking its share.
3. The outputs are right: 9.3d step 2 again (`cargo probe sweep`,
   `cargo probe out` with a multimeter).
4. Settings: `SETUP` → `SAVE` still saves (toast); `TONE` plays on while
   the screen is open, and the save at most cuts it for a few milliseconds
   (journal/D-026, revision of 2026-12-04).
5. `TONE`, by ear then with a tuner on the sine (A): every note from C1 to
   C8 sounds at its own pitch, C5 and above included. Inputs unplugged, the
   sine is clean (no input at start). Give `NOTE` `CV1` (right encoder's
   click, the source to `CV1`, `ADD`): a volt raises the pitch an octave, the title
   row's note an octave up, its cents unchanged.

Record the values; with `oled-spi-8mhz`, repeat 1 and 2 (`frame` longer).

Results on the TLM module: journal/D-033 (revisions of lot 7e and of the
step's end) and `docs/plan/avancement/etape-7.md`.

### 9.3f — Supersaw (journal/D-037, lot 8c)

`SUPERSAW` from the app menu, A (and B) into a mixer or headphones amp:

1. `cargo probe stats` in `SUPERSAW`, just after a restart (the profile
   counts from the splash): `audio` mean and max, at A2 and at C8 with
   `DETUNE` at 100 %; the interrupt must stay well under its 21 µs period.
2. By ear from C1 to C8 at `DETUNE` 0, 50 and 100 %: no click, no tone that
   does not follow the note (aliasing).
3. `STEREO ON`: A and B differ, the field widens; `OFF`: the same on both.
   `SHAPE` from 0 to 100 %: from a sawtooth to a hollow square, about as
   loud all the way, no click as it turns. At `SHAPE` 100 %, `WIDTH` from
   50 down to 5 %: from the square to a thin, nasal pulse, about as loud.
   `LEVEL` is on the second page.
4. Inputs unplugged, `DETUNE` at 100 %: the seven bars stay still (an input
   nobody assigned moves nothing), and the pitch too. Give `NOTE` `CV1`
   (right encoder's click, the source to `CV1`, `ADD`): a volt raises the pitch
   an octave (the header's note an octave up, its cents unchanged); a tenth
   of a volt, 120 cents (`A2 + 0c` becomes `A#2 +20c`). Assign `CV2` to
   `DETUNE` (right encoder's click, the source to `CV2`, `ADD`): a volt adds 20 %:
   the line shows the
   panel's `60%` and `+CV2`, the submenu's top edge the `80%` played. Assign an envelope on `CV4` to `LEVEL` with `MULT`: A follows it.

Before the module, `cargo run -p oc-core --example aliasing --release -- <dir>`
gives the folding, the clipping and the difference from an ideal supersaw,
and WAVs to listen to (journal/D-037).

Results on the TLM module: `docs/plan/avancement/etape-8.md`.

### 9.3g — Supersaw's cost on the module (journal/D-039)

`SUPERSAW`, A into a mixer or headphones amp:

1. `scripts/profile-supersaw.sh` (or `cargo probe stats`) just after a
   restart, in three cases: **A**, A2, `DETUNE` 0 %, `NOTE` without an input
   (its source at `NONE`); **B**, C8, `DETUNE` 100 %, `NOTE` without an
   input (the worst case per sample: the `PolyBLEP` correction runs on about
   2 f / fs of the samples of each voice); **C**, as B with a fast LFO or
   noise into `CV1` on `NOTE` (`ADD`), so the parameters change every tick.
   Read `voice` (one sample) and `voice_params` (taking new parameters,
   case C), not `audio`: the interrupt spins until the DAC's burst echoes,
   so `audio` measures the burst and hides the computation; and `publish`
   for the preparation (journal/D-040). Compare a page of
   the applet with the same page: `render` depends on it.
2. By ear, from C1 to C8, `SHAPE` and `WIDTH` across their course: no
   zipper noise on a moving CV, no pitch drift at low notes.
3. Before the module, `cargo run -p oc-core --example aliasing --release`:
   the folding, and the difference from an ideal supersaw at every note.

Results on the TLM module: journal/D-039 (revisions of 2026-11-21),
`docs/plan/avancement/etape-9.md`.

### 9.3h — Output noise floor against the millivolt (journal/D-041)

What decides whether the outputs need a unit finer than the millivolt: the
module's own noise floor, against the rounding to the millivolt (about
0.29 mV RMS, 68 dB under a 1 V peak sine over 0 to 23.8 kHz).

1. `TONE`, output A (sine), into an audio interface whose own floor is at
   least 15 dB under what is measured, through an attenuator if its input
   cannot take ±1 V; record at 48 kHz or more, a few seconds per case.
2. Note A5 (880 Hz, no simple ratio to 47 619 Hz), level 1 V, then 100 mV
   (the lowest step), the interface's gain the same for both.
3. Spectrum of each: everything but the fundamental, over 0 to 23.8 kHz,
   against the 1 V sine's fundamental (its RMS is 0.707 V), and the same
   for the 100 mV case.

Reading: a floor about 68 dB under the 1 V sine, the same in volts at
100 mV, is the rounding: B or C of D-041 gain up to about 17 dB. A floor
clearly higher is the analog stage's: the millivolt is enough for audio.

### 9.3i — Melody (journal/D-047)

Open `MELODY` from the app menu (`SEQUENCE`). Patch a clock into `TR1` (a
second slot running `RATCHET` routed to a free jack and patched back, or an
external clock), output A into a tuner or an oscillator's V/oct, B and C
into two more oscillators or a multimeter, D into an envelope's gate. What
each setting does: `crates/oc-core/src/apps/melody/README.md`.

1. With `SCALE CHROMATIC` and `CHANGE 0%`, `LENGTH 4`: the same four notes
   loop; on a tuner each is in tune with the note the title shows (within a
   cent: the output rounds to the millivolt, journal/D-041).
2. `SCALE MAJOR`, `ROOT C`: every note A plays is a white key; `ROOT D`: the
   same melody moved into D major. Back to `CHROMATIC`: the first melody.
3. `CHANGE 100%`: every step changes as the clock reaches it; `JUMP NO REP`:
   no step repeats the one before; `JUMP 2`: steps never repeat and move by
   one or two degrees. Back to `CHANGE 0%` and `JUMP OFF`, then the window,
   each heard at once without a clock: `SPREAD` down to 0, the loop narrows
   onto the root, and back up to 24, the same melody again; `CENTER +100%`,
   every note at or above the root; `BIAS +100%`, the notes crowd towards
   the top of the window, its lowest and highest notes unchanged; an LFO
   assigned to `SPREAD` breathes the melody while it plays.
   `SCALE FREE` (after `WHOLE`): `ROOT` reads `--` and does not turn, the
   notes fall between the semitones, and the tuner agrees with the title's
   note and cents (within a cent); `JUMP 1` walks by about a semitone, the
   editor moves a step a semitone a detent. Back to `MAJOR`: the root and
   the melody of before.
4. B and C: with `CHORD TRIAD` on C, about +333 and +583 mV above A
   (E, G); the inversion's arrow ↑ raises the lower an octave (G, E above),
   ↓ lowers the upper (G below, E).
5. `GATE 50%`, a clock every 500 ms: D high 250 ms a step, at 5 V. On the
   routing page, `GATE` to `OFF`: D free and at 0 V; `CH2` to `OFF` and
   `GATE` to `C`: the gate on C.
6. `TR2`: a trigger arms the sequence (`--` in the title, the note held),
   the next clock plays step 01.
7. `CV1` at +1 V: A does not move (no input at start). Give `TRANSPOSE`
   `CV1` in its submenu (right click, the source to `CV1`, `ADD`): from the
   next clock A plays an octave up, `+CV1` beside `TRANSPOSE`.
8. Left encoder click: `EDIT`; turn the left encoder to a step, the right
   one: its mark moves and, when it plays, A follows.
   A short right click silences the framed step (its mark dotted, no gate
   on D when it comes round) and back; a long right press (a second) gives
   it a new note, its gate unchanged.
9. Rhythm: `DENSITY 50%`, about half the steps open D's gate, A holding the
   last note through the others; down to 20 %, the steps still playing are
   among those that played at 50 %. `LEGATO 100%`: D stays high across the clocks, A still moving;
   back to 0 %, the next gate starts after a 1 ms drop an envelope
   retriggers on. `R CHANGE 100%` with `CHANGE 0%`: the rhythm changes each time
   round under the same melody; `R REROLL` and `REROLL` each draw only their
   own.

### 9.3j — Internal routing (journal/D-048)

1. `MELODY` in slot 1, a clock on `TR1`; the focus stepped to slot 2 and
   `SUPERSAW` picked in the menu there; its routing page: no jack left,
   every port `OFF`. On `SUPERSAW`'s screen,
   the right click on `NOTE`, the source turned past `CV4`: `1:NOTE`, then
   `1:CH1`, `1:CH2`, `1:GATE`, and no further: `SUPERSAW`'s own ports, which
   carry sound, are not offered.
   `1:NOTE` picked: the submenu shows `1:NOTE`, `MODE SET` and a line `--`.
   Closed: the row reads `=1:NOTE`, no note of its
   own.
2. `MELODY`'s `NOTE` routed to A, a tuner on A and another on the jack
   `SUPERSAW` is given (route `L` to B, freeing it on `MELODY`'s
   page): the two show the same notes, step by step, with no lag heard;
   `SUPERSAW`'s own `NOTE` no longer matters.
3. `MELODY`'s `NOTE` back to `OFF`: `SUPERSAW` still plays the melody.
4. `MELODY` replaced by `-`: `SUPERSAW` holds its panel note (the
   input reads 0 V: C4), the row `=1:--`.
5. From the host: `cargo probe assign @2 note input=1:note` sets it and prints
   `1:NOTE SET`, `mult=0.5` halves it,
   `input=2:sub` (a sound) is refused; the browser page's
   input list offers `1:NOTE` to `1:GATE` for `SUPERSAW`, and its routing
   table draws each port's pictogram as the module's routing page does (a
   sine for a sound, a staircase for a level, a pulse for a trigger).

6. Internal clock: `RATCHET` in slot 1 on `TR1`, `MELODY` in slot 2, its
   routing page: `CLOCK` turned past `TR4` reads `1:THRU`, `1:BRST`, then
   `MELODY`'s own `2:NOTE` to `2:GATE`. `CLOCK <- 1:THRU`, a clock on `TR1` only: `MELODY`
   steps on each one; `1:BRST`, it steps on every trigger of the burst.
   `RATCHET` replaced by `-`: `MELODY` stops. `RESET` turned all the
   way down reads `OFF`: a trigger on `TR2` no longer resets `MELODY`.
   `cargo probe route @2 clock=1:brst` sets it; `instances` prints
   `CLOCK <- 1:BRST`.

7. A port shaped: `MELODY` in slot 1 clocked, `SUPERSAW` in slot 2, `NOTE`
   on `1:NOTE`, `MODE` turned to `ADD` and an operation `MULT x0.50`: the row
   reads the panel's note and `+1:NO` beside it; the melody is heard around
   that note, its intervals halved.
8. An app on itself: `CONTOUR` alone, `MODEL AD`, `DECAY` about a second,
   a trigger on `TR1`: it plays once. Another, and before its end the routing
   page's `GATE` turned past `TR4` to `1:EOC`: it starts again at each end,
   with nothing on `TR1`.

### 9.3k — The right encoder's long press (journal/D-049)

1. `SUPERSAW` on A, listened to. A short right click opens `NOTE`'s submenu
   on its release, not on the press. Held a second, then released: nothing
   opens, nothing changes on the screen nor in the sound.
2. `MELODY` clocked, into the step editor (left click): a long right press
   draws a note, heard when the step comes round. The same in `NOTES` and
   `WEAVE`.

### 9.3l — Patch file (journal/D-050)

1. A patch set by hand: `MELODY` clocked, a few steps edited, `RATCHET` and
   `SUPERSAW` routed into it. `cargo probe save live.toml`; the file reads
   by name (`[[slot]]`, `app = "MELODY"`, `CLOCK = "2:THRU"`, the steps as
   three arrays).
2. Everything changed on the panel (other applets, steps redrawn), then
   `cargo probe load live.toml`: the screen, the routing pages and the sound
   are as before, the melody included; `cargo probe save` again gives the
   same file. The calibration is unchanged.
3. A setting renamed by hand in the file: `load` says it passed it over and
   loads the rest.

### 9.3m — Acidity (journal/D-051)

`ACIDITY` from the app menu (`SOUND`), A into a mixer or headphones amp, B
into a scope; a gate sequencer on `TR1`, or `MELODY` in the first slot
playing it (`NOTE` assigned to `1:NOTE`, `GATE` plugged into `1:GATE`).

1. Cost: `scripts/profile-acidity.sh` (or `cargo probe stats`) just after a restart, `RESO` 90 %, `DRIVE`
   50 %, notes struck every 125 ms: `voice` with one `ACIDITY`, then with four
   (four slots, each on its own jack); a slide under way (`SLIDE` high) on
   top. The target is under 2.5 µs per voice, and the interrupt well under
   half its 21 µs period with four (journal/D-051). Read `publish` too: a
   setup per tick while a CV moves a setting. The levels held on their bits
   (issue #104, journal/D-039 R7): the same reading with the image built
   from the fix's parent commit, the same patch; `voice` no higher than
   there, both figures written in `docs/plan/avancement/etape-18.md`.
2. By ear: no sound without a gate; a struck note decays as `DECAY` says,
   faster when accented; `ACCENT` 100 % with accents close together: the
   sweep climbs. `RESO` from 0 to 100 %: the bass thins, the peak sharpens,
   and at the top the filter sings by itself, never louder than a few volts,
   never stuck once `RESO` comes down.
3. Slides: `MELODY` with `LEGATO` 50 %: tied steps glide over `SLIDE`'s time,
   the others jump; `LEGATO OFF`: none glides. `SLIDE` high on `TR3`: every
   note glides.
4. `ENV` on B: up to 4 V at the top of each note, 5 V under a full accent;
   the routing page shows it as a CV, `OUT` as a sound. `SUPERSAW` in
   another slot, its `LEVEL` assigned to `ACIDITY`'s `ENV` (`1:ENV` with
   `ACIDITY` in slot 1, `2:ENV` in slot 2): it swells and falls with each
   note, up to 2.4 V at its top, 3 V under a full accent.
   `SHAPE` 100 %, `WIDTH` swept by an LFO on its input: PWM without clicks.

### 9.3n — Rhythm and Notes (journal/D-058)

Each setting is described in `crates/oc-core/src/apps/weave/README.md` and
`crates/oc-core/src/apps/notes/README.md`.

1. `WEAVE` in slot 1, a clock on `TR1`, a pulse a beat; `NOTES` in slot 2,
   its routing page: `CLOCK <- 1:TRG1`, `RESET <- TR2`, `GATE <- 1:GAT1`.
   `NOTES`'s `NOTE` and `GATE` to two jacks, into `SUPERSAW`'s `NOTE` (by
   `2:NOTE`, no cable) and an envelope: the melody of `MELODY` at start,
   note for note (`MELODY` beside it, on the same clock, to compare).
2. `NOTES`'s `NOTE` into an external sample and hold clocked by `NOTES`'s
   `GATE`: no wrong note at the attack, at any tempo up to a clock of
   200 Hz. Same with a quantiser or a digital voice that samples on the
   gate.
3. `WEAVE`'s `DENSITY 40%`: rests, the note held, no attack; on a scope,
   no `TRG1` pulse on a rest and `ACC1` still while `GAT1` is shut; `LEGATO
   100%`: one long gate, the notes gliding under it on a voice that slides
   on a held gate (`ACIDITY`).
4. `VARIATION 100%`, `GRID 1/2`: some steps absorbed; `NOTES` falls behind
   within the pass; a reset on `TR2` brings both back to step 1 (`NOTES`'s
   title's step reads `01` with `WEAVE`'s first played step).
5. `ACCENTS 50%`, `ACC1` on a scope: 5 V from an accented step to the
   next step that plays, 0 V from a plain one, never a level in between;
   held over the rests.
6. `NOTES` alone, `GATE` input `OFF`: a clock on `TR1` gives a gate as wide
   as the clock's pulses on its `GATE` port.
7. `NOTES` at `CHANGE 0%`: its notes repeat; `WEAVE` at `CHANGE 100%` keeps
   drawing: the rhythm still changes.
8. `WEAVE`'s `TRG1` on A and `TRG2` on D, as at start, on a two-channel scope,
   `DENSITY 50%`, `VARIATION 100%`, `GRID 1/16`: at start (`SHIFT`,
   `FACTOR 2` 1) `TRG2` takes `TRG1`'s durations one step later within
   each group, about as many pulses as `TRG1`, its rests elsewhere;
   `MODIFY CONTRAST`, `FACTOR 2` 0: `TRG2` on an even grid, some of its
   pulses between two of `TRG1`'s, the group's first clock for both when
   both play there; `MODIFY FILL`, `FACTOR 2` 0: `TRG2` pulses on every
   step `TRG1` leaves, never with it; `FACTOR 2` 15: on a few of them;
   `FACTOR 3` 0 too, `ACC1` to `OFF` and `TRG3` on C: `TRG2` and `TRG3` the same rests at
   0, other ones at 8. A tempo up to a clock of 200 Hz:
   no step lost but those absorbed less than 2 ms after the last on their
   own port.
9. A clock of 50 % on `TR1`: each `TRG1` pulse as wide as the clock's,
   falling before the next step on every step, the short ones of
   `VARIATION 100%` included; a trigger clock of 1 ms: `TRG1` 1 ms wide.
10. In the editor, a step's duration turned down past one unit: the title
    reads `0/4` (at `GRID 1/4`), the step's column narrows to a pixel, no `TRG1` nor
    `GAT1` on it, the group still ending on the clock; every step of a
    group at `0/4`: the group silent, no bar over it.
11. In the editor, a step clicked round: `ACCENT`, `SILENCE`, `NORMAL`
    from a plain step, then a fourth click gives it back as drawn, at any
    `DENSITY`. `TRG2` on D, `FACTOR 2` 0, `DENSITY 50%`: a step silenced
    for `TRG1` leaves `TRG2` there more often silent, never every time
    across the steps; at `DENSITY 100%` `TRG2` still plays it.
12. The heaviest load (journal/D-073, R13): four `WEAVE` on one
    clock, aligned by loading their patch, each `LENGTH 32`, `GROUP 32`,
    `GRID 1/64T`, `FLOW 60%`, `MODIFY CONTRAST`, `CHANGE 100%`;
    `cargo probe stats --fresh 90`: `render` at most about 150 µs, no
    tick past 1 000 µs. Again under `cargo probe screensaver`: no tick past
    1 000 µs, `present` 1 800 in 90 s (20 frames a second, none dropped).
    Again with an LFO on one instance's `FLOW` input: the slowest tick read
    and compared (a reserve, `docs/plan/roadmap.md`).

### 9.3o — Patches on the module (journal/D-060)

1. Hold `down` one second: the global page lists
   `CLOCK & PARAMETERS`, `PATCH SAVE/LOAD`,
   `PATCH RESET`, `SETUP`, `CALIBRATE`, `SCREENSAVER` and `VERSION`, no `EXIT`,
   and `SETUP` no longer has a `CALIBRATE` line. The left encoder's click
   goes back to the applet from any line. Click
   `PATCH SAVE/LOAD` with the right encoder: eight lines `1 ----` to `8 ----`;
   the left encoder's click goes back to the global page and leaves the slot
   as it was.
2. Set a patch by hand (two applets routed into each other, a CV assignment,
   `MELODY` or `NOTES` steps edited). On slot 1, `SAVE`: `PATCH SAVED`, the
   line reads `1 PATCH 1`; the outputs rest a few milliseconds, no more; the
   USB log reads `patch saved`.
3. Change everything, then on slot 1, where `LOAD` is now the action shown
   first, click: back to the applet, the screens, the routing pages and the
   sound as before, the steps included.
4. `SAVE` on slot 1 again: `SURE?`; a turn of either encoder cancels it, a
   second click writes. `DELETE` asks the same way and empties the line.
5. `RENAME`: the editor shows `PATCH 1` with its first letter in inverse
   video; turn the right encoder and click it to write letters; its click does
   the actions too: `DEL` takes the last letter off, `RENAME` stores the name,
   `CANCEL` leaves it as it was, and so does the left encoder's click, from
   `RENAME` as from a letter.
6. Power-cycle: the boot log reads `patch 1 loaded` and
   the module plays the patch last loaded or saved. With every slot deleted,
   it starts with every slot empty.
7. `PATCH RESET` on the global page, clicked with the right encoder: `SURE?`,
   a turn cancels it, a second click empties every slot (`-`), `PATCH RESET`
   shown on screen; the patch page still lists every patch, and a power cycle loads
   the last one again.
8. With the data cache on (journal/D-067): save a patch, then at
   once, without a power cycle, load it again and list the page; rename,
   delete, save again in the same session. Every line reads what was last
   written: a stale cache line would show the old name or the old patch.
   Then power-cycle and load. Repeat with the settings (`SAVE` on the
   settings screen, 9.5). Step 10 does the same from the host.
9. Listen while saving over a full bank (eight patches, many saves): the
   outputs rest at each save, the audio interrupt resumes after it
   (`cargo probe stats`: `audio` as before the bank split changed,
   journal/D-038, revision of 2026-12-05).
10. From the host (journal/D-060, protocol 15), slot 8 empty:
   `cargo probe slot check --rounds 20` prints `round n/20 ok` twenty
   times and `every step read back what it wrote`, the module playing
   afterwards what it played before; a slot holding a patch is refused
   before anything is written. `cargo probe slot save 7 --name probe`,
   `slots` (`7 PROBE`), `slot rename 7 other`, `slot load 7`,
   `slot delete 7` each print their outcome, the screen showing the same
   toast as the page. Then `cargo probe settings-save`: `settings: Settings(Stored)`,
   `SETTINGS SAVED` on the screen; a power cycle keeps them (9.5b).

### 9.3p — Entropic (journal/D-061)

`ENTROPIC` from the app menu (`SOUND`), A into a mixer or headphones amp and
a scope.

1. Cost: `cargo probe stats` just after a restart, the default patch, then a
   CV moving on `CV2`: `voice` with one `ENTROPIC`, then with four (four
   slots, each on its own jack), `METAL` (six resonators) through a
   resonant `BP`, crushed; `publish`
   under the moving CV (a setup per tick); `update` (the picture's own copy
   and its analysis, 32 samples a tick). Target: `voice` under 1 µs per
   instance, the interrupt well under half its 21 µs period with four.
   `OUT` routed to `OFF` must lower `voice`. The levels held on their bits
   (issue #104, journal/D-061 R7): `voice` with `COLOR` at `SLOPE` 0 and
   with `PRIMES` at `SHAPE` 50 %, then the same with the image built from
   the fix's parent commit; `voice` no higher than there, lower for
   `PRIMES` (fifteen comparisons a sample gone), the figures written in
   `docs/plan/avancement/etape-20.md`.
2. By ear, each algorithm of the bank, `SHAPE` swept from 0 to 100 %:
   `CLUSTER` and `SAWS` from a tone to a beating cloud, `PRIMES` thickening,
   `RING` and `XMOD` metallic, `FM` brightening, `S&H` from steps to glides,
   `WALK` wandering wider, `LFSR` from a buzz to a hiss, `DUST` from clicks
   to pings. No click when a setting moves. `GRIT`: crackle thickening with
   `DENSITY`. The first page shows only what each takes.
3. Filter: `LP`, `BP`, `HP` swept by `CV1` (given to `CUTOFF`, its submenu's
   `MODE` at `ADD`: one volt per octave), `RESO`
   from 0 to 100 %: the peak sharpens to a whistle, never blows up, never
   sticks once `RESO` comes down; the level of a noise stays about even.
4. `COLOR`, `FILTER` at `OFF`: `SLOPE` from `BROWN` to `VIOLET`, the
   names on the way, at similar loudness, darkest to brightest, no click as
   it moves (an LFO on its input); `RATE` down from `OFF`: grainier, then
   pitched steps.
5. The picture: pink lies flat, white rises to the right, the slope tilts
   it as it moves; a held colour shows its levels in steps; a band-pass
   stands as a hill that moves with `CV1`; a `CLUSTER` at `SHAPE` 0 shows
   two bars at the ends of the histogram, `GRIT` one in the middle.
6. The new algorithms: `BAND` follows a V/oct sequence on `CV2`, given to
   `FREQ` with `ADD`, in tune,
   `WIDTH` from a whistle to a hiss; `METAL` at `SUSTAIN` 100 % rings
   without blowing up at any `FREQ`; `CHAOS` from two levels to noise as
   `SHAPE` rises; `VELVET` smooth; `BYTE` with `FREQ` near 8 kHz plays its
   eight formulas. `DIST` on `GRIT` and `COLOR`: `GAUSS` softer, `BINARY`
   buzzing. `CRUSH`: the histogram in steps. `LOOP`: a pitch at its rate.
7. `TRIG` and `DECAY`: a clock on `TR1`, `DECAY` 64 ms: a hat or a snare,
   no click at the strike; `DECAY` `OFF`: the noise plays on.
8. `RAND` on B into a scope: a new level 0–5 V at `RND RATE`, or at each
   `TRIG` at `TRIG`; `ACIDITY` in another slot, its `RESO` on `1:RAND`:
   the resonance follows.

### 9.3q — Recorder (journal/D-062)

1. `RECORDER` in slot 1, an LFO on `CV1`, a gate on `CV2` (`2 KIND GATE`), a
   gate on `TR2`: while it is high the title reads `REC` and the time counts
   up against the take's room (≈ 65.3 s with two voices at 1 kHz); the
   outputs follow the inputs.
2. `TR2` low, then `TR3` high: the title reads `PLAY`, A plays the LFO and B
   the gates as recorded, in a loop; `TR3` low pauses, high goes on.
3. `TR4`: the playback starts again at the beginning of the range.
4. A click on the left encoder: `EDIT`, `START` and `END` in place of the
   settings; turning moves the dotted marks, and the playback stays between
   them; a click on the right encoder plays or stops.
5. `SPEED CLOCK` with a clock on `TR1` while recording, then the same clock
   twice as fast: the playback goes twice as fast; `RATIO /2` brings it back.
6. `SAMPLE CLOCK`: A steps on each clock.
7. A second `RECORDER` in slot 2 reads `MEM BUSY`; replacing the first with
   `-` frees the arena for it.
8. A 30-second take at 1 kHz: `cargo probe stats` shows no tick longer than
   without it, rendering included, as the overview is rebuilt after `STOP`.

### 9.3r — Contour (journal/D-066)

`CONTOUR` from the app menu (`MODULATION`), A (`ENV`) and B (`INV`) into a scope
or voltmeter, a gate/clock source on `TR1`.

1. Models and screen: step `MODEL` through all nine (`ADSR`, `AD`, `DADSR`,
   `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`, `DOUBLE`); the lower
   `128 × 24` band draws each silhouette cleanly, thickens and underlines the
   segment of the selected setting, moves the playhead while running, and shows
   the `GATE`, `ENV` and `EOC` indicators at the right. Beside `SHAPE`, the
   small attack sags at `-100%`, is straight at `LIN`, bulges at `+100%`, and
   follows an input assigned to it. At default `LEVEL`
   `5.0 V`, `ENV` reaches `+5 V` and `INV` reads `LEVEL - ENV` (`+5 V` at rest,
   `0 V` at peak).
2. `MODE`, `TIME` and `RETRIG`:
   * `MODE GATE`: `ADSR` holds `SUSTAIN` while `TR1` is high and releases on
     the falling edge; `DADSR` dropped during `DELAY` cancels silently with no
     `EOC`. `AD` with `ATTACK` at 50 ms, fed 5 ms triggers from a sequencer,
     still reaches `+5 V` on A. Holding the left encoder triggers manually
     without a cable, once per press. The row under `MODE` reads `-`, and
     neither it nor `TIME` moves when turned.
   * `MODE SPAN`: a brief trigger on `TR1` generates a gate of length `SPAN`.
   * `MODE SYNC`: feed a clock into `CLOCK` (e.g. `TR2`), then set `CLOCK`
     back to `OFF` so it follows `GATE`'s cadence; the title bar shows the
     tempo in BPM and the row shows the clock ratio `DIV`.
   * `TIME REL` under `MODE SYNC`, `DIV /1`, `ATTACK` at `50%`: the attack
     lasts half a clock period on a scope, and follows when the clock speeds
     up or slows down; back to `TIME ABS`, it reads milliseconds again.
   * `RETRIG`: `CONT` restarts from the current level with no jump; `RESET`
     returns to rest first; `OFF` ignores rising edges until `EOC` fires.
3. Internal audio VCA and chaining (D-048):
   * Put `SUPERSAW` or `TONE` in slot 2 and assign its `LEVEL` to `1:ENV`
     (`SET`); listen to its output across short (`< 5 ms`) and long
     `ATTACK`/`DECAY` times and note any audible stepping at 1 kHz.
   * Put a second `CONTOUR` in slot 2 with `GATE <- 1:EOC`: the second envelope
     starts on the same tick the first finishes.
4. Two-quadrant CV VCA (`MOD`): patch a bipolar LFO into `CV1`, route `IN` to
   `CV1`, observe C (`MOD`) on a scope — the LFO keeps its sign and its
   amplitude follows `ENV`; setting `IN` to `OFF` turns `MOD` into the gate
   played: under `MODE SPAN` with `SPAN` near 200 ms, a short pulse on `TR1`
   gives C a +5 V gate of about 200 ms on the scope, closing while `ENV`'s
   release goes on.
   With `IN` at `OFF`, assign `LEVEL` to `CV1` (`SET`) and patch a voltage
   into `CV1`: the peak of A follows it, as with the same assignment on
   `CV2`.
5. `VACTROL` under `GATE`: hold a long gate on `TR1` and evaluate the held
   excitation and dual-time-constant decay (`DECAY` + `RING`) musically on the
   module; record whether purely percussive triggering would feel better
   (D-066 § 5).
6. Cost and FlexRAM 10 / 6 (D-038 R16): `cargo probe stats --fresh 6` with one
   `CONTOUR`, then four active instances simultaneously; loop `update` +
   `render` stay well under 1 ms, and `audio` stays at its 21 µs period with no
   clicks or DMA errors.

### 9.3s — Catalyst (journal/D-068)

`CATALYST` from the app menu (`TRIGGERS`), a clock on `TR1` (a sequencer or
`RATCHET`'s source at 120 BPM in sixteenths, gates of about 50 %), A to D
into drum voices or a scope.

1. Defaults: the routing page lists `TRG1`, `ACC1`, `TRG2`, `ACC2` and so on,
   `LOOP` last; `TRG1` is on A and `ACC1` on B, where it stays low (no two
   lanes hit together yet), the others `OFF`. There,
   `ACC1` to `OFF`, then `TRG2` to B, `TRG3` to C and `TRG4` to D, for the
   steps below. Four on the floor on lane 1, lanes 2 to 4 one, two and three
   steps later: A to D fire in turn, a sixteenth each, each gate as long as
   the clock is high. The title reads the step (`01/16` to `16/16`) and the
   tempo; the lanes at the bottom show each hit, the reached step in inverse
   video. A pulse on `TR2` brings the next clock back to step 1.
2. Banks: `BANK MOTHER`, `MODIFY SWAP`: A to D play four on the floor, the
   backbeat, the off-beats and a rock kick, `FOUR ON FLOOR` in place of the
   label `PRIME` (`NUMERIC` 49 reads `TRESILLO`, `EUCLID` 5 `BOSSA NOVA`,
   `EUCLID` 2 `PRIME`, `MOTHER` 30 `NGBAKA-MAIBO`); `PRIME` through the thirty
   patterns; from the 16th on, the shorter and odd-length ones (4 to 12
   steps) drift against the 16-step ones and meet again. `BANK EUCLID`: `PRIME` 1 to 15 adds a hit at a time over 16
   steps. `BANK NUMERIC` with `PRIME` at 72: `PRIME` comes down to the bank's
   size when `BANK` changes.
3. `MODIFY MULT`: `FACTOR 2` at 1, 3, 7 slides lane 2 later without wrapping;
   at an even value, lane 2 keeps step 1 and gains scattered hits.
   `MODIFY MASK`, `BANK NUMERIC`, `PRIME 72`, every `FACTOR` at 0: lanes 1
   and 2 play the pattern, lane 3 only its hits on steps 1–4 and 9–12, lane 4
   on steps 1–2 and 13–16.
4. Accents: `ACCENT PREV` in the `MOTHER`/`SWAP` groove above; on the
   routing page, `TRG4` to `OFF`, then `ACC2` to D: D fires on the backbeat's first hit of each bar only (it meets four
   on the floor; the next is plain). The lanes show the accented hits as full
   bars. `ACCENT OFF`: D stays silent.
5. Internal clock: `NOTES` in slot 2, `CLOCK <- 1:TRG3`, `RESET <- 1:LOOP`,
   which no jack gets: `NOTES` moves on lane 3's hits only and returns to
   its first step with `PRIME`'s.
6. CV: assign `FACTOR 1` to `CV1` (`SET`) and sweep 0 to 5 V: lane 1 walks
   through the sixteen factors, three a volt. `PRIME` on `CV2`: ten patterns
   a volt, held within the bank.
7. Cost: `cargo probe stats --fresh 6` with one `CATALYST` and three other
   instances; the loop's `update` + `render` stay well under 1 ms, `audio`
   unchanged.

### 9.3t — Screensaver (journal/D-070)

A patch of several applets playing (outputs into a scope, clocks on the
trigger inputs), the screensaver started over it.

1. Hold `down`, pick `SCREENSAVER` with the left encoder, click the right one: the still's
   gourd, its liquid and the fire, moving smoothly at 20 frames a second, no
   tearing, no band out of step. The outputs and their timing on the scope do
   not change from what they were under the applet's screen.
2. Press each button in turn (`up`, `down`, the left switch, the right
   switch), each from the screensaver: the applet's screen comes back, the
   press doing nothing else (no focus moved, no submenu, no page). Hold a
   button a second: the same, no long-press action. Turn each encoder a
   detent, then a quick turn of several, each from the screensaver: the
   applet's screen comes back, the turn doing nothing else (the same line
   picked, the same values); a turn after a short pause reaches the applet.
3. Its cost: with the screensaver on, `cargo probe stats` over 30 s. Record
   `render` (one step a tick, 49 of the 50 ticks between two frames), `tick`
   and `period`, mean and maximum, beside the same patch under the applet's
   screen. Expect `tick`'s maximum under the loop's period (1 000 µs) and
   `period`'s maximum near it: no late tick. Then four `SUPERSAW`
   (`INSTANCES=4 scripts/profile-supersaw.sh`, noise into CV1 and CV2), or
   the heaviest patch at hand, the screensaver started by
   `cargo probe screensaver`, then `cargo probe stats --fresh 60`: `tick`'s
   maximum under half the period (435 µs on 2026-12-18, `render`'s 390 µs),
   `period`'s maximum as without the screensaver, and no audible glitch.
4. `SETUP`'s rotation on, then the screensaver: the picture upside down,
   whole, never garbled; the same with a column shift.
5. `cargo probe screensaver` over an applet's screen: the screensaver as from
   the global page, any button stopping it; over `SETUP`, the probe answers
   `busy` and the settings screen stays.

### 9.3u — Mortar (journal/D-072)

`MORTAR` from the app menu (`SOUND`), A into a mixer or headphones amp,
triggers on `TR1` (a sequencer, or `CATALYST`'s `TRG1`), accents on `TR2`.

1. Defaults (`808`, G1, `DECAY` 0.8 s): each trigger a round kick on A, no
   click on a retrigger, silent between hits. The picture under the settings
   is the hit's outline; a playhead crosses it as each hit plays, solid when
   `TR2` was high.
2. Models: `909` with `SWEEP` 30 ST and `BEND` 10 ms, a hard attack with a
   noise click; `FM` with `TONE` from 0 to 100 %, round to metallic. `TONE`
   on `808` with `CLICK` 50 %: a dull thump at 0 %, a tick at 100 %.
   `ACOUSTIC` with `TONE` 100 %: a skin's ring that dies into the body;
   `HARD` with `TONE` 100 %, a buzzing, folded kick; `LAYER` with `TONE`
   from 0 to 100 %, the punch climbing from one octave to four above the
   sub; `SIMMONS` with `CLICK` 50 % and `TONE` 100 %, a falling "pew".
   `BASS` with `DECAY` 2 s, `NOTE` moved between hits by a sequencer's CV
   (`MODE` at `ADD`, or its notes are counted from C4): each hit glides from the last pitch; after a pause, it starts on its own.
   `RESONANT`, `DECAY` 2 s, triggers at 16 Hz: the hits swell rather than
   restart, never past `LEVEL`.
3. `DECAY` 20 ms to 4 s; `SWEEP` 0 to 48 ST: the picture redraws within a
   few dozen milliseconds of each change, its cycles widening at short
   decays.
4. Accent: `ACCENT` 100 %, accents every other hit: the plain ones half as
   loud. A scope on A: no peak above `LEVEL`, `DRIVE` and `CLICK` at 100 %
   included.
5. Three drums: `CATALYST` in slot 1, its `TRG1` and `ACC1` routed `OFF` on
   the routing page (other instances still read them); three `MORTAR` in
   slots 2 to 4, `OUT` on A to C, `TRIG` on `1:TRG1`, `1:TRG2`, `1:TRG3`:
   three lanes of kicks, in time with the clock.
6. Cost: `cargo probe stats --fresh 6` with one `MORTAR`, then four, on
   `SIMMONS` (the costliest per sample) then `HARD`: `voice` under 2 µs per
   `MORTAR`. Then the four drawing without rest: on each, an
   LFO (`CONTOUR` in `CYCLE`, or a module's LFO on `CV1`) assigned to `TONE`:
   the loop's `update` + `render` under 1 ms. A `TONE` that moves no longer
   blanks the picture: each drawing completes, then the next follows. The
   screensaver started over them (`cargo probe screensaver`): `tick`'s
   maximum under 1 ms, no audible glitch.
7. A patch saved with `MORTAR` in a slot, a few hits played, then the patch
   loaded again (`PATCHES`): no kick at the load, the next trigger plays.
   `LEVEL` under a fast LFO (`Mul`) during a long hit: no 1 kHz buzz.

### 9.3v — Shared sources (journal/D-074)

1. The internal clock: `RATCHET` in slot 1, `BRST` on A, a scope on it. Its
   routing page (long `up`): `CLOCK` turned past `TR4` reads `CLKx1`, then
   `RST`. On `CLK`, a line `RATIO x1` comes under the row, an elbow tying it
   to that row, gone again on `RST`. The left encoder's next detent picks it;
   turned to `x4`, A gives eight bursts a second, with nothing plugged into
   `TR1`.
2. The clock's page from there: the right click on the row opens `CLK`; `BPM`
   turned from 120 to 60 halves what A gives as it turns. The left click
   comes back to `RATCHET`'s routing page, the same row picked, and another to
   its screen, no burst fired. The same page from a long `down`,
   `CLOCK & PARAMETERS`, a right click on `CLK`: its left click goes
   back to `CLOCK & PARAMETERS`, then to the global page.
3. An external clock: a square wave at 2 Hz on `TR1`, `SOURCE` on `TR1`,
   `PPB` 1: the scope shows four bursts a period, the first on the edge.
   The wave unplugged: A stops within four periods; plugged back, it starts
   on an edge. The wave's rate moved slowly between 1 and 4 Hz for a minute:
   still four bursts a period.
4. Phase and reset: `MELODY` in slot 2 on `CLKx4`, `RATCHET` on `CLK`;
   `RESET` of the clock on `TR2`, `MELODY`'s `RESET` on `RST`. A trigger on
   `TR2` in the middle of a beat: both start again together, `MELODY` from
   its first step.
5. No pulse lost: `SOURCE` on `TR1`, a clock at 24 pulses a beat and 120 BPM
   (48 Hz), `PPB` 24, `MELODY` 16 steps on `CLKx4` beside the source's own
   sixteenths on a scope: in phase after ten minutes.
6. A number shared: `MELODY` and `WEAVE` in slots 1 and 2, both on `CLKx4`,
   `LENGTH` of each set to `G1:NEW` in its submenu, the right click there,
   `KIND` on `NUM`, `VALUE` 16, the left click. Both loop over 16 steps;
   `G1` turned to 12 from `CLOCK & PARAMETERS`: both over 12.
7. A gate's length: `ACIDITY`'s `GATE` on `G2`, an `ENV` in `MODE TRIG`, `IN`
   on `CLKx4`, `ATTACK` and `DECAY` at 0: `HOLD` turned from 20 to 100 ms
   lengthens each note, heard, and seen on its port `OUT` with a scope. At
   200 ms, longer than a step, every note is still struck. On the page of
   `G2`, `RATIO` is set in under `IN`, tied to it by an elbow.
8. A modulation made on the spot: `ACIDITY`'s `CUTOFF`, its submenu, the
   input turned to the free cell, `KIND` on `LFO`, `SYNC` on `CLK`, `RATE`
   `/4`: the filter sweeps once a bar; the left click is back in the submenu,
   an operation `MULT` then sets how deep.
9. A CV held, then opened: the clock's `RESET` back to `OFF`, `ACIDITY`'s
   `GATE` on `TR2` and its `ACC` on `OFF`; an external sequencer's CV on CV1
   and its clock on TR2; `NOTE` on `G4`, an `S&H` of `CV1` by `TR2`,
   `TRIG DELAY` at 1 ms: the same notes as `NOTE` on `CV1`, none taken from
   the step before over 200 steps. Then `G5` an `ENV` on `TR2`, `G6` an `LFO`
   with `SYNC` `FREE` at 8 Hz and `G7` a `VCA` of `G6` by `G5`, `CUTOFF` on
   `G7`, `MODE` at `ADD`: the wobble comes and goes with each step, round the
   panel's cutoff.
10. Saved and reached from the host: `PATCH SAVE/LOAD`, `SAVE`, `PATCH RESET`
   (`cargo probe global` lists eight `KIND=OFF`, `cargo probe clock` says
   `120 BPM`), then `LOAD`: both list what they did before, and the module
   plays as before. The same through `cargo probe save shared.toml`, a reset
   and `cargo probe load shared.toml`, with nothing said skipped; `[clock]` and
   a `[[global]]` per cell in use read as their pages do. `cargo probe global
   g1 value=8` changes both sequencers of step 6 at once. The web page's
   *Clock and cells*: the same values, one changed there heard at once, its
   `KIND` changing the settings beside it. A patch saved on the module by
   version 0.8.0 is listed by its name, `MIGRATE` first (9.3w); the
   file that version's `cargo probe save` made of it loads with this one's,
   its names changed and `RECORDER`'s two inputs written as `README.md`
   ("Patches") says, with nothing skipped but what it names.
11. The cost: four apps playing (`MELODY`, `WEAVE`, `ACIDITY`, `CONTOUR`),
   first on the jacks: a clock on TR1 for their `CLOCK`s and `GATE`s, eight
   settings assigned to the CV inputs; `cargo probe stats`. Then the same on
   the shared sources: `CLKx4`, and those settings on the eight cells, an
   `LFO` on `CLK`, an `ENV`, an `S&H` and a `VCA` among them;
   `cargo probe stats` again. The longest tick stays under 1 ms, no tick late,
   no audio dropout; note the difference.

### 9.3w — Version and older formats (journal/D-076)

1. On a module whose settings were saved by a firmware of format 5, flash
   this one: after the splash, a notice `OLDER FORMAT` shows the table
   `SAVED` / `LATEST`, `SETTINGS` `5` and `6` in inverse video, `LATER` at
   the left, `VERSION` at the right. The applet plays behind it.
2. Click the left encoder: the applet's screen, nothing saved. Power off and
   on: the notice again.
3. Click the right encoder: the page `VERSION` in a frame, `O&C Alambic` at
   the left of its top edge and `v` with the version `cargo probe` reports
   at the right; `COMMIT` as the splash shows it, `USB PROTOCOL` as `cargo
   probe` reports; the table: `SETTINGS` `5` / `6` in inverse video,
   `PATCHES` `-` / `3`, or `1` / `3` in inverse video with a patch of format
   1 (journal/D-060) in a slot; at the bottom, `PRESS RIGHT ENC TO MIGRATE`.
4. Click the right encoder: `SETTINGS SAVED`, the row `6` / `6` in plain
   video; the bottom line gone, or, with an older patch,
   `MIGRATE IN PATCH SAVE/LOAD`;
   the boot log at the next start reads `settings: Loaded`, and no notice
   shows unless a patch is older; it shows until that slot is saved over,
   deleted or migrated. The left encoder's click goes to the applet, which does nothing
   with it; nor with the turns and clicks made on the page or the notice.
5. Hold `down`, pick `VERSION`, the last line: the same page; its left click
   goes back to the global page, on `VERSION`. Pick `SETUP`: its title reads
   `SETUP` alone.
6. With a patch of format 1 or 2 in slot 1 (journal/D-060), flash this
   firmware: `PATCHES` lists slot 1 by its name, `MIGRATE` first; a click
   asks `SURE?`, a second shows `PATCH SAVED`, the patch playing unchanged;
   the action is now `LOAD`, and `VERSION` reads `PATCHES` `3` / `3` once no
   other slot is older. `LOAD` plays it as the firmware that wrote it did,
   but for the names `README.md` ("Patches") lists.
7. Formats too old (journal/D-077), on a module whose settings
   are of format 5 and a slot of format 1 again (flash v0.8.0, save the
   settings in `SETUP` and a patch, as before step 1): flash the firmware
   built with `cargo xtask flash --no-default-features`: the notice, then `VERSION` with
   `SETTINGS` `5` / `6` and `PATCHES` `1` / `3` in inverse video, and
   `TOO OLD: SAVE IN SETUP` at the bottom; the right click does nothing, the
   module runs on the defaults; the slot reads `????`. Flash this firmware
   again, without saving: the settings and the patch come back.

### 9.4 — Calibration

This step measures how far the module is from the factory calibration, then
calibrates it with the wizard (`README.md`, *Calibration wizard*;
journal/D-026, D-027). Measure with the red lead on the jack's tip and COM on
its sleeve, so the sign reads directly.

1. In **ZERO** mode (tap the left encoder on the module until the mode row
   reads `ZERO`), measure all four CV outputs with a voltmeter. They should
   read close to 0 V; note the actual offset error on each channel.
2. In **OFFS** mode, turn the right encoder to set a known offset (the
   screen shows it in volts) on the selected channel and measure the actual
   output voltage. Repeat at a few points across the range (e.g. -3 V, 0 V,
   +3 V, +6 V) to derive the real gain, not just the offset.
3. Compare against the values already fed into the module for the inputs
   (9.2, step 5) the same way, at a few known input voltages.
4. Record the offset and gain error of each channel, then run the wizard
   (`CALIBRATE` on the global page, or hold the left encoder switch at
   power-up): each output at −3 V and +5 V,
   the inputs unplugged for the zero, an output patched into `CV1` for the
   gain. Repeat points 1 to 3: the errors must now be within a few millivolts.
   Never edit `Calibration::FACTORY` for one module: it is the reference
   firmware's default for every module. Power-cycle: the calibration must
   still be in force (the USB log reads `settings: Loaded` at boot).

### 9.5 — Encoders and buttons

1. Turn the left encoder: the selected channel indicator (`>`) must move
   across the four channels and wrap at the ends, matching
   `turning_the_left_encoder_selects_a_channel_and_wraps_around` in Level 1.
2. Turn the right encoder: the offset must change by 100 mV per detent and
   saturate at the output limits rather than wrapping (Level 1:
   `the_offset_saturates_at_the_output_limits`).
3. Click the right encoder: offset returns to exactly 0 V, at the release.
4. Tap the left encoder: mode cycles `OFFS → RAMP → ZERO → OFFS`; hold it
   one second instead: the trigger counters reset. `up`/`down` are counted
   but leave the mode alone (journal/D-046).
5. In **RAMP** mode, confirm on a scope or by ear (through a VCA/audio
   interface) that the four outputs are a saw wave roughly a quarter-period
   apart, per Level 1's `the_four_ramp_channels_are_a_quarter_period_apart`.
6. The switches' roles (journal/D-075): `CONTOUR` in a slot,
   `ENV` on A, a scope on it. The right encoder's click on `ATTACK` opens its
   submenu, the left one's closes it. Open the app menu, the routing page, then
   the global page, and leave each with the left encoder, held half a second as
   it closes the page: A stays at rest. Pressed again on `CONTOUR`'s screen, it
   opens the gate.
7. The encoders' chord (journal/D-075). `RATCHET` in a slot: hold the
   left encoder, then the right one too, then let both go: the global page
   opens, and no burst fires; the left click goes back to `RATCHET`. The
   right one first: the same. A click of the left one alone fires the burst
   at its release. In `SETUP`, `ENC CHORD` walks `ROUTING`, `GLOBAL`,
   `CLOCK&PARAMS`, `SCREENSAVER`, `PATCHES`: saved on each, the chord opens that page
   (the screensaver at once), and the left click leaves it for the app. The
   chord made again on that page, either switch first, opens nothing and
   leaves it as the left click does, or wakes the screensaver: no burst, no
   submenu on `RATCHET`. On `PATCHES`, a slot holding a patch picked, the
   right one first loads nothing.

### 9.5b — System settings

1. Hold `down` one second: the global settings page opens (journal/D-054),
   the app still playing; hold it again, it stays open, and the left click
   closes it (journal/D-075); the app menu no longer lists `SETUP`. Open the page again and click the right encoder on
   `SETUP`: the settings screen opens and the app keeps playing behind it
   (journal/D-026, revision of 2026-12-04). `SAVE` may cut the outputs for
   a few milliseconds while it writes the flash, no more.
2. On `CONTRAST`, turn the right encoder: the panel brightens and dims at
   once. On `SCR ROTATE`, one detent turns the whole picture upside down; on
   `SCR SHIFT`, the picture moves sideways one column per detent.
3. On `ENC LEFT`, reverse the left encoder, then click it there: the global
   page is back, and nothing is kept. Do it again, and click `SAVE` with the
   right encoder: in the diagnostic applet (picked from the
   app menu) the left encoder
   now moves the channel selection the other way, the screen shows
   `SETTINGS SAVED` for a second and a half, and the USB log prints
   `settings saved`. Power-cycle: the setting is still there, and the boot
   log reads `settings: Loaded`.
4. Power-cycle holding the left encoder switch until the splash screen ends:
   the calibration wizard opens, and stays open as the switch is let go; a
   click of it then goes to the applet. From `CALIBRATE` on the global page,
   step to output A's −3 V and turn the right encoder: the left one's click
   asks, `PUSH L AGAIN TO LEAVE`, a turn stays, two clicks in a row go back to
   the global page, the output as before. Power-cycle holding `up` + `down`: they
   open in `SAFE MODE`, upright and with the encoders as wired, and the app
   menu does not open.

5. A module never set up starts with `TRIG DELAY` at `1.0ms` (journal/D-055).
   Settings in format 6 are read, and those of format 5, `ENC CHORD` at
   `GLOBAL`, by default (journal/D-028, D-077): a module
   updated from v0.8.0 keeps its calibration, and the boot log reads
   `settings: Loaded`; one last saved by an older firmware starts on the
   defaults, calibration included, until calibrated and saved again.

6. **Encoder acceleration** (journal/D-059). In `TONE`, `NOTE` (85
   values): a quick spin of the right encoder crosses the range in a turn
   or two, a slow turn moves a semitone a detent, and slowing down mid-spin
   gives single steps at once. `LEVEL` (31 values) and any list of names
   (`MELODY`'s `SCALE`, an input's source) move one value a detent however
   fast; the value of an input's `ADD` accelerates. With
   `ENC ACCEL` at `OFF`, every detent is one step; at `4`, a spin is faster than
   at `1`.

7. Sector rotation and power cuts during a save: see 9.5c, which automates
   both.

### 9.5c — Settings flash under stress (test firmware)

The settings store adds each save after the previous one and erases one of
its four 4 KiB sectors only when it has to reuse it, so the flash wears
evenly. That rotation (sectors filling, being reclaimed, erased) only shows
after dozens of saves, and a power cut only matters in the milliseconds of a
write or an erase: neither is practical by hand. A test firmware does both.

1. Calibrate and save first (9.4), so there is something to lose.
2. `cargo xtask flash --features settings-stress`. At power-up it saves the
   settings 300 times, alternating them with the contrast one step off, reads
   each save back, and shows progress (`STRESS OK 120/300 9 ERASES`). The
   last save restores the settings as they were. Each batch of ten saves
   runs with the outputs at rest (9.5d, point 4).
3. The result stays on screen for 3 s, then `SETTINGS SAVED` (or
   `SAVE FAILED!`) shows over the splash, and the USB log, read from the
   boot, ends the run with `STRESS OK 300/300 n ERASES`. Pass: `OK`,
   `300/300`, and `n` above a dozen (the sectors were reclaimed).
4. Power cut: power-cycle; the run starts again; cut the power while it is
   counting, at any moment. Power up again and let the run finish: it must
   pass, its first load having found the settings (a failed load would leave
   the defaults and show as a calibration lost in step 5). Repeat a few times
   at different moments.
5. **Reflash the normal firmware** (`cargo xtask flash`): the stress build
   rewrites the sectors at every power-up. The module must start with the
   calibration of step 1 (`settings: Loaded` in the boot log; the contrast may be one step
   off if the last cut landed between two saves).

### 9.5d — Flash work beside the audio path (journal/D-033, issue #81)

Every call to the boot ROM's flash driver masks the interrupts, reads
included, and a read that finds a save cut by a power loss repairs it,
erasing. The start-up loads the settings and the last patch before the
audio path starts; a save rests the outputs and pauses the DAC's DMA first,
its wait bounded by a millisecond (`oc_drivers::wait`, tested on the host).

What tells this firmware from the one before (issue #81) is the **order of
the boot log**: the line `settings and patch loaded in N us, n sector
erases` comes before the `audio at 47619 Hz` line, where the former firmware
printed `audio at` first and read the flash with the DMA running. N counts
both loads whole: the ROM's `init`, the reads, a repair if any, and applying
what was read. The other points check that nothing regressed; the former
firmware passed them too unless a repair at its boot stalled the bus.

1. Normal firmware, a normal start-up: `settings and patch loaded in N us,
   0 sector erases`, then the `audio at` line. Expect N of a few
   milliseconds; record it in the progress file. The audio line reads
   about 47 619 interrupts and as many DAC bursts a second, `DMA error
   false` (no regression; the same as before).
2. **The start-up window.** A scope on A, single shot, triggered by the
   module's power-up: record the level A holds from power-up to the first
   DAC write (0 V, then the patch), and how long. Not measured yet: the
   DAC's power-on value, by the boot's own comment zero scale, about +6 V
   after the inverting stage; the window is the USB wait (about 1 s) plus
   the boot, and this firmware adds N to it.
3. **A boot that repairs.** Flash the `settings-stress` firmware (9.5c),
   cut the power while it counts, power up again. Its boot log prints
   `settings and patch loaded in N us, n sector erases` before the
   `audio at` line, with `n` 1 or more when the cut fell inside an erase
   or a migration (repeat the cut until it does), and N then tens of
   milliseconds. The order, with `n` at least 1, is the check: the repair
   ran before the DMA started. The audio line reads as many bursts as
   interrupts, `DMA error false`.
4. In that session, during the stress run: the screen shows each progress
   line clean, no stray pixels (an OLED selected while a DAC burst passes
   takes its words as pixels; the former run, without rests, could show
   them). The outputs stay at 0 V; they did before too (nothing is
   published before the loop), so that alone tells nothing.
5. Still in that session, once the run is over and the loop runs (a repair
   at boot, then normal use): `TONE` on A, a square at a low pitch, the
   scope on A; press `SAVE` on the settings screen. The square stops at
   0 V within about 0.1 ms (five periods), stays flat for the save (no
   level held off zero, no fragment of the waveform), then plays on;
   `cargo probe stats` afterwards shows `audio_period` at 21 µs as before
   the save. Then reflash the normal firmware (9.5c, point 5) and repeat
   the `SAVE` there.
6. Throughout, the log never prints `outputs paused without the audio
   interrupt`: on a healthy module the interrupt always confirms the rest.
   Nothing here provokes the timeout (a stopped interrupt); its bound is
   tested on the host only.

### 9.6 — Sign-off

Record the outcome (pass/fail per section, measured calibration values, OLED
controller identified) in the step's progress file
(`docs/plan/avancement/etape-N.md`), and what belongs to this module in
`docs/hardware.md`. Only after
this checklist passes should the module be considered fit for anything beyond
bench testing, and only after 9.4 should the factory calibration be treated
as anything but a starting guess for this module.

**Proves:** the full signal chain — analog front end, GPIO, SPI peripherals,
OLED — works on the actual module, and yields the real calibration.
**Does not prove:** long-term reliability, temperature drift, or behaviour
under Eurorack power-supply noise; none of that is in scope for this plan.

## What is not tested yet

* **9.3t, the screensaver on the module** (journal/D-070): its
  cost (step 3) was measured on 2026-12-18, from the probe, and its picture
  seen on the panel (step 1) the same day, the fire's variants compared by
  eye; the rotation and the column shift (step 4) and the probe's refusal
  over `SETUP` (step 5) are not seen yet. A step put off on a tick an
  applet has loaded is tested on the host only: no patch at hand loads a
  tick that much.
* **9.3o step 8 through the panel** (journal/D-067): the flash writes
  under the data cache were run from the probe (step 10, 2026-12-14:
  `slot check`, 200 rounds; a patch and the settings saved, then read
  back after a power cycle), not through the patch page, which takes the
  same path in the engine and the firmware.
* **The VCV Rack 2 module inside a running Rack instance, systematically.**
  The ABI is implemented and defensively tested (see *VCV Rack ABI
  robustness* above), and the plugin builds against a real Rack SDK and loads
  in Rack (it showed in Rack's module browser, `8bdd9bc`), but there is no
  recorded check of patching cables to it. There is no automated way to do
  that; treat the panel layout, the knob-as-encoder interaction and the
  "Open app menu" context entry in `Alambic.cpp` as unverified until
  someone has. `TONE` played at Rack's sample rate through `oc_engine_audio`
  (journal/D-033) has not been heard in Rack either. The plugin's side of
  Rack's two threads (journal/D-015, R4) is not tested: the C++ is built in
  no CI, so the atomic chord counter and the screen drawing a copied frame
  were only compiled; an autosave while audio applets play has not been
  listened to. The context menu's *Load patches…* and *Save patches…*
  (journal/D-015, R5) were only compiled too: their file
  dialogs, a demo of the browser simulator loaded through them, and Rack's
  undo after a load are not checked.
* **Renode boot smoke test** — dropped as originally specified because the
  firmware drives no UART (every LPUART on pins 0–23 collides with the
  panel, as documented in `crates/oc-firmware/src/main.rs`). journal/D-012
  records the alternatives (USB CDC banner, semihosting, or observing SPI
  writes); none is implemented.
* **The `settings-stress` build.** No CI step compiles it (9.5c, 9.5d);
  check it by hand after a change to the firmware's boot or to
  `stress.rs`:
  `cargo clippy -p oc-firmware --target thumbv7em-none-eabihf --features settings-stress -- -D warnings`.
* **The firmware without its default features.** No CI step compiles it
  (9.3w step 7); its core is tested (`cargo test --package oc-core
  --no-default-features`). Check it by hand after a change to
  `oc_core::formats` or to the stores:
  `cargo clippy -p oc-firmware --target thumbv7em-none-eabihf --no-default-features -- -D warnings`.
* **Choosing the module's port on Windows.** `serialport` 4.10.1 reports a
  port without USB identifiers there for a COM port known only from the
  registry and for a composite device's interface (`MI_xx`) whose parent
  hardware ID it cannot read. The module is composite, so on Windows
  `cargo xtask flash` and `cargo probe` may not recognise it and need
  `--port` (journal/D-016). Not tried on Windows.
* **The browser simulator's worklet paths no gesture reaches**
  (journal/D-064, R2): the gestures dropped after a trap and the greyed
  panel (a trap needs a panic, which no gesture is known to cause), a
  block longer than `MAX_FRAMES` rendered in parts (browsers render 128
  frames a quantum), and the exports called before `memory.buffer` is read
  (no export grows the memory today). The repository has no JavaScript
  test harness; they were checked by reading, and the exports they rely on
  by `oc-websim`'s tests.
* **The browser simulator's files read back by the terminal simulator**
  (journal/D-064). A patches image the page loads (a demo's, which
  `cargo xtask web` writes) starts `cargo sim run --patches` on its patch
  (2026-12-21, `groove`: `WEAVE` and its settings on screen, the status
  `Loaded(PatchSlot(0), Loaded)`). A file downloaded from the page
  (*Download patches*, *Download settings*) has not been given to
  `cargo sim run`, and no settings image at all: both keep the simulator's
  own flash images, so they should read, but nobody has tried.
* **Parts of Level 9.** The DAC8565's simultaneous update has no step yet;
  point 9 of 9.3 and point 8 by ear (issue #42; point 8 was measured)
  have not been run on the module, nor have 9.3h (journal/D-041), 9.3r
  (journal/D-066) and 9.5d; 9.3i, 9.3j, 9.3l, 9.3n, 9.3q and
  9.5b point 6 have (2026-12-06), as have 9.3m (journal/D-051), 9.3o
  (journal/D-060) with point 7 and the empty start, and the probe's flow
  control (journal/D-029), all without a record of each point, 9.3m's cost
  measured and the voice heard; `ENV` shown as a CV and read by another app
  (9.3m point 4) came later and has not been seen there. 9.3c, 9.3k, 9.3n,
  9.3s, 9.3u and 9.3v as they are now, and the gestures of journal/D-075
  (9.3o points 1, 5 and 7, 9.5 point 6, 9.5b points 1, 3 and 4), have been
  run on 2026-12-21 (steps 26 to 28). The browser page's
  routing pictograms are unchecked. The other sections have been, on the TLM
  module; their results are in the progress files of their steps.
* **What the module does with records it did not write** (issue #77): a
  patch slot shown `????` (journal/D-060), a stored calibration replaced
  by the factory one, the wizard's `REFUSED: CHECK DAC` (journal/D-006).
  This firmware writes neither such a patch nor such a calibration, so no
  Level 9 step makes one; the host tests (`oc-core`'s `patches`, `settings`,
  `wizard` and `tests/patch.rs`) are the only check. The wizard's refusal
  could be reached on the module by turning a −3 V point past the +5 V
  one, which nobody has done.

## Continuous integration

`.github/workflows/ci.yml` runs, on every push and pull request: `rustfmt`
check, the dependency policy (`cargo xtask deps`), `clippy` on host crates,
separately on `oc-firmware`, `oc-board` and `oc-realtime` for
`thumbv7em-none-eabihf` and on `oc-websim` for `wasm32-unknown-unknown`,
`cargo test --all-features` on Ubuntu (macOS only
on demand: *Run workflow* with "macos" ticked, because its runners are slow
and expensive),
`cargo xtask build && cargo xtask size && cargo xtask hex`, then
`cargo xtask flash --dry-run` (Level 8: the pre-flash gate on the real ELF,
plus the `.hex` SHA-256 in the log), with the resulting `.hex` uploaded as a
build artefact, and `cargo bench --no-run` to catch
benchmark compilation rot without paying for timing runs on shared runners.
CI covers Levels 0, 0b (its `cargo xtask deps` part), 1, 2, 4, 6, 7 and 8,
plus the VCV Rack ABI robustness tests
(`oc-vcv-ffi` is a default workspace member); Levels 3 (bench timings), 5,
5b and 9, and the C++ plugin build against a real Rack SDK, are manual by
nature — the last needs a downloaded SDK CI does not provision — and are
not, and should not be, run unattended.
