# `ENTROPIC`

Noises in the manner of a noise plethora (journal/D-061): two generators of
ten programs each, a gritty noise and a coloured noise, each through its own
filter. It lives in the `SOUND` column of the app menu.

## Ports

| Port | Default | What it carries |
|---|---|---|
| `NOISE1` | A | the first generator, its program through its filter |
| `NOISE2` | B | the second generator, the same |
| `GRIT` | C | impulses of random sign and level at a density, through its filter |
| `COLOR` | D | a white, pink, brown, blue or violet noise, unfiltered |

Every port can be sent to another jack or to `OFF` on the routing page (a
long press of `up`); a lane at `OFF` is not computed at all. Each lane swings
around 0 V, up to `LEVEL` either way.

## Programs

Every program takes a frequency (`FREQ`, 10 Hz to 10 kHz: a pitch, a clock
rate or a density) and a shape (`SHAPE`, its second dimension).

| Program | What plays | `SHAPE` |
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

The coloured noises: white (flat), pink (3 dB less per octave), brown (6 dB
less per octave above 20 Hz), blue (3 dB more), violet (6 dB more). Their
colour is their spectrum, so `COLOR` has no filter.

## Filters

Each lane but `COLOR` goes through a state-variable filter: `FILTER` picks
low-pass (`LP`), band-pass (`BP`) or high-pass (`HP`), `CUTOFF` its corner
(20 Hz to 20 kHz, held below 0.42 of the sample rate), `RESO` its resonance,
from flat to a narrow whistle (a Q of 25). The band-pass peaks at the input's
level; the low- and high-pass lose a little level as the resonance rises, so
that a noise through them does not swell.

## Settings

The left encoder picks a setting, the right one changes it; the pages follow
the lanes. A name (a program, a filter, a colour) is picked a detent at a
time and stops at its ends.

| Page | Settings |
|---|---|
| 1 | `1 PROG`, `1 FREQ`, `1 SHAPE` |
| 2 | `1 FILTER`, `1 CUTOFF`, `1 RESO` |
| 3 | `2 PROG`, `2 FREQ`, `2 SHAPE` |
| 4 | `2 FILTER`, `2 CUTOFF`, `2 RESO` |
| 5 | `DENSITY`, `G FILTER`, `G CUTOFF`, `G RESO` |
| 6 | `COLOR`, `LEVEL` (all four lanes, 0 to 3 V) |

## Inputs

A click on the right encoder opens the highlighted setting's input submenu
(journal/D-036). Every number takes an input: `FREQ`, `DENSITY` and `CUTOFF`
at one volt per octave, `SHAPE` and `RESO` at 20 % a volt, `LEVEL` 0 to 3 V
over 0 to 5 V. Names take none. At start, as on the first version:

| Input | Setting |
|---|---|
| `CV1` | `1 CUTOFF` |
| `CV2` | `1 FREQ` |
| `CV3` | `2 CUTOFF` |
| `CV4` | `2 FREQ` |

## The picture

Under the settings, the lane of the page is drawn as it sounds, its program
named at the right of the title:

* on the left, its **spectrum**: twenty bars, half an octave apart from
  25 Hz to 18 kHz, 2 dB a pixel. The bands are half an octave wide, so a
  white noise rises to the right and a pink one lies flat, as on a
  spectrum analyser; a band-pass stands as a hill, a resonance as a peak, a
  `CLUSTER` or a `RING` as a few spikes;
* on the right, the **distribution** of its levels, on its side: from minus
  full scale at the bottom to plus full scale at the top, each bar the time
  spent there against the most frequent. A square sits at its two ends, the
  grit at zero, a white noise everywhere alike, a filtered noise in a bell.

The applet plays its own copy of the lane for the picture, at 48 kHz
whatever the backend's rate: the picture is the same in the simulator, in
Rack and on the module. The low bands settle in about half a second, the
high ones at once.
