# `SUPERSAW`

Seven detuned band-limited sawtooths around one pitch (journal/D-037), after
Adam Szabo's measurements of the Roland JP-8000: a PolyBLEP sawtooth bank with
a one-pole high-pass on the fundamental, a blend into a pulse with variable
width, mono or stereo spread, and a sub-octave sawtooth. It lives in the
`SOUND` column of the app menu.

## Patching

| Port | Default | What it carries |
|---|---|---|
| `L/MONO` | A | all seven voices with `STEREO OFF`, or the centre voice and three side voices (left half) with `STEREO ON` |
| `R/MONO` | B | all seven voices with `STEREO OFF`, or the centre voice and the other three side voices (right half) with `STEREO ON` |
| `SUB` | C | a sawtooth an octave below the fundamental, whatever `SHAPE` is set to |

Output D is left free at 0 V. Every output port can be routed to another jack
or to `OFF` on the routing page (a long press of `up`); a port routed to `OFF`
is not prepared. Because the ports carry audio, they are not offered as
internal CV sources to other apps.

`SUPERSAW` has no trigger input and plays continuously: pair it with an
external VCA or assign an envelope to `LEVEL` with `MUL` to shape its notes.

## The bank and its waveform

* **Detune and mix** follow Szabo's JP-8000 curves: six side voices spread
  around the centre voice (from −11.0 % to +10.7 % at full `DETUNE`), mixed
  against the centre by `MIX` and normalised so the loudness stays about the
  same across the range.
* **High-pass**: the summed voices go through a one-pole high-pass tuned on
  the fundamental, keeping the low end clean when the side voices spread below
  it. The outputs run as falling sawtooths so the filter's spikes sit in the
  upper half of the DAC's headroom.
* **Shape and width**: `SHAPE` blends each of the seven voices from a sawtooth
  (0 %) to a pulse (100 %) by subtracting a phase-shifted copy of the same
  sawtooth, keeping the loudness steady; `WIDTH` sets that pulse's width from
  a square at 50 % down to 5 %. `SUB` stays a pure sawtooth throughout.
* **Stereo**: with `STEREO ON`, the six side voices split evenly between
  `L/MONO` and `R/MONO` (a wide, a middle and a narrow voice on each side, of
  mixed signs), with the centre voice present on both.

## Settings

The left encoder picks a setting, stopping at the first and the last, the
right one changes it; two pages, five
waveform settings on the first and `LEVEL` / `STEREO` on the second, with a
scroll bar on the left.

| Page | Setting | Range | At start | What it does |
|---|---|---|---|---|
| 1 | `NOTE` | C1–C8 | A2 | the pitch; takes `CV1` at start, added at one volt per octave |
| 1 | `DETUNE` | 0–100 % | 50 % | how far the six side voices spread from the fundamental |
| 1 | `MIX` | 0–100 % | 50 % | how loud the side voices are against the centre |
| 1 | `SHAPE` | 0–100 % | 0 % | blends each voice from a sawtooth into a pulse |
| 1 | `WIDTH` | 5–50 % | 50 % | the pulse's width at `SHAPE` 100 %, a square at 50 % (PWM through its input) |
| 2 | `LEVEL` | 0–3 V | 1.0 V | the peak level of one sawtooth, the bank scaled to match |
| 2 | `STEREO` | `OFF` / `ON` | `OFF` | whether `L/MONO` and `R/MONO` carry all seven voices or left and right halves |

## CV inputs

Every setting but `STEREO` takes an input, chosen in the submenu the right
encoder's click opens (*Assigning an input* in the main `README.md`). At
start, only `NOTE` has one (`CV1`, `ADD` at 1 V/octave); the others take none
so an unplugged jack moves nothing.

* `NOTE`: 1 V/octave (`ADD` offsets the panel's note, `SET` follows from C4 at
  0 V, `MUL` scales the frequency with 5 V leaving it unchanged).
* `DETUNE`, `MIX`, `SHAPE`: 20 % per volt (0–100 % over 0–5 V).
* `WIDTH`: its full course (5–50 %) over 0–5 V, 9 % per volt.
* `LEVEL`: 0–3 V over 0–5 V; with `MUL`, a 0–5 V envelope acts as a VCA.

`MELODY` plays `SUPERSAW` without a cable: in `NOTE`'s submenu, turn `INPUT`
past `CV4` to `1:NOTE` (`MELODY` in slot 1) so the bank tracks the melody's
pitches directly.

## The screen

The title bar shows `SUPERSAW` and the pitch played as its nearest note and
the cents it lies off it (`A2` and `+ 0c`, the sign always in the same column), what a player tunes by: the note
over `NOTE`'s value, the cents over the inputs' column, each right-aligned
in a place wide enough for the widest (`C#-4`, `-50c`), so neither moves
the other however the pitch drifts. The `NOTE` submenu shows both on one
line of a fixed width (`A2   + 0c`). Below it sit the
page's settings with a scroll bar on the left, each showing its input at the
right (`+CV1`, `=1:NOTE`, or a small ring when it takes one and has none yet);
the `SHAPE` row also draws two periods of the played waveform between its
label and its value. At the bottom, seven vertical bars over a dotted baseline
show the voices as played: each bar sits at its pitch offset from the
fundamental and stands as tall as its gain.

## Through the probe

The parameters are those of the table above, by name: `NOTE` (a note's name
such as `A2`, or its MIDI number), the amounts in percent, `LEVEL` in volts,
`STEREO` on or off. What plays once the inputs moved the settings can be
read: `FREQ` (hertz), `DETUNE NOW`, `MIX NOW`, `SHAPE NOW`, `WIDTH NOW`
(percent) and `LEVEL NOW` (volts).

```sh
cargo probe app supersaw
cargo probe set supersaw detune 70
cargo probe get supersaw freq
```
