# `DIAGNOSTIC` — every input and output on one screen

> **A development tool.** `DIAGNOSTIC` serves to bring up and check the
> module's hardware; it is not meant for playing, and may be removed in a
> later version (journal/D-063).

`DIAGNOSTIC` shows every input of the module and drives every output in a
known way, so that a freshly flashed module can be checked end to end from
the front panel alone. It sits in the `TOOLS` column of the app menu.

At power-up the module loads the patch last loaded or saved; with none, it
starts with `DIAGNOSTIC` in the first slot, the others empty, and
`PATCH RESET` puts it back that way (README, *Patches*).

## Patching

It reads the jacks directly: the four CV inputs, the four trigger inputs.
Its outputs, `A` to `D` on A to D by default, carry what `MODE` sets:

* **`OFFS`**: the selected channel carries the offset; the other three copy
  the CV input of the same number, which checks an input and an output at
  once;
* **`RAMP`**: the four carry a slow sawtooth over the outputs' whole range,
  −3 V to +6 V in two seconds, each a quarter period after the previous one,
  so that the four jacks tell apart on a scope;
* **`ZERO`**: the four sit at 0 V, to measure the outputs' offset error.

## Controls

| Control | What it does |
|---|---|
| left encoder, turn | selects the channel the offset drives (`>` on screen) |
| left encoder, click | the next `MODE`: `OFFS`, `RAMP`, `ZERO` |
| left encoder, long press | zeroes the trigger counters |
| right encoder, turn | the offset, by 100 mV, from −3 V to +6 V |
| right encoder, click | the offset back to 0 V |

`up` and `down` keep their usual role on the panel (journal/D-046). Every
press of a button or an encoder is counted, for the probe and the tests.

## The screen

* **Title bar**: the firmware's name and version, and how long the last tick
  took, in microseconds.
* **Four rows, one per channel**: the selected channel's mark (`>`), its
  number, the CV input's level in volts, then three marks: `P` when the
  input seems to carry something (`.` otherwise, journal/D-024), `~` when it
  moves (`-` otherwise), `H` or `l` for the trigger input's level, and the
  count of rising edges on that trigger input.
* **`MODE`** and the offset (`OFS`).
* **`OUT`**: what the four outputs carry, in volts; `OUT*` while the probe
  holds an output.
* **`TICKS`**: ticks since the applet started.

## Through the probe

The parameters are `MODE` (`OFFS`, `RAMP`, `ZERO`), `OFFSET` (in volts) and
`CHANNEL` (1 to 4). `TR1` to `TR4`, the rising edges counted on each trigger
input, can be read; `RESET` zeroes them, as the long press does.

```sh
cargo probe app diagnostic
cargo probe set diagnostic mode ramp
cargo probe get diagnostic tr1
cargo probe act diagnostic reset
```
