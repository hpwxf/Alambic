# `ENTROPIC`

A noise in the manner of a noise plethora (journal/D-061): one algorithm
picked among seventeen, through a resonant filter, crushed and looped if
wanted, shaped by an envelope a trigger starts; and beside it `RAND`, a
random control voltage. It lives in the `SOUND` column of the app menu.

## Patching

| Port | Default | What it carries or reads |
|---|---|---|
| `OUT` | A | the noise, at the audio rate |
| `RAND` | B | a level drawn between 0 and 5 V at `RND RATE`, or at each trigger, held in between |
| `TRIG` | `TR1` | a rising edge starts the envelope again (`DECAY`), and draws `RAND` when `RND RATE` is at `TRIG` |

`OUT` is a sound: rendered sample by sample, it reaches a jack, never
another applet's setting. `RAND` is a control voltage, a level held a
tick: another applet can read it without a cable, as a jack, in the input
submenu of any of its settings (`1:RAND` for `ENTROPIC` in the first slot;
journal/D-048). To move `ACIDITY`'s `RESO` at random, for example, pick
`1:RAND` as its input. Every port can be routed elsewhere on the routing
page (a long press of `up`); `OUT` at `OFF` is not computed at all.

## Settings

Three pages of four rows at most. The left encoder walks the settings
shown, stopping at the first and the last, the right one changes the
selected one; a name (an algorithm, a formula, a filter) is picked a detent
at a time and stops at its ends.

| Page | Settings |
|---|---|
| 1 | `ALGO`, then what it takes (below), a row left empty when it takes fewer |
| 2 | `FILTER`, `CUTOFF`, `RESO`, `CRUSH` |
| 3 | `DECAY`, `LEVEL` (0 to 3 V), `LOOP`, `RND RATE` |

The filter never moves up to the first page, even when the algorithm
leaves a row free there: it stays where the hand finds it. Each algorithm
keeps its own settings: `FREQ` and `SHAPE` wait while `GRIT` plays on its
`DENSITY`. The probe and the patch file name every setting as the screen
does; one the algorithm does not take is shown inactive there.

At start: `CLUSTER` at 160 Hz, half detuned, unfiltered (`FILTER OFF`), not
crushed, no envelope (`DECAY OFF`), `LEVEL` 1.5 V, no loop, `RAND` drawn
at 3.2 Hz. An algorithm picked for the first time starts from its own
defaults: `GRIT` at 1.3 kHz, `COLOR` white and not held, uniform draws, a
third of `BAND`'s width, half of `METAL`'s sustain, `BYTE`'s first formula;
the filter, once on, nearly open with a little resonance.

## Algorithms

| `ALGO` | Its settings | What plays |
|---|---|---|
| `CLUSTER` | `FREQ`, `SHAPE`: detunes them from unison, irregularly, so the beating never lines up | six squares |
| `SAWS` | `FREQ`, `SHAPE`: the same | six sawtooths |
| `PRIMES` | `FREQ`, `SHAPE`: adds them one by one | squares at half the first six primes |
| `RING` | `FREQ`, `SHAPE`: the second's ratio, half to four times the first | two squares in a ring (exclusive or) |
| `XMOD` | `FREQ`, `SHAPE`: the depth | two squares pushing each other's frequency up and down |
| `FM` | `FREQ`, `SHAPE`: the index, up to nearly two turns | a sine modulated in phase by another, `sqrt 2` above |
| `S&H` | `FREQ`, `SHAPE`: smooths the steps into glides | a random level each period |
| `WALK` | `FREQ`, `SHAPE`: how far, up to three quarters of `FREQ` | a square whose pitch wanders at random each period |
| `LFSR` | `FREQ`, `SHAPE`: its length, 3 to 15 bits: tones when short, noise when long | a shift register clocked at `FREQ` |
| `DUST` | `FREQ`, `SHAPE`: how long each rings down, 20 µs to 40 ms | random impulses, `FREQ` a second on average |
| `GRIT` | `DENSITY`, `DIST` | single-sample impulses of random sign and level, `DENSITY` a second on average |
| `COLOR` | `SLOPE`, `RATE`, `DIST` | a coloured noise (below) |
| `BAND` | `FREQ`, `WIDTH`: from a whistle to a hiss | a band of noise around `FREQ`: a low-passed white noise multiplying a sine; at one volt per octave, a noise that plays notes |
| `METAL` | `FREQ`, `SHAPE`: spreads the partials from a cluster to the TR-808's cymbal ratios; `SUSTAIN`: how long they ring | white noise through six resonators at inharmonic ratios: cymbals, bells, metal |
| `CHAOS` | `FREQ`, `SHAPE`: the map's `r`, 3 to 4 | the logistic map `x <- r x (1 - x)` stepped at `FREQ`: two levels, four, eight, then chaos as `SHAPE` rises; past 3.57, the rounding loops a computed map falls into are broken, while the map's own periodic windows remain (three levels near 3.83) |
| `VELVET` | `DENSITY` | one impulse of random sign per period of a grid at `DENSITY`, somewhere in it: a sparse noise that sounds smooth (as in reverberators) |
| `BYTE` | `FREQ`: the counter's clock; `FORMULA`: 1 to 8 | a bytebeat: classic formulas of a counter (`t*(t>>5\|t>>8)`…), their low byte the level; a clock near 8 kHz plays them as written |

The oscillators' squares and sawtooths are not band-limited, as on the
original: high up they alias, which is part of the sound.

### `COLOR`

* `SLOPE`, from −6 to +6 dB per octave by half a decibel, reads as the
  colour's name where it has one: `BROWN` at −6 (above 20 Hz; red noise is
  another name of it), `PINK` at −3, `WHITE` at 0, `BLUE` at +3, `VIOLET`
  at +6, and as the slope between them (`-4.5DB`). An input moves it 3 dB
  an octave a volt, white at 0 V: from brown to violet over −2 to +2 V.
  Between two named colours the noise is a blend of the two, an
  approximate slope, which a moving `SLOPE` sweeps without a click.
* `RATE` holds the noise between the ticks of a clock, from 20 Hz to
  20 kHz, at one volt per octave; at the top of its course, `OFF`, nothing
  is held. Held, the noise grows grainy and digital: its spectrum folds
  into lines at multiples of `RATE`, its levels into steps.

### `DIST`

The distribution of the random draws `GRIT` plays and `COLOR`'s white is
made of: `UNIFORM` at 0 (every level alike), `GAUSS` at 50 % (four draws
summed: most levels near 0 V, a bell on the histogram, a softer noise
about 4 dB under the uniform one; about one level in a thousand reaches
full scale and is held there), `BINARY` at 100 % (only the two ends: a
hard, buzzing noise), blended in between. In `COLOR`, the white, the
brown (the white integrated) and the violet (its differences) follow
`DIST`; the pink and the blue are made of other draws and keep their
spread whatever it is, and a slope between two named colours changes only
by its share of white, brown or violet.

## Filter and crush

A state-variable filter: `FILTER` picks none (`OFF`, at start), low-pass
(`LP`), band-pass (`BP`) or high-pass (`HP`), `CUTOFF` its corner (20 Hz to
20 kHz, held below 0.42 of the sample rate), `RESO` its resonance, from
flat to a narrow whistle (a Q of 25). The band-pass peaks at the input's
level; the low- and high-pass lose a little level as the resonance rises,
so that a noise through them does not swell.

`CRUSH` then takes bits from the levels: `OFF`, then 15 bits down to one
(`8BIT`, `1BIT`), three bits a volt on an input. The histogram shows the
steps.

## Envelope, loop and `RAND`

* `DECAY`: a rising edge on `TRIG` opens the level at once and lets it fall
  to a tenth in `DECAY`, from 2 ms to 2 s; at the top of its course, `OFF`
  (at start), there is no envelope and the noise plays on. `ENTROPIC`
  becomes a snare or a hat under a clock: `WEAVE`'s `TRIG` or `RATCHET`'s
  bursts can play it without a cable (the routing page of `TRIG`).
* `LOOP` starts the noise again from the same point, at a rate from 10 Hz
  to 10 kHz (one volt per octave); `OFF` at the bottom (at start). A slow
  loop repeats a stretch of noise, a fast one becomes a pitch; an
  oscillator algorithm is reset, as by a hard sync.
* `RND RATE` sets how often `RAND` draws, from 0.05 to 51 Hz at one volt
  per octave; at the bottom, `TRIG`, it draws at each rising edge of
  `TRIG` instead, a sample and hold of random levels.

## CV inputs

A click on the right encoder opens the selected setting's input submenu
(journal/D-036). Every number takes an input: frequencies, `DENSITY`,
`RATE`, `CUTOFF`, `DECAY`, `LOOP` and `RND RATE` at one volt per octave;
`SHAPE`, `WIDTH`, `SUSTAIN`, `DIST` and `RESO` at 20 % a volt; `SLOPE` 3 dB
an octave a volt; `CRUSH` three bits a volt; `LEVEL` 0 to 3 V over 0 to
5 V. Names take none. At start, no setting takes an input: one is picked
in its submenu, so that a cable meant for another applet moves nothing
here.

Under `SET`, as a new input starts, the panel's value no longer counts: at 0 V
`SLOPE` is white and every other setting at the bottom of its course, `FREQ`
and `CUTOFF` at 20 Hz. `MODE` at `ADD` moves each from where the panel has it.

## The screen

Under the settings, the noise is drawn as it sounds. Here `COLOR` at
`SLOPE` `PINK`, not held, unfiltered, from the simulator
(`entropic_colors.scn`):

![ENTROPIC's first page: a pink noise, its spectrum flat, its levels in a bell](pink.png)

* On the left, its **spectrum**: twenty bars, one a band half an octave
  wide, from 25 Hz on the left to 18 kHz on the right, 2 dB a pixel, the
  top of the picture about -6 dB of full scale. Each band is as wide in
  octaves as the next, as on a spectrum analyser, so a noise with as much
  power in every octave draws level bars: the pink noise here lies flat. A
  white noise, as much power in every hertz, would rise to the right (3 dB
  an octave), a brown one fall; a band-pass stands as a hill, a resonance
  as a peak, a `CLUSTER` or a `RING` as a few spikes, its partials.
* On the right, the **distribution** of its levels, a histogram on its
  side: minus full scale at the bottom, plus full scale at the top, each
  bar the time spent at that level against the most frequent. The pink
  noise spends most of its time near 0 V and less and less towards the
  peaks: a bell. A square would show two bars at its ends, the grit one in
  the middle, a white noise bars all alike. The bell drifts up and down a
  little: a pink noise wanders slowly, its lowest rows renewed only a few
  times a second.

The applet plays its own copy of the noise for the picture, at 48 kHz
whatever the backend's rate: the picture is the same in the simulator, in
Rack and on the module. The low bands settle in about half a second, the
high ones at once.

## Through the probe

The parameters are named as the screen names them. Frequencies, densities,
rates, the cutoff, `DECAY`, `LOOP` and `RND RATE` are in octaves above their
lowest value, to the hundredth; amounts in percent; `SLOPE` in decibels an
octave; `CRUSH` in bits taken; names by their name; `LEVEL` in volts. What
plays can be read: `FREQ NOW` and `CUTOFF NOW` in hertz, `RANDOM NOW` in
volts.

```sh
cargo probe app entropic
cargo probe set entropic algo metal
cargo probe get entropic randomnow
```
