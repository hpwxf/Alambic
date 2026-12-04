# `ACIDITY`

One voice in the manner of the TB-303 (journal/D-051): a band-limited sawtooth
blended into a pulse, a resonant diode ladder, an envelope on its cutoff, a
VCA, an accent and a slide. It lives in the `SOUND` column of the app menu.

## Ports

| Port | Default | What it carries or reads |
|---|---|---|
| `OUT` | A | the sound |
| `ENV` | B | the filter envelope, 0 to 4 V at its peak, up to 1 V more under a full accent: a filter or a VCA elsewhere can follow it |
| `GATE` | `TR1` | a rising gate strikes a note; while it stays high the note is held; low, the sound fades out in about 8 ms |
| `ACC` | `TR2` | high when the gate rises (or within the next 2 ms), the note is accented |
| `SLIDE` | `TR3` | while high, the pitch slides to each new note |

Every port can be routed elsewhere on the routing page (a long press of
`up`): the outputs to another jack or to `OFF`, the inputs to another
trigger, to another app's port, or to `OFF`.

No gate, no sound: the voice is silent until a note is struck.

## Notes, ties and slides

* A **rising gate** strikes a note: both envelopes start again from where
  they are (no click), and the accent is read.
* A gate **held** from one note to the next is a **tie**: nothing starts
  again. The pitch follows `NOTE` as it changes.
* With `LEGATO ON` (at start), a tie **slides**: once the gate has been high
  for 2 ms, a new pitch is reached through the slide's glide instead of at
  once. That is the TB-303's slide, which is a held gate. A pitch that
  arrives within 2 ms of its gate (a sequencer's CV settling) still jumps.
* `SLIDE` high slides whatever the gate, for a sequencer that outputs its
  slides apart.

`MELODY` plays `ACIDITY` without a cable: assign `ACIDITY`'s `NOTE` to `1:NOTE` (the
right encoder's click, `INPUT`), and plug its `GATE` into `1:GATE` on the
routing page; `MELODY`'s `LEGATO` then gives slides.

## Settings

The left encoder picks a setting, the right one changes it; three pages of
four.

| Page | Setting | Range | At start | What it does |
|---|---|---|---|---|
| 1 | `NOTE` | C1–C8 | C2 | the pitch; takes `CV1` at start, added at one volt per octave |
| 1 | `SHAPE` | 0–100 % | 0 % | from the sawtooth to a pulse, its waveform drawn beside it, as `SUPERSAW`'s |
| 1 | `WIDTH` | 5–50 % | 50 % | the pulse's width at `SHAPE` 100 %, a square at 50 % (PWM through its input) |
| 1 | `LEVEL` | 0–3 V | 1.5 V | the peak level into the filter |
| 2 | `CUTOFF` | 50 Hz–10 kHz | about 400 Hz | the resonant peak's frequency, evenly in octaves |
| 2 | `RESO` | 0–100 % | 60 % | the resonance; the filter sings by itself near the top |
| 2 | `ENV MOD` | 0–100 % | 50 % | how far the envelope lifts the cutoff, up to five octaves |
| 2 | `DECAY` | 200–2000 ms | 400 ms | the time the filter envelope takes to fall to a tenth; an accented note always takes 200 ms |
| 3 | `ACCENT` | 0–100 % | 50 % | what an accented note adds: up to three octaves of cutoff through the accent sweep, up to twice the level |
| 3 | `SLIDE` | 10–200 ms | 60 ms | the time a slide takes to come within about 5 % of its note |
| 3 | `DRIVE` | 0–100 % | 0 % | the saturation of the output, its peak kept at `LEVEL` |
| 3 | `LEGATO` | `ON` / `OFF` | `ON` | whether a held gate slides |

The **accent sweep** smooths the accented envelope, more slowly as `RESO`
rises, as on the TB-303: accents close together climb.

Every setting but `LEGATO` takes an input, chosen in the submenu the right
encoder's click opens (*Assigning an input* in the main `README.md`). Amounts
move 20 % a volt, `WIDTH`, `DECAY` and `SLIDE` their whole course over 0–5 V,
`LEVEL` 0–3 V over 0–5 V. `CUTOFF` moves one octave a volt, so that a pitch
assigned to it tracks the keyboard.

## Screen

The title, then the page of settings, each with its input at the right (a
round where it takes none yet), and the waveform played between `SHAPE` and
its value (`SUPERSAW`'s picture). Under them:

* the **trace** of what `ENV` puts out over the last 1.6 seconds, newest at
  the dotted playhead: 0 V at the bottom, the envelope's 4 V peak and a full
  accent's volt above it at the top. Each note jumps up and falls back at
  `DECAY`'s pace (an accented note at the shortest), and close accents climb
  with the accent sweep; an accented note's hump is filled. It is drawn
  whether `ENV` reaches a jack or not;
* a **face**, dark features on a lit disc, that plays along: mouth open
  while the gate is high, eyes wide on an accent, glancing aside and
  whistling while the pitch slides to a new one (not for every
  note held with `LEGATO ON`), teeth gritted with `RESO` or `DRIVE` at 80 %
  or more, a blink now and then at rest, asleep after four seconds without a
  gate. It follows the phrase: a livelier look shows at once, a calmer one
  after a quarter of a second, so it keeps singing between sixteenths;
* three **lamps** on the last line: `GATE`, `ACC` (the note under way is
  accented), `SLIDE` (the pitch is on its way to a new one, as for the face).
  A lamp is filled while it holds.
