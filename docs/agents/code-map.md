# Code map for agents

Routed from `AGENTS.md`: what each crate does and where a given piece of
behaviour lives. The policies (`no_std`, `unsafe`) are in `AGENTS.md`; the
rationale behind each crate is in the journal entry cited.

## Crates

| Crate | Role |
|---|---|
| `crates/oc-dsp` | The applets' signal processing, `no_std`, no applet, engine or platform: the supersaw's coefficients and oscillator, `ACIDITY`'s voice, `ENTROPIC`'s noises, filters and analysis, the shared PolyBLEP sawtooth (`blep`), `f32` approximations without `libm` (`approx`: `exp2`, `log2`, `tan`, `tanh`, `sine`, and `hold`, a level bounded on its bits), fixed-point helpers, `phase_step`. A crate of its own so that the release profile compiles it at `opt-level = 3` while `oc-core` compiles at `s` (journal/D-038). |
| `crates/oc-core` | **All** behaviour: platform traits, `Engine::tick`, the applets and the app menu, the output parameters, routes and voices (`audio`: `Patch`, `Route`, `Voices`; backends play them through `audio::Player`, `audio::Follower`), CV modulation of a parameter and its submenu (`modulation`), graphics (`gfx`, `text`), buttons and the chord, calibration, settings, framebuffer, profiling. Knows nothing about registers or an OS. |
| `crates/oc-drivers` | Peripheral protocols (DAC8565, SH1106 / SSD1306 / SSD1309, triggers, shared SPI bus) over `embedded-hal` 1.0 only, tested against recording mock buses. |
| `crates/oc-firmware` | Pure wiring: `teensy4-bsp` / `imxrt-hal` resources into the `oc-core` traits, the 1 kHz loop, USB, the settings flash; compiled for size. With `oc-board` and `oc-realtime`, the crates that cannot be tested on the host. |
| `crates/oc-board` | The pinout (the only file allowed to name a pin) and the board's clocks, bus timings and real-time budgets, read by the firmware and its real-time path (journal/D-007, D-038). |
| `crates/oc-realtime` | The real-time path, compiled for speed: the DAC written by DMA, the audio interrupt that renders each sample and sends the screen between bursts, the mailbox and publisher the loop feeds it through (journal/D-033, D-038). |
| `crates/oc-protocol` | Probe messages (`Request`, `Reply`), `postcard` + COBS framing, `FrameReader`, and the module's side (`server`) (journal/D-029). |
| `crates/oc-probe` | Host tool over the probe port: a `Client` over any byte stream (tested through an in-memory loopback on a mock engine); a CLI (`cargo probe --help`) that finds the module's port, reads its profile, inputs, outputs and screen, drives its applets, slots, routes and CV assignments, saves and loads its patch, drives its own patch slots and settings save (`src/slots.rs`, `slot check`), and restarts it into its bootloader (journal/D-029, D-043, D-045, D-046, D-050, D-060). |
| `crates/oc-image` | The pre-flash gate (`validate`, re-exported as `xtask::validate`), the flash contents of a validated ELF (`flash::flash_image`, byte for byte what `llvm-objcopy -O ihex` gives) or of an Intel HEX (`hex`, `boot`: reduced checks), and the whole gate the command line runs on an ELF and its HEX (`flash::elf_and_hex`); pure over bytes (journal/D-016, D-031). |
| `crates/oc-halfkay` | The Teensy bootloader's write protocol as reports, transport-free (what `teensy_loader_cli --mcu=TEENSY40` sends) (journal/D-031). |
| `crates/oc-web`, `web/` | Browser probe and flasher: a WebAssembly core without I/O (`wasm-bindgen` pinned exactly, no `JsValue`, so host-tested) and a plain-JS page, built by `cargo xtask web` into `dist/web/` (journal/D-031). |
| `crates/oc-sim` | Host backend, ratatui TUI (feature `tui`, by default), deterministic virtual clock; runs the real engine. Without `tui`, the simulator alone, which builds for WebAssembly. |
| `crates/oc-websim`, `web/sim/` | The simulator in a browser (journal/D-064): `WebSim` over `oc-sim`'s `Simulator`, ticked by the audio clock and played at the audio rate (`sim.rs`), the input generators (`inputs.rs`), the monitor and scopes (`monitor.rs`), an import-free raw ABI (`abi.rs`, its only `unsafe` the `no_mangle` attribute); the page's worklet (`worklet.js`) and panel (`sim.js`); built by `cargo xtask web` (`xtask/src/websim.rs`), the applets' guides beside it (`xtask/src/guides.rs`). |
| `crates/oc-vcv-ffi` | `staticlib` / `rlib` exposing a defensive C ABI over `oc-core` (`oc_engine_*`): every function tolerates a null pointer or an out-of-range index and never lets a panic unwind (`catch_unwind`). |
| `vcv/OrnamentCrimeAlambic` | The Rack SDK plugin shim (C++): ports, a widget reading the ABI's framebuffer, no behaviour. Built by `cargo xtask vcv`. |
| `crates/oc-buildinfo` | Build-script helper of `oc-firmware`, `oc-sim`, `oc-vcv-ffi`: `OC_BUILD_ID`, the short commit hash (`-dirty` if tracked files differ), through `vergen-gix` plus its own `rerun-if-changed`; handed to `Engine::set_build_id`, never computed in `oc-core` (journal/D-025). |
| `xtask` | The only supported build / flash / VCV / web entry point: cross-compilation, size report and layout checklist, HEX packaging, the pre-flash gate, `vcv` (`xtask/src/vcv.rs`), `web` (`xtask/src/web.rs`), `deps` (the dependency policy, `xtask/src/deps.rs`, journal/D-065), `adr check` and `adr land` (`xtask/src/adr.rs`: the journal's numbers and a line's provisional identifiers; `xtask/src/repo.rs`: what git says, the files to commit, unpushed messages, the branch targeted; journal/D-001), `patches export` (`xtask/src/patches.rs`: every slot of a patches image as a patch file, through `xtask/src/loopback.rs`, the probe's server over a simulator in memory, which the browser simulator's demos load through too). |

## Where things live

| Looking for… | File |
|---|---|
| Platform traits (`AnalogIn`, `Clock`, `Display`…) | `crates/oc-core/src/platform.rs` |
| The tick every backend calls | `crates/oc-core/src/engine.rs` |
| The `App` trait, the registry and dispatch (`AppId`, `AppHost`) | `crates/oc-core/src/apps/mod.rs` (journal/D-043) |
| What an applet exposes: parameters, observables, actions (`ParamSpec`, `write_summary`) | `crates/oc-core/src/apps/param.rs` (journal/D-043) |
| How a fresh applet is made: its constant written in place, then started; the token (`Blank`) only this module makes; `Unstarted`, the only way a constant leaves it by value; `write_fresh`, which writes it in place through a nested `write`, then starts it; `Instance::new`, `Instance::restart`, `Instance::NOTHING` | `crates/oc-core/src/apps/fresh.rs` (journal/D-057) |
| The applets | `crates/oc-core/src/apps/`, one directory per applet with `mod.rs` and, as they are written, its user guide `README.md` (journal/D-063; rule test: `xtask/tests/applet_guides.rs`): `diagnostic/` and `gfx_demo/` (development tools that may be removed; `README.md`: their user guide), `scope/` (`README.md`: its user guide), `nothing/` (`-`; `README.md`: its user guide), `ratchet/` (`burst.rs`: when the repeats fall; `README.md`: its user guide; journal/D-032), `catalyst/` (`CATALYST`, four trigger lanes from one pattern: `bank.rs`: the patterns and the three banks, constant tables; `lanes.rs`: the lanes derived by their factor, the accents, the step counter; `README.md`: its user guide; `PATTERNS.md`: the catalogue of every pattern, drawn, and the formulas, its tables written by `crates/oc-core/tests/catalyst_patterns.rs`; journal/D-068), `tone/` (`README.md`: its user guide; journal/D-033), `supersaw/` (`README.md`: its user guide; journal/D-037), `acidity/` (`ACIDITY`; `README.md`: its user guide; journal/D-051), `entropic/` (`ENTROPIC`; `view.rs`: the spectrum and the histogram under its settings; `README.md`: its user guide; journal/D-061), `common/` (no applet, counted as shared by `cargo xtask size`: the settings several applets share, defined once, journal/D-052: `note.rs` (`NOTE`, pitch, note names), `level.rs` (`LEVEL`), `amount.rs` (0–100 % amounts), `shape.rs` (`SHAPE`, `WIDTH`, the waveform drawn beside `SHAPE`), `steps.rs` (the playhead, a pulse on a port, signed values, for `NOTES` and `RHYTHM`), `marks.rs` (seven bars beside a value, fixed in place: three shapes, `spread`, `shift`, `crowd`, for `SKEW`, `VARIATION`, `SPREAD`, `CENTER`, `BIAS`)), `melody/` (`scale.rs`: scales, quantisation, chords; `window.rs`: a step's place to a pitch; `sequence.rs`: steps, clock, draws; `README.md`: its user guide; journal/D-047), `rhythm/` (`RHYTHM`, `MELODY`'s rhythm alone: `pattern.rs`: each step's play, tie and weight ranks, draws; `timing.rs`: each step's duration shared over a group of clock periods; `README.md`: its user guide; journal/D-058), `notes/` (`NOTES`, `MELODY`'s pitches alone, `scale` and `window` taken from `melody/`: `sequence.rs`: places, clock, draws, a copy of `MELODY`'s kept apart while the two are compared; `README.md`: its user guide; journal/D-058), `recorder/` (`RECORDER`, CVs and gates recorded into the arena and played back: `take.rs`: the frames, the overview at the arena's end, a position in 16.16 frames; `README.md`: its user guide; journal/D-062), `contour/` (`CONTOUR`, multi-model envelope generator and two-quadrant CV modulator in `MODULATION`: `engine.rs`: nine models, `SHAPE`, `MODE` (`GATE`, `SPAN`, `SYNC`), `RETRIG`, the gate played; `preview.rs`: silhouette and segment highlight; `view.rs`: 128 × 24 graphical band and meters; `README.md`: its user guide; journal/D-066) |
| The order the host updates its slots in: a slot after those whose ports it reads, a cycle cut on an assignment first (`Links`, `Link`) | `crates/oc-core/src/apps/order.rs` (journal/D-048, revision of 2026-12-05) |
| A clock's tempo on a trigger input (`Tempo`), shared by `RATCHET`, `CATALYST`, `MELODY`, `RHYTHM` and `CONTOUR` | `crates/oc-core/src/tempo.rs` |
| The render cache, what the drawing of the screen in front hands on from one tick to the next (`RenderCache`, `BUDGET`), held by the engine (journal/D-new-render-cache) | `crates/oc-core/src/render_cache.rs` |
| The arena an applet borrows for what does not fit its state (`ARENA_WORDS`, `Memory`), lent per tick (`Engine::tick_with`), leased by `AppHost`; the firmware's in OCRAM | `crates/oc-core/src/arena.rs`, `crates/oc-firmware/src/arena.rs`, which places the patch buffers in OCRAM too (journal/D-038, D-062) |
| The supersaw's DSP, compiled for speed | `crates/oc-dsp/src/supersaw/mod.rs` (the sound's parameters `Supersaw`, parts, Szabo's curves, `Coefficients::new`: the preparation in integers), `supersaw/oscillator.rs` (`Oscillator`: the seven voices in `f32`, integer phases, journal/D-039); re-exported as `oc_core::apps::supersaw::dsp` |
| Fixed-point helpers (`log2`, `exp2`, `div_wide`) and `phase_step` | `crates/oc-dsp/src/fixed.rs`, `lib.rs`; re-exported as `oc_core::fixed`, `oc_core::audio::phase_step` |
| `ACIDITY`'s DSP, compiled for speed | `crates/oc-dsp/src/acidity/mod.rs` (the sound's parameters `Acidity` and `Note`, its `strike` counter, `Coefficients::new`), `acidity/voice.rs` (`AcidityVoice`: slide, oscillator, envelopes, accent sweep, drive), `acidity/ladder.rs` (the diode ladder, TPT, solved by Thomas); re-exported as `oc_core::apps::acidity::dsp` |
| `ENTROPIC`'s DSP, compiled for speed | `crates/oc-dsp/src/entropic/mod.rs` (the programs, `Lane`, `Entropic`, `LaneCoefficients`, `Coefficients::new`), `entropic/source.rs` (each program's sample, phases and random state in integers), `entropic/filter.rs` (the TPT state-variable filter), `entropic/voice.rs` (`EntropicVoice`, `LaneVoice`), `entropic/analysis.rs` (the band bank and the histogram the applet draws); re-exported as `oc_core::apps::entropic::dsp` |
| `ENTROPIC` as a generator | `crates/oc-core/src/apps/entropic/generator.rs` (`EntropicGenerator`: a lane an output) |
| `ACIDITY` as a generator | `crates/oc-core/src/apps/acidity/generator.rs` (`AcidityGenerator`: the sound on lane 0, the filter envelope on lane 1) |
| How an input moves a setting in its own units | `oc_core::modulation::Rate` (every applet's settings; the shared ones' in `apps/common/`) |
| The supersaw as a generator | `crates/oc-core/src/apps/supersaw/generator.rs` (`SupersawGenerator`: `SupersawParams`, `SupersawSetup`, `SupersawState`, journal/D-044) |
| The generators this image composes (`Sound`) and what an applet publishes (`Params`) | `crates/oc-core/src/apps/sound.rs` (journal/D-044) |
| What a backend plays them with, for this image's instance slots (`Patch`, `Setup`, `Voice`, `Changes`, `Voices`, `Follower`, `Player`; `MAX_INSTANCES` in `apps/mod.rs`) | `crates/oc-core/src/playback.rs` (journal/D-040, D-046) |
| The `Generator` trait, the voice, `Setup`, routes and the voices of every slot, the waveforms, levels and tones (`Basic`) | `crates/oc-core/src/audio/mod.rs`, `audio/wave.rs`, `audio/basic.rs` (journal/D-033, D-040, D-044, D-046) |
| A parameter modulated by a CV input, and its submenu | `crates/oc-core/src/modulation/mod.rs`, `modulation/editor.rs` (journal/D-035, D-036); every instance's assignments, in one pool of the host, and an applet's submenu: `modulation/pool.rs` (`AssignPool`, `Assignments`, `AssignmentsMut`, `AssignMenu`, journal/D-056); a parameter's slot: `modulation/slots.rs` (`slot_of`); reached by the probe through `assign` / `set_assign` on `AppHost` (journal/D-045); what an input reads, a jack or another instance's port (`Source`), and the levels the instances publish to one another (`apps/bus.rs`, `Bus`, filled by `AppHost::update` from each port's `Params::held_level`, journal/D-048) |
| The patch file: its layout, saving and loading through the probe | `crates/oc-probe/src/patch.rs`; an applet's own state: `App::save_state` / `App::load_state`, `oc_core::apps::melody::sequence::Steps`; the protocol's `GetState` / `SetState` (journal/D-050) |
| The module's patch slots from the host | `ListSlots`, `SlotOp`, `SaveSettings` in `crates/oc-protocol/src/lib.rs`, the reply held in `server.rs` (`awaiting`); `Engine::request_patch_from_host`, `take_host_outcome`; `crates/oc-probe/src/slots.rs` (journal/D-060) |
| The freeze: the copy the panel edits, its gesture, what is published | `crates/oc-core/src/apps/mod.rs` (`AppHost::follow_freeze`, `apply_freeze`, `adopt_edits`; `App::takes_long_right`, `App::adopt`), the title bar in `engine.rs` (journal/D-049) |
| The app menu (`up`+`down`) | `crates/oc-core/src/menu.rs` |
| The page `REPLACE`, before the menu replaces an applet that has links, and the links of a slot (`Wire`, `End`, `AppHost::wires`, `AppHost::unplug`) | `crates/oc-core/src/replace.rs`, `crates/oc-core/src/apps/wires.rs` (journal/D-048) |
| Button debouncing and the `up`+`down` chord | `crates/oc-core/src/buttons.rs` |
| The left encoder over a list: round on one screen, stopping at the ends across pages and on a view it scrolls (journal/D-069) | `crates/oc-core/src/walk.rs` (`Walk`) |
| The system settings screen (`SETUP`, boot gestures) | `crates/oc-core/src/system.rs` (routing in `engine.rs`) |
| The global settings page (a long `down`, journal/D-054) | `crates/oc-core/src/global.rs` |
| The screensaver (journal/D-new-screensaver): its state and a frame's steps paced a tick each (`mod.rs`), the picture drawn a band at a time (`scene/mod.rs`), the fire (`scene/fire.rs`), the liquid and its bubbles (`scene/boil.rs`), the integer arithmetic (`scene/fixed.rs`); started in `engine.rs` (`Screen::Screensaver`), its wear measured in `crates/oc-core/tests/screensaver.rs`; the frame last presented, which the probe captures, through `Display::copy_shown` (`platform.rs`) | `crates/oc-core/src/screensaver/` |
| Patches kept on the module (journal/D-060): names, keys by name hash, the stream codec | `crates/oc-core/src/patch/mod.rs` |
| The patch store over a `NorFlash`, `serve` and `start` for every backend, the bank Rack keeps | `crates/oc-core/src/patch/store.rs` |
| The patch playing written down and put back (`AppHost::capture` / `restore`) | `crates/oc-core/src/apps/snapshot.rs` |
| The patch page and its name editor | `crates/oc-core/src/patches.rs` |
| The calibration wizard | `crates/oc-core/src/wizard.rs` |
| ADC / DAC conversion and calibration | `crates/oc-core/src/calibration.rs` |
| Input presence derived from the signal | `crates/oc-core/src/presence.rs` |
| Persistent settings and the flash store | `crates/oc-core/src/settings.rs` (`MemoryFlash` in `testing.rs`) |
| The boot splash | `crates/oc-core/src/splash.rs` |
| Graphics primitives | `crates/oc-core/src/gfx/` (journal/D-030) |
| Text and fonts | `crates/oc-core/src/text/mod.rs`; generated `text/fonts.rs`; the `embedded-graphics` test adapter is `crates/oc-core/tests/common/mod.rs` |
| Where the loop's time goes | `crates/oc-core/src/profile.rs` |
| Deterministic mocks used by every `oc-core` test | `crates/oc-core/src/testing.rs` |
| The pinout (the only file allowed to name a pin) | `crates/oc-board/src/lib.rs` (rule test: `xtask/tests/pin_rule.rs`) |
| The real-time path: what the interrupts own and the loop hands them | `crates/oc-realtime/src/lib.rs` (shared state, bus, timing, mailbox, start and checks), `dac.rs` (the DAC side, `Publisher`, `MutedOutputs`), `screen.rs` (the screen side, `MailboxDisplay`); DMA, ring, handlers: `irq.rs` |
| The two USB serial ports and the log | `crates/oc-firmware/src/usb.rs`, `usb_log.rs` |
| The OLED's blocking initialisation bus, whose `flush` waits for the last bit | `crates/oc-firmware/src/framed_spi.rs` |
| The Teensy's settings flash (boot ROM calls) | `crates/oc-firmware/src/flash_store.rs` |
| The CV inputs converted by the hardware (PIT, XBAR1, `ADC_ETC`, journal/D-055) | `crates/oc-firmware/src/adc_chain.rs` (read by `cv_in.rs`) |
| The OLED's frame in chunks, the DAC's words, FIFO words | `crates/oc-drivers/src/ssd130x.rs` (`FrameStream`), `dac8565.rs`, `fifo.rs` |
| The MPU's regions before the caches (journal/D-067) | `crates/oc-drivers/src/mpu.rs` (`REGIONS`, tested in `tests/mpu.rs`), written by `crates/oc-firmware/src/caches.rs` |
| The loop's bounded wait for the audio interrupt's periods (around a flash operation, journal/D-033) | `crates/oc-drivers/src/wait.rs`, used by `crates/oc-realtime/src/dac.rs` |
| The probe protocol and the module's side of it | `crates/oc-protocol/src/lib.rs`, `server.rs` |
| Pre-flash validation | `crates/oc-image/src/validate.rs` |
| Flash contents from an ELF or a HEX; HalfKay reports | `crates/oc-image/src/flash.rs` (`hex.rs`, `boot.rs`); `crates/oc-halfkay/src/lib.rs` |
| Flash orchestration (the gated HEX of `hex` and `flash`, confirm, invoke loader) | `xtask/src/flash.rs` |
| The rule tests (`unsafe` files, pins, applet guides) and the lexer they read code with | `xtask/tests/unsafe_rule.rs`, `pin_rule.rs`, `applet_guides.rs`; `xtask/tests/common/mod.rs`, tested by `lexer.rs` (journal/D-017) |
| The dependency policy: licences, sources, exceptions and their dates; RustSec advisories | `xtask/src/deps.rs` (test of the real command: `xtask/tests/deps_colour.rs`), `deny.toml`, `.github/workflows/advisories.yml` (journal/D-065) |
| The browser probe and flasher | `crates/oc-web/src/lib.rs`, `web/`, `xtask/src/web.rs` |
| The browser simulator: ticks among samples, buttons held by the hand, generators, monitor, exports | `crates/oc-websim/src/sim.rs`, `inputs.rs`, `monitor.rs`, `abi.rs`; `web/sim/worklet.js`, `web/sim/sim.js`; `xtask/src/websim.rs` |
| The guide of the applet on screen in the browser simulator | `xtask/src/guides.rs`, `web/sim/guides/guide.css`; the status fields `STATUS_APP` and `STATUS_MENU` (`crates/oc-websim/src/abi.rs`), `showGuide` (`web/sim/sim.js`) |
| The C ABI linked into VCV Rack | `crates/oc-vcv-ffi/src/lib.rs` |
| The Rack plugin shim, and its stand-in for the chord | `vcv/OrnamentCrimeAlambic/src/Alambic.cpp` (`appendContextMenu`) |
| Memory map, boot sections | `crates/oc-firmware/MEMORY.md` |
| Release notes; version rule (Rack plugin = `2.<minor>.<patch>`) | `CHANGELOG.md` (checked by `xtask/tests/versions.rs`) |
| Step-0 foundation plan | `.junie/plans/oc-rust-firmware-foundation.md` |
