# Host tools for agents

Routed from `AGENTS.md`: the commands and the rules of the tools around the
firmware (flashing, probe, browser, VCV Rack, release, benchmarks). How to
run each verification level and what it proves: `TESTING.md`. User-facing
usage: `README.md`.

## Commands

```sh
# Firmware variants and flashing (journal/D-016, D-033)
cargo xtask build|hex --features ssd1306      # OLED override (default SH1106); ssd1309 also available
cargo xtask flash --features oled-spi-8mhz    # OLED at 8 MHz, DAC at 22 MHz (TESTING.md 9.3d)
cargo xtask flash --features formats-0.8     # also reads v0.8.0's formats, to migrate a module from it; never released (journal/D-077)
cargo xtask flash --no-default-features      # reads the current formats alone, not the release before's (journal/D-077)
cargo xtask flash --features settings-stress  # test firmware: 300 settings saves at power-up (TESTING.md 9.5c), never for a module in use
cargo xtask flash --dry-run                   # validate only, upload nothing
cargo xtask flash                             # validate, show SHA-256 digest, confirm, upload
cargo xtask flash --port /dev/cuaU0           # restart the module on that port: where the host lists it without USB identifiers

# Live probe of a running module (journal/D-029)
cargo probe stats                             # also ports, info, stream, out, inputs, triggers, sweep, screen, reboot, screensaver
cargo probe app ratchet                       # the applets' model (D-043): also apps, get, set, act, select, assign (D-045), instances, add, remove, focus, route (D-046)
cargo probe clock source=tr1 ppb=4            # the module's clock; `cells`, its cells (`cells g1 kind=num value=16`): D-074
cargo probe save live.toml                    # the patch to a TOML file, `load` puts it back (D-050)
cargo xtask patches export patches.bin out/   # every slot of a patches image (--patches, the web's Download patches) as such a file
cargo probe slot check --rounds 20            # the module's own slots (D-060): save, list, load, compare, rename, delete an empty slot; also slots, slot save|load|rename|delete, settings-save
scripts/profile-supersaw.sh 10 label         # SUPERSAW's profile through the probe (CV assigned by it)
INSTANCES=4 DETUNE_INPUT=cv1 scripts/profile-supersaw.sh 10 label   # four at once, one output each, all on CV1
INSTANCES=4 scripts/profile-acidity.sh 10 label   # ACIDITY's profile, one to four instances (RESO, DRIVE in the environment)

# VCV Rack 2 plugin (needs a downloaded Rack SDK)
cargo xtask vcv build --rack-dir <path>
cargo xtask vcv install --rack-dir <path>     # build + drop into the Rack user plugin folder
cargo xtask vcv clean                         # wipe plugin + oc-vcv-ffi build artefacts

# Browser probe and flasher into dist/web/ (needs the wasm-bindgen CLI at the pinned version, journal/D-031),
# and the browser simulator into dist/web/sim/ (journal/D-064)
cargo xtask web
python3 -m http.server -d dist/web 8000       # http://localhost:8000/sim/ for the simulator
# From another device (a phone): audio worklets need https or localhost, and over plain http to the
# Mac's address browsers hide AudioWorkletNode. A quick tunnel gives an https URL, public while it runs:
cloudflared tunnel --url http://localhost:8000   # brew install cloudflared; open https://<name>.trycloudflare.com/sim/
cargo probe save web/sim/demos/<id>.toml       # a demo of the simulator's page: the module's patch, plus its entry in index.json

# Dependency policy (journal/D-065, TESTING.md level 0b)
cargo xtask deps                              # licences, sources, path dependencies, deny.toml's exceptions dated
cargo xtask deps --dates                      # the exceptions' revisit dates against today
cargo xtask adr check                         # the journal's numbers and a line's provisional identifiers
cargo xtask adr land                          # numbers a line's provisional identifiers, once rebased on master; drops a new entry's own revisions
cargo install --locked cargo-deny@0.20.2      # once: the version advisories.yml pins
cargo deny check advisories                   # RustSec advisories, fetched from the network

# Measurements on the host
cargo run -p oc-core --example aliasing --release   # SUPERSAW's folding by FFT, C2-C8 (add a dir for WAVs)
cargo bench                                         # criterion; HTML report in target/criterion/report/index.html
cargo bench -p oc-core --bench graphics             # text and shapes against embedded-graphics, demo pages
```

**Release** (`.github/workflows/release.yml`, journal/D-034): pushing a tag
`vX.Y.Z` equal to the workspace version builds the firmware images onto a
GitHub release; `pages.yml` deploys `dist/web` to GitHub Pages. The Rack
plugin's version is `2.<minor>.<patch>` of the workspace's
(`xtask/tests/versions.rs`).

## Rules

* **The pre-flash gate stays a pure function over bytes**
  (`validate_image(&[u8]) -> Result<...>`), reachable from tests through
  `xtask/src/lib.rs`; never fold it back into `main.rs`.
  `xtask/tests/validate_image.rs` builds synthetic ELF buffers in memory and
  needs no firmware build. The gate lives in `oc-image` so the browser
  flasher runs the same one: keep that crate free of OS dependencies.
  `cargo xtask hex` and `cargo xtask flash` both run the whole of it on the
  HEX they write (`oc_image::flash::elf_and_hex`, through
  `xtask/src/flash.rs`'s `write_gated_hex`): the ELF laid out as flash
  contents, the HEX read back, the same bytes in both; a refused HEX is
  removed, an earlier one first; the loader gets a private copy of the
  bytes checked (`xtask/tests/hex_gate.rs`). A check on the real firmware belongs there, not in a test that
  skips when the artifacts are missing: `cargo test` runs before the
  firmware is built.
* **`oc-probe`'s command line** (`serialport`, `clap`, `png`, the `port`
  module) sits behind its default `cli` feature; the client and the text
  rendering must build without it, `oc-web` depends on them that way.
* **The browser simulator's module imports nothing** (journal/D-064): the
  audio worklet instantiates it with an empty import object, and has no
  `TextDecoder` for `wasm-bindgen`'s glue. `cargo xtask web` refuses a module
  with an import; a dependency that needs one (`getrandom`, `web-sys`, a
  clock) does not belong in `oc-websim`. Its exports (`abi.rs`) take and
  return integers and addresses only, and `web/sim/worklet.js` mirrors them
  (`STATUS_LEN`, the layouts); change both together. A value of the core
  the page needs is exported, never copied into JavaScript (the CV range,
  `oc_sim_cv_min` / `oc_sim_cv_max`); the worklet calls an export before
  it reads `memory.buffer`, and reads a render only as far as
  `oc_sim_rendered` says. After a trap it drops the instance and every
  gesture until the user's *Restart* boots a new one.
* **A scenario holds inputs only** (journal/D-013, R4): a recording opens
  on the input levels in force (a button or trigger held then replays as
  pressed at that tick), and replays from a module freshly powered on; the
  applets chosen, the settings and the patches before it are not
  in it, nor the `--settings` and `--patches` files.
* **A simulator demo is built, not stored** (journal/D-064): `web/sim/demos/`
  holds the patch file and the page's entry; `cargo xtask web`
  (`xtask/src/demos.rs`) loads it through the probe server over the
  simulator and writes the patches image, and fails on a patch it cannot
  load whole or that does not come back from the image. It does so in the
  boot splash, the applets at rest: let one play and `CHANGE` redraws its
  steps between two readings. Never commit a
  `.patches` image. A demo is kept in the file's current form
  (journal/D-064): `build` refuses one in an older `format`, one with
  anything passed over, and a demo `index.json` lists without its file;
  `every_demo_builds` runs it on the repository's demos, so CI does too.
  When the format or a name changes, the demos are rewritten in the same
  change, never left to what the tool still reads.
* **A patches image becomes patch files through the simulator** (journal/D-050,
  D-060): `cargo xtask patches export` (`xtask/src/patches.rs`) starts a
  simulator on the image (refusing one whose patches cannot be read, rather
  than taking it for empty), then lists, loads and reads each slot through
  the probe's server (`xtask/src/loopback.rs`, shared with the demos), with
  the requests `cargo probe slot` and `save` send the module, so a file says
  what the module would play. A slot loaded in part is said so; one
  unreadable or that does not load is left out, with what the load said,
  the others exported all the same. A file of the same name is replaced.
* **The simulator's guides are built, not stored** (journal/D-064):
  `cargo xtask web` (`xtask/src/guides.rs`) renders each applet's
  `README.md` into `dist/web/sim/guides/<directory>/`, with the images it
  shows, and writes `guides/index.json`, the map from an applet's index
  (`AppId::index`, which the module reports in its status block) to its
  guide, and where the list of guides is, shown while the app menu is
  open (the status block says so too). It fails on an applet without a guide or with two, a title
  (`` # `NAME` ``) naming no applet, a link other than to another guide
  (`../<directory>/README.md`, no anchor: headings carry no identifier), a
  companion page or an address, or an image outside the guide's directory.
  A companion page is another Markdown file beside the guide that it links
  to (`catalyst/PATTERNS.md`), rendered beside the guide's page as
  `<name>.html`, its link to `README.md` leading back to the guide. Their style sheet is
  `web/sim/guides/guide.css`.
* **`oc-sim`'s terminal interface stays behind its `tui` feature**: the
  simulator itself (`Simulator`, scenarios, clock) must build for
  `wasm32-unknown-unknown` without it (CI runs clippy on `oc-websim` for that
  target).
* **Restarting into the bootloader never depends on the probe protocol**:
  `cargo xtask flash` and, past a version refusal, `cargo probe reboot` set
  a module port to 134 baud, which every firmware since lot 3b3 honours
  (`oc_probe::port::restart_into_loader`). That rate restarts any
  Teensyduino board too, so no tool opens a port it has not identified as
  the module's by its USB identifiers, nor one of several devices showing
  them (the pair is shared with other Rust Teensy 4 firmwares), unless the
  user names it (`--port`;
  `oc_probe::port::Candidates::to_open`, tested in
  `crates/oc-probe/tests/port.rs`). The probe messages a tool of any
  version needs (`Hello`, the version refusal, `RebootToLoader`) keep their
  rank: new variants of `Request`, `Reply` and `Error` go last
  (`crates/oc-protocol/tests/stable.rs`).
* **The HalfKay bootloader cannot be erased** by application firmware
  (separate chip, ROM); pressing PROGRAM always restores it, so bricking is
  not a real risk here. The flash validations save time and catch
  wrong-architecture images; what they do protect is the top 64 KiB of the
  flash (`crates/oc-firmware/MEMORY.md`): an image reaching it would lose
  the settings and the patches, and in the last sector Teensyduino's
  restore program, the image the 15-second press on PROGRAM writes back.
* **Benchmarks are a regression guard, not a hardware measurement**
  (`TESTING.md`, Level 3); the hardware measurement is the engine's own
  profile (`docs/agents/firmware.md`, "Measuring costs").
* **The VCV Rack module is not checked systematically inside Rack**
  (`TESTING.md`, "What is not tested yet"), and CI does not build it: it
  needs the Rack SDK (`RACK_DIR` / `--rack-dir`).
