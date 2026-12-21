# Firmware notes for agents

Routed from `AGENTS.md`; read it before touching `crates/oc-firmware`, the
audio path or the screen path. The rationale is in the journal (D-004, D-008,
D-033, D-040, D-042); measured figures are in `PLAN.md` and
`docs/plan/avancement/`, never here. Where a module's own documentation says
it already, this file only points to it.

## Cross-compilation

* **Target** `thumbv7em-none-eabihf`; toolchain pinned by
  `rust-toolchain.toml` (bumped deliberately by hand) with `rust-src`,
  `llvm-tools`, that target and `wasm32-unknown-unknown` for `oc-web`;
  `rustup` provisions everything on first build.
* **`oc-firmware` is excluded from `default-members`**: a bare
  `cargo build|test|clippy` never touches ARM code. Build the firmware through
  `cargo xtask build|size|hex` or `cargo fw`.
* **No `memory.x`, on purpose.** `crates/oc-firmware/build.rs` drives
  `imxrt-rt::RuntimeBuilder`, which generates `t4link.x` (memory regions and
  the i.MX RT boot sections) into `OUT_DIR`; `.cargo/config.toml` links with
  `-Tt4link.x`. A hand-written `memory.x` would conflict with it.
  `teensy4-bsp` is used without its `rt` feature, so the `FlexRAM` bank split
  is `FLEXRAM_BANKS` in that `build.rs` (journal/D-038).
* **No `flip-link`**: it needs a `MEMORY { RAM }` region. `imxrt-rt` already
  puts `.stack` at the bottom of DTCM, so an overflow faults; `cargo xtask
  size` checks it, and estimates how deep the stack gets (`stack-depth`,
  journal/D-038): a big local inlined into the probe server once overflowed
  it. Calls through `&dyn App` count as the deepest applet method; other
  calls through a pointer are not followed. Layout, reserved flash and the checklist:
  `crates/oc-firmware/MEMORY.md`.
* **Never set `RUSTFLAGS` in the environment**: it replaces
  `target.thumbv7em-none-eabihf.rustflags` and silently drops `-Tt4link.x`.
  CI denies warnings per invocation (`-D warnings`) instead.
* **LLVM tools come from the Rust sysroot** (`xtask/src/llvm.rs`), not from
  `PATH`.

## Two contexts (journal/D-008, D-033, D-042)

* **The control context** is a cooperative 1 kHz loop
  (`crates/oc-firmware/src/main.rs`): each tick samples the inputs (the
  trigger edge latches, then the four latest CV conversions, which PIT
  channel 1, XBAR1 and `ADC_ETC` run on their own, journal/D-055,
  `adc_chain.rs`; then the panel), runs
  `Engine::tick`, then publishes `Engine::patch` and the output
  calibration (`realtime::Publisher`), and waits for its deadline (previous
  deadline + 1 ms) while serving USB. The publisher compares
  the patch's revisions (`Patch::revision`, one per slot besides) rather than the patch, and builds there,
  outside any critical section, the `Setup` of each instance slot whose
  parameters changed, handed over as `oc_core::playback::Changes` with
  every route and held level (journal/D-040, D-046).
* **The audio path** owns the SPI bus at 47 619 Hz (PIT channel 0 on PERCLK,
  21 counts). Each timeout makes the DMA copy one slot of a ring into
  LPSPI4, so the DAC is written at instants the hardware fixes; the DMA's
  interrupt computes the next sample with its own `Voices` (one `Voice` per
  slot, each lane sent where its route says), two slots ahead,
  waits for the burst's echo and sends a piece of the screen; LPSPI4's
  frame-complete interrupt releases the OLED's chip select. One sample per
  period, no blocks (journal/D-042). Step by step: the module documentation
  of `crates/oc-realtime/src/lib.rs` (the DAC side in `dac.rs`,
  the screen side in `screen.rs`); DMA, ring and handlers: `irq.rs`.
* The two share mailboxes behind `critical_section::Mutex`, short copies
  only. The engine renders no voice (journal/D-040): on the module the
  interrupt plays and the loop reports what it played
  (`Engine::set_played`), the engine's outputs (`realtime::MutedOutputs`)
  never written; the simulator plays an `oc_core::audio::Player` once a
  tick and writes it (`Engine::write_outputs`), Rack once a sample
  (`oc_engine_audio`). The firmware's `realtime::Publisher` and the
  `Player` decide when to prepare through one `oc_core::audio::Follower`,
  slot by slot.

## The screen

* **Vocabulary.** The *framebuffer* is the screen's copy in RAM (128 x 64,
  1 024 bytes). A *frame* is one whole image. A *page* is one eighth of it, a
  band 8 pixels high (128 bytes), the unit the SH1106 / SSD130x controllers
  store and receive, not a screen. *Drawing* (`Stage::Render`) computes
  pixels, CPU only; *sending* copies them to the panel over the shared bus.
  The panel keeps showing what it last received.
* The engine draws every `board::RENDER_INTERVAL_TICKS` ticks (the applet in
  front may first prepare its frame a step a tick through `App::prepare`, up
  to `engine::MAX_PREPARE_TICKS` ticks later; journal/D-071) and
  `present`s the frame: on the module (`realtime::MailboxDisplay`) a 1 KiB copy
  into the mailbox, the latest frame winning. The interrupt sends it in
  chunks (`oc_drivers::ssd130x::FrameStream`, commands or pixels, never both,
  `board::OLED_CHUNK_BYTES` a period). The boot splash presents every tick.
* The engine still supports paged displays (`Display::page_count`, one page
  per tick after the drawing), but no backend uses them; the simulator, Rack
  and the tests send the frame in the tick that drew it.

## Measuring costs

* Costs are measured, not assumed: `cargo probe stats` shows the loop's
  stages and the interrupt's (`audio`, `audio_period`, `frame`, and inside
  `audio` the voice's own `voice` and `voice_params`). The interrupt spins
  until the DAC's burst echoes, so `audio` hides any computation shorter than
  the burst (journal/D-039).
* The loop's stages are wall-clock time, the audio interrupt included: a
  stage that lasts long enough takes one (4.2 µs), so a stage's mean moves
  with where the interrupt falls, and only sums of stages compare. `publish`
  (`realtime::Publisher::publish`, after the tick) is the loop's share of new
  parameters: the comparison, and `Setup::new` when they changed
  (journal/D-040).
* The end of a transfer is read from its echo in the receive FIFO: the busy
  flag and the transfer-complete flag answer early, and the OLED then takes
  DAC bits.
* Every access to the PIT waits on its 1 MHz domain for microseconds: never
  read it per period.
* `cargo xtask size` fails (`float-formatting`) when the image holds
  `core`'s formatting of floats, about 11 KiB of ITCM, and names the
  function that uses it. Since the panic handler no longer formats its
  message (journal/D-018), a panic's `f32` no longer brings it: only an
  `f32` the firmware formats itself does, in a log line or for the
  probe. Never format one; bound with `oc_dsp::approx::hold` where an
  `f32::clamp` would panic (journal/D-038).
* `cargo xtask size` fails (`debug-formatting`) when the image holds
  `Debug` formatting: a `{:?}` in a log line brings the type's derived
  `Debug` and `core`'s builders, about 1 KiB of ITCM that nothing on the
  module shows. Log a word (a `const fn word(self) -> &'static str`, as
  `LoadOutcome` and `StoreError` have), a number by `Display`.
* A panic blinks the SOS and its message is never formatted: nothing
  would send it. `cargo xtask size` fails (`panic-formatting`) when the
  panic handler formats `PanicInfo`, which keeps every panic's text,
  location and `Debug` code, about 12 KiB of ITCM; and (`host-paths`) when
  the image holds a path of the build machine. Never re-enable
  `teensy4-panic`'s `log` feature (journal/D-018).
* **The caches are on, behind the MPU** (`caches.rs`, journal/D-067):
  `oc_drivers::mpu::REGIONS` first, then both caches, at the start of
  `boot`. The loop runs about a fifth faster than with the caches off; the
  audio interrupt, in the DTCM, the same. A DMA buffer in the OCRAM would
  need cleaning before and invalidating after each transfer: keep them in
  the DTCM. `flash_store.rs` drops the cache's lines over each erased
  sector and programmed page. An address outside the regions faults: a new
  memory the firmware uses gets a region there, with its test.
* The ITCM and the DTCM share the 16 banks: a DTCM a few bytes over a
  bank costs the code a whole one. `cargo xtask size` says how many the
  DTCM needs (`dtcm-banks`) and maps it: the stack, the vectors, every
  static of 256 B or more, and the gaps alignment leaves (`imxrt-usbd`'s
  endpoint state is 4 KiB-aligned). `build.rs` sorts `.bss`'s statics by
  alignment in the script `imxrt-rt` generates, so that the endpoint state
  comes first; `bss-order` fails on a large gap inside `.bss`, and the
  build stops if the script's line changed (journal/D-004, D-038). The
  OCRAM is cached (journal/D-067), the TCMs never. A static only
  the loop touches, and seldom, may go to OCRAM, in `.uninit`, written
  once in place (`arena.rs`: the arena, the patch buffers); never one the
  audio interrupt or a DMA touches. Moving a value from the stack to a static
  spends DTCM for stack margin: `.stack` stays 16 KiB (journal/D-038).
* `cargo xtask size` ends with each applet's share of `.text`, estimated
  from the image's symbols (`xtask::applet_size`): the functions named in
  `oc_core::apps::<applet>` or `oc_dsp::<applet>`, which `dyn App` keeps
  apart from the shared code. What is inlined into shared code (the DSP into
  the audio interrupt, the constructors into `Instance::restart`) counts as
  shared; an applet's exact cost is still the difference of two builds, with
  and without it (journal/D-038). Beside it, each applet's **state**: the
  size of its `…App` type on the target, read from the image's DWARF
  (`object`, `gimli`: `llvm-tools` dumps none), and the size of `Instance`,
  as large as the largest state. That size reaches the stack: building an
  `Instance` under `AppHost::select_at` is the deepest main path, so a state
  that grows past the others costs its growth there too.
* The engine times its stages through `Clock::fine_count` (the core's cycle
  counter on the module; the virtual clock's time, read without advancing
  it, elsewhere), so profiling never changes a test or a golden screen
  (`oc_core::profile`, journal/D-029). Host benchmarks are a regression guard,
  not a hardware measurement (`docs/agents/tools.md`).
* `scripts/profile-supersaw.sh` sets `SUPERSAW` through the probe, its CV
  assignments included, and runs `stats`; `INSTANCES=N` runs N of them side
  by side, `DETUNE_INPUT` moves `DETUNE` off CV2. `render`
  depends on the page shown (about 95 µs on `SUPERSAW`'s first page, its
  voices animated, 54 µs on the second), and moves the tick's mean by
  about 2 µs: compare a page with the same page.

## DSP in `f32`

What the supersaw bank taught (journal/D-039, its revisions of 2026-11-21
for the module's figures; D-040 and D-044 for the loop's side). They hold
for any block that runs per sample in the audio interrupt.

* **Accumulators stay integers.** A phase is a `u32`, a turn being `2^32`:
  it wraps for free and keeps 32 bits everywhere, where an `f32` phase near
  the end of its turn keeps 24 and its sum drifts (the bank was 10 dB
  further from the ideal supersaw at C2 until its phases became integers,
  lot 9j). Read it as a fraction of a turn per sample; take distances
  (to a jump, between two phases) in integers first. The same goes for
  delay-line positions, LFO phases and counters.
* **Avoid floating-point comparisons per sample.** The target compiles for
  the generic FPv4 unit, without FPv5's branch-free selections (`VSEL`,
  `VMINNM`): every `f32` comparison is a `vcmp`, a transfer of the FPU's
  flags (`vmrs`, which stalls) and a branch. Decide in integers when the
  data is (phases); compare `to_bits()` when both values are at least zero
  (same order); or write the arithmetic so that it needs no test. `max`
  and `min` of `f32` are comparisons too, a `max` then a `min` three
  `vcmp` / `vmrs` pairs: bound an `f32` level with `oc_dsp::approx::hold`,
  on its bits, or in the `Setup` when the parameters alone decide it
  (journal/D-039, R7). Removing
  the bank's phase comparisons took `voice` from 1.56 to 1.18 µs at
  `SHAPE` 25 % (lot 9i). To hold a level, round by adding a signed half
  (`copysign`), convert (saturating), then clamp the integer: 1.15 to
  1.07 µs more (`millivolts` in the bank). `-C target-cpu=cortex-m7` was tried and dropped
  (no floating-point instruction left in the image; a toolchain change,
  D-004).
* **The FPU is single precision only.** `f64` is emulated in software:
  never on the module. 64-bit integer division is a library routine too
  (some hundred cycles): `oc_core::fixed::div_wide` divides 64 bits by 32
  with the core's divider when the quotient fits. An `f32` division is in
  hardware, fine in a `Setup`, never per sample (D-040).
* **Everything the parameters decide goes in `Generator::setup`**, run in
  the loop when they change (D-040): reciprocals, coefficients, gains. Under
  a moving CV it runs every tick, in `realtime::Publisher`, so its cost shows
  in `publish`, not in `voice`.
* **Per sample `exp2`, per change `exp2_outlined`.** `oc_dsp::approx::exp2`
  is inlined, for the blocks run per sample; a caller that runs once per
  change or per tick (a `Setup`, an applet's coefficients, a preview) calls
  `exp2_outlined`, the same function kept out of line, by that name. The
  inlined copies in such callers cost 6.6 KiB of ITCM (`ENTROPIC`,
  `ACIDITY`, `CONTOUR`, `MORTAR`), for values bit-identical either way.
* **`core` has no `sqrt`, `round` or `floor`.** Prepare roots in integers
  (`isqrt`) in the `Setup`; round by hand. An `as` conversion from `f32` to
  an integer saturates (and maps NaN to zero), as the core's `vcvt` does.
* **Measure on the module, not on the host.** For these choices x86 answers
  the other way (bits comparisons: 29 -> 39 ns on the host, -24 % on the
  module; `div_wide`: 57 -> 112 ns on the host, about 2 µs saved a `Setup`
  on the module). The figure is `voice` in `cargo probe stats`; criterion
  only guards against gross regressions.
* **Validate against a reference, not for equality.** Pin a checksum of
  the first samples (`crates/oc-core/tests/voice_samples.rs`) so that a
  change of structure cannot change a bit unnoticed, retaking it only for
  an intended change; compare with an integer or ideal rendering within a
  tolerance; and measure the spectrum against the ideal at low and high
  notes (`cargo run -p oc-core --example aliasing --release`): only that
  showed the drift of `f32` phases.
* **The interrupt uses the FPU.** Once the loop computes in floating point
  too, entering the interrupt stacks the FPU's registers (lazily, up to 18
  words): not measured yet, watch `audio` when it happens.
