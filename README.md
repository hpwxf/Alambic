# Alambic — Ornament & Crime firmware in Rust

A Rust firmware for the [Ornament & Crime](https://ornament-and-cri.me/) Eurorack
module (TLM Audio build, **Teensy 4.0 / NXP i.MX RT1062**), designed to be more
approachable than the reference *Phazerville* firmware.

The distinguishing goal is not musical richness but **verifiability**: the same
behaviour runs on hardware, in a native simulator, and inside VCV Rack 2.

**In a browser, nothing to install:**

* **[The simulator, with sound](https://hpwxf.github.io/Alambic/sim/)**: the
  firmware running in the page, its outputs on your speakers, with demos
  ([*Ambient*](https://hpwxf.github.io/Alambic/sim/?demo=ambient),
  [*Electro*](https://hpwxf.github.io/Alambic/sim/?demo=electro),
  [*Groove*](https://hpwxf.github.io/Alambic/sim/?demo=groove),
  [*Tone*](https://hpwxf.github.io/Alambic/sim/?demo=tone)). No module needed.
* **[The module tool](https://hpwxf.github.io/Alambic/)**: flashes a module
  over USB and controls it from afar (screen, apps, settings, routing, CV
  inputs), in Chrome or Edge. The firmware images are on the
  [releases](https://github.com/hpwxf/Alambic/releases). Read
  [Hardware safety](#hardware-safety) before plugging USB into a module
  powered by the case.

> Status: the cross-compilation chain, the shared core, the simulator, the
> Teensy firmware, the safe flashing tool and the VCV Rack 2 module are in
> place, with host tests throughout. On a real module (TLM build), the SH1106
> OLED, the USB log and probe ports, the encoders and buttons, the CV inputs
> and outputs, the trigger inputs, the calibration wizard, the settings flash
> and the audio path have been checked (Level 9 of `TESTING.md`). Not checked:
> the DAC8565's simultaneous update; the inputs read within about 20 mV only.
> The VCV Rack plugin builds against the real Rack SDK and loads in Rack, but
> its panel and controls have not been checked systematically there, nor its
> audio listened to. The Renode boot smoke test is not written.

## Layout

| Path                 | Role                                                              |
|----------------------|-------------------------------------------------------------------|
| `crates/oc-core`     | `no_std`, `forbid(unsafe_code)` core: platform traits, engine, UI  |
| `crates/oc-dsp`      | `no_std` signal processing of the applets, compiled for speed      |
| `crates/oc-drivers`  | `no_std` peripheral protocols (DAC8565, OLED controllers, triggers, shared SPI bus) |
| `crates/oc-board`    | The pinout, the only place naming a Teensy pin, and the board's clocks and timings |
| `crates/oc-realtime` | The audio interrupt: the DAC written by DMA, the screen sent between its bursts |
| `crates/oc-firmware` | Teensy 4.0 binary: wiring, the loop, USB, settings                 |
| `crates/oc-protocol` | `no_std` messages and server of the live probe (postcard over COBS) |
| `crates/oc-probe`    | Host tool talking to a running module over its probe port          |
| `crates/oc-image`    | Pre-flash image gate; the flash contents of a validated ELF or HEX |
| `crates/oc-halfkay`  | The Teensy bootloader's write protocol, as reports to send          |
| `crates/oc-web`, `web/` | Browser probe and flasher: WebAssembly core and a static page   |
| `crates/oc-sim`      | Native backend and terminal UI, with a deterministic virtual clock |
| `crates/oc-websim`, `web/sim/` | The simulator in a browser, its outputs heard through Web Audio |
| `crates/oc-vcv-ffi`  | `staticlib` exposing a C ABI to the VCV Rack 2 module              |
| `vcv/OrnamentCrimeAlambic` | The Rack SDK plugin shim: module declaration and widget only, no behaviour |
| `crates/oc-buildinfo` | Build-script helper: the build identifier (see below)             |
| `xtask`              | Build, packaging, flashing, browser and VCV plugin automation       |

`oc-core` holds **all** behaviour. The four backends (the firmware, the
terminal and browser simulators, VCV Rack) only differ in how they read and
write signals, which is what makes the simulators a meaningful proxy for the
hardware.

## Apps and the app menu

The module runs **four slots**, each an app on its own outputs
(journal/D-046). One slot at a time is on the screen and the panel; the
others play on. An empty slot runs `-`: it holds no output and says how to
fill one. At power-up the module reloads the last patch it loaded or
saved; without one, every slot is empty (journal/D-060).

### The panel

Each encoder keeps one role, in every app and on every page
(journal/D-075):

| | Turned | Clicked |
|---|---|---|
| **right encoder** | changes the value picked | opens what is picked, or does it: a setting's [input](#assigning-an-input), a page, `SAVE` |
| **left encoder** | picks a setting or a line | leaves, back to where the page or the submenu was opened from; on an app's screen, opens its editor if it has one (the steps of `MELODY`, `NOTES` and `WEAVE`, the range of `RECORDER`) |

On their own screen, some apps without an editor give the left click a
gesture of their own: `RATCHET` fires a burst, `CONTOUR` holds its gate,
`DIAGNOSTIC` changes mode.

| Gesture | What it does |
|---|---|
| `up` or `down`, short | shows the slot to the left or right, empty ones included, round from the last to the first (on the routing page too) |
| `up` + `down` held together | on an app's screen, opens the **app menu** |
| both encoders held together | on an app's screen, opens the page `SETUP`'s `ENC CHORD` names: the routing page, the global page (by default), the shared sources, the screensaver or the patches; the left click comes back to the app |
| `up`, long (one second) | on an app's screen, opens its **routing page** |
| `down`, long | on an app's screen, opens the **global page** |
| left encoder's click | closes any page, back to where it was opened from: the one way out (journal/D-075) |
| right encoder, long | in the step editor of `MELODY`, `NOTES` or `WEAVE`, draws the step anew; on an app's other screens, nothing |

On an app's screen both clicks act on their release, so that a long press
never also opens a submenu, and the first switch of the encoders' chord does
nothing; `CONTOUR`'s gate by hand follows the left switch held, so press the
right one first there. On a page a click acts at once, however long, but for the right one on the
patches, which waits for its release too. Held together on a page, the two
encoders act as that page's left click alone. The left encoder goes round a list on one screen,
scrolling or not, and stops at the first and the last line of an app's
settings shown a page at a time (journal/D-069).

Apps do not use `up` and `down` themselves. Both fire on **release**, and not
at all when the chord formed while they were down: otherwise the first of
the two presses would act before the chord could be seen. In the simulator
the chord is `m`; in VCV Rack, right-click the module and choose
*Open app menu*. The encoders' chord is `u` in the simulator (holding
`a` and `y` in the browser), *Open the page SETUP names* in Rack.

A column of marks left of the title, as wide as a scroll bar, shows the
slots on an app's screen, its routing page and the app menu: a dot for each
slot that runs an app, nothing for an empty one, a bar across the one shown.

### The app menu

Two columns, each with its scroll bar: on the left `-`, which empties the
slot, then the categories; on the right, the apps of the highlighted one.
The bottom row, under a rule, says in a few words what the highlighted app
does.

| Category | Apps |
|---|---|
| `TOOLS` | `DIAGNOSTIC`, `SCOPE`, `GFX DEMO` |
| `TRIGGERS` | `RATCHET`, `CATALYST`, `WEAVE` |
| `SOUND` | `TONE`, `SUPERSAW`, `ACIDITY`, `ENTROPIC`, `MORTAR` |
| `SEQUENCE` | `MELODY`, `NOTES`, `RECORDER` |
| `MODULATION` | `CONTOUR` |

* The left encoder picks the category, the right one the app; `up` and
  `down` step to the previous or next app across the categories.
* A right click puts the highlighted app in the shown slot, started afresh;
  a left click closes the menu and changes nothing, as it closes every page:
  the chord, a long `up` or `down` open their page from an app's screen and
  close none (journal/D-075).
* A new app takes the outputs no other app uses, in order (`RATCHET` beside
  `SUPERSAW` gets D); `CATALYST` takes two at most, for the first of its
  lanes. `-` frees the slot's outputs, which go to 0 V.
* Every app keeps reading its inputs and driving its outputs while the menu
  is open: opening it never interrupts a patch.

### Replacing an app that has links

When the app picked would replace one that another app or the module's clock
reads, or that reads another (an input on the routing page such as `CLOCK <- 1:THRU`, or a
setting's input in its submenu such as `=1:NOTE`), the menu does not replace
it at once: the page `REPLACE` opens, titled with the app replaced and
the one picked, `ACIDITY>SUPERSAW`, and `LINKED` in inverse video at the
top right (journal/D-048). It lists the links: on the left the app's own
port or setting, on the right the other app's, with that app's slot and
name above it:

```
             1:ENTROPIC
RESO      <- RAND          ACIDITY's RESO reads ENTROPIC's RAND
             3:RATCHET
GATE      <- BRST          ACIDITY's GATE reads RATCHET's BRST
```

* The left encoder scrolls the list, the right one picks a choice on the
  bottom row, its click confirms it; the line above says what it does.
* `KEEP` replaces the app; the other apps keep reading the slot, now the new
  app's port of the same rank (0 V for a port it lacks or one that carries
  sound).
* `UNPLUG` replaces the app and unplugs what the others read of it: their
  inputs go to `OFF`, their settings' inputs to none, as the submenu's none
  (the operations kept for a jack picked again).
* `CANCEL`, picked when the page opens, or the left click changes nothing.
* What the replaced app read itself goes with it whichever the choice: the
  new one starts with its own inputs. When nothing reads the app, `KEEP` and
  `UNPLUG` do the same, and the hint says `ITS INPUTS GO WITH IT`.
* `cargo probe select` and a patch loaded replace without asking.

### The routing page

The left encoder picks a row, round the list, and its click goes back to the
app; the right one changes the row, stopping at the ends instead of wrapping
round: a quick turn down lands on `OFF`, one up on the last free jack.

* **An output** (`L`, `R`, `SUB` for `SUPERSAW`) goes to `OFF` or to one of
  the jacks `A` to `D`, skipping those another app holds.
* **An input** the app reads by itself (`RATCHET`'s `CLOCK`, `SCOPE`'s `IN`)
  reads `OFF`, one of the four jacks of its kind (apps may share a jack), or
  an app's port that carries a level, its own included, such as `1:THRU`
  (journal/D-048). A trigger input is high from 1 V: `MELODY`'s
  `CLOCK <- 1:THRU` steps on `RATCHET`'s copy of `TR1` on the same tick.
  `OFF` reads nothing, for a `RESET` the patch does not need.
* **A trigger input also reads the module's clock**, after the jacks: `CLK`
  with a ratio, `x4` for four pulses a beat, `/4` for one every four beats,
  from `/64` to `x24`, then `RST`, the clock's reset
  ([the clock](#the-modules-clock)). While an input reads `CLK`, a line for
  its ratio, `RATIO x4`, comes under it, tied to it by an elbow, which the
  right encoder turns. The right click on either opens the clock's settings,
  and the left click there comes back to the line it left.
* **Both kinds read the module's [cells](#the-shared-cells)**, `G1` to `G8`:
  those in use before the ports, the first free one, `G3:NEW`, at the end.
  The right click on such a row opens the cell's page.
* **Some inputs read something at `OFF`**, and the page says what: `OPEN`
  reads high (`ACIDITY`'s `GATE`), `=GATE` follows another input's source
  (`ACIDITY`'s `STRIKE`). With both, nothing strikes and `ACIDITY`'s VCA stays
  open.

### The global page

A long press of `down` (journal/D-054); the apps play on behind it. The left
encoder picks a line, round the page, the right click opens it, and the left
click goes back to the app:

* `CLOCK & PARAMETERS`: the [module's clock](#the-modules-clock) and
  its [cells](#the-shared-cells);
* `PATCH SAVE/LOAD`: the module's [patches](#patches);
* `PATCH RESET`: empties the patch playing;
* `SETUP`: the [system settings](#system-settings);
* `CALIBRATE`: the [calibration wizard](#calibration-wizard);
* `SCREENSAVER`: the [screensaver](#screensaver);
* `VERSION`: [what runs and what is stored](#version).

### The module's clock

One clock for the whole module, `CLK` (journal/D-074), which
any trigger input reads at its own ratio. Two inputs on `CLKx4` and `CLK/2`
share their phase, whenever they were plugged in. It plays from power-up at
120 beats a minute; nothing hears it until an input reads it.

Its settings open from the global page (`CLOCK & PARAMETERS`, then a
right click on the `CLK` line), or straight from a row of the routing page that
reads it, by a right click. The left encoder picks a setting, the right one
changes it, the left click closes the page and goes back where it was opened
from.

| Setting | What it does |
|---|---|
| `SOURCE` | `INT`, the tempo `BPM` gives; or a jack `TR1` to `TR4`, an app's port or a cell, whose pulses the clock then follows |
| `BPM` | 30 to 300, the internal tempo. `-` while a source is followed |
| `PPB` | the pulses of that source that make a beat: 1, 2, 4, 8 or 24 |
| `RUN` | `OFF` stops the clock, and every input that reads it; `ON` starts it again from the beginning of a beat |
| `RESET` | a trigger that puts every ratio back at the start of a beat, and gives a pulse on `RST`. On a followed source, the next pulse is the first beat |

A beat is a quarter note: `CLKx4` is a sixteenth. Each ratio gives exactly
its pulses every beat, even when the source followed is uneven. When that
source stops, the clock stops.

### The shared cells

Eight cells, `G1` to `G8`, each a value or a small function that any app can
read (journal/D-074): set once, heard everywhere it is read,
and none of them takes a slot.

| `KIND` | What it gives | Settings |
|---|---|---|
| `OFF` | nothing: the cell is free | |
| `NUM` | a number, for a setting that counts: steps, a note, a percentage | `VALUE` |
| `VOLT` | a steady level, ±10 V | `LEVEL` |
| `LFO` | a wave, 0 to 5 V or ±5 V (`SPAN`) | `SHAPE` (`SIN`, `TRI`, `SAW`, `SQR`, `RND`, a new value each cycle); `SYNC`: `FREE` at a `RATE` in hertz, started again by `RESET`, or `CLK` at a ratio of the clock, in phase with it |
| `ENV` | an envelope, 0 to 5 V, started by `IN` | `MODE TRIG`: `ATTACK`, `HOLD`, `DECAY` from each trigger; `MODE GATE`: `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`, held as long as the gate |
| `S&H` | its `SOURCE`, held | `MODE SAMPLE`: taken on each trigger of `IN`; `MODE TRACK`: followed while `IN` is high, then held |
| `VCA` | its `SOURCE`, let through by `IN` | `IN` a trigger, a gate or the clock: whole while it is high, 0 V otherwise; `IN` an app's port or another cell: times its level, 5 V leaving it as it is, 10 V doubling it, 0 V and under shutting it |

`IN` and `RESET` read what any trigger input does: a jack, the clock at a
ratio, its reset, an app's port, a cell. A line `RATIO`, set in, follows one
that reads the clock. `SOURCE` reads what a CV input does: a `CV` jack, an
app's port, a cell that gives a level. `KIND` starts at `OFF`: to the left is
`NUM`, to the right are the kinds that give a level. A setting that reads the
cell follows it, a number or a level, unless you give its input another
`MODE`.

* **A number shared by several settings.** `MELODY`'s `LENGTH` and `WEAVE`'s
  both on `G1`, a `NUM` at 16: turning `G1` changes the two together, and
  `MULT x0.50` on one of them gives it half the steps, `ADD +1` one more. A
  number is exact, whatever the setting's volts: its operations count in the
  setting's unit, and the page shows the number before and after them
  (`IN 16`, `OUT 8`). They keep their values if you turn the cell into
  something else:
  `MAX +10` becomes `MAX +10.00V`, and back. Settings with decimals are not
  offered one.
* **A gate of a chosen length.** `ACIDITY`'s `GATE` on `G2`, an `ENV` whose
  `IN` is `CLKx4`: `HOLD` sets how long each note is held, the attack and the
  decay at 0. Held longer than the time to the next trigger, it still gives
  each one: the gate drops for a millisecond.
* **An envelope or an LFO on any setting**, shaped by the assignment as a CV
  is.
* **A CV that moves on a trigger only.** `NOTE` on `G3`, an `S&H` of `CV1` by
  `TR2`: the note changes with each trigger and holds between them. It takes
  its CV once `TRIG DELAY` is over, on the tick the apps hear the same
  trigger, and keeps it until the next whatever you turn on its page but
  `KIND`. An app's port is read a tick late: on the trigger that steps the
  app, an `S&H` of `1:NOTE` holds the note before; on the app's own gate (`IN`
  on `1:GATE`), the note that has just come.
* **A CV opened by a gate or an envelope.** `G1` an `ENV` on `TR2`, `G2` a
  `VCA` of `CV1` by `G1`: `CUTOFF` on `G2`, its `MODE` at `ADD`, moves
  with `CV1` only while the envelope is up, and as much as it is, and comes
  back to the panel's value.

**Making one where it is needed.** In an input's submenu, the last choice of
the first line is the first free cell, `G3:NEW`. The right click opens its page, where
`KIND` makes it an LFO or a number; the left click comes back to the submenu,
still open on the same setting. The same goes for a row of the routing page,
and for `IN`, `SOURCE` or `RESET` on a cell's page.

`CLOCK & PARAMETERS` on the global page lists them all: the left
encoder picks one, the right one turns its main value there, the right click
opens its settings. `PATCH RESET` frees every cell.

### Screensaver

`SCREENSAVER` on the global page (journal/D-070) shows the
bottom of the still's gourd, the liquid boiling in it and the fire licking
the glass, in a loop of 24 seconds, until a button is pressed or an encoder
turned. The apps play on behind it, their inputs and outputs live. The press
or the turn that stops it does nothing else: the app's screen comes back as
it was. No pixel stays lit over the loop, which spares the OLED.

### Version

`VERSION` on the global page (journal/D-076) shows, in a frame
titled with the firmware's name, `O&C Alambic`, and its version, `v` then
`x.y.z`:

* `COMMIT`: the commit it was built from, `-dirty` if the tree differed;
* `USB PROTOCOL`: the version the probe must speak (`-` in the simulators
  and VCV Rack, which have none);
* a table of the formats, `SETTINGS` and `PATCHES`: under `SAVED` the one
  stored, for the patches the oldest among the slots, `-` for nothing
  stored; under `LATEST` this firmware's.

A format older than this firmware's is shown in inverse video, and the
bottom line says what to do, the settings first:

* `PRESS RIGHT ENC TO MIGRATE`: settings this firmware reads, the right
  click saving them again in its format;
* `TOO OLD: SAVE IN SETUP`: settings in a format it no longer reads
  ([below](#formats-by-version)); the module runs on the defaults until
  calibrated and saved again;
* `MIGRATE IN PATCH SAVE/LOAD`: a patch it reads, which `MIGRATE` writes
  again ([below](#patches));
* `TOO OLD: SEE PATCH SAVE/LOAD`: a patch it no longer reads, shown `????`.

The left click goes back. `SETUP`'s title reads `SETUP` alone.

After the splash, while anything stored is older, a notice shows the same
table: its
right click opens `VERSION`, its left one (`LATER`) goes on to the app. It
comes back at each start until nothing is older: for a patch, until its
slot is saved over, deleted or migrated (`PATCHES`, [below](#patches)).
VCV Rack writes its document in this firmware's format whenever it saves
its patch: migrating matters on the module and in the simulators.

### Formats by version

The firmware reads the settings and patches its own release writes, and by
default those of the release before (journal/D-077); what it
reads, it converts to its own format when loading, and migrates when asked
([above](#version)). The formats of each release before are a Cargo feature,
`formats-X.Y`; they add up: build with more to read further back (`cargo
xtask flash --features formats-0.y`), or with `--no-default-features` to read
the current formats alone. VCV Rack and the simulators read every release's
formats. The formats of v0.7.0 and before have no feature: no build reads
them.

| Firmware | Settings written | Patches written | USB protocol | Reads by default |
|----------|------------------|-----------------|--------------|------------------|
| v0.7.0   | 1                | none            | 10           | settings 1 |
| v0.8.0   | 5                | 1               | 14           | settings 5; patches 1 |
| next     | 6                | 3               | 23           | settings 6, 5; patches 3, 2, 1 (`formats-0.8`) |

A format older than every one read is shown too old on `VERSION`: its
settings are not loaded, the defaults in use; its patches stay in their
slots as `????`, and the firmware that wrote them still loads them.

### An app's CV inputs

Each setting that takes an input has its own submenu (below, *Assigning an
input*). It reads one of the four `CV` jacks or, past `CV4`, one of the
module's [cells](#the-shared-cells) or an app's output port that carries a
level (journal/D-048), read without a cable or a converter, whether that port
goes to a jack or not.

* **A jack, a port or a cell modulates** the setting the same way: the
  same `MODE`, the same operations.
* **It sets at first**: the mode is `SET` until you pick another, so the
  setting takes the value its input carries, and its own value no longer
  shows. `SUPERSAW`'s `NOTE` assigned `1:NOTE` (slot 1, the
  port's name; `=1:NOTE` on its screen) plays `MELODY`'s pitches themselves,
  C4 at 0 V. `MODE` turned to `ADD` adds them to the panel's note, which
  shows again, the port named beside it in two characters (`+1:NO`).
* A port that carries sound (`SUPERSAW`'s, `TONE`'s, `ACIDITY`'s `OUT`) is
  not offered. The app's own ports are, for a setting or an input of the
  same app: `CONTOUR`'s `GATE` on its own `EOC`, plugged while it plays,
  starts it again at each end.
* Apps are updated in the order of these links, so the level read is the
  one the other app publishes on the same tick; an app reads its own ports a
  tick late. In a loop of links, one is
  cut and reads the tick before, a CV assignment before a clock or trigger
  input (journal/D-048, revision of 2026-12-05).

### The apps

| App          | What it does                                             |
|--------------|----------------------------------------------------------|
| `DIAGNOSTIC` | the I/O diagnostic screen; a development tool, its guide: [`crates/oc-core/src/apps/diagnostic/README.md`](crates/oc-core/src/apps/diagnostic/README.md) |
| `SCOPE`      | a scrolling view of `CV1`, buffered to all four outputs; its guide: [`crates/oc-core/src/apps/scope/README.md`](crates/oc-core/src/apps/scope/README.md) |
| `RATCHET`    | bursts of triggers on B after each rising edge on `TR1` (below) |
| `CATALYST`   | four trigger lanes derived from one pattern, with accents, in the style of the Multi Repetitor: an output for each lane, for its accents and for the loop's start (below) |
| `WEAVE`      | `MELODY`'s rhythm alone, each step's duration shared over a group of clock periods, in four voices, three derived from the first by `MODIFY`: an output for the trigger, the gate and the accent of each, for `NOTES` or any app to read (below) |
| `TONE`       | a test tone at one pitch on the four outputs: a sine on A, a triangle on B, a sawtooth on C and a square on D; `NOTE` and `LEVEL`, the pitch played in the title as its nearest note and cents; its guide: [`crates/oc-core/src/apps/tone/README.md`](crates/oc-core/src/apps/tone/README.md) |
| `SUPERSAW`   | seven detuned band-limited sawtooths around one pitch (below) |
| `ACIDITY`    | one TB-303 style voice: a sawtooth or a pulse through a resonant diode ladder, a filter envelope, an accent and a slide, gated by `TR1` (below) |
| `ENTROPIC`   | a noise in the manner of a noise plethora: one of seventeen algorithms through a resonant filter, a trigger's envelope, a random CV beside it, its spectrum and the distribution of its levels drawn live (below) |
| `MORTAR`     | a percussion voice struck by `TR1`, accented by `TR2`: a kick in nine models (`808`, `909`, `FM`, `ACOUSTIC`, `HARD`, `BASS`, `LAYER`, `SIMMONS`, `RESONANT`), its sweep, decay, tone, click and drive, the hit drawn as it will sound (below) |
| `MELODY`     | a looping sequence of random but controllable notes on A, quantised to a scale, a two-tone chord on B and C, a gate on D (below) |
| `NOTES`      | `MELODY`'s pitches alone, clocked from outside, the gate it is given echoed on the tick the note changes (below) |
| `RECORDER`   | records up to two CVs or gates, then plays them back, free or on a clock (below) |
| `CONTOUR`    | a multi-model envelope generator (nine models) and two-quadrant CV modulator with a live silhouette on screen (below) |
| `GFX DEMO`   | the graphics primitives on five pages (fonts, knobs, curves, sequencer, meters); left encoder turns the pages, its click moves to the next knob, right encoder the value; outputs A–D carry the simulated LFO, gate, knob and needle; a development tool, its guide: [`crates/oc-core/src/apps/gfx_demo/README.md`](crates/oc-core/src/apps/gfx_demo/README.md) |

### `RATCHET`

Each rising edge on `TR1` is copied to A and starts a burst of triggers on B
(journal/D-032). The left encoder picks a setting, stopping at the first and
the last, the right one changes it, the left encoder's click fires a burst by
hand.

* `COUNT`, the repeats in a burst, 1 to 32; one more detent gives `GATE`:
  repeats for as long as `TR1` stays high.
* `MODE` picks how the repeats are placed, between two to compare:
  * `FIRST`: the time setting is the first interval; the following ones
    change geometrically, the last being the first times 2^`SHAPE`;
  * `SPAN`: the time setting, then labelled `SPAN`, is the time over which
    the repeats spread; `SHAPE` crowds them towards its end or its start.
* `FIRST` or `SPAN`, the time setting: a duration in milliseconds, or with
  `SYNC ON` a fraction of `TR1`'s period (×2, ×1.5, ×4/3, ×1, ×3/4, ×2/3,
  /2 … /32; for a span, ×1 fills the step). The rate of the clock shows in
  BPM in the title bar, a disc right of it while the clock is high, a ring
  while it is low, whichever input it reads; a dotted line on the timeline marks where the next trigger is due.
* `SHAPE`, −3.0 to +3.0, an abstract curve rather than a unit: from an
  exponential one at −3.0, through a straight line at 0 (even repeats), to a
  logarithmic one at +3.0. Below 0 the burst accelerates, above 0 it slows
  down.
* `PROB`, the chance each repeat fires; `PASSTHRU` copies the incoming
  trigger to B too.

Each burst setting can take an input (*Assigning an input*, below). How a
burst plays, every setting and its input:
[`crates/oc-core/src/apps/ratchet/README.md`](crates/oc-core/src/apps/ratchet/README.md).

### `CATALYST`

Four lanes of triggers derived from one base pattern, clocked by `TR1` and
reset by `TR2` (journal/D-068). Nothing is random: the same
settings give the same groove.

* `BANK` and `PRIME` pick the base pattern: `NUMERIC` (72 patterns of 16
  steps built from the Numeric Repetitor's rules), `MOTHER` (30 traditional
  patterns of 4 to 16 steps), `EUCLID` (33 Euclidean rhythms).
* `FACTOR 1` to `FACTOR 4` derive each lane from it, as `MODIFY` says:
  `SHIFT` delays it, `MULT` multiplies it as a binary number, `MASK` masks
  lanes 3 and 4 before multiplying, as the Numeric Repetitor, `SWAP` takes
  another pattern of the bank.
* `ACCENT` accents a hit when the next (`NEXT`) or previous (`PREV`) lane
  hits too, never twice in a row.
* Nine outputs, read by the other applets whether or not a jack is left for
  them, lane by lane: `TRG1`, the hits, `ACC1`, the accented ones alone,
  `TRG2` and so on to `ACC4`; then `LOOP`, step 1 of the base pattern. Lane 1
  alone is on the jacks at start, `TRG1` on A and `ACC1` on B; the routing
  page sends the others. A hit is high while the clock is.

`PRIME` and the factors can take an input. Every setting, the banks and the
screen: [`crates/oc-core/src/apps/catalyst/README.md`](crates/oc-core/src/apps/catalyst/README.md);
every pattern drawn, and the formulas:
[`crates/oc-core/src/apps/catalyst/PATTERNS.md`](crates/oc-core/src/apps/catalyst/PATTERNS.md).

### `SUPERSAW`

Seven detuned band-limited sawtooths around one pitch (journal/D-037): A and
B carry all seven, or the left and right halves with `STEREO ON`; C a
sawtooth an octave below; D rests at 0 V. The left encoder picks a setting
over two pages, the right one changes it:

* page 1: `NOTE` (C1–C8, A2 at start), `DETUNE` and `MIX` (0–100 %),
  `SHAPE` (from the sawtooth to a square, 0–100 %, its waveform drawn beside
  it) and `WIDTH` (the width of that square's pulse, 50 down to 5 %);
* page 2: `LEVEL` (0–3 V) and `STEREO`.

Every setting but `STEREO` takes an input (*Assigning an input*,
below), none at start. `NOTE` moves one octave a volt (`ADD` to the panel's
note, `SET` from C4 at 0 V, `MULT` on the frequency). `DETUNE`, `MIX` and
`SHAPE` move 20 % a volt, `WIDTH` its whole course over 0–5 V, `LEVEL` 0–3 V
over 0–5 V, `MULT` on it a VCA. The screen shows the pitch played, as its nearest note and the cents off it
(`A2`, `+ 0c`), each
setting's input (`+CV1`) and the seven voices: where each sits in pitch and
how loud.

How it plays, every setting and its input:
[`crates/oc-core/src/apps/supersaw/README.md`](crates/oc-core/src/apps/supersaw/README.md).

### `ACIDITY`

One voice in the manner of the TB-303 (journal/D-051). `TR1` gates the
notes, `TR2` accents them, `TR3` makes them slide; A carries the sound, B
the filter envelope (`ENV`), a CV that another app's setting also takes
without a cable (`1:ENV`). A gate held from one note to the next ties them,
and with `LEGATO ON` the pitch slides to the new note, as the TB-303's does:
`MELODY`'s `LEGATO` plays slides through it without a cable. `TR1` both
strikes the notes (`STRIKE`) and opens the VCA (`GATE`); routed apart, with
`GATE` at `OFF` (`OPEN`), the VCA stays open and `STRIKE` plucks a drone.
Thirteen settings on four pages: the oscillator (`NOTE`, `SHAPE`, `WIDTH`,
`LEVEL`; `SHAPE` and `WIDTH` as `SUPERSAW`'s, the waveform drawn beside
`SHAPE`), the filter (`CUTOFF`, `RESO`, `ENV MOD`, `DECAY`), the playing
(`ACCENT`, `SLIDE`, `DRIVE`, `LEGATO`) and the VCA's fall (`VCA DECAY`, up
to `HOLD`).

How it plays, every setting and its input:
[`crates/oc-core/src/apps/acidity/README.md`](crates/oc-core/src/apps/acidity/README.md).

### `ENTROPIC`

A noise in the manner of Befaco's Noise Plethora (journal/D-061). The first
page picks its algorithm among seventeen (`ALGO`) and shows, under it, what
that algorithm takes: ten programs of oscillators, registers and draws
(`CLUSTER` to `DUST`), `GRIT` (random impulses), `COLOR` (a slope from brown
to violet, named where a colour is), `BAND` (a noise that plays notes),
`METAL` (cymbals and bells), `CHAOS` (the logistic map), `VELVET` and
`BYTE` (bytebeats). The second page is its resonant filter (`OFF` at start,
`LP`, `BP`, `HP`) and `CRUSH`; the third the envelope a trigger on `TRIG`
starts (`DECAY`), the level, a `LOOP` that repeats the noise, and the rate
of `RAND`. The noise comes out on `OUT` (A); `RAND` (B) is a random
control voltage, 0 to 5 V, which any other applet's setting can read
without a cable (`1:RAND`). Under the settings, the noise is drawn as it
sounds: its spectrum in bands half an octave apart and the
distribution of its levels.

How it plays, every algorithm, setting and input, and how to read the picture:
[`crates/oc-core/src/apps/entropic/README.md`](crates/oc-core/src/apps/entropic/README.md).

### `MORTAR`

A percussion voice (journal/D-072). `INSTR` picks the
instrument, the kick for now, and `MODEL` how it is made, among nine:
`808` (a sine, a low-pass `TONE`), `909` (the sine saturated), `FM` (the
sine modulated at twice its pitch), `ACOUSTIC` (a membrane's three modes),
`HARD` (the sine folded and saturated off centre), `BASS` (gliding from the
pitch still sounding), `LAYER` (a punch above a sub), `SIMMONS` (sine and
noise under a falling filter) and `RESONANT` (the 808's resonator, a strike
adding to what rings). Every model starts `SWEEP`
semitones above `NOTE` and falls back in `BEND`, its level falling by 60 dB
in `DECAY`; `CLICK`, `DRIVE` and `ACCENT` shape the attack. `TR1` strikes,
`TR2` accents; the hit comes out on `OUT` (A). One instance is one drum:
four slots give four, each on its own jack. Under the settings, the hit is
drawn as it will sound, a playhead crossing it as it plays.

Every model, setting and input:
[`crates/oc-core/src/apps/mortar/README.md`](crates/oc-core/src/apps/mortar/README.md).

### `MELODY`

A looping sequence of random but controllable notes, in the spirit of the
meloDICER, Mimetic Digitalis and Marbles (journal/D-047). `TR1` clocks it,
`TR2` arms its first step; each step reached is redrawn with the chance
`CHANGE`, from a scale over a range or by a walk from the step before. A
carries the note at one volt per octave (C4 at 0 V), B and C a chord stacked
in the scale, D a gate; the routing page sends each where it should go. The
bottom of the screen shows the loop with a playhead, and a click on the left
encoder edits its steps there.

How it plays, every setting and its input:
[`crates/oc-core/src/apps/melody/README.md`](crates/oc-core/src/apps/melody/README.md).

### `WEAVE` and `NOTES`

`MELODY` split in two, kept beside it to compare (journal/D-058). `WEAVE`
(journal/D-073) makes the rhythm: which steps play, rest or tie, and how long each lasts,
its share of a group of `GROUP` clock periods (`VARIATION`, `GRID`,
`FLOW`), and which are accented (`ACCENTS`). Three more voices read the
first one's groups each its own way (`MODIFY`, `FACTOR 2` to `FACTOR 4`),
so that their notes start at other times within a group. Each voice has three
outputs, read by the other applets whether or not a jack is left for them: for
the first, `TRG1` (a trigger, as wide as the clock's pulses, per step that
plays), `GAT1` and `ACC1` (5 V while the step that played last was accented),
on A to C at start, with `TRG2` on D.
`NOTES` makes the pitches, as `MELODY` does, a step per rising edge on its
`CLOCK`. On `NOTES`'s routing page, `CLOCK <- 1:TRG1`, `RESET <- TR2`
and `GATE <- 1:GAT1` (`WEAVE` in slot 1) make the pair play a note per
step that plays, the pitch and its gate on the same tick: what `MELODY`
plays when every step does. Alone, `NOTES` takes a clock on `TR1`, its gate as wide as the
clock's pulses.

How they play, every setting and its input:
[`crates/oc-core/src/apps/weave/README.md`](crates/oc-core/src/apps/weave/README.md),
[`crates/oc-core/src/apps/notes/README.md`](crates/oc-core/src/apps/notes/README.md).

### `RECORDER`

Records up to two voices (`IN1` and `IN2`, on `CV1` and `CV2`), each a level or a
gate (`n KIND`; a gate reads high from 1 V and plays 0 or 5 V), and plays
them back on A and B (journal/D-062). `TR2` (`REC`) high records, `TR3`
(`PLAY`) high plays, `TR4` (`RESET`) goes back to the start, `TR1` (`CLOCK`)
gives a tempo; the routing page can put `REC` and `PLAY` on one jack, or
none. The `TRANSPORT` row does the same from the panel: the right encoder
picks `REC` or `PLAY`, its click starts or stops it.

* `MODE`: `OVERWRITE` starts a new take, `APPEND` goes on after the last.
* `VOICES` (1 or 2) and `RATE` (1 kHz to 100 Hz) set how long a take can be:
  about 65 s with two voices at 1 kHz, over 21 minutes with one at 100 Hz.
* `SPEED`: a ratio (`/4` to `X4`), or `CLOCK`, the tempo now against the one
  recorded, times `RATIO`.
* `SAMPLE CLOCK` holds the levels from one clock to the next; `LOOP` or
  `ONCE`.

Below the settings, the shape of the take, a band per voice, the playhead
across it. A click on the left encoder edits the part that plays: the left
encoder moves its start, the right one its end, and a click on the right
encoder plays or stops. The take lives in the
module's RAM: it is lost at power-off, when the slot gets another applet,
or when a patch loads, and it is not saved with a patch (its settings are).
Only one `RECORDER` can hold a take: a second one reads `MEM BUSY`. How it
records and plays, every setting:
[`crates/oc-core/src/apps/recorder/README.md`](crates/oc-core/src/apps/recorder/README.md).

### `CONTOUR`

A multi-model envelope generator and two-quadrant CV modulator in the
`MODULATION` category (journal/D-066). The first page selects one of nine
models (`ADSR`, `AD`, `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`,
`DOUBLE`) and its main settings; the second holds any remaining model settings,
continuous `SHAPE` (−100 % logarithmic to +100 % exponential) and `LEVEL` (0 to
5.0 V); the third sets `MODE` (`GATE`, a free `SPAN`, or `SYNC` on
`CLOCK`, falling back to `GATE`'s cadence), `SPAN` (1 ms to 10 s, or a clock
ratio `/16` to `X8`), `TIME` (`ABS`, or `REL`: the times as fractions of that
length, the envelope following the clock) and `RETRIG` (`CONT`, `RESET`, `OFF`). Holding the left
encoder triggers manually without a cable. All four outputs are control
voltages, internally routable to any other slot: `ENV` (A), `INV` (B,
`LEVEL - ENV`), `MOD` (C, `IN × ENV / 5 V`, preserving `IN`'s sign; with `IN`
at `OFF`, the gate played at +5 V, a trigger-to-gate under `SPAN` or `SYNC`), and `EOC`
(D, 5 ms / +5 V pulse at end of cycle). Below the settings, the full silhouette
of the active model is drawn with the selected setting's segment highlighted, a
live playhead, and `GATE`/`ENV`/`EOC` indicators.

Every model, setting, CV input and probe observable:
[`crates/oc-core/src/apps/contour/README.md`](crates/oc-core/src/apps/contour/README.md).

### Assigning an input

In `RATCHET`, `CATALYST`, `SUPERSAW`, `ACIDITY`, `ENTROPIC`, `MORTAR`,
`MELODY`, `WEAVE`, `NOTES` and `CONTOUR`, a click on the right encoder opens the
submenu of the highlighted setting's input, a page of its own
(journal/D-035, D-036). The left encoder picks a line, lit from end to end, and
the right one turns it. Where the right click goes further, to a value or to a
cell's page, an arrow says so before the value of that line. The lines are:

* **`SRC`**, the source: a `CV`, another app's port, a [shared cell](#the-shared-cells).
  The right click opens the cell's page, if it is one;
* **`MODE`**, what the input does to the panel's value: `SET`, as it starts
  (follows it, `=CVn` in place of the value), `ADD` (`+CVn`) or `MULT`
  (multiplies it, 5 V leaving it unchanged, `*CVn`);
* **`MODIFIERS:`**, up to four operations on the input before that, applied from
  the top down: `ADD` (±10 V), `MULT` (±2, below 0 to turn it over), `MIN` (no lower
  than) and `MAX` (no higher than). A line `--` is always there for the next
  one, until the fourth. The right encoder picks the operation; its click goes
  to the value, then lit alone, an up-and-down arrow before it, for the encoder
  to turn; the left click comes back. An operation turned to `--` goes.
  `MULT x0.50` then `ADD +1.00V` is not `ADD` then `MULT`: the order is yours.
  Three of them show at a time, the bar at their left saying where you are in
  the list.

The right half draws the input over the last four seconds: `IN` as it comes,
`OUT` once through the operations, as the setting receives it, each with its
lowest and highest level in volts. Each has its own scale, fitted to it, a volt at
least, so that the details of both show. A crest cut by `MAX` shows at a glance;
a swing halved by `MULT` is drawn about as high as before, and its levels tell.
0 V is dotted when it is in sight. A scale follows an operation as you turn it;
it widens with its signal at once, and narrows some ten seconds later. The bar
under them is the setting's course: a cursor at its value now and, unless `MODE`
is `SET`, a stroke at the panel's own value. The trace starts again each time
the page opens or its source changes. The left click closes the submenu. On the
main screen, a setting that can take an input shows it at the right of its row
(`+CV2`), or a small ring while it has none, so those an input can move stand
out at a glance.

The module keeps the inputs of every app in one pool of 24 (journal/D-056):
a setting takes a place only while its submenu holds something, an input, a
`MODE` other than `SET` or an operation. When all 24 are in use,
the submenu does not take a new input and says `FULL` in its bottom corner;
free one elsewhere first. `cargo probe assign` is refused the same way
(`Full`).

## System settings

`SETUP`, on the global settings page (a long press of `down`), opens the
system settings: the screen contrast, a 180° rotation for a module mounted
upside down, a horizontal picture shift, the direction of each encoder, the
right encoder's acceleration, the page both encoders held together open
(`ENC CHORD`: `ROUTING`, `GLOBAL`, `CLOCK&PARAMS`, `SCREENSAVER` or `PATCHES`,
`GLOBAL` by default) and the trigger delay. `CALIBRATE`, the line
under it, opens the calibration wizard (below). `ENC ACCEL`, `OFF` or 1
to 4 (2 by default, journal/D-059), enlarges the right encoder's steps when
it turns fast, on numeric settings with at least 32 values only, and more
the more values they have (`NOTE`, an input's `ADD`): turned
slower than about 20 detents a second, or the other way, every detent is
one step again at once. Lists of names always move one name a detent. `TRIG DELAY`, 0 to 31 ms by steps of one tick of the
loop, 1 ms (journal/D-053, D-055), makes every app see its trigger inputs that much
later, a jack and an internal route alike, so that a CV an app latches on a
clock, sent by the same sequencer, was converted after the clock and has
settled; everything the apps play is late by as much. On the module it
starts at 1 ms: the CV inputs are converted continuously, and a reading can
be a fraction of a millisecond old, which the delay covers. The simulator
and VCV Rack read triggers and CVs at the same instant and start at 0 ms.
At `0.0ms` a warning sign follows the value: on the module, an edge may
then meet the CV from before it. `up`/`down` or
the left encoder move between lines, the right encoder changes the
highlighted value, and pressing it runs `SAVE`.
Changes show at once; `SAVE` keeps and stores them (the screen confirms with
`SETTINGS SAVED`, or `SAVE FAILED!`); pressing the left
encoder on any line leaves and puts back what was in force,
without asking. The apps play on behind the screen, so a changed
`TRIG DELAY` is heard at once; `SAVE` may cut the sound for a few
milliseconds while it writes the flash. The screen always reads the encoders as
wired, whatever their direction setting, and without acceleration, so that
a wrong setting cannot make the very screen that fixes it unusable.

Two gestures work at power-up, held until the splash screen ends (it recalls
them at the bottom):

| Held through the splash | Opens                                                         |
|-------------------------|---------------------------------------------------------------|
| left encoder switch     | the calibration wizard                                        |
| `up` + `down`           | the settings in **safe mode**: screen and encoders at their defaults until saved, to recover from a setting that made the module hard to use |

### Patches

The module keeps eight patches of its own (journal/D-060): what each slot
runs, where its outputs go, what its inputs read, every setting, every CV
assignment, an applet's own state (`MELODY`'s, `NOTES`' and `WEAVE`'s
steps), the [clock](#the-modules-clock) and the [cells](#the-shared-cells),
under a name. `PATCH SAVE/LOAD`, on the global settings page, lists
them: `1 NAME`, `2 ----` for an empty slot, or `3 ????` for a patch this
firmware cannot read (one of another format, or damaged; see below).
The left encoder picks a slot, round the list, and its click goes back to the
global page, or to the app when both encoders held together opened the page;
the right encoder picks what to do with it, shown at the right of the line,
`LOAD` first on a slot holding a patch, and its click does it, at its release
(a `????` slot offers `SAVE` and `DELETE` alone):

| Action   | What it does |
|----------|--------------|
| `LOAD`   | puts the slot's patch in the place of the one playing, and goes back to the app |
| `SAVE`   | writes the patch playing into the slot, as `PATCH n` on an empty or a `????` slot, keeping the name of a patch it replaces; over either it asks `SURE?` first, and a second click writes |
| `DELETE` | empties the slot, after `SURE?` |
| `RENAME` | opens the name editor |
| `MIGRATE` | on a patch of an older format this firmware reads: writes it back in the current one, after `SURE?` ([below](#patches)) |

Turning either encoder after a `SURE?` thinks better of it. In the name
editor the left encoder walks the letters, the place after the last, then
`RENAME`, `CANCEL` and `DEL`, round (`DEL` a detent back from the first
letter); on a letter the right encoder runs through
the symbols (`A`–`Z`, `0`–`9`, a few signs) and its click writes the one
shown and moves on; on an action its click does it, `DEL` taking the last
letter off. The left click leaves the name as it was, as `CANCEL` does. A name
is ten characters at most.

`PATCH RESET`, under `PATCH SAVE/LOAD`, asks `SURE?` and on a second click
puts the module back as it starts without a patch: every slot empty (`-`),
the [clock](#the-modules-clock) on its own 120 beats a minute, every
[cell](#the-shared-cells) free.
It writes nothing: the stored patches stay,
and so does the one the module loads at power-up.

At power-up the module loads the patch last loaded or saved; with none, it
starts with every slot empty, the app menu (`up` + `down`) a gesture away. Applets and settings are found again by
name, so a patch saved before a firmware update loads after it, if its format
is the same (below); a setting or an output the update removed or renamed is
passed over, the output left at `OFF`, and the message says `IN PART`. The calibration and the system
settings are never part of a patch. A save or a load rests the outputs for a few milliseconds while the flash is written.

An update that changes the format of the patches, as the one after version
0.8.0 does, still reads those of the release before
([Formats by version](#formats-by-version)): it lists them by name, `LOAD`
converts one then loads it, and `MIGRATE`, the first action on such a slot,
asks `SURE?` then writes it back in the current format, the patch playing
left as it is. The names changed since are passed over, as below.

A patch of a format the firmware no longer reads shows as `????`. It stays
in its slot: the firmware that wrote it still loads it. To bring one over:

1. before the update, load it on the module and save it to a file with the
   `cargo probe save` of that version;
2. in the file, write the names changed since 0.8.0 as they are now, in a
   slot's `app`, its `[slot.outputs]` and where another app reads its output
   (`"1:BURST"`):

   | App | In a file of 0.8.0 | Now |
   |-----|--------------------|-----|
   | `SUPERSAW` | `L/MONO`, `R/MONO` | `L`, `R` |
   | `RATCHET`  | `BURST` | `BRST` |
   | `ENTROPIC` | `RANDOM` | `RAND` |
   | `RHYTHM`   | `TRIG`, `GATE`, `ACCENT`, `LOOP` | `WEAVE`, with `TRG1`, `GAT1`, `ACC1`; `LOOP` is gone |

   A `RECORDER` needs its `IN1` and `IN2` written by hand, in its
   `[slot.inputs]`, as its routing page shows them: that version's
   `cargo probe save`, and the export below, write `CV1` for both whatever
   they read;
3. after the update, load it with the new version's `cargo probe load`, which
   reads the files of every format and lists what it passed over. From
   `RHYTHM`, that is its beats and its `SKEW`: `WEAVE` draws beats of its own.

VCV Rack and the simulators read the patches of 0.8.0 in the same way:
listed by name, loaded converted, and written again by `MIGRATE`; `cargo
xtask patches export` converts them too. Only a format no build reads stays
`????` there.

The module keeps its patches in the eleven 4 KiB sectors above its settings
(`0x601F_4000`), the simulator in a file (`--patches`), VCV Rack in its
patch. `cargo probe save` and `load` (below) still exchange a patch with a
computer, as a TOML file. A patches image, the simulator's `--patches` file
or the browser simulator's *Download patches*, gives its patches as such
files:

```sh
cargo xtask patches export patches.bin out/   # out/01-my-patch.toml…, one per slot, for cargo probe load; same names replaced
```

### Calibration wizard

`CALIBRATE` on the global settings page opens it, as does holding the left
encoder switch at power-up. The steps are those of the Phazerville firmware, so they will be familiar.
`up`/`down` go to the previous/next step, the right encoder adjusts or
chooses, pressing it toggles coarse steps on a DAC point or captures on an ADC
step. Pressing the left encoder abandons the wizard; once something was
measured it asks first, `PUSH L AGAIN TO LEAVE`.

1. **Start fresh?** `YES` starts from the factory calibration.
2. **DAC A to D**, two points each: every output is driven to −3 V, then to
   +5 V; with a multimeter on the output being calibrated (red lead on the
   tip, COM on the sleeve), turn the right encoder until it reads the target.
   Leaving the +5 V point redraws that output's table through the two points.
   Starting fresh, A's table is copied to B, C and D as a starting point.
3. **ADC zero**: unplug every CV input and press the right encoder.
4. **ADC gain**: patch any output into `CV1`; the outputs go to +1 V, then
   +3 V, press at each. The gain applies to all four inputs.
5. **Save values?** `YES` keeps and stores the calibration, `NO` restores the
   previous one.

A capture far from the factory values (an input left patched, nothing in
`CV1`) is refused with a message instead of stored.

The simulator keeps the settings in a file (`--settings`, see below), VCV
Rack in the patch, the module in four sectors at the top of its own flash
(`0x601F_0000`, outside the firmware image, kept across firmware uploads). A
save takes a fraction of a second at most. That area is also where the
Teensyduino EEPROM emulation lives: a module that ran a firmware storing its
settings there (Phazerville, for one) starts here on the defaults, and finds
its old settings gone if it goes back to that firmware.

## The diagnostic applet

The first milestone's application is deliberately trivial musically: it makes
every input and output observable so that a freshly flashed module can be
validated from the front panel alone.

| Control              | Effect                                     |
|----------------------|--------------------------------------------|
| left encoder, turn   | select the channel driven by the offset    |
| left encoder, tap    | next output mode                           |
| left encoder, hold 1 s | reset the trigger counters               |
| right encoder, turn  | change the offset by 100 mV per detent     |
| right encoder, press | set the offset back to 0 V                 |
| up / down            | counted only: they move between apps       |
| up + down together   | open the app menu                          |

Output modes:

* **OFFS** — the selected channel emits the offset, the other three mirror the
  matching CV input, exercising the input and output paths at once;
* **RAMP** — a two-second saw across the whole output range, each channel
  shifted by a quarter period;
* **ZERO** — all outputs pinned at 0 V, to measure the output offset error.

The screen shows, per channel, the measured level in volts, whether the input
is present (`P`) or absent (`.`), whether a signal is moving (`~`), the gate
level and the number of trigger edges counted, plus the tick duration and
count. Presence is *derived from the signal*, not from a cable: the module's
jacks cannot detect one, so an input is present when it has moved or sat more
than 50 mV away from 0 V within the last 300 ms, identically on the module,
in the simulator and in Rack (journal/D-024). A cable carrying a steady 0 V
therefore reads as absent.

### Build identifier

Under the version, every backend's splash screen shows which build is
running: the short commit hash, suffixed `-dirty` when a tracked file differed
from that commit at build time (untracked files do not count). It is computed
by `crates/oc-buildinfo` from each backend's build script, through
[vergen-gix](https://crates.io/crates/vergen-gix) (pure Rust, no `git` binary
needed), and is empty when building outside a git checkout. A source edit
shows as `-dirty` at the next build; a documentation-only edit, from the next
`git add` or commit. Set `OC_BUILD_ID` in the environment to impose a value
instead (journal/D-025).

## The simulator

`cargo run -p oc-sim` opens a terminal interface running the real `oc-core`
engine against an in-memory platform. The module's 128x64 screen is drawn with
braille characters by default (2x4 dots per cell), so every pixel stays
individually visible and almost every terminal font can render it; the
"module screen" panel keeps this fixed 128x64 size (64x16 characters)
regardless of how wide the terminal is. If your font leaves visible
horizontal banding between braille rows, rebuild with
`cargo run -p oc-sim --features octant` to use denser Unicode octant glyphs
instead (same resolution; needs a font that covers the Symbols for Legacy
Computing Supplement — see below). Like the firmware and the VCV Rack module,
the simulator boots into the boot splash screen (name, version, build
identifier and a border tracing itself around the screen) before the first slot takes over (empty
until an app is picked),
and `o` (or `0`) replays that same boot sequence at any time, exactly like a
host's "Initialize" action.

**Fonts that render octants well** (for `--features octant`): the block is
Unicode 16.0 *Symbols for Legacy Computing Supplement* (around U+1CD00).
SauceCodePro Nerd Font / Source Code Pro usually do **not** include it yet.
Good bets as of 2025–2026:

* [JuliaMono](https://juliamono.netlify.app/) — deliberately wide Unicode;
* [Cascadia Code](https://github.com/microsoft/cascadia-code) (recent builds);
* [Noto Sans Mono](https://fonts.google.com/noto/specimen/Noto+Sans+Mono) /
  Noto Sans Symbols 2 as a fallback face if your terminal can stack fonts;
* Some [Nerd Font](https://www.nerdfonts.com/) like [CaskaydiaMono Nerd font](https://github.com/ryanoasis/nerd-fonts/releases/download/v3.4.0/CascadiaMono.zip) 
  patched builds pick up octants when the upstream face has them.

Quick check in the terminal (should look like a solid 2×4 block, not `?`/`�`):

```text
echo -e '\U1cd00\U1cd01\U1cd02\U1cd03  \U1cd3f'
```

The keyboard has two selectable layouts, **AZERTY** (default) and
**QWERTY**, toggled with `l`; a permanent "help" panel below "outputs"
always shows the key map, key and meaning aligned in columns, for whichever
layout is active. They differ only on trigger 1 and the left encoder's
turn: pressing the physical key that types `w` on QWERTY types `z` on
AZERTY (and vice versa), so those bindings swap between the two:

| Action                              | AZERTY | QWERTY |
|---------------------------------------|:------:|:------:|
| pulse / hold trigger 1                | `w` / `W` | `z` / `Z` |
| turn the left encoder anticlockwise (`Shift` for ten detents) | `z` / `Z` | `w` / `W` |

Everything else is the same on both layouts. Both encoders live on six
consecutive keys of the top letter row, skipping quit (`q`) and `p`:
press–turn–turn for the left encoder, turn–turn–press for the right
one:

| Key            | Action                                            |
|----------------|---------------------------------------------------|
| `Tab`          | select which CV input the arrows drive            |
| `←` / `→`      | selected CV input by ±100 mV (`Shift` for ±1 V)   |
| `Home`         | selected CV input to 0 V                          |
| `x` `c` `v`    | pulse triggers 2 to 4                             |
| `X` `C` `V`    | hold triggers 2 to 4 high or low                  |
| `↑` / `↓`      | the module's up / down: the slot on the left / right (on release) |
| `m`            | press up and down together: open the app menu      |
| `u`            | press both encoders together: the page `SETUP`'s `ENC CHORD` names |
| `Shift+↑` / `Shift+↓` | hold up / down, again to release: held a second, a long press (see below) |
| `a`            | press the left encoder                            |
| `e`            | turn the left encoder clockwise (`Shift` for ten detents) |
| `r` / `t`      | turn the right encoder anticlockwise / clockwise (`Shift` for ten detents) |
| `y`            | press the right encoder                           |
| `Y`            | hold the right encoder, again to release: held a second, a long press |
| `1` `2` `3`    | paused, real time, 50x                            |
| `Space`        | run a single tick while paused                    |
| `o` / `0`      | reset the module (replays the boot splash screen) |
| `l`            | switch between AZERTY and QWERTY                  |
| `q` / `Esc`    | quit                                              |

A plain `↑`/`↓`/`z x c v` press is only held for a handful of ticks — long
enough to register as a clean edge, too short for two separate keystrokes to
reliably overlap. That is enough for the module's up/down and trigger
reactions on their own, but **up and down held together** opens the app menu,
which needs a real overlap. `m` presses both in the same tick, which is the
one-keystroke way to do it; to hold them by hand instead, press `Shift+↑` then
`Shift+↓` (in either order), and `Shift+↑`/`Shift+↓` again to release them.
A long press is formed the same way, as a terminal sends no key release and
holding a key down would only repeat it: `Shift+↑`, a second of real time,
then `Shift+↑` again opens the shown app's routing page; the left encoder's
click closes it, as every page. The encoders' presses and turns do
what each app gives them; the panel's gestures are under *Apps and the app
menu*.

### Settings

The module's settings (calibration, screen and encoder preferences, trigger
delay) can be kept between sessions in a file, a raw image of the 16 KiB
settings flash the module itself uses, managed by the same store; its patches
likewise, in an image of the 44 KiB patch flash:

```sh
cargo run -p oc-sim -- run --settings module.bin --patches patches.bin   # created on first save
```

Without `--settings` the simulator starts from the defaults every time, which
is what the scenarios rely on; without `--patches` the patch page works for
the session only. In VCV Rack both travel with Rack's patch.

### Scenarios

Inputs can be recorded and replayed, which turns a bug found by hand into a
committed regression test:

```sh
cargo run -p oc-sim -- run --record bug.scn   # play, then quit
cargo run -p oc-sim -- replay bug.scn         # headless, prints the final state
```

The format is plain text and meant to be edited and reviewed:

```text
ticks 40
0  cv 2 -2500
10 trigger 1 high
20 encoder 2 +15
```

`crates/oc-sim/tests/scenarios/` holds the committed scenarios, each with a
golden snapshot of the resulting screen; how they are checked and
regenerated: `TESTING.md`, Level 4.

### In the browser, with sound

The same simulator runs in a web page, and there it **plays the four outputs
through the computer's speakers** (journal/D-064). Each version tag publishes
it at **https://hpwxf.github.io/Alambic/sim/**, beside the module tool; to
build it yourself:

```sh
cargo xtask web                              # builds dist/web/ and dist/web/sim/
python3 -m http.server -d dist/web 8000      # then open http://localhost:8000/sim/
```

Any recent browser works, desktop or phone (it needs Web Audio worklets and
WebAssembly; tried on an iPhone in Safari and Chrome, silent mode included),
over `localhost` or https. *Power on* starts the module; browsers
start audio only after a click.

* **The panel**: the screen; an encoder's cap turns with the mouse wheel or
  by dragging up and down, and never presses: its press is the *push* button
  under it. *push*, `UP` and `DOWN` stay down as long as the mouse button
  does; each has a *long* half that gives one long press, timed by the
  simulator. *menu* is the `up`+`down` chord. The terminal simulator's keys work too (AZERTY or
  QWERTY, chosen under *Keyboard*), and a held key holds its button.
* **Outputs**: each goes to the left speaker, the right one, both, or neither
  (A left and B right at first), under one volume. A constant level, such as
  a pitch, is filtered out of what you hear (below 5 Hz) but not out of the
  output's scope. Each scope shows its own span, chosen beside the route,
  from 10 ms to 10 s: up to 100 ms it starts on a rising edge, so that a
  steady tone stands still; a longer one, for an LFO or an envelope, rolls
  with the newest on the right.
* **The guide**: beside the module (below it on a narrow window), the guide
  of the applet with the focus, the same text as its `README.md` in the
  repository; it follows the focus as it moves, and *open in a new tab*
  shows it alone. While the app menu is open, and before *Power on*, it
  lists every applet's guide.
* **Inputs**: a trigger input is pulsed or held by hand, or clocked (tempo
  and width); a CV input is set by a slider (−3.3 to +6.6 V, the module's
  range) or driven by an LFO (sine, triangle, saw, square, random; rate,
  amplitude, offset). The generators run in the module's time, a thousand
  steps a second.
* **Settings and patches**: what the module saves (`SAVE` on the settings
  screen, the patch page) is kept in the browser and comes back on the next
  visit. *Download* gives the files `--settings` and `--patches` read above;
  *Load* takes them back. `cargo xtask patches export` turns the patches
  file into patch files, one per slot, that `cargo probe load` puts on the
  module.
* **Record a session**: every gesture and input change, generators
  included, downloaded as a scenario that `cargo sim replay` plays.
* **Demos**: *Play the demo* starts the module on one of five patches, the
  first three on the [module's own clock](#the-modules-clock), nothing
  plugged in: *Ambient*, two pads and a breath of noise that swell and fade
  with no beat; *Electro*, an electro loop; *Groove*, a drum groove on three
  `MORTAR`s; *Tone* (`TONE` alone) and *Empty* (every slot empty). The
  address `sim/?demo=<id>` (`ambient`, `electro`, `groove`, `tone`, `empty`)
  makes *Power on* start it. A demo's patches stay for
  the session; *Download patches* keeps them. A new demo is a patch file,
  the module's saved with `cargo probe save web/sim/demos/<id>.toml` or one
  written by hand, and an entry in `web/sim/demos/index.json`.

  *Ambient* and *Electro* show what the [shared cells](#the-shared-cells) are
  for. In *Ambient*, each `SUPERSAW` pad's `LEVEL` follows an envelope of
  seconds, started by a slow square `LFO` of its own, and its `NOTE` is an
  `S&H` of `NOTES` taken as that envelope starts again: a pad takes its next
  note while it is silent, and the two swell together only once every 50 s.
  In *Electro*,
  an envelope on `CATALYST`'s first rhythm, through `MULT x-0.90` and
  `ADD +5.00V`, ducks `ACIDITY`'s `LEVEL`; another one, read by five of
  `MORTAR`'s settings, makes it a kick while it is high and a hat while it
  is low, and as `CATALYST` plays it stays high on every strike. In *Groove*,
  `WEAVE`'s four voices play the hats, the kick and the snare, each its own
  rhythm drawn from one beat; the accents of the kick, the snare and the
  hats are heard each their own way: harder and, through an assignment that
  reads them, driven on the kick and bent from higher on the snare; harder on
  the hats. The second voice opens the hats, an envelope on their `DECAY`. The links are listed at the top of each file,
  [`ambient.toml`](web/sim/demos/ambient.toml),
  [`electro.toml`](web/sim/demos/electro.toml) and
  [`groove.toml`](web/sim/demos/groove.toml), which `cargo probe load` puts on
  a module.

The engine runs in the page's audio thread, ticked by the audio clock: the
sound never drifts from the screen, and a busy page does not starve it.

## Performance

`cargo bench` times the tick, the applets, the conversions and the graphics
on the host (`TESTING.md`, Level 3): a regression guard, not the module's
figures, since the target is a 600 MHz Cortex-M7 with the code in ITCM.
Screen rendering costs about three orders of magnitude more than the state
update, and an OLED panel cannot show more than about 60 frames per second
anyway, so the redraw rate is decoupled from the control loop through
`Engine::set_render_interval`.

On the module itself, the engine times every stage of the loop on the core's
cycle counter (journal/D-029), the audio interrupt's included, and the probe
gives it as a table:

```sh
cargo probe stats              # mean and longest time of each stage, loop jitter
cargo probe stats --fresh 10   # the same over the next ten seconds only
cargo probe stream --every 10  # inputs, codes, outputs and triggers every 10 ticks
cargo probe out A -2000        # hold output A at -2 V until Enter, printing the inputs
cargo probe screen --png s.png # capture the screen as the module shows it
cargo probe reboot             # restart into the bootloader (any firmware version: at 134 baud if need be)

cargo probe apps               # the applets, the running one marked
cargo probe app ratchet        # its parameters and values, observables, actions
cargo probe set ratchet prob 50  # as the panel would, within its bounds
cargo probe get supersaw freq  # a parameter or what it plays now
cargo probe act ratchet burst  # an action, here a burst as the left click starts one
cargo probe select tone        # put it in the slot shown; `select tone @2` in slot 2 (slots count from 1)
cargo probe assign supersaw detune input=cv2 mode=add  # a parameter's CV input, field by field
cargo probe assign supersaw detune mult=0.5 max=3  # its operations, in the order typed, instead of those it had; `ops=none`
cargo probe assign @2 note input=1:note  # an app's port, as the submenu names it: slot 1, NOTE
cargo probe add ratchet        # put RATCHET in the first empty slot, on the free outputs
cargo probe instances          # the four slots, @1 to @4, where their ports go
cargo probe route @1 sub=off   # its routing page from afar: sub=off, brst=d, clock=tr2, clock=1:thru, reset=off
cargo probe route @1 clock=clkx4  # the module's clock at a ratio (clk, clkx4, clk/2), its reset: rst, or a cell: g1
cargo probe clock              # the module's clock; `clock bpm=96`, `clock source=tr1 ppb=4`, `clock run=off`
cargo probe global             # its cells, G1 to G8, and what each gives
cargo probe global g1 kind=num value=16  # one set field by field, named as on its page
cargo probe global g2 kind=env in=clkx4 hold=80ms decay=0  # also kind=lfo rate=0.5hz (or rate=x4, the clock's), kind=sh source=cv1 in=tr2
cargo probe assign @1 length input=g1  # a setting on a cell
cargo probe set @2 prob 50     # @N names the instance in slot N; a name, the first of that app
cargo probe focus @2           # show it on the screen; `remove @2` empties the slot
cargo probe save live.toml     # the whole patch to a file: applets, routes, settings, CV inputs, MELODY's steps, clock and cells
cargo probe load live.toml     # back onto the module, in place of everything; never the calibration
cargo probe slots              # the module's own patch slots, 1 to 8, as its patch page lists them
cargo probe slot save 3 --name live  # the patch playing into slot 3, in the module's flash; also load, rename, delete
cargo probe slot check         # save, load, compare, rename and delete slot 8, ten rounds: flash writes checked
cargo probe settings-save      # store the settings, as SAVE on the settings screen
cargo probe screensaver        # start the screensaver, as its line of the global page; any button or encoder stops it
```

`cargo probe` is an alias of `cargo run -q -p oc-probe --`. The tool finds the
module's probe port by itself (`--port` to name it); it is the second of the
module's two USB serial ports, the first being the text log. Closing the tool
ends the session, which releases every held output. As for flashing, check
the module's build before plugging USB into it while the case powers it
([Hardware safety](#hardware-safety)).

### In the browser

The same probe, and a flasher, run in a web page (journal/D-031), for anyone
without the Rust toolchain. Each version tag publishes it at
**https://hpwxf.github.io/Alambic/**, and attaches the firmware to the
[GitHub release](https://github.com/hpwxf/Alambic/releases): the ELF and HEX
for the stock SH1106 panel, the HEX for SSD1306 and SSD1309 panels, and their
SHA-256 (journal/D-034). To build the page yourself:

```sh
cargo xtask web                              # builds dist/web/
python3 -m http.server -d dist/web 8000      # then open http://localhost:8000
```

It needs Chrome or Edge on a desktop (Web Serial and WebHID; neither Firefox
nor Safari has them) and a secure context: `localhost` or https. The probe
side does what `cargo probe` does: screen capture (live too), profile, sample
stream, held outputs, and an *Apps* panel that reads and sets each applet's
settings and their CV inputs as `cargo probe set` and `assign` do. Under it,
*Clock and cells* shows and sets the module's clock and `G1` to `G8`, as
`cargo probe clock` and `global` do. The flash side takes the firmware **ELF**, with the
same checks as `cargo xtask flash`, or an Intel **HEX** (the CI artefact,
say) with reduced checks ([ELF or HEX](#elf-or-hex)); it shows the file's
SHA-256 and writes it through the bootloader (HalfKay) after an explicit
confirmation; with the probe
connected it restarts the module into the bootloader itself. `cargo xtask
web` needs the `wasm-bindgen` command line at the version `Cargo.lock` pins
(it says which, and how to install it). Both sides have been tried on a
module from Chrome on macOS; `cargo xtask flash` stays the reference for
development. Each build stamps the page's scripts with a fingerprint of
what it built (`app.js?v=…`), so a plain reload picks up a rebuilt page:
Chrome would otherwise keep the previous `app.js` under a new page, whose
new buttons then do nothing.

## Requirements

The toolchain is pinned by `rust-toolchain.toml`; `rustup` installs everything
on first build, including the `thumbv7em-none-eabihf` target and `llvm-tools`.
Checking the dependencies against the RustSec advisories, which CI does on
its own, needs `cargo install --locked cargo-deny@0.20.2` (`TESTING.md`,
level 0b).

## Everyday commands

```sh
cargo test              # host crates only (see below)
cargo clippy --all-targets --all-features -- -D warnings
cargo run -p oc-sim     # simulator
cargo xtask ci          # the definition of done, as CI runs it, in order
cargo xtask deps        # dependencies: licences, sources, exceptions

cargo xtask build       # cross-compile the firmware (release)
cargo xtask size        # selective section table + layout checklist
cargo xtask hex         # dist/oc-firmware.hex, through the pre-flash gate

# OLED controller override (stock O&C is SH1106):
cargo xtask build --features ssd1306
cargo xtask hex -F ssd1309
```

### Why the firmware is not in `default-members`

`oc-firmware` only compiles for `thumbv7em-none-eabihf`. It is a workspace
member but is excluded from `default-members`, so a bare `cargo build`,
`cargo test` or `cargo clippy` operates on host crates only and never tries to
build ARM code for the host. Build it explicitly:

```sh
cargo xtask build
# or
cargo build -p oc-firmware --target thumbv7em-none-eabihf --release
```

## Flashing the module

The module stays powered by the case while USB is plugged in: check its
build first ([Hardware safety](#hardware-safety)).

```sh
cargo xtask flash --dry-run    # validate everything, upload nothing
cargo xtask flash              # validate, show the digest, ask, restart the module into its bootloader, upload
cargo xtask flash --yes        # no confirmation prompt (for CI)
```

To restart the module into its bootloader, the command opens only the
serial ports that carry the module's USB identifiers, and only while they
belong to one device: at that line rate any Teensyduino board would restart
too, and the loader would write into it, and the module's identifiers are
shared with other Rust Teensy 4 firmwares. When no port of the module is
found, it may be unplugged or already in its bootloader: press PROGRAM.
Name the module's port with `--port` only when it is there but not
recognised (a host that lists ports without USB identifiers, such as
FreeBSD) or when several devices show its identifiers.

The upload itself is delegated to `teensy_loader_cli` (`brew install
teensy_loader_cli` on macOS), which speaks the proven HalfKay HID protocol.
What `xtask` adds is the validation that tool lacks; if any check fails it
reports **all** the problems, exits non-zero, and never invokes the uploader:

| Check                                      | On failure |
|--------------------------------------------|------------|
| ELF, 32-bit, little-endian, `ET_EXEC`      | abort      |
| machine is `EM_ARM`                        | abort      |
| loadable size within 1984 KiB              | abort      |
| FlexSPI Configuration Block at `0x6000_0000` | abort    |
| reset vector and stack pointer in valid memory | abort  |
| built for `thumbv7em-none-eabihf`          | abort      |
| Teensy detected                            | warning    |
| SHA-256 shown, confirmation requested      | `--yes` skips |

It then prints the loadable size, the entry point, the initial stack pointer
and the SHA-256; how to read them: `TESTING.md`, Level 8.

### ELF or HEX

The build produces an **ELF**,
`target/thumbv7em-none-eabihf/release/oc-firmware`; `cargo xtask hex` turns
it into an **Intel HEX** file, `dist/oc-firmware.hex`, with the toolchain's
own `llvm-objcopy`. The HEX is the format PJRC's tools read: the Teensy
Loader application and `teensy_loader_cli`. Use it to install without this
repository's tooling, or to hand a firmware to someone who uses PJRC's
loader; CI uploads it as a build artefact. `cargo xtask flash` writes the
same HEX itself before invoking the loader, so running `cargo xtask hex`
first is never needed. Both commands run the whole gate on the HEX they
write: the ELF's checks, then the HEX's own (below), then that the two
describe the same flash contents byte for byte; a HEX that fails is
removed from `dist/`.

The checks above need the ELF: a HEX holds only addresses and bytes, so
neither the architecture, nor the target, nor the vector table can be
verified from it. The browser flasher ([In the browser](#in-the-browser))
therefore prefers the ELF, and gives a HEX reduced checks: valid records
and checksums, an end record (a truncated download is refused), every byte
inside the application flash and none written twice, and the boot header
the boot ROM reads (FlexSPI Configuration Block, Image Vector Table, boot
data), which every Teensy 4.0 firmware carries (journal/D-031). The flash
contents the page derives from the ELF and from its HEX are the same, byte
for byte: `cargo xtask hex` and `cargo xtask flash --dry-run` check it on
every build, CI's included (`TESTING.md`, Level 8).

## Memory layout and boot

The memory map and the i.MX RT boot sections (FlexSPI Configuration Block,
Image Vector Table) are generated by `imxrt-rt`'s `RuntimeBuilder`, driven
from `oc-firmware`'s `build.rs` (`teensy4-bsp` is used without its `rt`
feature), not hand-written. See
[`crates/oc-firmware/MEMORY.md`](crates/oc-firmware/MEMORY.md), which also
documents why `flip-link` is not used and how stack-overflow protection is
achieved instead.

## VCV Rack 2 module

`crates/oc-vcv-ffi` builds `oc-core` into a `staticlib` behind a small,
defensive C ABI (every function tolerates a null pointer or an out-of-range
index, and no Rust panic is allowed to unwind across the boundary). The C++
side, `vcv/OrnamentCrimeAlambic`, is a thin shim required by the Rack SDK: module
declaration, port/param mapping, and a widget that reads the framebuffer —
**no behaviour lives there**. The whole point is that the module inside VCV
Rack runs the exact same `oc-core` engine as the firmware and the simulator,
right down to the boot sequence: a freshly constructed engine (`Alambic()`)
and Rack's own "Initialize" action (`Alambic::onReset`, wired to
`oc_engine_reset`) both show the same splash screen — the module's name and
version centred on the screen, the build identifier under it, with a one-pixel border tracing itself around
the edge — before the first slot, empty, takes over.

Building it needs a [Rack SDK](https://vcvrack.com/downloads) (not the full
Rack source) matching your platform, extracted anywhere:

```sh
cargo xtask vcv build --rack-dir /path/to/Rack-SDK     # or set $RACK_DIR
cargo xtask vcv install --rack-dir /path/to/Rack-SDK   # build + drop into your Rack user folder
cargo xtask vcv clean                                  # wipe plugin + oc-vcv-ffi artefacts
```

`build` and `install` rebuild `oc-vcv-ffi`, regenerate its C header with
`cbindgen`, and copy it next to the plugin sources before invoking the Rack
SDK's own `Makefile` — a plain `make` in `vcv/OrnamentCrimeAlambic` never sees a
stale header or a staticlib built for the wrong profile. `vcv install`
finishes by running the SDK's own `install` target, which already knows the
correct plugin folder for the current OS. If a C++ rebuild looks polluted by
older objects or a previously linked `plugin.*`, run `vcv clean` first: it
removes the plugin's `build`/`dep`/`dist` trees, the linked binary, the
copied header, and Cargo's host artefacts for `oc-vcv-ffi`, without needing
a Rack SDK path.

**Opening the app menu in Rack.** The module's buttons are Rack's momentary
push buttons, and a mouse has one pointer, so the hardware's up + down chord
cannot be played on the panel. Right-click the module and choose
**Open app menu** instead; it holds both buttons down for ten engine
ticks, which is the same gesture the engine sees from two thumbs. Everything
after that — moving the highlight, launching — works from the panel as usual.
**Open the page SETUP names** does the same for both encoder switches.

**Patches to and from a file.** *Save patches…*, in the same menu, writes
the module's eight patches to the file the browser simulator's *Download
patches* gives and the terminal simulator's `--patches` keeps. *Load
patches…* takes such a file in place of every patch, and loads the one last
loaded or saved, as the module does at power-up; Rack's undo puts the
patches back as they were. A demo of the browser simulator comes to Rack
this way: *Play the demo*, *Download patches*, then *Load patches…* in Rack.
The file holds the patches alone: what the page plugs into the inputs and
where it sends the outputs are Rack's cables to patch.
`cargo xtask patches export` turns the file into patch files for `cargo
probe load` (journal/D-015, R-new-patch-files).

The plugin builds and links against a real Rack SDK (2.6.x) and loads in
Rack, but it has not been checked systematically there, nor its audio
listened to: treat the panel layout and the encoder-emulation-via-knob
interaction as a first pass (`TESTING.md`, *What is not tested yet*).

## Testing

Every verification level — static checks, host unit and property tests,
criterion benchmarks, simulator scenarios, the pre-flash image gate, and the
step-by-step **manual hardware validation checklist** — is documented with
its exact command and what it does (and does not) prove in
[`TESTING.md`](TESTING.md). Start there before touching a real module.

## Before the first flash

The firmware has run on a real module (TLM build), and Level 9 of
`TESTING.md` has been run on it: screen, panel, USB ports, CV inputs and
outputs, trigger inputs, calibration, settings and the audio path. On
another module, check with the diagnostic applet before trusting it:

* **the calibration.** A module starts from the reference firmware's
  factory calibration (`Calibration::FACTORY` in
  `crates/oc-core/src/calibration.rs`: both stages invert, 0 V input at ADC
  code 2730, 10 V over each converter's range); the exact gain and offset are
  per-unit properties, measured by the calibration wizard (*System settings*
  above) and saved in the module's flash.
* **the CV inputs and the trigger inputs** on another build (pin mapping,
  polarity, levels).
* **the OLED controller** on other builds. SH1106 is the default and is what
  the TLM build carries; build or flash with `cargo xtask … --features ssd1306`
  or `--features ssd1309` if the screen stays blank or only a band of rows
  lights up.

The pinout itself is in one reviewed table in `crates/oc-board/src/lib.rs`,
which is the only file allowed to name a pin. Note that the firmware drives
**no** UART: every LPUART available on pins 0-23 collides with the panel. Boot
diagnostics go out over **USB CDC** instead (a virtual serial port on the
Teensy's native USB), which shows two serial ports: the text log first, the
binary probe protocol second (journal/D-029). After flashing with the cable
still plugged in:

```sh
# macOS — the ports usually appear as cu.usbmodem*1 (log) and *3 (probe)
ls /dev/cu.usbmodem* 2>/dev/null
cat /dev/cu.usbmodem*1          # or: cat … | tee boot.log; Ctrl-C to stop
```

The log carries the boot and the events only (settings loaded or saved,
errors, restarts); live values and the loop profile come from `cargo probe`
(`stats`, `stream`, `inputs`). It is held until a program opens the port, so
there is no hurry: the boot lines come first, however late it starts. `cat`
keeps every line in the terminal's scrollback, where `screen` scrolls them
out of its own window (`screen -L` would keep them in `screenlog.0`).

Setting either port to 134 baud restarts the module into its bootloader
(Teensyduino's convention): `stty -f /dev/cu.usbmodem…1 134` with macOS's own `stty` (`/bin/stty`), or `stty -F …` with GNU coreutils.

The lines to expect, and what the onboard LED's flash groups mean before
SPI claims its pad (a Morse SOS is a panic): `TESTING.md` 9.1.

Before connecting the real module, follow the **Level 9 — Manual hardware
validation** checklist in [`TESTING.md`](TESTING.md#level-9--manual-hardware-validation):
power-up and screen legibility, per-channel CV input checks, trigger checks,
the calibration-slope measurement procedure, and encoder/button checks, in
that order.

## Hardware safety

The Teensy 4.0 carries the **HalfKay** bootloader in ROM on a separate chip.
Application firmware cannot erase it, so a bad image can neither destroy the
module nor prevent a later upload: pressing PROGRAM always restores bootloader
mode. The residual risks are electrical (driving a pin that is wired as an
input, out-of-range voltages) and are addressed by a single reviewed pinout
table in `crates/oc-board/src/lib.rs`, not by the upload tool.

**USB with the case powered.** Flashing, the probe and the browser tools use
the USB port while the module sits powered in the case. On a Teensy, the
USB's 5 V (`VUSB`) and the board's 5 V input (`VIN`) are joined by a pad on
its underside. A module that feeds `VIN` from the case's supply must keep
them apart, the pad cut or a diode between them; otherwise the computer's
5 V and the module's meet, and one feeds the other, which can damage the
computer's USB port or the module's regulator. **Check the build before
plugging USB into a module powered by the case**: look at the pad, or, with
everything unplugged, check with a multimeter that `VUSB` and `VIN` are not
joined. On the module this firmware is developed on (TLM Audio build), USB
and the case's power together work; that is one build, not a promise for
another.

## Licence

Dual-licensed under MIT or Apache-2.0, at your option.
