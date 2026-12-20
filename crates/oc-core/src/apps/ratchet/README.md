# `RATCHET` — bursts of triggers from a clock

`RATCHET` copies each clock trigger to A and answers it on B with a burst of
repeats: a ratchet, a roll, a bouncing ball, a burst that speeds up or slows
down (journal/D-032). It sits in the `TRIGGERS` column of the app menu.

The burst's settings are taken when the trigger arrives, its inputs
included, so a burst runs as it started; the next trigger starts a new one
and cuts the one under way.

## Patching

| Port | Default jack | What it carries |
|---|---|---|
| `CLOCK` (input) | `TR1` | each rising edge starts a burst |
| `THRU` | A | a copy of each clock trigger, 5 V for 5 ms |
| `BRST` | B | the repeats, 5 V each; with `PASSTHRU ON`, the clock trigger too |

C and D stay free for another app. The jacks are the defaults; the routing
page moves each port as for any app (README, *Apps and the app menu*). `THRU`
and `BRST` can also be read by another app without a cable
(journal/D-048), and `CLOCK` can read another app's port: `MELODY`'s `CLOCK`
on `1:THRU` steps with `RATCHET`'s clock.

A trigger lasts 5 ms, or half the time to the next repeat when they come
faster, never less than 1 ms. A repeat falls on the first tick of the loop
at or past its time: on the module, less than a millisecond late.

A click on the **left encoder** starts a burst by hand, as a clock trigger
would, A included, at the switch's release: its press may be the first half
of both encoders held together, which opens the page `SETUP` names
(journal/D-075). Not while an input's submenu is open: there it closes the
submenu.

## How a burst plays

`COUNT` repeats follow the trigger on B. Their timing depends on `MODE`:

* **`FIRST`**: the first repeat comes one *first interval* after the
  trigger; each next interval changes by the same factor, so that the last
  is the first times 2^`SHAPE`. At `SHAPE 0` the repeats are even; at
  `-1.0` the last interval is half the first, at `+3.0` eight times it.
* **`SPAN`**: the repeats spread over a *span* of time; even, repeat *k* of
  *N* falls at *k* / (*N* + 1) of the span, so the last stops short of its
  end. `SHAPE` bends them: below 0 they crowd towards the end of the span,
  above 0 towards its start. A span of one clock period (`SYNC ON`, `/1`)
  fills the step.

`SHAPE` runs from −3.0 to +3.0, a curve rather than a unit: below 0 the
burst accelerates, at 0 it is even, above 0 it slows down. Each interval
stays between 2 ms and 2 s.

`COUNT GATE` repeats for as long as the clock stays high, 64 repeats at
most. As its end is not known, `SHAPE` and `SPAN` apply over its first eight
repeats; past them `FIRST` keeps changing at the same rate and `SPAN` keeps
the last interval.

`PROB` is the chance each repeat fires. A repeat that does not fire leaves
its time to pass all the same, so the others keep their places. The chance
comes from a random generator that starts from the same seed every time:
the same patch played the same way gives the same bursts.

## Settings

Two pages of four rows at most; the scroll bar left of the list shows which
page is on screen. The left encoder picks a setting, stopping at the first
and the last; the right encoder changes it.

| Page | Setting | Range | Default | What it does |
|---|---|---|---|---|
| 1 | `COUNT` | 1–32, `GATE` | 4 | repeats in a burst; one detent past 32 gives `GATE`: repeats while the clock is high |
| 1 | `FIRST` | 2–2000 ms | 100 ms | the first interval (*How a burst plays*); a detent moves it by a sixteenth, at least 1 ms |
| 1 | `SPAN` | 2–8000 ms | — | the same row in `MODE SPAN`: the time the repeats spread over; leaving `SPAN` for `FIRST` brings a longer time down to 2000 ms |
| 1 | `SHAPE` | −3.0 to +3.0 | 0.0 | the curve: below 0 accelerating, above 0 slowing down |
| 1 | `PROB` | 1–100 % | 100 % | the chance each repeat fires |
| 2 | `PASSTHRU` | `ON`, `OFF` | `ON` | whether B carries the clock trigger too, before the repeats |
| 2 | `SYNC` | `ON`, `OFF` | `OFF` | with `ON`, `FIRST` or `SPAN` is a fraction of the clock's period instead of milliseconds |
| 2 | `MODE` | `FIRST`, `SPAN` | `FIRST` | how the repeats are placed (*How a burst plays*) |

With `SYNC ON`, the time row takes one of fifteen fractions of the clock's
period: `X2`, `X1.5`, `X4/3`, `/1`, `X3/4`, `X2/3`, `/2`, `/3`, `/4` (the
default), `/6`, `/8`, `/12`, `/16`, `/24`, `/32`. Until two clock triggers
give the period, the burst uses the time in milliseconds. A turn of the
right encoder flips `PASSTHRU`, `SYNC` and `MODE`, whichever way it turns.

## CV inputs

`COUNT`, `FIRST` (or `SPAN`), `SHAPE` and `PROB` take an input; `PASSTHRU`,
`SYNC` and `MODE` do not. A click on the right encoder opens the input
submenu of the highlighted setting, shared with the other apps (README,
*Assigning an input*): its source, its mode and its operations. No
setting has an input at start.

| Setting | With `ADD` | `SET` at 0 V |
|---|---|---|
| `COUNT` | 4 repeats a volt | 1 repeat |
| `FIRST`, `SPAN` | a volt more halves the time (1 V/octave on the rate) | 100 ms (`FIRST`), 400 ms (`SPAN`) |
| `SHAPE` | 1.0 a volt | 0.0 |
| `PROB` | 20 % a volt | 0 % (100 % at 5 V) |

`MULT` multiplies the panel's value by the input over 5 V. An input can take
`PROB` down to 0 %, which the panel cannot. A `COUNT GATE` stays a gate
burst under `ADD` and `MULT`; only `SET` turns it into a count.

The inputs are read when a burst starts, like the panel's values: turning
an input during a burst changes the next one.

## The screen

* **Title bar**: `RATCHET`, the clock's rate in beats per minute (one
  trigger a beat; `--- BPM` until two triggers give it), and the clock's
  state: a disc while it is high, a ring while it is low, whatever input it
  reads.
* **The settings**, four rows a page, the selected one highlighted. At the
  right of a row, its input (`+CV1`, `=CV1`, `*CV1`), or a small ring for a
  setting that can take one and has none. A setting that follows its input
  (`SET`) shows the input in place of the value.
* **The timeline**, at the bottom: B's triggers as marks along a line, from
  the clock trigger at the left (tall with `PASSTHRU ON`, short without).
  It shows the burst under way, or the one a trigger would start now; a
  gate burst shows its first eight repeats. Once the clock's rate is known,
  a dotted line marks where the next clock trigger is due; repeats past it
  would be cut by that trigger and are drawn short. Under way, a playhead
  above the line follows the burst, the triggers sent are drawn bold, and
  the repeats `PROB` dropped are a dot.

## Through the probe

The parameters are `COUNT`, `GATE`, `FIRST` (named `SPAN` in `MODE SPAN`),
`DIVISION` (the fraction with `SYNC ON`), `SHAPE` (in tenths, −30 to +30),
`PROB`, `PASSTHRU`, `SYNC` and `MODE`. `RATE` (BPM) and `SENT` (repeats sent
by the burst under way) can be read; `BURST` is an action, a burst as the
left click starts one.

```sh
cargo probe app ratchet          # its parameters, values, observables
cargo probe set ratchet prob 50
cargo probe get ratchet rate
cargo probe act ratchet burst
```
