# AGENTS.md — technical specifics of this repository

Facts about *this* codebase that are easy to get wrong by analogy with a
typical embedded or workspace project, and the rules every change must keep.

**This file is the single source of truth for agents** (Claude Code, Junie,
Codex, …). Tool-specific files such as `CLAUDE.md` are local, untracked, and
only point here plus tool-specific notes; anything that matters for the
repository belongs in this file or in a file it routes to, never only in a
tool file (journal/D-001).

## Where to read

| Need | Read |
|---|---|
| Project state, the lots pending | **`PLAN.md`, first** |
| The decisions in force | the index in `journal/README.md` |
| Why a choice was made | `journal/` (ADRs in English; format and index in `journal/README.md`, terms in `docs/GLOSSARY.md`). An entry's fields 1–5 are the decision in force; read its `## Revisions` only for history (`sed '/^## Revisions/q'`) |
| Firmware: build chain, the loop and the audio interrupt, the screen, measuring costs | `docs/agents/firmware.md` |
| What each crate does, which file holds what | `docs/agents/code-map.md` |
| Host tools: flashing variants, probe, browser, VCV Rack, release, benchmarks | `docs/agents/tools.md` |
| Test levels: what runs by itself, what needs a person (the hardware checklist) | `TESTING.md` |
| Reviewing a lot before it closes | `docs/agents/review.md` |
| Memory map, boot sections, reserved flash | `crates/oc-firmware/MEMORY.md` |
| The hardware: principles, data sheets, this module's measurements (French) | `docs/hardware.md` |
| User-facing usage | `README.md`; each applet's guide, `crates/oc-core/src/apps/<name>/README.md` |
| The contributor's overview: code map, everyday commands, the probe's commands | `docs/developing.md` |
| The terminal simulator: its keys, its settings files, its scenarios | `docs/simulator.md` |

## Working rules

* **This file holds rules and routes, never state** (journal/D-001, R7): no
  step number, no "not yet", no list of what works so far. State is
  `PLAN.md`'s and the progress files'; a sentence here that the next lot
  would make false belongs there.
* **Never assume what is not verified.** What is not checked yet, on the
  module or in Rack, is listed in `docs/plan/roadmap.md` ("Réserves
  ouvertes") and, for the verification side, in `TESTING.md` ("What is not
  tested yet"): read them before relying on a path.
* **Read `PLAN.md` first**, then only what the current lot needs:
  `docs/plan/roadmap.md`, `docs/plan/avancement/etape-N.md`. Keep
  `PLAN.md` slim (journal/D-001): one short line per step, and for a step
  in progress its pending lots only. A lot done moves, in the commit that
  ends it, to `docs/plan/avancement/etape-N.md` (opened at the step's first
  lot done), with its measurements; when a step ends, its long summary goes
  to the top of that file and `PLAN.md` keeps one line. A step's plan
  (`docs/plan/etape-N-*.md`) lives only while the step is open: at its
  close, what still holds goes to the ADR, the applet's guide or the
  progress file (measurements, reserves), links to it become
  `git show <hash>:<path>`, and the plan is removed.
* **Architectural decisions go in `journal/` as ADRs** (format in
  `journal/README.md`). From `D-024` on, the ADR is committed *before or
  with* the code it describes, as the first file of that commit. Never start
  an architectural change without its entry; if the implementation diverges
  from a recorded decision, *revise* that entry (status `adopted, revised`,
  a dated `Rn` under `## Revisions`, fields 1–5 updated to the text in force;
  format in `journal/README.md`) rather than opening a new one. A line names
  its new entries and revisions provisionally, numbered when it lands (see
  "Parallel work"); a number on `master` is final and never reassigned.
  Keep the index in `journal/README.md` current: it is the one list of the
  decisions in force. An assistant plan that carries an architectural decision
  must be tracked by git.
* **Language**: working docs (`PLAN.md`, `docs/plan/`, `docs/hardware.md`)
  in French; code, comments, commit messages, `README.md`, `AGENTS.md`,
  `docs/agents/`, `docs/simulator.md`, `docs/developing.md`,
  `TESTING.md` and `journal/` in English, the journal's terms
  from `docs/GLOSSARY.md` (journal/D-001, D-063).
* **Measurements** go in `docs/plan/avancement/`, not in this file or its
  annexes.
* **A lot starts from its acceptance tests** (journal/D-001, R6). In the
  step plan, each lot's "Fait quand" says how each criterion is checked: by
  a test, named, or, for what only the module can show, by a step of
  `TESTING.md`'s Level 9 with the value to expect. The tests come first in
  the lot's commit: written, run once to see them fail for the reason the
  lot addresses, then made to pass by the code.
* **Definition of done**: a lot is done only when its acceptance tests pass,
  it has been reviewed (below), and the CI commands pass locally
  (journal/D-001, D-017):

```sh
cargo fmt --all -- --check
cargo xtask deps
cargo xtask adr check
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --package oc-firmware --package oc-board --package oc-realtime --target thumbv7em-none-eabihf -- -D warnings
cargo clippy --package oc-websim --target wasm32-unknown-unknown -- -D warnings
cargo test --all-features
cargo test --package oc-core --no-default-features
cargo clippy --package oc-core --all-targets --no-default-features -- -D warnings
cargo xtask build
cargo xtask size
cargo xtask hex
cargo xtask flash --dry-run
cargo bench --no-run
```

  `cargo xtask ci` runs exactly these, in order, from one list
  (`xtask/src/ci.rs`); `.github/workflows/ci.yml` replays them, and
  `xtask/tests/ci_steps.rs` fails when the workflow, this list or `ci.rs`
  differ: a change to one changes all three (journal/D-017).
* **A lot is reviewed by a fresh context before it closes** (journal/D-001,
  R6). Once the commands pass, someone with no part in the lot reviews its
  diff against its row of the step plan and this file, following
  `docs/agents/review.md`, whose hardware part applies to any lot touching
  `oc-board`, an `unsafe` module, the flash layout, the audio interrupt or
  the memory budget: a new session of any agent given that brief, or a
  person. Each finding is fixed in the lot or recorded as a reserve in the
  step's progress file, whose lot entry says who reviewed and what came of
  it. Work outside a step records its review in its last commit's message
  before the journal's numbering (below), and in its pull request; a
  reserve still open also goes in
  `docs/plan/roadmap.md` until treated.

* **`[skip ci]` is for documentation-only commits**, and never at the head
  of a push to a pull request's branch: GitHub skips the whole push, every
  code commit it carries included, when the head commit's message holds the
  marker anywhere, its body too. Order the documentation commit before the
  code, or end the push on a commit that runs CI; never quote the marker in
  a message ("the skip marker").

## Parallel work

Several agents, or people, may work at once, each on its own branch
(journal/D-001, R6). Where a branch is worked does not matter to these
rules: a worktree, another machine, a pull request.

* **A parallel line** is a branch from `master`. On this machine it gets its
  own worktree (`git worktree add ../Alambic-<name> -b <name> master`).
* **Lines are not recorded on `master`** (journal/D-001). What is open is
  read from the repository itself: the branches (`git branch -r`), the pull
  requests (`gh pr list`), what a line rewrites (`git diff --stat
  master...<branch>`). A line that wants to be seen pushes its branch, when
  the user asks; it opens its pull request only once numbered (below), since
  CI refuses provisional identifiers bound for `master`. A session on a line
  reads `master`'s rules from `master` (`git show master:AGENTS.md`;
  `origin/master` after a fetch when worked elsewhere): its own `PLAN.md` is
  the line's.
* **`master` has priority.** A line rebases onto `master` (or
  `origin/master`) before landing, never the reverse; it resolves the
  conflicts, adopts the rules `master` gained meanwhile, and replays `cargo
  xtask ci` on its rebased tip.
* **Journal identifiers are provisional on a line, numbered when it lands**
  (journal/D-001, D-017; grammar in `journal/README.md`):
  * a new entry is `journal/D-new-<slug>.md`, cited `D-new-<slug>` (its
    index row too); a new revision of an entry already on `master` is
    `R-new-<word>`, its anchor `r-new-<word>`, the word unique in the tree;
    a slug or a word is lowercase ASCII letters, digits and `-`; a new
    entry may take revisions of its own, `R1`, `R2`…, the text in force
    being the last and its `R0` kept true to it: `adr land` drops them
    and their citations, the drafts staying in the line's commits;
  * they are cited anywhere in the tree, never in a commit message, which is
    not rewritten: a message names the entry in words;
  * once rebased, the line runs `cargo xtask adr land` as its last change: it
    numbers the entries after `master`'s last, in the order of the index, and
    each new revision after its entry's last; renames the files; rewrites
    every citation; prints the numbers, for the pull request. The numbering
    stays a change of its own: if `master` takes a number before the line
    lands, the line drops that change, rebases, and runs `adr land` again.
    It heads the push and touches only documents, yet never carries the
    skip marker: CI must run on the code it carries;
  * `cargo xtask adr check` refuses a gap or a repeat among numbered entries
    or an entry's revisions, a provisional identifier outside the grammar or
    that names nothing, and any provisional identifier bound for `master` (a
    pull request into it, a push to it, the branch `master` checked out).
* **Two lines avoid rewriting the same area.** Before starting, a session
  looks at what the open lines rewrite (above); when two must, the line that
  lands second pays the merge.
* **Decisions shared between agents go in the repository**, never only in
  one tool's memory or a local file (journal/D-001).

## Commands

```sh
cargo xtask ci                              # the definition of done, as CI runs it; stops at the first failure
cargo xtask deps                            # licences, sources, path dependencies, deny.toml's exceptions dated
cargo xtask adr check                       # the journal's numbers and a line's provisional identifiers
cargo xtask adr land                        # numbers a line's provisional identifiers: its last change before landing
cargo xtask deps --dates                    # the exceptions' revisit dates against today
cargo deny check advisories                 # RustSec advisories (needs cargo-deny 0.20.2 and the network)
cargo test                                  # host crates only (oc-firmware excluded, see below)
cargo test -p oc-core some_test_name        # one crate, one test

cargo run -p oc-sim                         # native simulator (ratatui TUI)
cargo run -p oc-sim -- run --record bug.scn # record a simulator scenario
cargo run -p oc-sim -- replay bug.scn       # replay one headless
UPDATE_SCREENS=1 cargo test -p oc-sim --test scenarios   # regen golden .screen snapshots after an intentional render change
cargo xtask web                             # browser probe, and the browser simulator with sound in dist/web/sim/
UPDATE_FONTS=1 cargo test -p oc-core --test fonts         # regen the text font tables from embedded-graphics
UPDATE_PATTERNS=1 cargo test -p oc-core --test catalyst_patterns  # regen CATALYST's catalogue of patterns after a change of its banks

cargo xtask build                           # cross-compile the firmware (release)
cargo xtask size                            # section table + linker-layout checklist
cargo xtask hex                             # dist/oc-firmware.hex
cargo xtask flash --dry-run                 # validate only, upload nothing
cargo probe stats                           # live profile of a running module
```

`cargo xtask`, `cargo fw`, `cargo sim` and `cargo probe` are aliases in
`.cargo/config.toml`. Other commands: `docs/agents/tools.md`.

## What this is

A Rust firmware for the **Ornament & Crime** Eurorack module (TLM Audio
build, **Teensy 4.0 / NXP i.MX RT1062**, Cortex-M7 @ 600 MHz), built as an
engineering foundation: cross-compiled firmware, native simulator, VCV Rack 2
module and safe flashing tool, all on one behavioural core. Applets are
picked from a front-panel menu; the list is `AppId` in
`crates/oc-core/src/apps/mod.rs`.

| Crate | `no_std` | `unsafe` |
|---|---|---|
| `oc-core` (all behaviour), `oc-dsp` (the applets' signal processing, compiled for speed), `oc-drivers` (peripheral protocols, and the real-time path's host-tested helpers), `oc-protocol` (probe messages), `oc-halfkay` (bootloader reports) | yes | `forbid(unsafe_code)` |
| `oc-firmware` (wiring, the loop, USB, settings) | yes (bin) | `deny(unsafe_code)`, five exceptions (below) |
| `oc-board` (the pinout, clocks and timings), `oc-realtime` (the audio interrupt, the DAC by DMA, the screen between bursts) | yes | `deny(unsafe_code)`; `oc-realtime` one exception (below) |
| `oc-sim`, `oc-websim`, `oc-probe`, `oc-image`, `oc-web`, `oc-vcv-ffi`, `oc-buildinfo`, `xtask` | no | ordinary (`oc-vcv-ffi`: defensive C ABI; `oc-websim`: `deny(unsafe_code)`, the exports' `no_mangle` in `abi.rs` only) |

Details per crate: `docs/agents/code-map.md`.

## Rules that are easy to break

### Behaviour lives in `oc-core`

* **`oc-core` is the single source of behavioural truth.** The firmware, the
  simulator and VCV Rack differ only in how they read and write signals;
  every decision (mode cycling, calibration, debouncing, rendering) lives in
  `oc-core` and is tested once, on the host.
* **`Engine::tick` is the one function every backend calls**; a new
  behaviour belongs there or in an applet reached through `AppHost`, tested
  via `oc_core::testing::mock_engine`, never duplicated per backend.
* **`oc-firmware` has no unit tests, on purpose**: add them to `oc-core` or
  `oc-drivers` and wire the firmware to the tested abstraction.
* **A setting several applets share is defined once**, in
  `oc_core::apps::common` (`NOTE`, `LEVEL`, amounts, `SHAPE` / `WIDTH`: spec,
  `Rate`, display, drawing); an applet keeps only its own defaults. Nothing
  there is an applet, and `cargo xtask size` counts it as shared
  (journal/D-052).
* **An applet is a constant, then started, only through
  `oc_core::apps::fresh`**: each applet has
  `const fn blank(token: Blank) -> Unstarted<Self>` (its defaults, nothing
  computed, wrapped by `Unstarted::new(Self { .. }, token)`), `new()`
  (`fresh::blank(Self::blank).start()`,
  a ready applet), and its own `App::start(&mut self, _: &Blank)`, empty if
  nothing is computed (`MELODY` draws its sequence there). Only `fresh` can
  make a `Blank`, so only it holds an unstarted applet, and a constant
  leaves it only as `Unstarted` (by value, reached through `start`) or
  started (in place, `Instance::restart`: `write_fresh` writes it through
  a nested `write`, then starts it, and returns nothing): an applet built
  at run time and moved puts a temporary of every applet on the stack.
  Never make `Blank` `Clone`, `Copy` or `Default`, nor return one
  (`compile_fail` doctests on `Blank` check all three; journal/D-057).
* **Each applet is a directory**, `oc_core::apps::<name>/`, with `mod.rs` and
  its user guide `README.md` (sections and their order in journal/D-063,
  terms in `docs/GLOSSARY.md`); a change of an applet's behaviour updates
  its guide in the same commit, and `xtask/tests/applet_guides.rs` checks
  that every applet has one.
  The guide says how to use the applet, its journal entry what was chosen
  and why; neither copies the other.
* **An applet keeps no CV assignment**: the host keeps them all in one
  pool (`oc_core::modulation::pool`, an entry per assignment other than
  `Assign::NONE`, refused with `Refused::Full` when the pool is full) and
  passes the instance's part to `update`, `render`, `observe` and `act`; the
  applet keeps only its submenu (`AssignMenu`), whose page the host draws in
  place of the applet's screen (`App::assign_menu`, `App::input_param`,
  journal/D-036), never the applet itself. None starts with an
  assignment. A setting's slot (`input_slot`) must be its rank
  among the assignable parameters (`slot_of`), which the host and the probe
  name it by. An applet's own tests drive it through
  `oc_core::testing::Standalone` (journal/D-056).
* **What the module shares between applets is a shared source**
  (`oc_core::shared`): the clock `CLK`, read by any trigger input, and the
  cells `G1` to `G12`, read by any input or assignment. A function of time or of a trigger (a slew, a random
  draw) is one more kind of cell, never a field of an assignment or a copy in
  an applet. A patch and the protocol hold the settings of a cell and of the
  clock as a record (`oc_core::patch::record`): a new kind takes the next
  number in `CellKind`, a new setting goes last in its structure and in its
  `Record`, and raises the protocol's version, though an old patch still
  reads (journal/D-074).
* **A buffer larger than an applet's state goes in the arena**
  (`oc_core::arena`, 256 KiB of `i16`, the same on every backend): the
  backend owns it and lends it per tick (`Engine::tick_with`), the host
  leases it whole to the first instance that asks (`App::uses_memory`) until
  that instance is replaced, and refuses any other (`Memory::Busy`). Never
  put such a buffer in an applet: every `Instance` is as large as the
  largest, and is built on the stack (journal/D-038, D-062).
* **What a screen's drawing hands on from one tick to the next goes in
  the render cache** (`oc_core::render_cache`, one block in the engine,
  a variant per user, within its `BUDGET`, lent to the applet in front
  through `App::render`, and `App::prepare` for a frame too long for one
  tick), never in `Screen` or an `Instance`: a user
  that finds it another's resets it, and reuses its own part only where it
  knows it valid (journal/D-071).
* **No backend reports whether a cable is plugged in** (the module cannot
  know). An applet that needs a default for an unused input asks
  `oc_core::presence`, which derives it from the levels; never add a
  backend-specific source such as Rack's `isConnected()` (journal/D-019,
  D-024).
* **A list the left encoder walks takes `oc_core::walk::Walk`**: a list
  shown a page at a time (an applet's settings past one page) stops at
  either end, a list on one screen, scrolling or not, goes round, a view
  it scrolls without picking a line (`REPLACE`) stops (`Walk::stopping`),
  and so does a list of names the right encoder steps through
  (journal/D-069).
* **Each encoder keeps one role, on every page and in every applet**: the
  right one turned changes the value, clicked enters what is picked or does
  it; the left one turned picks, clicked leaves, and on an applet's own
  screen opens its editor, or is a gesture of its own for an applet without
  one. No page lists an `EXIT`; `CANCEL` stays only where it answers a
  question (`REPLACE`, the name editor). What closes on a click swallows it
  (the engine's pages) or closes on its release (a submenu), so that it never
  reaches what is shown next (`crates/oc-core/tests/encoder_switches.rs`; the
  four pages whose turns differ in journal/D-075).
* **Holding `up`+`down` opens the app menu**, so `up` and `down` fire their
  own action on release (`crates/oc-core/src/buttons.rs`).
* **Holding both encoder switches on an applet's screen opens the page
  `SETUP` names** (`ENC CHORD`), so an applet acts on an encoder's click
  at its release (`tapped`), never on its press (`pressed`), which the
  engine's pages keep, but for the patch page's right switch
  (`crates/oc-core/tests/encoder_chord.rs`, journal/D-075).

### Signals

* **An applet publishes what each output carries, not samples**: the
  parameters of a generator (`oc_core::apps::sound::Params`: levels and
  tones, or `SUPERSAW`'s bank), on the lanes of its declared output ports
  (`App::output_ports`); with more ports than the four lanes, the level of
  each (`App::level`). A `Route` sends each port to a jack or nowhere; a
  level no jack gets never reaches the audio side. A
  `Voice` per instance slot renders them one sample at a time at its
  backend's rate, keeping the generator's state across changes, and
  `Voices` places the lanes on the outputs (journal/D-033, D-042, D-044,
  D-046). **`oc_core::audio` names no applet**: it
  holds the `Generator` trait, the voice and the generic blocks; an
  applet's own DSP lives with the applet, and the list of generators an
  image has is `apps/sound.rs`. **Applets never see the playback side**:
  what a backend plays with (`Patch`, `Voices`, `Follower`, `Player`) is
  `oc_core::playback`, made concrete for the image there. **Anything that depends on the parameters
  alone belongs in `Generator::setup`** (through `Setup::new`), never per
  sample (journal/D-040).
* **Internal unit: millivolts, `i32`** (`oc_core::platform::MilliVolts`).
  Floating point only inside a DSP block, which computes in `f32` with
  integer accumulators and renders millivolts at its edges (the supersaw
  oscillator, `crates/oc-dsp/src/supersaw/oscillator.rs`, journal/D-039; the rules in
  `docs/agents/firmware.md`, "DSP in `f32`"); `core` only (no `sqrt` or
  `round` without `std`). Parameters, control, conversions and calibration
  stay integer; `oc-vcv-ffi`'s ABI stays `int32_t` millivolts, `f32` in
  Rack's C++ (`Alambic::process()`).
* **Backends exchange raw converter codes**, not millivolts
  (`AnalogIn::read_code`, `AnalogOut::write_code`); `Engine` converts them
  with its `Calibration` (journal/D-027). The simulator and Rack quantise
  inputs to 12 bits too; tests comparing an input with an output use
  `testing::adc_reading`.
* **Both analog stages invert.** `Calibration::FACTORY` expresses it as a
  *negative* input slope and a *decreasing* output table, enforced by
  `const` assertions: a positive slope there is a hardware-modelling bug.
  Per-module values come from the calibration wizard, not from editing
  constants (journal/D-006, D-026, D-027).

### Firmware and hardware safety

* **`crates/oc-board/src/lib.rs` is the only file allowed to name a
  Teensy pin.** A wrong pin direction is the one way this firmware could
  damage the hardware. `board::split` hands out signal groups whose `claim`
  methods apply direction and pad configuration; a new pin goes in the table
  *and* in a group. Enforced by `xtask/tests/pin_rule.rs` (journal/D-007).
* **`unsafe` is confined to six modules**, each with a module-level
  `#![expect(unsafe_code, reason = "…")]` and a `SAFETY:` comment on every
  block:
  `oc-firmware`'s `flash_store.rs` (boot ROM flash driver, journal/D-028),
  `reboot.rs` (fuse read and hand-over to the bootloader, journal/D-029),
  `adc_chain.rs` (the CV inputs converted by PIT, XBAR and `ADC_ETC`,
  journal/D-055), `arena.rs` (the arena's `static` in OCRAM made a slice,
  journal/D-062, and the patch buffers' beside it, journal/D-038) and
  `caches.rs` (the MPU's regions before the caches, journal/D-067),
  and `oc-realtime`'s `irq.rs` (the DAC's DMA, its ring, the interrupt
  handlers, journal/D-033); both crates deny it elsewhere. Any
  new `unsafe` goes in a module of its own, the same way. Enforced:
  `clippy::undocumented_unsafe_blocks` wants the `SAFETY:` comments, and
  `xtask/tests/unsafe_rule.rs` lists every file allowed the keyword (these
  six, `oc-vcv-ffi`'s C ABI and `oc-websim`'s exports): a new one fails
  until it is listed there and here, with its journal entry.
* **The data cache is on** (journal/D-067): what a DMA reads or
  writes stays in the DTCM, which the cache never holds (the DAC's ring,
  the USB's endpoints); never in the OCRAM without cleaning and
  invalidating around each transfer. The MPU's regions are
  `oc_drivers::mpu`'s: an address the firmware starts to use outside
  them faults.
* **The firmware drives no UART**: every LPUART on pins 0–23 collides with
  the panel (`crates/oc-firmware/src/main.rs`). Diagnostics use USB CDC (a
  text log port and a binary probe port) and the boot LED (journal/D-011).
* **The top 64 KiB of the flash (`0x601F_0000`..) is reserved**: the settings
  in its first four sectors, the module's patches in the eleven after them
  (journal/D-060), Teensyduino's restore program in the last. `xtask::validate`
  rejects an image that reaches it; never write the last sector (`MEMORY.md`).
* **The release profile optimises for size (`opt-level = "s"`) by
  default**; a crate goes to `3` only with its reason written next to it in
  the root `Cargo.toml` (journal/D-038): today `oc-dsp` (the coefficients
  prepared per change, the per-sample blocks), `oc-realtime` (the audio
  interrupt and the per-sample path it instantiates), `oc-vcv-ffi` and
  `oc-websim` (the browser's audio callback, journal/D-064); the
  firmware binary itself is at `s`. Speed-critical computation goes in
  `oc-dsp`, or in `oc-realtime` for what the interrupt does, never in
  `oc-core` or `oc-firmware`.
* **`oc-firmware`, `oc-board` and `oc-realtime` are outside
  `default-members`** (they build for the target only), and **`RUSTFLAGS` must
  never be set in the environment** (it drops `-Tt4link.x`; `cargo xtask
  build` refuses to start when it is). There is no
  `memory.x` and no `flip-link`, on purpose (`docs/agents/firmware.md`).

### Tests

* **Never hand-edit a `.screen` file**: regenerate with
  `UPDATE_SCREENS=1 cargo test -p oc-sim --test scenarios` and diff before
  committing (`crates/oc-sim/tests/scenarios/`).
* **Tool crates keep their seams**: the pre-flash gate is a pure function
  over bytes in `oc-image`, free of OS dependencies; `oc-probe`'s command
  line sits behind its `cli` feature (`docs/agents/tools.md`).

## Code style and lints

* Edition 2024; MSRV equal to the pinned toolchain (`rust-toolchain.toml`,
  `[workspace.package] rust-version`), so every CI job tests it
  (journal/D-017).
* Workspace lints in the root `Cargo.toml`: `clippy::pedantic`,
  `missing_debug_implementations`, `missing_docs`, `unreachable_pub`,
  `rust_2018_idioms`, `clippy::allow_attributes(_without_reason)`,
  `clippy::undocumented_unsafe_blocks`, `clippy::unwrap_used` (allowed in
  tests by `clippy.toml`), all as warnings. Clippy runs with `-D warnings` on
  the host, for the firmware crates on their target and for `oc-websim` on
  wasm32 (journal/D-017).
* `clippy::module_name_repetitions` is allowed workspace-wide; anything else
  is silenced on the narrowest item with `#[expect(lint, reason = "…")]`: an
  expectation that no longer holds fails, an `allow` would outlive its cause.
  A module-wide or crate-wide silencing is an inner `#![expect(lint, reason
  = "…")]` too (the `unsafe` modules, the helpers of integration tests); an
  inner `#![allow(lint, reason = "…")]` only where an expectation cannot hold
  (`tests/common/mod.rs`, which each test file uses in part). Do not blanket-allow a pedantic lint to make
  a function pass; prefer restructuring (see the history of `validate_image`
  in `crates/oc-image/src/validate.rs`).
* No `unwrap` outside tests: a panic on the module stops it. `expect("…")`
  only where a failure would be a bug, its message stating the invariant.
* Doc comments explain **why**, not what; British-leaning English, full
  sentences, no emoji. Every `pub` / `pub(crate)` item needs one
  (`missing_docs` checks the `pub` ones).
* **Prefer real types to aliases of primitives**: a value with a meaning
  of its own (a span, an index, a unit) gets a named struct or a newtype
  with named fields and the few methods it needs, not `type X = (usize,
  usize)` or `type X = [u8; N]` (`oc_core::modulation::pool`'s `Span`).
  Aliases stay for generic instantiations (`playback::Patch`) and trait
  associated types; the older `MilliVolts`, `MilliHertz` and
  `TriggerHistory` aliases stay as they are.
* **Dependencies** (journal/D-065): `cargo xtask deps`, a step of the
  definition of done, fails on a licence outside its allow-list
  (`xtask/src/deps.rs`), a source other than crates.io, a crate that could
  be published with a path dependency without a version, or an exception of
  `deny.toml` without a `[revisit YYYY-MM-DD]`; it depends on the workspace
  alone, never on the day. What does depend on the day runs in a workflow
  of its own (`.github/workflows/advisories.yml`), outside the definition
  of done: RustSec advisories (`cargo deny check advisories`) and the
  exceptions' dates, past or more than a year ahead
  (`cargo xtask deps --dates`). An
  advisory is fixed by updating the lock when a fixed version is compatible;
  an exception only after reading whether anything reaches the functions it
  names, and with a revisit date.
* let-else and inline format arguments (`format!("{x}")`) are the norm.
* `cargo fmt --all -- --check` must pass; `rustfmt.toml` only pins the
  edition.
