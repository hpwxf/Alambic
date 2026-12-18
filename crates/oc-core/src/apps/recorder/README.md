# `RECORDER` — record CVs and gates, play them back

`RECORDER` records one or two voices, each a CV or a gate, and plays them
back on A and B: in a loop or once, slower or faster, or following a clock
(journal/D-062). It sits in the `SEQUENCE` column of the app menu.

The take lives in the module's RAM, in a buffer of 256 KiB that one
instance at a time can hold (the arena, journal/D-038). It is lost at
power-off, when the slot gets another applet, and when a patch loads; a
patch keeps the settings, not the take nor its range.

## Patching

| Port | Default jack | What it carries |
|---|---|---|
| `CLOCK` (input) | `TR1` | a tempo: `SPEED CLOCK` follows it, `SAMPLE CLOCK` holds the levels from one rising edge to the next |
| `REC` (input) | `TR2` | high records: a rising edge starts, a falling edge stops |
| `PLAY` (input) | `TR3` | high plays: a rising edge starts, a falling edge stops where the playback is |
| `RESET` (input) | `TR4` | a rising edge takes the playback back to the start of the range |
| `IN1` (input) | `CV1` | voice 1, recorded |
| `IN2` (input) | `CV2` | voice 2, recorded with `VOICES 2` |
| `A` | A | voice 1 |
| `B` | B | voice 2; 0 V with one voice |

C and D stay free for another app. The jacks are the defaults; the routing
page moves each port as for any app (README, *Apps and the app menu*): `REC`
and `PLAY` can share one jack, or have none and leave the transport to the
panel. `IN1` and `IN2` can read another app's port without a cable
(journal/D-048), so `RECORDER` can record `MELODY`'s notes, and its own
outputs can be read the same way.

## How it records and plays

**A voice** is a CV or a gate (`1 KIND`, `2 KIND`):

* a **CV** is recorded as it reads and played back interpolated between
  two frames;
* a **gate** reads high from 1 V and plays 0 or 5 V, never interpolated. A
  gate high at any moment between two frames records the frame high, so a
  short trigger is kept even at `100HZ`.

**Recording** writes a frame of every voice at `RATE`. While it records,
the outputs carry what the voices recorded read; with one voice, B stays
at 0 V, as it does in playback. `MODE` decides where a recording goes:

* `OVERWRITE` starts a new take, with the voices, rate and kinds set now;
  the range becomes the whole take;
* `APPEND` goes on after the end of the last take, in that take's voices,
  rate and kinds, whatever the settings say now; a range that ended at the
  take's end follows its new end.

The arena holds about 65 s with two voices at `1KHZ`, and over 21 minutes
with one voice at `100HZ`. When it fills up, the recording stops and the
title reads `FULL`.

**Playing** reads the range, from its start: in a loop with `LOOP`, or once
with `ONCE`, holding the last frame at the end. `PLAY` after a `ONCE` that
reached its end starts from the range's start again. Starting to play while
recording ends the take first. Stopped, the CVs hold where they were and
the gates close.

**Speed**: `SPEED` plays at a ratio of the recorded rate, `/4` to `X4`. With
`SPEED CLOCK`, it plays at the clock's tempo now against the tempo the clock
had when the take was recorded, times `RATIO`: record a phrase against a
clock, and it follows when the clock speeds up or slows down. Until both
tempos are known, `RATIO` alone sets the speed.

**`SAMPLE CLOCK`** holds the CV voices from one rising edge of `CLOCK` to
the next, as a sample-and-hold of the playback; gates play as recorded.

## Settings

Three pages of four rows at most; the scroll bar left of the list shows
which page is on screen. The left encoder picks a row, stopping at the
first and the last; the right encoder changes it, stopping at either end.
No setting takes a CV input.

| Page | Row | Range | Default | What it does |
|---|---|---|---|---|
| 1 | `TRANSPORT` | `REC`, `PLAY`, `STOP` | `REC` | the panel's transport: turn right for `PLAY`, left for `REC`; a click on the right encoder starts what is picked, and while that runs the row reads `STOP` and the click stops it |
| 1 | `MODE` | `OVERWRITE`, `APPEND` | `OVERWRITE` | a new take, or more of the last one (*How it records and plays*) |
| 1 | `VOICES` | 1–2 | 2 | voices a new take records |
| 1 | `RATE` | `1KHZ`, `500HZ`, `250HZ`, `100HZ` | `1KHZ` | frames a second of a new take: a lower rate records longer, less finely |
| 2 | `SPEED` | `CLOCK`, `/4` to `X4` | `X1` | the playback's speed: a ratio, or following `CLOCK` |
| 2 | `RATIO` | `/4` to `X4` | `X1` | with `SPEED CLOCK`, the ratio to the clock; `-` otherwise |
| 2 | `SAMPLE` | `FREE`, `CLOCK` | `FREE` | with `CLOCK`, the CVs held from one clock to the next |
| 2 | `LOOP` | `LOOP`, `ONCE` | `LOOP` | whether the playback loops over the range |
| 3 | `1 KIND` | `CV`, `GATE` | `CV` | what voice 1 of a new take carries |
| 3 | `2 KIND` | `CV`, `GATE` | `CV` | what voice 2 carries; `-` with `VOICES 1` |

The ratios are `/4`, `/3`, `/2`, `X2/3`, `X3/4`, `X1`, `X4/3`, `X3/2`, `X2`,
`X3`, `X4`. `VOICES`, `RATE` and the kinds apply to the next take
recorded with `OVERWRITE`, not to the one in memory.

## Editing the range

A click on the **left encoder** edits the range that plays, once a take
exists; `START` and `END`, in seconds, replace the settings.

* The left encoder moves the start, the right encoder the end, by a 128th
  of the take a detent; the range stays a frame long at least.
* A click on the right encoder plays or stops, to hear the range being set.
* If the playback falls outside the new range, it goes back to its start.
* Another left click leaves. Starting a recording leaves too.

## The screen

* **Title bar**: `RECORDER`, then what it does: a disc while it records, a
  triangle while it plays, a square once stopped with a take. At the right,
  the time at the playhead out of the take's length (`3.2/12.5S`), or while
  recording the time recorded out of the room in the arena. In place of the
  times, why it cannot record: `MEM BUSY` (another `RECORDER` holds the
  arena), `NO MEMORY` (the backend lent none), `FULL`.
* **The settings**, or `START` and `END` while the range is edited.
* **The shape of the take**, below: a band per voice, from −5 V to +5 V,
  each column from its lowest to its highest level. Outside the range the
  columns are dotted, and dotted lines mark the range's ends; the playhead
  is a line in inverse video. While recording, the bands span the whole
  arena, so they show how much room is left.

During a freeze (journal/D-049), the take goes on recording or playing; the
frozen copy edits the settings only.

## Through the probe

The parameters are `MODE`, `VOICES`, `RATE`, `SPEED`, `RATIO`, `SAMPLE`,
`LOOP`, `1 KIND` and `2 KIND`. `LENGTH` (the take's length) and `POSITION`
(the playhead) can be read, in milliseconds; `REC`, `PLAY` and `STOP` are
actions, as the transport does them.

```sh
cargo probe app recorder          # its parameters, values, observables
cargo probe act recorder rec
cargo probe act recorder stop
cargo probe get recorder length
```
