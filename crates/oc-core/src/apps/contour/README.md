# `CONTOUR`

A multi-model envelope generator and two-quadrant CV modulator (journal/D-066):
nine distinct envelope models, held by a classic `GATE` or triggered for a
free or clock-synced length `SPAN`, times absolute or relative to that length,
four internally routable CV ports, and a
live silhouette on screen. It lives in the `MODULATION` column of the app menu.

## Patching

| Port | Default | What it carries or reads |
|---|---|---|
| `ENV` | A | main envelope, `0` to `LEVEL` (`5.0 V` at start) |
| `INV` | B | inverted envelope, `LEVEL - ENV` |
| `MOD` | C | two-quadrant CV VCA, `IN × ENV / 5 V`; when `IN` is `OFF`, the gate played at +5 V (below) |
| `EOC` | D | end-of-cycle trigger: +5 V for 5 ms when a cycle returns to rest |
| `GATE` | `TR1` | triggers and/or holds the envelope according to `MODE` |
| `CLOCK` | `OFF` | clock source for `MODE SYNC`; when `OFF`, `GATE`'s rate is measured instead |
| `IN` | `OFF` | CV signal scaled by the envelope onto `MOD`; at `OFF`, `MOD` carries the gate |

All four outputs are control voltages (`PortSignal::Cv`), so any other slot can
read them without a cable (journal/D-048):

* route `1:ENV` to `SUPERSAW`'s, `TONE`'s or `ENTROPIC`'s `LEVEL` (as `SET` or
  `MULT`) to use `CONTOUR` as an internal audio VCA;
* route `1:EOC` to a second `CONTOUR` slot's `GATE` input to chain multi-stage
  envelopes in cascade, or, while it plays, to its own `GATE` to start it
  again at each end;
* patch a bipolar LFO or `NOTES`/`RECORDER` CV into `IN` to dose its amplitude
  on `MOD` while keeping its sign;
* leave `IN` at `OFF` to take the gate played from `MOD`: +5 V while the
  envelope is held, the gate in under `MODE GATE`, the span a trigger opens
  under `SPAN` or `SYNC` (a trigger-to-gate converter, its length set by
  `SPAN` or locked to the clock by `DIV`), from the attack on for `DADSR`
  (after `DELAY`). It closes with the span, whatever the release or a
  `DUCK` does after it. Only the routing counts: `IN` on an unplugged jack
  reads 0 V, and `MOD` is then 0 V.

Holding the left encoder switch fires a manual gate (or a trigger under `MODE SPAN` or `SYNC`)
for auditioning without a cable. Not while an input's submenu is open: there it
closes the submenu. To hold both encoders together, which opens the page `SETUP` names
(journal/D-075), press the right one first: the left one first opens the gate until the
right one comes.

## Settings

Three pages of at most four rows. The left encoder walks the settings shown,
stopping at the first and the last, the right one edits the selected one;
choices stop at their ends, numbers accelerate with turn speed
(journal/D-059).

| Page | Settings |
|---|---|
| 1 | `MODEL`, then its first three settings |
| 2 | remaining model settings (if any), `SHAPE` (`-100 %` log to `+100 %` exp, a small attack beside it bent as it is played), `LEVEL` (`0.0` to `5.0 V`) |
| 3 | `MODE` (`GATE` / `SPAN` / `SYNC`), `SPAN` (`-`, `1 ms`–`10 s` or a clock ratio), `TIME` (`ABS` / `REL`), `RETRIG` (`CONT` / `RESET` / `OFF`) |

The settings are shared between the models: `ATTACK` set on `ADSR` is also
`CYCLE`'s attack. Settings inactive for the chosen model or mode remain
stored and show inactive in the probe.

At start: `ADSR` (`10 ms` attack, `200 ms` decay, `60 %` sustain, `300 ms`
release), `+40 %` exponential curve, `5.0 V` level, `MODE GATE`, `200 ms`
span, `TIME ABS`, `CONT` retrigger.

## Models

| `MODEL` | Own settings | Behaviour |
|---|---|---|
| `ADSR` | `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE` | classic four-stage envelope; holds `SUSTAIN` while `GATE` (or `SPAN` under `MODE SPAN` or `SYNC`) is active |
| `AD` | `ATTACK`, `HOLD`, `DECAY` | percussive Attack–Hold–Decay; in `GATE` mode holds at the peak while high (ASR) |
| `DADSR` | `DELAY`, `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE` | waits `DELAY` before Attack; in `GATE` mode a gate dropped during `DELAY` cancels silently with no `EOC` |
| `VACTROL` | `STRIKE`, `DECAY`, `RING` | nonlinear Buchla-style strike (`1 ms`–`40 ms`) and dual-time-constant decay (fast drop + lingering organic tail); holds excitation while `GATE` is active |
| `DUCK` | `DEPTH`, `ATTACK`, `RELEASE` | inverted / sidechain envelope resting at `LEVEL`, dipping by `DEPTH` on each trigger/gate before recovering |
| `BOUNCE` | `DECAY`, `GRAVITY`, `COUNT` | `1`–`16` decreasing parabolic arches; `GRAVITY` `50 %` is even, higher accelerates like a falling ball, lower decelerates |
| `CYCLE` | `ATTACK`, `DECAY`, `COUNT` | `1`–`16` repeating Attack–Decay cycles, or `INF` looping while `GATE` / `SPAN` is active before finishing the current cycle |
| `STEP` | `ATTACK`, `HOLD`, `DECAY`, `COUNT` | Attack–Hold–Decay quantised onto `2`–`16` discrete voltage steps |
| `DOUBLE` | `ATTACK`, `BREAK`, `SURGE`, `DECAY` | a rise that breaks off at `BREAK` after `ATTACK`, then surges on to `100 %` over `SURGE`, holds while active, then falls over `DECAY` |

## Triggering, sync and retrigger

* **`MODE`**, three ways to set how long the envelope is held:
  * `GATE`: as long as `GATE` stays high; the row below reads `-`, and
    `TIME` does nothing;
  * `SPAN`: a rising edge opens a gate of `SPAN`, `1 ms` to `10 s`;
  * `SYNC`: a rising edge opens a gate of a clock ratio `DIV` (`/16` to `X8`,
    default `/2`) of the period measured on `CLOCK` (or on `GATE` when `CLOCK`
    is `OFF`); once locked, the title bar shows the tempo in BPM. The period
    is measured under every `MODE`, from edges up to `10 s` apart (6 BPM):
    set `MODE GATE` while the clock runs, and `SYNC` is locked at once. Until
    two edges give the rate, or after `10 s` without one, `SYNC` plays as
    `GATE` (and `TIME REL` as `ABS`), the row still showing `DIV`.

  Under `MODE GATE`, `ADSR` and `DADSR` release as soon as the gate
  drops; `AD`, `STEP`, `DUCK`, `DOUBLE` and `VACTROL` always complete their
  attack, a short trigger included, and a longer gate holds them at their
  peak.
* **`TIME`**, under `MODE SPAN` or `SYNC`: `ABS` reads `ATTACK`, `DECAY`,
  `RELEASE`, `DELAY`, `HOLD` and `SURGE` in milliseconds; `REL` as fractions of
  the length the mode sets, shown in percent (`100%` where `ABS` reads about
  `1 S`, about `0.1%` to `985%`): the whole envelope then stretches with
  `SPAN`, or with the clock under `SYNC`. A time plays within `1 ms` to
  `10 s` whatever the fraction, and the percentage shown is the one played:
  `ATTACK` at `1.0%` of a `5 ms` `SPAN` plays `1 ms` and shows `20%`. A CV
  input still moves a time by octaves, 1 V doubling it.
* **`RETRIG`**: `CONT` restarts from the current level without clicks; `RESET`
  jumps back to the resting level before starting; `OFF` ignores new rising
  edges until the current cycle completes and emits `EOC`. Under `CONT`,
  `DADSR` does not wait its `DELAY` again: past it, the attack goes on at
  once (the gate on `MOD` stays high); within it, the delay counts on from
  the first trigger, so triggers closer than `DELAY` still open it. `RESET`
  waits it again.

## CV inputs

A click on the right encoder opens the selected setting's input submenu
(journal/D-036). All 16 numeric parameters take a CV input:

* times (`ATTACK`, `DECAY`, `RELEASE`, `DELAY`, `HOLD`, `SURGE`, `SPAN`):
  1 V/oct; the `SPAN` row's input moves what the row shows, the span under
  `MODE SPAN`, the synced span under `SYNC` (the probe then lists `SPAN`
  inactive: its value does not play, its input does);
* amounts (`SUSTAIN`, `STRIKE`, `RING`, `DEPTH`, `GRAVITY`, `BREAK`):
  20 % per volt (`0`–`5 V`);
* `COUNT`: ~3 steps per volt (`0`–`5 V`);
* `SHAPE`: 40 % per volt (`-2.5` to `+2.5 V`);
* `LEVEL`: 1 V/V (`0`–`5 V`).

Choices (`MODEL`, `MODE`, `TIME`, `RETRIG`, `DIV`) take no CV input.
No CV input is assigned at start.

Under `SET`, as a new input starts, the panel's value no longer counts: at 0 V a
time is at its shortest, `COUNT` at 1, `SHAPE` at 0 and the others at 0. `MODE`
at `ADD` moves each from where the panel has it.

## The screen

Below the four settings rows (`y = 40..64`), `CONTOUR` draws:

* **the complete theoretical silhouette** of the active model scaled by `LEVEL`,
  using square-root time compression so short attacks stay visible beside long
  releases;
* **a thickened and underlined segment** matching the currently selected
  setting (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`, `DELAY`, `HOLD`, `SURGE`,
  etc.);
* **a live playhead** (vertical dotted guide and bead on the curve) tracking
  the running phase in real time;
* **three right-edge indicators**: the `GATE` lamp at the top, an `ENV` level
  bargraph in the middle, and the `EOC` pulse indicator at the bottom.

## Through the probe

Parameters use their screen names: times in octaves above 1 ms (under `TIME
REL`, above about 1/1024 of `SPAN`) to the hundredth, amounts and `SHAPE` in percent, `LEVEL` in volts, `COUNT` as an
integer (`17` = `INF`), choices by name (`SPAN` active under `MODE SPAN`,
`DIV` under `SYNC`, `TIME` under both). Live observables: `ENV NOW` (V), `MOD NOW` (V) and `PHASE` (`IDLE`,
`DELAY`, `ATTACK`, `HOLD`, `DECAY`, `SUSTAIN`, `RELEASE`, `SURGE`, `BOUNCE`,
`CYCLE`).

```sh
cargo probe app contour
cargo probe set contour model vactrol
cargo probe get contour envnow
```
