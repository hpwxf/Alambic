# The terminal simulator and its scenarios

`oc-sim` runs the module in a terminal: the real `oc-core` engine against an
in-memory platform, on a deterministic virtual clock. It plays no sound: to
hear the module without one, use [the simulator in a
browser](../README.md#the-simulator-in-the-browser). It is a development
tool, for what a terminal does best: a session recorded as a
[scenario](#scenarios), replayed headless, and kept as a regression test.

## Running it

`cargo run -p oc-sim` opens it. The module's 128x64 screen is drawn with
braille characters by default (2x4 dots per cell), so every pixel stays
individually visible and almost every terminal font can render it; the
"module screen" panel keeps this fixed 128x64 size (64x16 characters)
regardless of how wide the terminal is. If your font leaves visible
horizontal banding between braille rows, rebuild with
`cargo run -p oc-sim --features octant` to use denser Unicode octant glyphs
instead (same resolution; needs a font that covers the Symbols for Legacy
Computing Supplement — see below). Like the firmware and the VCV Rack module,
the simulator boots into the boot splash screen (name, version, build
identifier and a border tracing itself around the screen) before the first slot takes over (empty
until an app is picked),
and `o` (or `0`) replays that same boot sequence at any time, exactly like a
host's "Initialize" action.

**Fonts that render octants well** (for `--features octant`): the block is
Unicode 16.0 *Symbols for Legacy Computing Supplement* (around U+1CD00).
SauceCodePro Nerd Font / Source Code Pro usually do **not** include it yet.
Good bets as of 2025–2026:

* [JuliaMono](https://juliamono.netlify.app/) — deliberately wide Unicode;
* [Cascadia Code](https://github.com/microsoft/cascadia-code) (recent builds);
* [Noto Sans Mono](https://fonts.google.com/noto/specimen/Noto+Sans+Mono) /
  Noto Sans Symbols 2 as a fallback face if your terminal can stack fonts;
* Some [Nerd Font](https://www.nerdfonts.com/) like [CaskaydiaMono Nerd font](https://github.com/ryanoasis/nerd-fonts/releases/download/v3.4.0/CascadiaMono.zip) 
  patched builds pick up octants when the upstream face has them.

Quick check in the terminal (should look like a solid 2×4 block, not `?`/`�`):

```text
echo -e '\U1cd00\U1cd01\U1cd02\U1cd03  \U1cd3f'
```

## Keys

The keyboard has two selectable layouts, **AZERTY** (default) and
**QWERTY**, toggled with `l`; a permanent "help" panel below "outputs"
always shows the key map, key and meaning aligned in columns, for whichever
layout is active. They differ only on trigger 1 and the left encoder's
turn: pressing the physical key that types `w` on QWERTY types `z` on
AZERTY (and vice versa), so those bindings swap between the two:

| Action                              | AZERTY | QWERTY |
|---------------------------------------|:------:|:------:|
| pulse / hold trigger 1                | `w` / `W` | `z` / `Z` |
| turn the left encoder anticlockwise (`Shift` for ten detents) | `z` / `Z` | `w` / `W` |

Everything else is the same on both layouts. Both encoders live on six
consecutive keys of the top letter row, skipping quit (`q`) and `p`:
press–turn–turn for the left encoder, turn–turn–press for the right
one:

| Key            | Action                                            |
|----------------|---------------------------------------------------|
| `Tab`          | select which CV input the arrows drive            |
| `←` / `→`      | selected CV input by ±100 mV (`Shift` for ±1 V)   |
| `Home`         | selected CV input to 0 V                          |
| `x` `c` `v`    | pulse triggers 2 to 4                             |
| `X` `C` `V`    | hold triggers 2 to 4 high or low                  |
| `↑` / `↓`      | the module's up / down: the slot on the left / right (on release) |
| `m`            | press up and down together: open the app menu      |
| `u`            | press both encoders together: the page `SETUP`'s `ENC CHORD` names |
| `Shift+↑` / `Shift+↓` | hold up / down, again to release: held a second, a long press (see below) |
| `a`            | press the left encoder                            |
| `e`            | turn the left encoder clockwise (`Shift` for ten detents) |
| `r` / `t`      | turn the right encoder anticlockwise / clockwise (`Shift` for ten detents) |
| `y`            | press the right encoder                           |
| `Y`            | hold the right encoder, again to release: held a second, a long press |
| `1` `2` `3`    | paused, real time, 50x                            |
| `Space`        | run a single tick while paused                    |
| `o` / `0`      | reset the module (replays the boot splash screen) |
| `l`            | switch between AZERTY and QWERTY                  |
| `q` / `Esc`    | quit                                              |

A plain `↑`/`↓`/`z x c v` press is only held for a handful of ticks — long
enough to register as a clean edge, too short for two separate keystrokes to
reliably overlap. That is enough for the module's up/down and trigger
reactions on their own, but **up and down held together** opens the app menu,
which needs a real overlap. `m` presses both in the same tick, which is the
one-keystroke way to do it; to hold them by hand instead, press `Shift+↑` then
`Shift+↓` (in either order), and `Shift+↑`/`Shift+↓` again to release them.
A long press is formed the same way, as a terminal sends no key release and
holding a key down would only repeat it: `Shift+↑`, a second of real time,
then `Shift+↑` again opens the shown app's routing page; the left encoder's
click closes it, as every page. The encoders' presses and turns do
what each app gives them; the panel's gestures are under [*Apps and the app
menu*](../README.md#apps-and-the-app-menu).

## Settings

The module's settings (calibration, screen and encoder preferences, trigger
delay) can be kept between sessions in a file, a raw image of the 16 KiB
settings flash the module itself uses, managed by the same store; its patches
likewise, in an image of the 44 KiB patch flash:

```sh
cargo run -p oc-sim -- run --settings module.bin --patches patches.bin   # created on first save
```

Without `--settings` the simulator starts from the defaults every time, which
is what the scenarios rely on; without `--patches` the patch page works for
the session only. In VCV Rack both travel with Rack's patch; the browser simulator keeps them
in the browser, and gives them as these files
([README](../README.md#the-simulator-in-the-browser)).

## Scenarios

Inputs can be recorded and replayed, which turns a bug found by hand into a
committed regression test:

```sh
cargo run -p oc-sim -- run --record bug.scn   # play, then quit
cargo run -p oc-sim -- replay bug.scn         # headless, prints the final state
```

The format is plain text and meant to be edited and reviewed:

```text
ticks 40
0  cv 2 -2500
10 trigger 1 high
20 encoder 2 +15
```

[`crates/oc-sim/tests/scenarios/`](../crates/oc-sim/tests/scenarios/) holds the committed scenarios, each with a
golden snapshot of the resulting screen; how they are checked and
regenerated: [`TESTING.md`, Level 4](../TESTING.md#level-4--simulator-scenarios).
