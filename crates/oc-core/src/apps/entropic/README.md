# `ENTROPIC`

A noise in the manner of a noise plethora (journal/D-061): one algorithm
picked among sixteen, through a resonant filter. It lives in the `SOUND`
column of the app menu.

## Port

| Port | Default | What it carries |
|---|---|---|
| `OUT` | A | the noise, through its filter |

`OUT` can be sent to another jack or to `OFF` on the routing page (a long
press of `up`); at `OFF` nothing is computed. It swings around 0 V, up to
`LEVEL` either way. Two noises at once take two `ENTROPIC`s, each in its own
slot.

## Pages

Three pages, three rows at most each, so that the picture under them is
tall. The left encoder walks the settings shown, the right one changes the
selected one; a name (an algorithm, a filter) is picked a detent at a time
and stops at its ends.

| Page | Settings |
|---|---|
| 1 | `ALGO`, then what it takes: `FREQ` and `SHAPE` for a program of the bank, `DENSITY` for `GRIT`, nothing for a colour |
| 2 | `FILTER`, `CUTOFF`, `RESO` |
| 3 | `LEVEL`, 0 to 3 V |

Off the first page, the title names the algorithm the picture shows. Each
algorithm keeps its own settings: `FREQ` and `SHAPE` wait while `GRIT` plays
on its `DENSITY`. The probe and the patch file name every setting as the
screen does; one the algorithm does not take is shown inactive there.

## Algorithms

The ten of the bank take a frequency (`FREQ`, 10 Hz to 10 kHz: a pitch, a
clock rate or a density) and a shape (`SHAPE`, their second dimension).

| `ALGO` | What plays | `SHAPE` |
|---|---|---|
| `CLUSTER` | six squares | detunes them from unison, irregularly, so the beating never lines up |
| `SAWS` | six sawtooths | the same |
| `PRIMES` | squares at half the first six primes | adds them one by one |
| `RING` | two squares in a ring (exclusive or) | the second's ratio, half to four times the first |
| `XMOD` | two squares pushing each other's frequency up and down | the depth |
| `FM` | a sine modulated in phase by another, `sqrt 2` above | the index, up to nearly two turns |
| `S&H` | a random level each period | smooths the steps into glides |
| `WALK` | a square whose pitch wanders at random each period | how far, up to three quarters of `FREQ` |
| `LFSR` | a shift register clocked at `FREQ` | its length, 3 to 15 bits: tones when short, noise when long |
| `DUST` | random impulses, `FREQ` a second on average | how long each rings down, 20 µs to 40 ms |

The squares and sawtooths are not band-limited, as on the original: high up
they alias, which is part of the sound.

`GRIT` plays single-sample impulses of random sign and level, `DENSITY` a
second on average (10 Hz to 10 kHz).

The coloured noises take nothing: `WHITE` (flat), `PINK` (3 dB less per
octave), `BROWN` (6 dB less per octave above 20 Hz), `BLUE` (3 dB more),
`VIOLET` (6 dB more). With `FILTER` at `OFF` they keep their own spectrum.

## Filter

A state-variable filter: `FILTER` picks low-pass (`LP`), band-pass (`BP`),
high-pass (`HP`) or none (`OFF`), `CUTOFF` its corner (20 Hz to 20 kHz, held
below 0.42 of the sample rate), `RESO` its resonance, from flat to a narrow
whistle (a Q of 25). The band-pass peaks at the input's level; the low- and
high-pass lose a little level as the resonance rises, so that a noise
through them does not swell.

## Inputs

A click on the right encoder opens the selected setting's input submenu
(journal/D-036). Every number takes an input: `FREQ`, `DENSITY` and `CUTOFF`
at one volt per octave, `SHAPE` and `RESO` at 20 % a volt, `LEVEL` 0 to 3 V
over 0 to 5 V. Names take none. At start, as on the first version:

| Input | Setting |
|---|---|
| `CV1` | `CUTOFF` |
| `CV2` | `FREQ` |

## The picture

Under the settings, the noise is drawn as it sounds. Here `PINK`, its filter
`OFF`, on the filter's page (the title names the algorithm off the first
page), from the simulator (`entropic_colors.scn`):

![ENTROPIC's filter page: a pink noise, its spectrum flat, its levels in a bell](pink.png)

* On the left, its **spectrum**: twenty bars, one a band half an octave
  wide, from 25 Hz on the left to 18 kHz on the right, 1.5 dB a pixel, the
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
