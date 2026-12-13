# `CONTOUR`

A multi-model envelope generator and two-quadrant CV modulator (journal/D-new-contour-envelope-applet):
nine distinct envelope models, reactive to a classic `GATE` or a `TRIG` with a
free or clock-synced duration `SPAN`, four internally routable CV ports, and a
live silhouette on screen. It lives in the `MODULATION` column of the app menu.

## Patching

| Port | Default | What it carries or reads |
|---|---|---|
| `ENV` | A | main envelope, `0` to `LEVEL` (`5.0 V` at start) |
| `INV` | B | inverted envelope, `LEVEL - ENV` |
| `MOD` | C | two-quadrant CV VCA, `IN × ENV / 5 V` (0 V when `IN` is `OFF`) |
| `EOC` | D | end-of-cycle trigger: +5 V for 5 ms when a cycle returns to rest |
| `GATE` | `TR1` | triggers and/or holds the envelope according to `MODE` |
| `CLOCK` | `OFF` | clock source for `SYNC ON`; when `OFF`, `GATE`'s rate is measured instead |
| `IN` | `OFF` | CV signal scaled by the envelope onto `MOD` |

All four outputs are control voltages (`PortSignal::Cv`), so any other slot can
read them without a cable (journal/D-048):

* route `1:ENV` to `SUPERSAW`'s, `TONE`'s or `ENTROPIC`'s `LEVEL` (as `SET` or
  `MUL`) to use `CONTOUR` as an internal audio VCA;
* route `1:EOC` to a second `CONTOUR` slot's `GATE` input to chain multi-stage
  envelopes in cascade;
* patch a bipolar LFO or `NOTES`/`RECORDER` CV into `IN` to dose its amplitude
  on `MOD` while keeping its sign.

Holding the left encoder switch fires a manual gate (or trigger in `TRIG` mode)
for auditioning without a cable.

## Settings

Three pages of at most four rows. The left encoder walks the settings shown,
the right one edits the selected one; choices stop at their ends, numbers
accelerate with turn speed (journal/D-059).

| Page | Settings |
|---|---|
| 1 | `MODEL`, then its first three settings |
| 2 | remaining model settings (if any), `SHAPE` (`-100 %` log to `+100 %` exp, a small attack beside it bent as it is played), `LEVEL` (`0.0` to `5.0 V`) |
| 3 | `MODE` (`GATE` / `TRIG`), `SYNC` (`OFF` / `ON`), `SPAN` (`1 ms`–`10 s` or clock ratio), `RETRIG` (`CONT` / `RESET` / `LOCK`) |

The settings are shared between the models: `ATTACK` set on `ADSR` is also
`CYCLE`'s attack. Settings inactive for the chosen model (or `SPAN` vs `DIV`
under `SYNC`) remain stored and show inactive in the probe.

At start: `ADSR` (`10 ms` attack, `200 ms` decay, `60 %` sustain, `300 ms`
release), `+40 %` exponential curve, `5.0 V` level, `GATE` mode, `SYNC OFF`,
`200 ms` span, `CONT` retrigger.

## Models

| `MODEL` | Own settings | Behaviour |
|---|---|---|
| `ADSR` | `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE` | classic four-stage envelope; holds `SUSTAIN` while `GATE` (or `SPAN` in `TRIG` mode) is active |
| `AD` | `ATTACK`, `HOLD`, `DECAY` | percussive Attack–Hold–Decay; in `GATE` mode holds at the peak while high (ASR) |
| `DADSR` | `DELAY`, `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE` | waits `DELAY` before Attack; in `GATE` mode a gate dropped during `DELAY` cancels silently with no `EOC` |
| `VACTROL` | `STRIKE`, `DECAY`, `RING` | nonlinear Buchla-style strike (`1 ms`–`40 ms`) and dual-time-constant decay (fast drop + lingering organic tail); holds excitation while `GATE` is active |
| `DUCK` | `DEPTH`, `ATTACK`, `RELEASE` | inverted / sidechain envelope resting at `LEVEL`, dipping by `DEPTH` on each trigger/gate before recovering |
| `BOUNCE` | `DECAY`, `GRAVITY`, `COUNT` | `1`–`16` decreasing parabolic arches; `GRAVITY` `50 %` is even, higher accelerates like a falling ball, lower decelerates |
| `CYCLE` | `ATTACK`, `DECAY`, `COUNT` | `1`–`16` repeating Attack–Decay cycles, or `INF` looping while `GATE` / `SPAN` is active before finishing the current cycle |
| `STEP` | `ATTACK`, `HOLD`, `DECAY`, `COUNT` | Attack–Hold–Decay quantised onto `2`–`16` discrete voltage steps |
| `DOUBLE` | `ATTACK`, `PEAK 1`, `TIME 2`, `DECAY` | dual-peak contour moving to `PEAK 1` over `ATTACK`, then to `100 %` over `TIME 2`, holding while active, then falling over `DECAY` |

## Triggering, sync and retrigger

* **`MODE`**: `GATE` follows the high/low duration of `GATE`; `TRIG`
  reacts to rising edges only and generates an internal gate of duration
  `SPAN`. In `GATE` mode, `ADSR` and `DADSR` release as soon as the gate
  drops; `AD`, `STEP`, `DUCK`, `DOUBLE` and `VACTROL` always complete their
  attack, a short trigger included, and a longer gate holds them at their
  peak.
* **`SYNC`** and **`SPAN`**: with `SYNC OFF`, `SPAN` is set in milliseconds
  (`1 ms` to `10 s`); with `SYNC ON`, `SPAN` picks a clock ratio (`/16` to
  `X8`, default `/2`) of the period measured on `CLOCK` (or on `GATE` when
  `CLOCK` is `OFF`), falling back to the free `SPAN` until two clock edges are
  seen. When locked, the title bar shows the tempo in BPM.
* **`RETRIG`**: `CONT` restarts from the current level without clicks; `RESET`
  jumps back to the resting level before starting; `LOCK` ignores new rising
  edges until the current cycle completes and emits `EOC`.

## CV inputs

A click on the right encoder opens the selected setting's input submenu
(journal/D-036). All 16 numeric parameters take a CV input:

* times (`ATTACK`, `DECAY`, `RELEASE`, `DELAY`, `HOLD`, `TIME 2`, `SPAN`):
  1 V/oct;
* amounts (`SUSTAIN`, `STRIKE`, `RING`, `DEPTH`, `GRAVITY`, `PEAK 1`):
  20 % per volt (`0`–`5 V`);
* `COUNT`: ~3 steps per volt (`0`–`5 V`);
* `SHAPE`: 40 % per volt (`-2.5` to `+2.5 V`);
* `LEVEL`: 1 V/V (`0`–`5 V`).

Choices (`MODEL`, `MODE`, `SYNC`, `RETRIG`, `DIV`) take no CV input.
No CV input is assigned at start.

## The screen

Below the four settings rows (`y = 40..64`), `CONTOUR` draws:

* **the complete theoretical silhouette** of the active model scaled by `LEVEL`,
  using square-root time compression so short attacks stay visible beside long
  releases;
* **a thickened and underlined segment** matching the currently selected
  setting (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`, `DELAY`, `HOLD`, `TIME 2`,
  etc.);
* **a live playhead** (vertical dotted guide and bead on the curve) tracking
  the running phase in real time;
* **three right-edge indicators**: the `GATE` lamp at the top, an `ENV` level
  bargraph in the middle, and the `EOC` pulse indicator at the bottom.

## Through the probe

Parameters use their screen names: times in octaves above 1 ms to the
hundredth, amounts and `SHAPE` in percent, `LEVEL` in volts, `COUNT` as an
integer (`17` = `INF`), choices by name (`DIV` active when `SYNC` is
`ON`). Live observables: `ENV NOW` (V), `MOD NOW` (V) and `PHASE` (`IDLE`,
`DELAY`, `ATTACK`, `HOLD`, `DECAY`, `SUSTAIN`, `RELEASE`, `STAGE2`, `BOUNCE`,
`CYCLE`).

```sh
cargo probe app contour
cargo probe set contour model vactrol
cargo probe get contour envnow
```
