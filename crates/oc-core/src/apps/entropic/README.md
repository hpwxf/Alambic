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
the lanes, the lane of the page named at the right of the title, so the two
generators' pages read alike (`PROG`, `FREQ`, `SHAPE` under `NOISE1`, then
under `NOISE2`). A name (a program, a filter, a colour) is picked a detent
at a time and stops at its ends.

| Page | Title | Settings | Name for the probe and the patch file |
|---|---|---|---|
| 1 | `NOISE1` | `PROG`, `FREQ`, `SHAPE` | `1 PROG`, `1 FREQ`, `1 SHAPE` |
| 2 | `NOISE1` | `FILTER`, `CUTOFF`, `RESO` | `1 FILTER`, `1 CUTOFF`, `1 RESO` |
| 3 | `NOISE2` | `PROG`, `FREQ`, `SHAPE` | `2 PROG`, `2 FREQ`, `2 SHAPE` |
| 4 | `NOISE2` | `FILTER`, `CUTOFF`, `RESO` | `2 FILTER`, `2 CUTOFF`, `2 RESO` |
| 5 | `GRIT` | `DENSITY`, `FILTER`, `CUTOFF`, `RESO` | `DENSITY`, `G FILTER`, `G CUTOFF`, `G RESO` |
| 6 | `COLOR` | `COLOR`, `LEVEL` (all four lanes, 0 to 3 V) | `COLOR`, `LEVEL` |

The probe and the patch file need a name per setting, unique in the applet:
there, the lane's number or initial comes first.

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

Under the settings, the lane named in the title is drawn as it sounds. Here
`COLOR` set to `PINK`, from the simulator (`entropic_colors.scn`):

![ENTROPIC's last page: a pink noise, its spectrum flat, its levels in a bell](pink.png)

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

The applet plays its own copy of the lane for the picture, at 48 kHz
whatever the backend's rate: the picture is the same in the simulator, in
Rack and on the module. The low bands settle in about half a second, the
high ones at once.
