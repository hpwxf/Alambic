# `MORTAR`

A percussion voice (journal/D-072): each trigger strikes a hit,
its instrument picked by `INSTR` and made by one of its models. The kick is
the first instrument, in nine models. It lives in the `SOUND` column of the
app menu.

One instance plays one drum: four slots give four drums, each on its own
jack.

## Patching

| Port | Default | What it carries or reads |
|---|---|---|
| `OUT` | A | the hit |
| `TRIG` | `TR1` | a rising edge strikes: the pitch and the level start again |
| `ACC` | `TR2` | high when the hit is struck (or within the next 2 ms), the hit is accented |

Every port can be routed elsewhere on the routing page (a long press of
`up`): `OUT` to another jack or to `OFF`, the inputs to another trigger, to
another app's port, or to `OFF`. Each new `MORTAR` reads `TR1` and `TR2`:
give each of four kicks its own trigger there, or another app's port
(`CATALYST`'s `1:TRG2`, for instance).

A strike while the last hit still rings starts the new one from zero, the
old one fading out beside it in about a millisecond: no click, and no
build-up past the level. `BASS` glides from the note last struck, and
`RESONANT` adds the new strike to the ringing (below).

## Settings

The left encoder picks a setting, stopping at the first and the last, the
right one changes it; three pages of four.

| Page | Setting | Range | At start | What it does |
|---|---|---|---|---|
| 1 | `INSTR` | `KICK` | `KICK` | the instrument; only the kick for now |
| 1 | `MODEL` | `808`, `909`, `FM`, `ACOUSTIC`, `HARD`, `BASS`, `LAYER`, `SIMMONS`, `RESONANT` | `808` | how the kick is made (below) |
| 1 | `NOTE` | C1–C8 | G1 (49 Hz) | the pitch the hit settles on |
| 1 | `LEVEL` | 0–3 V | 2 V | the peak level |
| 2 | `DECAY` | 20 ms–4 s | 0.8 s | the time the level takes to fall by 60 dB |
| 2 | `SWEEP` | 0–48 ST | 7 ST | how far above `NOTE` the hit starts, in semitones; it falls back to `NOTE` |
| 2 | `BEND` | 1–200 ms | 25 ms | how fast it falls back: the sweep has fallen by two thirds after `BEND`, by 95 % after three times it |
| 2 | `TONE` | 0–100 % | 40 % | the model's colour (below) |
| 3 | `CLICK` | 0–100 % | 30 % | the attack's transient (below) |
| 3 | `DRIVE` | 0–100 % | 0 % | the saturation of the output, from none at 0 %, without a jump in level as it leaves 0 % |
| 3 | `ACCENT` | 0–100 % | 50 % | an unaccented hit is lowered by half of it; an accented one keeps the full level and its click is raised by it |

`MODEL` and the other settings are kept apart: a patch tried on another
model keeps its values.

## Models

Every model starts on a zero crossing, its pitch falling from `SWEEP` back
to `NOTE`, its level falling over `DECAY`. They differ by what they ring and
what `TONE` and `CLICK` do:

| Model | `TONE` | `CLICK` | Character |
|---|---|---|---|
| `808` | a low-pass over the whole output, from 200 Hz to 10 kHz | the trigger's pulse, through that low-pass: a dull thump at a low `TONE`, a tick at a high one | round, a long boom with a small `SWEEP` |
| `909` | a saturation of the sine, from a sine to nearly a square | a short burst of noise | punchy, with a large `SWEEP` and a short `BEND` |
| `FM` | the depth of a modulator at twice the pitch, more at the attack than in the tail | a short burst of noise | from round to metallic as `TONE` rises |
| `ACOUSTIC` | the weight of a drum skin's two upper modes, at 1.59 and 2.14 times the pitch, which die out first | the beater: noise, softened | an acoustic kit's bass drum, woody |
| `HARD` | how far the sine is folded back on itself (more harmonics), then saturated off its centre | a pulse with noise | hard and industrial techno: distorted, buzzing |
| `BASS` | a gentle saturation | a short burst of noise | a bass to play: struck while the last hit still sounds, it starts `SWEEP` above the note last struck and glides to `NOTE` in `BEND` (trap 808s; `SWEEP` at 0 for a plain glide from note to note); after silence, as the others |
| `LAYER` | the pitch of a short punch above the sub, from one to four octaves | a short burst of noise | a modern kick: a sharp attack over a long sub |
| `SIMMONS` | how far a low-pass opens at the strike before falling with the sweep | how much of the body is noise | an 80s electronic drum, the "pew" of a falling filter |
| `RESONANT` | how narrow the pulse striking the resonator is | the pulse, leaking through | the 808's own circuit: a strike adds to what still rings, so fast hits swell rather than restart, rounded so as to stay within `LEVEL` |

`ACOUSTIC`'s overtones and `LAYER`'s punch add to a body at its full
level: where they pile up, at the attack, the sum is rounded so as to stay
within `LEVEL`, as `RESONANT`'s strikes are; the tail rings at the full
level.

## CV inputs

Every setting but `INSTR` and `MODEL` takes an input, chosen in the submenu
the right encoder's click opens (*Assigning an input* in the main
`README.md`). None is assigned at start. `NOTE` moves one volt per octave;
the amounts 20 % a volt; `DECAY`, `SWEEP` and `BEND` their whole course over
0–5 V; `LEVEL` 0–3 V over 0–5 V. An input is read every millisecond, the
hit under way following it.

Under `SET`, as a new input starts, the panel's value no longer counts: at 0 V
`NOTE` is C4, high for a kick, and every other setting at the bottom of its
course. `MODE` at `ADD` moves each from where the panel has it.

## The screen

The title and the pitch played, as its nearest note over `NOTE`'s value and
the cents off it over the inputs' column, then the page of settings, each
with its input at the right (a round where it takes none yet). Under them,
the **hit as it will sound**: a copy of the voice struck on the settings,
drawn over the first half of `DECAY` (the level falls by 30 dB across it),
scaled to its own peak, so that `LEVEL` and the accent leave it as it is.
The sweep shows as cycles widening from left to right where `DECAY` is
short; with a long one, the drawing is the hit's outline. It is drawn again,
over a few dozen milliseconds (a tenth of a second at the longest `DECAY`),
whenever a setting that shapes it moves; under an input that keeps moving
(an LFO), each drawing is finished first, then the next follows where the
settings went.

A **playhead** crosses the drawing as a hit plays, solid for an accented
one, dotted otherwise.

## Through the probe

The parameters are those of the table above, by name: `INSTR` and `MODEL` by
their names, `NOTE` (a note's name or its MIDI number), the amounts in
percent, `DECAY` and `BEND` in milliseconds, `SWEEP` in semitones, `LEVEL`
in volts. What plays can be read: `FREQ` in hertz, and whether the hit under
way is accented (`ACCENTED`).

```sh
cargo probe app mortar
cargo probe set mortar model 909
cargo probe set mortar sweep 30
cargo probe get mortar freq
```
