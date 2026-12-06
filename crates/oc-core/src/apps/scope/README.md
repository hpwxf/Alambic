# `SCOPE` — a scrolling view of one input

`SCOPE` draws the last second of one CV input and copies it to the four
outputs: to see an LFO, an envelope or a gate, and to check that an input
reaches the module. It sits in the `TOOLS` column of the app menu. It has
no settings: the panel's encoders do nothing in it.

## Patching

| Port | Default jack | What it carries |
|---|---|---|
| `IN` (input) | `CV1` | the level drawn and copied |
| `A`, `B`, `C`, `D` | A, B, C, D | the input's level, each the same |

The jacks are the defaults; the routing page moves each port, or cuts it,
as for any app (README, *Apps and the app menu*). `IN` can read another
app's CV port without a cable (journal/D-048), so `SCOPE` can show what
`MELODY` or `RECORDER` sends. Its outputs can be read by another app the
same way.

The outputs follow the input within what they can play, −3 V to +6 V; a
level outside it stays at the nearer end.

## The screen

* **Title bar**: `SCOPE CV1` and the level the input reads now, in volts
  with three decimals. The title says `CV1` whichever jack or port the
  routing page gives `IN`.
* **The trace**, below: a point per column, a sample every 8 ms, so the
  screen's 128 columns hold about a second. The newest sample is at the
  right once the screen is full; until then the trace grows from the left.
  The trace spans −3 V at the bottom to +6 V at the top, the outputs'
  range; a level outside it is drawn at the edge.

## Through the probe

`SCOPE` has no parameters and no actions. `CV1`, the level the input reads,
can be read, in volts.

```sh
cargo probe app scope            # its observables
cargo probe get scope cv1
```
