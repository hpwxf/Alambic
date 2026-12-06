# `GFX DEMO` — the graphics primitives on five pages

> **A development tool.** `GFX DEMO` shows and measures the screen's
> drawing primitives; it is not meant for playing, and may be removed in a
> later version (journal/D-063).

`GFX DEMO` draws the graphics primitives the applets are built from
(journal/D-030): fonts, controls, curves, sequencer patterns and meters, on
five animated pages. Each page is also a drawing load to measure:
`cargo probe stats` shows what it costs on the module. It sits in the
`TOOLS` column of the app menu.

## Patching

The outputs carry the signals the pages simulate, so a scope can follow
them:

| Port | Default jack | What it carries |
|---|---|---|
| `A` | A | the LFO, ±3 V, a two-second period, in the shape the `CURVES` page picks |
| `B` | B | the Euclidean rhythm, 5 V on a hit, a step every 125 ms |
| `C` | C | the first knob (`ATTACK`), 0 to 5 V |
| `D` | D | the tuner's needle, wobbling around 0 V |

It reads no input.

## Pages and controls

The left encoder turns the pages, round the five; the title bar names the
page (`GFX/FONTS`) and shows where it is among them. The right encoder
changes what the page offers:

| Page | What it shows | Right encoder |
|---|---|---|
| `FONTS` | a line in each text font, from 4×6 to 10×20 | the focused knob, as on `KNOBS` |
| `KNOBS` | four knobs (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`), a selector, a value box, a caption, a bar | the focused knob, by 2.5 %; a click on the left encoder moves the focus to the next knob, a click on the right one sets it back to its start |
| `CURVES` | the LFO scrolling, the envelope the knobs describe, a decaying sample | the LFO's shape: `SIN`, `TRI`, `SQR`, `SAW` |
| `SEQUENCER` | a Euclidean ring of 16 steps, a shift register's bits, dots, a keyboard | the hits on the ring, 0 to 16 (5 at start) |
| `METERS` | a tuner with its needle, a spectrum, bars | the hits, as on `SEQUENCER` |

## Through the probe

The parameters are `PAGE` (`FONTS`, `KNOBS`, `CURVES`, `SEQUENCER`,
`METERS`) and `KNOB1` to `KNOB4` (0 to 1000).

```sh
cargo probe set gfxdemo page meters
cargo probe stats                # what drawing the page costs
```
