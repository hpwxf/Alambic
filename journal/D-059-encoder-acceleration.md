# D-059 — Encoder acceleration: larger steps when turning fast

| | |
|---|---|
| **Identifier** | D-059 |
| **Date** | 2026-12-06 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `encoder-acceleration`: this entry (`ee0946e`), then the code (`2375c9d`); revisions: see [R1](#r1) |
| **Relations** | the settings and the `SETUP` screen of D-026, persistence of D-028; the shared settings and `ParamSpec::turned` of D-052; the trigger delay in `Settings` (D-053, D-055); settings format 5 of D-060 |

## 1. Context

One detent of the right encoder changes a value by one step. For a setting with many values (`NOTE` has 85, an
assignment's `SHIFT` 401, its bounds 201), going from one end to the other takes dozens of turns. Dynamic steps were
asked for on 2026-12-05: turning fast, the scale grows; at low speed, back to one step per detent. The strength of
the acceleration is set in `SETUP`.

## 2. Options considered

**Where the speed is measured:**

* in each backend (the firmware in its interrupt, Rack and the simulator in their own way);
* **in `Engine::tick`**, on the detents every backend already delivers, with the tick's elapsed time.

**How the speed becomes a gain:**

* an accumulator that rises with each detent and decays with time (as in the reference firmware);
* **the interval between two detents**, smoothed over two, a gain of 1 above a threshold.

**Where the gain applies:**

* to the detents themselves, before any applet: one place, but a looping choice of five names then jumps at random;
* **to settings with many values only**, the applet saying how many values its setting has.

**Which encoders:** both; **the right one only**, the left one picking lines in short lists.

**The settings format:**

* a new format that ignores the previous one (the module's calibration lost);
* **a new format that reads the previous one** and adds the default value.

## 3. Decision

The code is `crates/oc-core/src/acceleration.rs`.

**The pace:** `Engine::tick` keeps a `Pace` per encoder, the interval between detents smoothed over two.

* Slower than 50 ms per detent, the gain is 1.
* A single slow detent, a start from rest (several detents in one tick after 50 ms without movement, as the
  simulator and the scenarios deliver them) or a change of direction brings it back to 1.
* Faster, `gain = 1 + strength × (50 ms − t) / t`, `t` the smoothed interval.

**The gain reaches the applets** with the detents in a `Turn` (`InputSnapshot::turn`).

* `Turn::over(values)` caps it at `values / 16`: nothing changes below 32 values.
* `ParamSpec::turned` applies it to every declared number (D-052).
* An enumeration (a list of names, an assignment's input and effect) always moves one name per detent, whatever its
  length.
* Settings counted in detents keep their own steps: `RATCHET`'s `TIME`, the duration of a step of `RHYTHM`, the
  pitch of a step in an editor.

**The right encoder only.** The applets read the left encoder's detents alone, one line per detent.

**The strength:** `ENC ACCEL` in `SETUP`, `OFF` or 1 to 4, 2 by default (`Settings::encoder_acceleration`).

* The `SETUP` screen reads its detents without gain, as it reads them without reversal.
* Safe mode puts the strength back to its default, like the encoders' direction.

**The settings format:** a field added to `Settings` takes a new format, which reads the previous one for a while
and converts it with the default value, so that a module's calibration is not lost. The format in force is 5
(D-060); the older ones are no longer read ([R1](#r1)).

## 4. Why

* **The measurement in the core rather than per backend.** It gives the same behaviour on the module, in the
  simulator and in Rack, and is tested once on the host.
* **The interval rather than an accumulator.** The return to one step per detent is immediate at the first slow
  detent, as required, with no decay constant to tune.
* **A cap by the number of values rather than a gain on every detent.** What is short stays precise, and long ranges
  get a gain that grows with them (`NOTE` up to 5, an input's `ADD` up to 25). A gain applied before the applets would make a
  looping choice of names jump at random.
* **Names one per detent rather than accelerated.** Acceleration was asked for numeric values only, never for
  enumerations.
* **`RATCHET`'s `TIME` kept as it is.** It already moves by a sixteenth of itself per detent.
* **The `SETUP` screen without gain.** A bad setting must not hinder the screen that repairs it.
* **The right encoder rather than both.** The left one picks lines in short lists.
* **The previous format read rather than ignored.** A module's calibration is not lost for an added setting.

## 5. What would change our mind

* Jumps on a value one wants to set finely while turning fast from one detent to the next: lower the threshold, or
  cap per value.
* A gain that drops to 1 in the middle of a fast turn (irregular detents from the encoder): smooth over more than
  two intervals.
* The need to accelerate the choice of lines too (long lists on the left): a `Turn` on the left encoder.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-05: initial decision

The speed measured in `Engine::tick` by a `Pace` per encoder, the interval between detents smoothed over two, a
gain of 1 slower than 50 ms per detent, `1 + strength × (50 ms − t) / t` faster (at strength 2: 3 at 40 detents/s,
towards 5 at 60). The gain in a `Turn`, capped at `values / 16` by `Turn::over`, applied by `ParamSpec::turned`;
enumerations one name per detent. The right encoder only. `ENC ACCEL` in `SETUP`, `OFF` or 1 to 4, 2 by default.
Settings format 4, reading format 3 (`SettingsV3`, converted with the default strength).

<a id="r1"></a>

### R1 — 2026-12-06: settings format 5, recorded on consolidation

On 2026-12-05 D-060 moved `Settings` to format 5 (no start applet, the last patch instead), and formats 4 and 3 were
read, then no longer read once the one module that held them had been saved again (`7162bc0`, D-028, revision of
2026-12-05). `SettingsV3` is gone. The principle stays: an added setting takes a new format that reads the previous
one for a while.
