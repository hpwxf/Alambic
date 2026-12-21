# Developing Alambic

What a contributor needs beyond the [README](../README.md): how the code is
laid out, the commands used every day, where the tests are described, the
live probe and the memory layout. The rules every change keeps are in
[`AGENTS.md`](../AGENTS.md), the decisions and their reasons in
[`journal/`](../journal/README.md), and the terminal simulator with its
scenarios in [simulator.md](simulator.md).

## The code map

| Path                 | Role                                                              |
|----------------------|-------------------------------------------------------------------|
| `crates/oc-core`     | `no_std`, `forbid(unsafe_code)` core: platform traits, engine, UI  |
| `crates/oc-dsp`      | `no_std` signal processing of the applets, compiled for speed      |
| `crates/oc-drivers`  | `no_std` peripheral protocols (DAC8565, OLED controllers, triggers, shared SPI bus) |
| `crates/oc-board`    | The pinout, the only place naming a Teensy pin, and the board's clocks and timings |
| `crates/oc-realtime` | The audio interrupt: the DAC written by DMA, the screen sent between its bursts |
| `crates/oc-firmware` | Teensy 4.0 binary: wiring, the loop, USB, settings                 |
| `crates/oc-protocol` | `no_std` messages and server of the live probe (postcard over COBS) |
| `crates/oc-probe`    | Host tool talking to a running module over its probe port          |
| `crates/oc-image`    | Pre-flash image gate; the flash contents of a validated ELF or HEX |
| `crates/oc-halfkay`  | The Teensy bootloader's write protocol, as reports to send          |
| `crates/oc-web`, `web/` | Browser probe and flasher: WebAssembly core and a static page   |
| `crates/oc-sim`      | Native backend and terminal UI, with a deterministic virtual clock ([docs/simulator.md](simulator.md)) |
| `crates/oc-websim`, `web/sim/` | The simulator in a browser, its outputs heard through Web Audio |
| `crates/oc-vcv-ffi`  | `staticlib` exposing a C ABI to the VCV Rack 2 module              |
| `vcv/OrnamentCrimeAlambic` | The Rack SDK plugin shim: module declaration and widget only, no behaviour |
| `crates/oc-buildinfo` | Build-script helper: the build identifier ([below](#the-build-identifier))             |
| `xtask`              | Build, packaging, flashing, browser and VCV plugin automation       |

`oc-core` holds **all** behaviour. The four backends (the firmware, the
terminal and browser simulators, VCV Rack) only differ in how they read and
write signals, which is what makes the simulators a meaningful proxy for the
hardware.

## Requirements

The toolchain is pinned by `rust-toolchain.toml`; `rustup` installs everything
on first build, including the `thumbv7em-none-eabihf` target and `llvm-tools`.
Checking the dependencies against the RustSec advisories, which CI does on
its own, needs `cargo install --locked cargo-deny@0.20.2` (`TESTING.md`,
level 0b).

## Everyday commands

```sh
cargo test              # host crates only (see below)
cargo clippy --all-targets --all-features -- -D warnings
cargo run -p oc-sim     # terminal simulator (simulator.md)
cargo xtask ci          # the definition of done, as CI runs it, in order
cargo xtask deps        # dependencies: licences, sources, exceptions

cargo xtask build       # cross-compile the firmware (release)
cargo xtask size        # selective section table + layout checklist
cargo xtask hex         # dist/oc-firmware.hex, through the pre-flash gate

# OLED controller override (stock O&C is SH1106):
cargo xtask build --features ssd1306
cargo xtask hex -F ssd1309
```

### Why the firmware is not in `default-members`

`oc-firmware` only compiles for `thumbv7em-none-eabihf`. It is a workspace
member but is excluded from `default-members`, so a bare `cargo build`,
`cargo test` or `cargo clippy` operates on host crates only and never tries to
build ARM code for the host. Build it explicitly:

```sh
cargo xtask build
# or
cargo build -p oc-firmware --target thumbv7em-none-eabihf --release
```

## Testing

Every verification level — static checks, host unit and property tests,
criterion benchmarks, simulator scenarios, the pre-flash image gate, and the
step-by-step **manual hardware validation checklist** — is documented with
its exact command and what it does (and does not) prove in
[`TESTING.md`](../TESTING.md). Start there before touching a real module.

## What has been checked

The cross-compilation chain, the shared core, the simulators, the Teensy
firmware, the safe flashing tool and the VCV Rack 2 module are in place,
with host tests throughout. On a real module (TLM Audio build), the SH1106
OLED, the USB log and probe ports, the encoders and buttons, the CV inputs
and outputs, the trigger inputs, the calibration wizard, the settings flash
and the audio path have been checked (Level 9 of
[`TESTING.md`](../TESTING.md#level-9--manual-hardware-validation)).

Not checked yet: the DAC8565's simultaneous update; the inputs are read
within about 20 mV only. The VCV Rack plugin builds against the real Rack
SDK and loads in Rack, but its panel and controls have not been checked
systematically there, nor its audio listened to. The Renode boot smoke test
is not written. The full list: `TESTING.md`, *What is not tested yet*.

## Performance and the probe

`cargo bench` times the tick, the applets, the conversions and the graphics
on the host (`TESTING.md`, Level 3): a regression guard, not the module's
figures, since the target is a 600 MHz Cortex-M7 with the code in ITCM.
Screen rendering costs about three orders of magnitude more than the state
update, and an OLED panel cannot show more than about 60 frames per second
anyway, so the redraw rate is decoupled from the control loop through
`Engine::set_render_interval`.

On the module itself, the engine times every stage of the loop on the core's
cycle counter (journal/D-029), the audio interrupt's included, and the probe
gives it as a table:

```sh
cargo probe stats              # mean and longest time of each stage, loop jitter
cargo probe stats --fresh 10   # the same over the next ten seconds only
cargo probe stream --every 10  # inputs, codes, outputs and triggers every 10 ticks
cargo probe out A -2000        # hold output A at -2 V until Enter, printing the inputs
cargo probe screen --png s.png # capture the screen as the module shows it
cargo probe reboot             # restart into the bootloader (any firmware version: at 134 baud if need be)

cargo probe apps               # the applets, the running one marked
cargo probe app ratchet        # its parameters and values, observables, actions
cargo probe set ratchet prob 50  # as the panel would, within its bounds
cargo probe get supersaw freq  # a parameter or what it plays now
cargo probe act ratchet burst  # an action, here a burst as the left click starts one
cargo probe select tone        # put it in the slot shown; `select tone @2` in slot 2 (slots count from 1)
cargo probe assign supersaw detune input=cv2 mode=add  # a parameter's CV input, field by field
cargo probe assign supersaw detune mult=0.5 max=3  # its operations, in the order typed, instead of those it had; `ops=none`
cargo probe assign @2 note input=1:note  # an app's port, as the submenu names it: slot 1, NOTE
cargo probe add ratchet        # put RATCHET in the first empty slot, on the free outputs
cargo probe instances          # the four slots, @1 to @4, where their ports go
cargo probe route @1 sub=off   # its routing page from afar: sub=off, brst=d, clock=tr2, clock=1:thru, reset=off
cargo probe route @1 clock=clkx4  # the module's clock at a ratio (clk, clkx4, clk/2), its reset: rst, or a cell: g1
cargo probe clock              # the module's clock; `clock bpm=96`, `clock source=tr1 ppb=4`, `clock run=off`
cargo probe cells             # its cells, G1 to G8, and what each gives
cargo probe cells g1 kind=num value=16  # one set field by field, named as on its page
cargo probe cells g2 kind=env in=clkx4 hold=80ms decay=0  # also kind=lfo rate=0.5hz (or rate=x4, the clock's), kind=sh source=cv1 in=tr2
cargo probe assign @1 length input=g1  # a setting on a cell
cargo probe set @2 prob 50     # @N names the instance in slot N; a name, the first of that app
cargo probe focus @2           # show it on the screen; `remove @2` empties the slot
cargo probe save live.toml     # the whole patch to a file: applets, routes, settings, CV inputs, MELODY's steps, clock and cells
cargo probe load live.toml     # back onto the module, in place of everything; never the calibration
cargo probe slots              # the module's own patch slots, 1 to 8, as its patch page lists them
cargo probe slot save 3 --name live  # the patch playing into slot 3, in the module's flash; also load, rename, delete
cargo probe slot check         # save, load, compare, rename and delete slot 8, ten rounds: flash writes checked
cargo probe settings-save      # store the settings, as SAVE on the settings screen
cargo probe screensaver        # start the screensaver, as its line of the global page; any button or encoder stops it
```

`cargo probe` is an alias of `cargo run -q -p oc-probe --`. The tool finds the
module's probe port by itself (`--port` to name it); it is the second of the
module's two USB serial ports, the first being the text log. Closing the tool
ends the session, which releases every held output. As for flashing, check
the module's build before plugging USB into it while the case powers it
([Before the first flash](../README.md#before-the-first-flash)).

## Memory layout and boot

The memory map and the i.MX RT boot sections (FlexSPI Configuration Block,
Image Vector Table) are generated by `imxrt-rt`'s `RuntimeBuilder`, driven
from `oc-firmware`'s `build.rs` (`teensy4-bsp` is used without its `rt`
feature), not hand-written. See
[`crates/oc-firmware/MEMORY.md`](../crates/oc-firmware/MEMORY.md), which also
documents why `flip-link` is not used and how stack-overflow protection is
achieved instead.

## Flashing from the command line

The module stays powered by the case while USB is plugged in: check its
build first ([Before the first flash](../README.md#before-the-first-flash)).
A firmware cannot brick the module (HalfKay is in ROM); its residual risks
are electrical, a pin wired as an input driven, a voltage out of range, and
are met by one reviewed pinout table in `crates/oc-board/src/lib.rs`, the
only file allowed to name a pin, not by the upload tool.

```sh
cargo xtask flash --dry-run    # validate everything, upload nothing
cargo xtask flash              # validate, show the digest, ask, restart the module into its bootloader, upload
cargo xtask flash --yes        # no confirmation prompt (for CI)
```

To restart the module into its bootloader, the command opens only the
serial ports that carry the module's USB identifiers, and only while they
belong to one device: at that line rate any Teensyduino board would restart
too, and the loader would write into it, and the module's identifiers are
shared with other Rust Teensy 4 firmwares. When no port of the module is
found, it may be unplugged or already in its bootloader: press PROGRAM.
Name the module's port with `--port` only when it is there but not
recognised (a host that lists ports without USB identifiers, such as
FreeBSD) or when several devices show its identifiers.

The upload itself is delegated to `teensy_loader_cli` (`brew install
teensy_loader_cli` on macOS), which speaks the proven HalfKay HID protocol.
What `xtask` adds is the validation that tool lacks; if any check fails it
reports **all** the problems, exits non-zero, and never invokes the uploader:

| Check                                      | On failure |
|--------------------------------------------|------------|
| ELF, 32-bit, little-endian, `ET_EXEC`      | abort      |
| machine is `EM_ARM`                        | abort      |
| loadable size within 1984 KiB              | abort      |
| FlexSPI Configuration Block at `0x6000_0000` | abort    |
| reset vector and stack pointer in valid memory | abort  |
| built for `thumbv7em-none-eabihf`          | abort      |
| Teensy detected                            | warning    |
| SHA-256 shown, confirmation requested      | `--yes` skips |

It then prints the loadable size, the entry point, the initial stack pointer
and the SHA-256; how to read them: `TESTING.md`, Level 8.

### ELF or HEX

The build produces an **ELF**,
`target/thumbv7em-none-eabihf/release/oc-firmware`; `cargo xtask hex` turns
it into an **Intel HEX** file, `dist/oc-firmware.hex`, with the toolchain's
own `llvm-objcopy`. The HEX is the format PJRC's tools read: the Teensy
Loader application and `teensy_loader_cli`. Use it to install without this
repository's tooling, or to hand a firmware to someone who uses PJRC's
loader; CI uploads it as a build artefact. `cargo xtask flash` writes the
same HEX itself before invoking the loader, so running `cargo xtask hex`
first is never needed. Both commands run the whole gate on the HEX they
write: the ELF's checks, then the HEX's own (below), then that the two
describe the same flash contents byte for byte; a HEX that fails is
removed from `dist/`.

The checks above need the ELF: a HEX holds only addresses and bytes, so
neither the architecture, nor the target, nor the vector table can be
verified from it. The browser flasher ([in the browser](../README.md#in-the-browser-nothing-to-install))
therefore prefers the ELF, and gives a HEX reduced checks: valid records
and checksums, an end record (a truncated download is refused), every byte
inside the application flash and none written twice, and the boot header
the boot ROM reads (FlexSPI Configuration Block, Image Vector Table, boot
data), which every Teensy 4.0 firmware carries (journal/D-031). The flash
contents the page derives from the ELF and from its HEX are the same, byte
for byte: `cargo xtask hex` and `cargo xtask flash --dry-run` check it on
every build, CI's included (`TESTING.md`, Level 8).

## The browser page: probe and flasher

The module's live probe ([`cargo probe`](#performance-and-the-probe)), and a flasher, run in a web page (journal/D-031), for anyone
without the Rust toolchain. Each version tag publishes it at
**https://hpwxf.github.io/Alambic/**, and attaches the firmware to the
[GitHub release](https://github.com/hpwxf/Alambic/releases): the ELF and HEX
for the stock SH1106 panel, the HEX for SSD1306 and SSD1309 panels, and their
SHA-256 (journal/D-034). To build the page yourself:

```sh
cargo xtask web                              # builds dist/web/
python3 -m http.server -d dist/web 8000      # then open http://localhost:8000
```

It needs Chrome or Edge on a desktop (Web Serial and WebHID; neither Firefox
nor Safari has them) and a secure context: `localhost` or https. The probe
side does what `cargo probe` does: screen capture (live too), profile, sample
stream, held outputs, and an *Apps* panel that reads and sets each applet's
settings and their CV inputs as `cargo probe set` and `assign` do. Under it,
*Clock and cells* shows and sets the module's clock and `G1` to `G8`, as
`cargo probe clock` and `cells` do. The flash side takes the firmware **ELF**, with the
same checks as `cargo xtask flash`, or an Intel **HEX** (the CI artefact,
say) with reduced checks ([ELF or HEX](#elf-or-hex)); it shows the file's
SHA-256 and writes it through the bootloader (HalfKay) after an explicit
confirmation; with the probe
connected it restarts the module into the bootloader itself. `cargo xtask
web` needs the `wasm-bindgen` command line at the version `Cargo.lock` pins
(it says which, and how to install it). Both sides have been tried on a
module from Chrome on macOS; `cargo xtask flash` stays the reference for
development. Each build stamps the page's scripts with a fingerprint of
what it built (`app.js?v=…`), so a plain reload picks up a rebuilt page:
Chrome would otherwise keep the previous `app.js` under a new page, whose
new buttons then do nothing.

## The boot log

The firmware drives **no** UART: every LPUART available on pins 0-23
collides with the panel (the pinout is one reviewed table in
`crates/oc-board/src/lib.rs`, the only file allowed to name a pin). Boot
diagnostics go out over **USB CDC** instead (a virtual serial port on the
Teensy's native USB), which shows two serial ports: the text log first, the
binary probe protocol second (journal/D-029). After flashing with the cable
still plugged in:

```sh
# macOS — the ports usually appear as cu.usbmodem*1 (log) and *3 (probe)
ls /dev/cu.usbmodem* 2>/dev/null
cat /dev/cu.usbmodem*1          # or: cat … | tee boot.log; Ctrl-C to stop
```

The log carries the boot and the events only (settings loaded or saved,
errors, restarts); live values and the loop profile come from `cargo probe`
(`stats`, `stream`, `inputs`). It is held until a program opens the port, so
there is no hurry: the boot lines come first, however late it starts. `cat`
keeps every line in the terminal's scrollback, where `screen` scrolls them
out of its own window (`screen -L` would keep them in `screenlog.0`).

Setting either port to 134 baud restarts the module into its bootloader
(Teensyduino's convention): `stty -f /dev/cu.usbmodem…1 134` with macOS's own `stty` (`/bin/stty`), or `stty -F …` with GNU coreutils.

The lines to expect, and what the onboard LED's flash groups mean before
SPI claims its pad (a Morse SOS is a panic): `TESTING.md` 9.1.

The calibration a module starts from is the reference firmware's factory
one, `Calibration::FACTORY` in `crates/oc-core/src/calibration.rs`: both
stages invert, 0 V input at ADC code 2730, 10 V over each converter's
range (journal/D-006, D-026).

## The build identifier

Under the version, every backend's splash screen shows which build is
running: the short commit hash, suffixed `-dirty` when a tracked file differed
from that commit at build time (untracked files do not count). It is computed
by `crates/oc-buildinfo` from each backend's build script, through
[vergen-gix](https://crates.io/crates/vergen-gix) (pure Rust, no `git` binary
needed), and is empty when building outside a git checkout. A source edit
shows as `-dirty` at the next build; a documentation-only edit, from the next
`git add` or commit. Set `OC_BUILD_ID` in the environment to impose a value
instead (journal/D-025).

## The VCV Rack plugin

`crates/oc-vcv-ffi` builds `oc-core` into a `staticlib` behind a small,
defensive C ABI (every function tolerates a null pointer or an out-of-range
index, and no Rust panic is allowed to unwind across the boundary). The C++
side, `vcv/OrnamentCrimeAlambic`, is a thin shim required by the Rack SDK: module
declaration, port/param mapping, and a widget that reads the framebuffer —
**no behaviour lives there**. The whole point is that the module inside VCV
Rack runs the exact same `oc-core` engine as the firmware and the simulator,
right down to the boot sequence: a freshly constructed engine (`Alambic()`)
and Rack's own "Initialize" action (`Alambic::onReset`, wired to
`oc_engine_reset`) both show the same splash screen — the module's name and
version centred on the screen, the build identifier under it, with a one-pixel border tracing itself around
the edge — before the first slot, empty, takes over.

Building it needs a [Rack SDK](https://vcvrack.com/downloads) (not the full
Rack source) matching your platform, extracted anywhere:

```sh
cargo xtask vcv build --rack-dir /path/to/Rack-SDK     # or set $RACK_DIR
cargo xtask vcv install --rack-dir /path/to/Rack-SDK   # build + drop into your Rack user folder
cargo xtask vcv clean                                  # wipe plugin + oc-vcv-ffi artefacts
```

`build` and `install` rebuild `oc-vcv-ffi`, regenerate its C header with
`cbindgen`, and copy it next to the plugin sources before invoking the Rack
SDK's own `Makefile` — a plain `make` in `vcv/OrnamentCrimeAlambic` never sees a
stale header or a staticlib built for the wrong profile. `vcv install`
finishes by running the SDK's own `install` target, which already knows the
correct plugin folder for the current OS. If a C++ rebuild looks polluted by
older objects or a previously linked `plugin.*`, run `vcv clean` first: it
removes the plugin's `build`/`dep`/`dist` trees, the linked binary, the
copied header, and Cargo's host artefacts for `oc-vcv-ffi`, without needing
a Rack SDK path.
