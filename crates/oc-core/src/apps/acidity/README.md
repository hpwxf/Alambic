# `ACIDITY`

One voice in the manner of the TB-303 (journal/D-051): a band-limited sawtooth
blended into a pulse, a resonant diode ladder, an envelope on its cutoff, a
VCA, an accent and a slide. It lives in the `SOUND` column of the app menu.

## Patching

| Port | Default | What it carries or reads |
|---|---|---|
| `OUT` | A | the sound |
| `ENV` | B | the filter envelope, a CV: 0 to 4 V at its peak, up to 1 V more under a full accent. A filter or a VCA elsewhere can follow it, and so can another app's setting, without a cable (`1:ENV`), whether it reaches a jack or not |
| `GATE` | `TR1` | while high, the VCA is open and the note held; low, the sound fades out in about 8 ms. At `OFF`, shown `OPEN`, it reads high |
| `STRIKE` | `OFF`, shown `=GATE` | a rising edge strikes a note: the envelopes start again and the accent is read. At `OFF` it follows `GATE`'s source, so that a gate routed elsewhere strikes too; plugged into a jack of its own, it strikes alone |
| `ACC` | `TR2` | high when the note is struck (or within the next 2 ms), the note is accented |
| `SLIDE` | `TR3` | while high, the pitch slides to each new note |

Every port can be routed elsewhere on the routing page (a long press of
`up`): the outputs to another jack or to `OFF`, the inputs to another
trigger, to the module's clock or one of its cells (README, *The shared
cells*), to another app's port, or to `OFF`.

At start, `TR1` both strikes and gates, as on the TB-303: no gate, no sound.
Three patches go further, and a cell shapes the gate:

* **A drone**: `GATE` to `OFF` (`OPEN`), `STRIKE` left at `=GATE`. Nothing
  can strike, so the VCA stays open: the oscillator through the filter at
  its cutoff, for good. `VCA DECAY` has no use then: it shows `OPEN` and
  the right encoder leaves it as it was, until `GATE` or `STRIKE` reads a
  jack again.
* **Plucked notes**: `GATE` to `OFF` and `STRIKE` to `TR1`. Each trigger
  strikes a note, which fades in `VCA DECAY`: the length of the notes, for
  a sequencer that sends triggers and no gates.
* **A plucked drone**: the same with `VCA DECAY` at `HOLD`. The sound never
  stops; each trigger plucks it through the filter envelope.

A cell gives a gate a length of its own, which triggers do not have: `GATE` to
`G1`, an `ENV` in `MODE TRIG` started by `TR1` or by the clock (`CLKx4`), its
`ATTACK` and `DECAY` at 0. `HOLD` is the length of every note.

`OFF` is a routing choice: an empty jack still reads low, so pulling the
cable out of `TR1` closes the VCA (the module cannot tell a cable is
missing).

## Notes, ties and slides

* A **strike** (a rising `STRIKE`, which is the rising gate at start)
  starts both envelopes again from where they are (no click), and the
  accent is read. A gate that rises without a strike opens the VCA on the
  filter envelope as it is.
* While the gate is held, the VCA falls to a tenth in `VCA DECAY`, as the
  TB-303's does in about three seconds; at `HOLD` it does not fall.
* A gate **held** from one note to the next is a **tie**: nothing starts
  again. The pitch follows `NOTE` as it changes.
* With `LEGATO ON` (at start), a tie **slides**: once the gate has been high
  for 2 ms past the strike, a new pitch is reached through the slide's glide
  instead of at once. That is the TB-303's slide, which is a held gate. A
  pitch that arrives within 2 ms of its strike (a sequencer's CV settling)
  still jumps.
* `SLIDE` high slides whatever the gate, for a sequencer that outputs its
  slides apart.

`MELODY` plays `ACIDITY` without a cable: assign `ACIDITY`'s `NOTE` to `1:NOTE` (the
right encoder's click, its first line), and plug its `GATE` into `1:GATE` on the
routing page (`STRIKE`, at `=GATE`, follows); `MELODY`'s `LEGATO` then gives
slides.

## Settings

The left encoder picks a setting, stopping at the first and the last, the
right one changes it; three pages of four, and `VCA DECAY` alone on a
fourth.

| Page | Setting | Range | At start | What it does |
|---|---|---|---|---|
| 1 | `NOTE` | C1–C8 | C2 | the pitch |
| 1 | `SHAPE` | 0–100 % | 0 % | from the sawtooth to a pulse, its waveform drawn beside it, as `SUPERSAW`'s |
| 1 | `WIDTH` | 5–50 % | 50 % | the pulse's width at `SHAPE` 100 %, a square at 50 % (PWM through its input) |
| 1 | `LEVEL` | 0–3 V | 1.5 V | the peak level into the filter |
| 2 | `CUTOFF` | 50 Hz–10 kHz | about 400 Hz | the resonant peak's frequency, evenly in octaves |
| 2 | `RESO` | 0–100 % | 60 % | the resonance; the filter sings by itself near the top |
| 2 | `ENV MOD` | 0–100 % | 50 % | how far the envelope lifts the cutoff, up to five octaves |
| 2 | `DECAY` | 200–2000 ms | 400 ms | the time the filter envelope takes to fall to a tenth; an accented note always takes 200 ms |
| 3 | `ACCENT` | 0–100 % | 50 % | what an accented note adds: up to three octaves of cutoff through the accent sweep, up to twice the level |
| 3 | `SLIDE` | 10–200 ms | 60 ms | the time a slide takes to come within about 5 % of its note |
| 3 | `DRIVE` | 0–100 % | 0 % | the saturation of the output, from none at 0 %, without a jump in level as it leaves 0 %; a full wave's peak stays at `LEVEL`, and from about 35 % a resonant or accented one goes no higher. Below about 40 % it saturates less than before 2026-12-09: a patch saved there sounds cleaner |
| 3 | `LEGATO` | `ON` / `OFF` | `ON` | whether a held gate slides |
| 4 | `VCA DECAY` | 0.1–3 s, `HOLD` | 3 s | the time the VCA takes to fall to a tenth while the gate is held, the TB-303's at 3 s; `HOLD` keeps it open, as the Devil Fish's infinite sustain. Shown `OPEN` and left alone when nothing can strike (the drone above) |

The **accent sweep** smooths the accented envelope, more slowly as `RESO`
rises, as on the TB-303: accents close together climb.

## CV inputs

Every setting but `LEGATO` takes an input, chosen in the submenu the right
encoder's click opens (*Assigning an input* in the main `README.md`). None
has one at start: to play it from a sequencer, give `NOTE` the jack its pitch
comes on. `NOTE` moves one octave a volt. Amounts
move 20 % a volt; `WIDTH`, `DECAY`, `SLIDE` and `VCA DECAY` their whole
course over 0–5 V, `VCA DECAY` reaching `HOLD` at 5 V; `LEVEL` 0–3 V over
0–5 V. `CUTOFF` moves one octave a volt, so that a pitch
assigned to it tracks the keyboard.

Under `SET`, as a new input starts, the panel's value no longer counts: at 0 V
`NOTE` is C4 and every other setting at the bottom of its course, `CUTOFF`
included. Turn `MODE` to `ADD` to move either from where the panel has it, the
bass line from its C2.

## The screen

The title and the pitch played, as its nearest note over `NOTE`'s value and
the cents off it over the inputs' column (`SUPERSAW`'s), then the page of
settings, each with its input at the right (a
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
* four **lamps** on the last line, in the small font: `GATE`, `STRIKE`
  (lit for 50 ms after a strike, so that a short trigger shows), `ACC` (the
  note under way is accented), `SLIDE` (the pitch is on its way to a new
  one, as for the face). A lamp is filled while it holds.

## Through the probe

The parameters are those of the table above, by name: `NOTE` (a note's name
or its MIDI number), the amounts in percent, `CUTOFF` too (in percent of
its course in octaves, not in hertz), `DECAY`, `SLIDE` and `VCA DECAY` in
milliseconds (`VCA DECAY` 3100 is `HOLD`), `LEVEL` in volts, `LEGATO` on or
off. When nothing can strike, `VCA DECAY` is listed inactive; the probe
and a patch still set it, for when it acts again. What plays can be read: `FREQ` and `CUTOFF NOW` in hertz, and whether
the gate is high (`GATE`), the note accented (`ACCENTED`) and the pitch
sliding (`GLIDE`).

```sh
cargo probe app acidity
cargo probe set acidity reso 80
cargo probe get acidity cutoffnow
```
