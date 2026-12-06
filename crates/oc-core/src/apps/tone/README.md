# `TONE` — a test tone in four waveforms

`TONE` plays one tone on the four outputs, a different waveform on each, at
the same pitch: to hear the audio path, check a cable or a mixer, and tune
another oscillator against a known note (journal/D-033). It sits in the
`SOUND` column of the app menu.

## Patching

| Port | Default jack | What it carries |
|---|---|---|
| `SIN` | A | a sine |
| `TRI` | B | a triangle |
| `SAW` | C | a sawtooth |
| `SQR` | D | a square |

The jacks are the defaults; the routing page moves each port, or cuts it,
as for any app (README, *Apps and the app menu*). The four ports carry
sound, which another app's input cannot read (journal/D-048).

Each waveform swings from −`LEVEL` to +`LEVEL` around 0 V. The sawtooth and
the square are not band-limited, so they alias, more as the pitch rises:
that is expected of a test tone, and the sine and the triangle stay clean.
The module plays at 47 619 Hz, the simulator and VCV Rack at their own
rate.

## Settings

One page of two rows. The left encoder picks a row, stopping at either
end; the right encoder changes it.

| Setting | Range | Default | What it does |
|---|---|---|---|
| `NOTE` | C1–C8, by semitone | A4 (440 Hz) | the pitch of all four outputs |
| `LEVEL` | 0–3.0 V, by 0.1 V | 1.0 V | the peak level of all four outputs |

## CV inputs

Both settings take an input. A click on the right encoder opens the input
submenu of the highlighted setting, shared with the other apps (README,
*Assigning an input*): which `CV`, its scale, shift, bounds and effect.
Neither has an input at start: an unplugged input reads a few millivolts of
noise on the module, and a test tone must not wobble with it.

| Setting | With `ADD` | `SET` at 0 V | With `MUL` |
|---|---|---|---|
| `NOTE` | 1 V/octave | C4, at 1 V/octave (−3 V gives C1, +4 V C8) | the frequency times the input over 5 V: 5 V leaves it, 10 V is an octave up |
| `LEVEL` | 0.6 V a volt (3 V over 5 V) | 0 V | the level times the input over 5 V: a VCA |

Whatever the input, the pitch stays between 1 Hz and 20 kHz, and the level
between 0 and 3 V.

## The screen

* **Title bar**: `TONE`, then the pitch played, inputs included, as its
  nearest note and the cents off it (`A4`, `+ 0c`), as `SUPERSAW` shows it.
* **The settings**, the selected one highlighted. At the right of a row,
  its input (`+CV1`, `=CV1`, `*CV1`), or a small ring while it has none. A
  setting that follows its input (`SET`) shows the input in place of the
  value.
* **The waveforms**, at the bottom: each output's name and waveform (`A
  SIN`), and one period of it drawn under the name.

## Through the probe

The parameters are `NOTE` (a note's name such as `A3`, or its MIDI number,
24 for C1 to 108 for C8) and `LEVEL` (in volts). `FREQ` (the pitch played,
in hertz) and `LEVEL NOW` (the level played, in volts) can be read, inputs
included.

```sh
cargo probe app tone             # its parameters, values, observables
cargo probe set tone note A3
cargo probe set tone level 1.5
cargo probe get tone freq
```
