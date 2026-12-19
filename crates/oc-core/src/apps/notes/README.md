# `NOTES` — random but controllable pitches, clocked from outside

`NOTES` is `MELODY`'s pitches on their own (journal/D-058): a looping
sequence of notes that a clock steps through and chance rewrites, quantised
to a scale, with a chord stacked on each. It makes no rhythm: a step per
rising edge on its `CLOCK`, and the gate it is given passed on. Clocked by
`WEAVE`, it plays a note per step that plays, what `MELODY` plays when
every step does; clocked by anything else, it is a
quantised random sequencer, one instance per voice (as a Gamut Repetitor's
channels). It sits in the `SEQUENCE` column of the app menu, after
`MELODY`.

## Patching

| Port | Default | What it carries |
|---|---|---|
| `CLOCK` (input) | `TR1` | each rising edge plays the next step |
| `RESET` (input) | `TR2` | a rising edge arms the sequence: the next clock plays step 1; read before the clock of the same tick |
| `GATE` (input) | `OFF`, so it follows `CLOCK` | the gate to pass on |
| `NOTE` | A | the step's note, 1 V/octave, C4 at 0 V |
| `CH1` | B | the chord's lower tone, 1 V/octave |
| `CH2` | C | the chord's upper tone, 1 V/octave |
| `GATE` | D | the `GATE` input as it reads on this tick, 5 V or 0 V |

The `GATE` output follows the input on the very tick the note changes, so
that a module downstream that samples the pitch on the gate's edge (a sample
and hold, a quantiser, many digital voices) reads the new note. With the
input routed to `OFF`, as at start, it follows whatever `CLOCK` reads: the
gate is as wide as the clock's pulses. With `WEAVE` in slot `n`, its ports
as at start, `CLOCK <- n:OUT1`, `RESET <- TR2` (`WEAVE`'s) and `GATE <- n:OUT2` on
the routing page make the pair (`WEAVE`'s guide, *Patching*). `CLOCK` also
reads the module's clock, `CLKx4` for a note per sixteenth (README, *The
module's clock*).

A reset alone changes nothing on the outputs. Before the first clock, the
outputs carry step 1. Settings that change the pitch (`ROOT`, `SCALE`,
`OCTAVE`, `CHORD`, `INVERT`, the window, an edited note) take effect at once.

## The notes

Everything about the pitches is `MELODY`'s (its guide,
[`../melody/README.md`](../melody/README.md)): a step holds a place in a
window of pitches (`SPREAD`, `CENTER`, `BIAS`, each with its bars between
label and value), moved by `TRANSPOSE`,
quantised to `SCALE` from `ROOT` (`FREE` to the cent), placed by `OCTAVE`;
`CHANGE` redraws a step as the clock reaches it, by `JUMP`'s rule; `CH1` and
`CH2` carry `CHORD`, inverted by `INVERT`. At start `NOTES` draws the same
eight notes as `MELODY`. While the app is frozen (README; journal/D-049),
the clock draws nothing until the edits are published.

## Settings

Three pages of four rows at most. Two rows hold two fields each: `KEY`, the
root then the scale (`C MAJOR`), and `CHORD`, the chord then its
inversion's arrow; the left encoder walks the fields one by one, stopping at
the first and the last, the right encoder changes the one picked.

| Page | Row | Field | Range | Default | What it does |
|---|---|---|---|---|---|
| 1 | `LENGTH` | | 1–32 | 8 | steps in the loop |
| 1 | `CHANGE` | | 0–100 % | 0 % | the chance a step is redrawn as the clock reaches it |
| 1 | `KEY` | `ROOT`, `SCALE` | C–B; 14 scales | C `MAJOR` | the scale and its root (`--` in `FREE`) |
| 1 | `CHORD` | `CHORD`, `INVERT` | 5 chords; ↓, –, ↑ | `TRIAD` – | the chord on `CH1` and `CH2` and its inversion |
| 2 | `OCTAVE` | | −3 to +3 | 0 | octaves the whole moves by |
| 2 | `TRANSPOSE` | | −24 to +24 | 0 | semitones added before quantising |
| 2 | `JUMP` | | `OFF`, `NO REP`, 1–7 | `OFF` | how a step is drawn |
| 2 | `REROLL` | | `PRESS` | — | an action: draws the whole sequence anew; the row reads `DONE` for half a second |
| 3 | `SPREAD` | | 0–48 semitones | 24 | the window's width |
| 3 | `CENTER` | | −100 to +100 % | 0 % | the window's place round the root |
| 3 | `BIAS` | | −100 to +100 % | 0 % | the curve over the places |

## Editing the steps

A click on the **left encoder** enters the sequence; `EDIT` replaces
`NOTES` in the title. The left encoder picks a step; the right encoder moves
its note to the next or previous note of the scale, within the window; a
click on the right encoder draws a new note for that step alone, and so
does a long press, which there does not freeze the applet. Another left
click leaves.

## CV inputs

Six settings take an input, at `MELODY`'s rates: `LENGTH`, `CHANGE`,
`TRANSPOSE` (1 V/octave), `SPREAD`, `CENTER`, `BIAS`. `LENGTH`, `CHANGE` and
`TRANSPOSE` read their input at each clock, the window's three at once. No
setting has an input at start.

## The screen

The title bar shows `NOTES` (or `EDIT`), the step playing out of the loop's
length and the note `NOTE` plays with its cents; four rows of settings; the
loop at the bottom, a column per step, each mark as high as its note in the
window, the step playing filled under a playhead, the step edited framed.

## Through the probe

The parameters are those of the table above, by name (`ROOT`, `SCALE`,
`CHORD`, `INVERT` apart). `STEP` and `NOTE` can be read; `REROLL` and
`RESET` are actions. `cargo probe save` writes the steps' places to a patch
file as bytes (journal/D-050).

```sh
cargo probe app notes
cargo probe set notes change 25
cargo probe get notes note
```
