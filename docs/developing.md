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
| `crates/oc-buildinfo` | Build-script helper: the build identifier ([README](../README.md#build-identifier))             |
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
cargo probe global             # its cells, G1 to G8, and what each gives
cargo probe global g1 kind=num value=16  # one set field by field, named as on its page
cargo probe global g2 kind=env in=clkx4 hold=80ms decay=0  # also kind=lfo rate=0.5hz (or rate=x4, the clock's), kind=sh source=cv1 in=tr2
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
([Hardware safety](../README.md#hardware-safety)).

## Memory layout and boot

The memory map and the i.MX RT boot sections (FlexSPI Configuration Block,
Image Vector Table) are generated by `imxrt-rt`'s `RuntimeBuilder`, driven
from `oc-firmware`'s `build.rs` (`teensy4-bsp` is used without its `rt`
feature), not hand-written. See
[`crates/oc-firmware/MEMORY.md`](../crates/oc-firmware/MEMORY.md), which also
documents why `flip-link` is not used and how stack-overflow protection is
achieved instead.
