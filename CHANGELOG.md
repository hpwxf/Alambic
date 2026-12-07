# Changelog

Firmware and workspace versions follow `0.<minor>.<patch>`; the VCV Rack
plugin, which Rack 2 requires to have major version 2, ships as
`2.<minor>.<patch>` of the same release (checked by `xtask/tests/versions.rs`).
Architectural decisions behind each change are in `journal/` (French).

## 0.8.0 — 2026-12-07 (Rack plugin 2.8.0)

### Added

- **`ACIDITY`** (journal/D-051): a TB-303-style voice in the `SOUND`
  column: a PolyBLEP saw or pulse through a diode ladder filter, its
  envelope, a VCA, accent, slide (by `SLIDE` or legato) and `DRIVE`; `OUT`
  and `ENV` ports, `GATE` and `STRIKE` inputs apart, `VCA DECAY` up to
  `HOLD`, the VCA held open when nothing can strike; its envelope traced on
  screen.
- **`NOTES` and `RHYTHM`** (journal/D-058): `MELODY`'s pitches and its
  rhythm as two applets linked by internal routing. `RHYTHM` puts out
  `TRIG`, `GATE`, `ACCENT` and `LOOP`, its durations contrasted in octaves
  down to `1/64T`, a duration of its own per step, its groups and `SKEW`
  drawn, the clock's tempo in its title; `NOTES` plays the pitches on its
  clock. `MELODY` stays, to compare.
- **Patches on the module** (journal/D-060): eight patches in flash, keyed
  by name, on the `PATCHES` page (`LOAD`, `SAVE`, `DEL`, `RENAME`, a
  `SURE?` before anything lost); the last one loaded or saved comes back
  at power-up; `PATCH RESET` empties every slot.
- **The global page** (journal/D-054), on a long press of `down`:
  `PATCH SAVE/LOAD`, `PATCH RESET`, `SETUP`, `CALIBRATE` and `EXIT`; the
  left switch acts where the left encoder picks a line.
- A **trigger delay** in `SETUP` (journal/D-053, D-055): a CV read on a
  trigger waits 0 to 31 ms, on every trigger input, jack or internal.
- **Right encoder acceleration** (journal/D-059) on long numeric settings,
  `ENC ACCEL` in `SETUP`.
- **A user guide per applet** (journal/D-063), `README.md` in each
  `apps/<name>/` directory, and the shared glossary `docs/GLOSSARY.md`;
  the journal is in English.
- **The simulator in a browser, with sound** (journal/D-064): `cargo xtask
  web` also builds `dist/web/sim/`, published at `/sim/` beside the module
  tool. The firmware runs in the page and its four outputs play through the
  speakers, each routed left, right, both or off; scopes, trigger inputs by
  hand or clock, CV inputs by slider or LFO, the terminal simulator's keys,
  settings and patches kept in the browser and exchanged as the `--settings`
  and `--patches` files, and sessions recorded as scenarios; demos built
  from patch files: *Acid jam*, captured on the module, *Tone* and *Empty*
  (*Play the demo*, `sim/?demo=<id>`).
  `oc-sim`'s terminal interface moves behind its default `tui` feature.
- **`ENTROPIC`** (journal/D-061): a noise in the manner of a noise plethora,
  in the `SOUND` column: one of seventeen algorithms (ten programs of
  oscillators, registers and draws, a grit, a coloured noise whose slope
  runs from brown to violet, a band of noise that plays notes, a metal, the
  logistic map, a velvet noise, bytebeats), its own settings under it,
  through a resonant low-, band- or high-pass filter and a bit crusher,
  shaped by an envelope `TRIG` starts, looped at a rate if wanted; and
  `RANDOM`, a random CV another applet can read without a cable. Under the
  settings, the noise drawn as it sounds: its spectrum and the
  distribution of its levels.
- **`RECORDER`** (journal/D-062): records up to two CVs or gates into a
  256 KiB arena in OCRAM, then plays them back. `REC` and `PLAY` gates,
  `RESET`, a `TRANSPORT` row on the panel; `APPEND` or `OVERWRITE`;
  `VOICES` and `RATE` trade voices for length (65 s with two voices at
  1 kHz, over 21 minutes with one at 100 Hz); `SPEED` free or following
  `CLOCK` against the tempo recorded, `SAMPLE CLOCK`, `LOOP` or `ONCE`. The
  screen shows the take's shape; the left switch edits the range that
  plays. The take is not saved with a patch.
- `cargo xtask size` ends with each applet's estimated share of `.text`,
  from the image's symbols, then the shared parts (journal/D-038, note of
  2026-11-27).
- **Patch file** (journal/D-050): `cargo probe save live.toml` writes the
  module's whole patch, by name, in TOML (applets, routes, settings, CV
  inputs, `MELODY`'s steps); `cargo probe load live.toml` puts it back in
  place of everything, the calibration untouched. Probe protocol 12 reads
  and writes an applet's own state.
- **Internal routing** (journal/D-048): an input submenu offers, past
  `CV4`, the output ports of the other apps that carry a level, routed to a
  jack or not, read without a cable or a converter one tick late: in
  `SUPERSAW`'s `NOTE`, `1:NOTE` (slot 1, the port's name) plays
  `MELODY`'s pitches. A jack still modulates (scale, shift, bounds,
  effect); a port is an assignment, strictly, its setting's own value no
  longer shown. Ports that carry sound
  and the app's own are not offered. Probe protocol 11: `cargo probe assign
  … input=1:note`, the browser page's input list. An input port on the
  routing page reads such a port too: `MELODY`'s `CLOCK <- 1:THRU` steps
  on `RATCHET`'s copy of `TR1`, a trigger being high from 1 V (`cargo
  probe route @2 clock=1:thru`); `OFF` reads nothing, so an input the patch
  does not need (a `RESET`) leaves every jack to the other apps.
- **`MELODY`** (journal/D-047), in a new `SEQUENCE` column of the app
  menu: a looping sequence of up to 32 random but controllable notes,
  clocked by `TR1` and armed by `TR2`, each step drawn anew with the chance
  `PROB` (an even place, `JUMP NO REP`, or a walk with `JUMP`), `REROLL` on
  demand. Each step keeps a place in a window that bends the whole loop at
  once without losing it (journal/D-047, revision of 2026-11-27): `SPREAD`
  its width (0–48 semitones), `CENTER` its place round the root, `BIAS` a
  curve with fixed ends. A carries the note quantised to the scale
  of `KEY` (root and scale), moved by `OCTAVE` and `TRANSPOSE` (one volt
  per octave from an input, none at start); B and C a chord of two tones
  stacked in the scale (`CHORD`, its inversion an arrow ↓ / – / ↑), D a
  gate, each port routed like any other. Its settings fit three pages of
  four rows, `KEY` and `CHORD` holding two fields each, which the left
  encoder walks one by one. The loop shows at the bottom of the screen; a
  click on the left encoder edits its steps there. A looping random
  rhythm, drawn apart from the melody (journal/D-047, revision of
  2026-11-27): `DENSITY` (the steps that play, assignable, at once),
  `LEGATO` (ties without a new gate), `R PROB` and `R REROLL`; a silent
  step holds the last note, and in the editor a short right click toggles
  a step's gate, a long press draws it a new note. `REROLL`, an action,
  reads `PRESS`, then `DONE` for half a second once fired. Its own guide:
  `crates/oc-core/src/apps/melody/README.md`.

### Changed

- Every slot starts empty (`-`, first in the app menu) until a patch is
  loaded or saved (journal/D-060, D-054): the module no longer starts on
  `DIAGNOSTIC`.
- The CV inputs are converted continuously in hardware (PIT, XBAR,
  `ADC_ETC`, journal/D-055); the loop reads them without waiting.
- CV assignments live in one pool the host keeps, 24 entries shared by
  every slot (journal/D-056); a full pool refuses another.
  Probe protocol 14 (13: the CV conversions' age in `cargo probe stats`).
- **Freeze** (journal/D-049): a long press of the right encoder lets the
  panel edit a copy of the shown app while it plays on, its title bar in
  inverse video; the release of the next long press publishes every value,
  CV input and `MELODY` step at once. A short right click now acts on its
  release. In the simulator, `Y` holds the right encoder.
- `RATCHET`'s title bar: the `1 A B` lights give way to a mark right of the
  tempo, a disc while the clock is high, a ring while it is low; its clock
  may come from any input now (journal/D-048).
- Slots count from 1 to 4 everywhere, as the module names another app's
  port (`1:NOTE`): the browser page's buttons, and the probe's `@N`
  (`@1` is the first slot; it was `@0`). The protocol still counts from 0.
- Each row of the routing page starts with a pictogram of what its port
  carries (journal/D-046): a sine for a sound, a staircase for a CV, a
  pulse for a trigger.
- On the routing page, the right encoder stops at the ends instead of
  wrapping round, and an output's `OFF` comes first, before `A`
  (journal/D-046, revision of 2026-11-27): a quick turn down lands on
  `OFF`, one up on the last free jack.
- The firmware builds its engine without an applet and lets the settings'
  `START APP` choose it once the engine is in its static
  (`Engine::without_apps`; `Engine::new` applies the default settings): the
  start-up no longer builds `DIAGNOSTIC` under the engine's temporary
  value, and the estimated stack drops from 12,408 to 10,056 bytes
  (journal/D-038, revision of 2026-11-27).
- `cargo xtask size`'s `stack-depth` follows the applets reached through
  `&dyn App` (journal/D-038, revision of 2026-11-27): a call through a
  pointer from the workspace's crates counts as a call to the deepest
  applet method, which the report prints. Calls through a pointer from
  other crates are still not followed.
- In `RATCHET`, `SUPERSAW`, `TONE` and `MELODY`, a setting that can take a
  CV input but has none shows a small ring at the right of its row, where
  an assigned input shows its name (`+CV1`): the settings an input can move
  stand out at a glance (`modulation::draw_input`, shared by the four).
- The routing page opens and closes on a long press of `up` only
  (journal/D-046, revision of 2026-11-26); a long press of `down` does
  nothing, kept for the app's options page to come. Short presses of either still move to the
  slot on the left or right.
- The clock's tempo, which `RATCHET` measured, is `oc_core::tempo`, shared
  with `MELODY`; the playhead is `gfx::patterns::playhead`.

### Fixed

- The simulator's time: a tick lasted 1.24 virtual milliseconds for its
  applets (the cost charged to each of its two clock reads pushed the next
  tick later) while the inputs came once a millisecond, so a clock at
  120 BPM read as 97 in `RHYTHM` and `RATCHET`, and every duration an
  applet measured was off by as much. Each tick now starts exactly a
  millisecond after the previous one (journal/D-013), in the terminal and
  the browser alike; VCV Rack and the module were not affected.
- The simulator's TUI and `cargo sim -- replay` no longer panic once an
  applet has replaced `DIAGNOSTIC` in its slot: they read its counters,
  mode and offset only while it runs, and show dashes otherwise.
- The probe never drops a reply and paces its port to the loop
  (journal/D-029): a busy module no longer desynchronises the browser
  tool or `cargo probe`, and a failed request brings the session back in
  step.

## 0.7.0 — 2026-11-25 (Rack plugin 2.7.0)

### Added

- **The applets through the probe** (journal/D-043): `cargo probe apps`
  lists them, `cargo probe app <app>` prints an applet's parameters with
  their values and ranges, what it plays and what it can do, and `get`,
  `set`, `act` and `select` read, set (within the bounds the panel uses),
  trigger and pick one by name, as in `cargo probe set ratchet prob 50`.
  Probe protocol 7: a module and a host tool must be updated together.
- **CV inputs through the probe** (journal/D-045): `cargo probe app`
  shows each assignable parameter's input as its submenu writes it, and
  `cargo probe assign supersaw detune input=cv2 effect=add scale=0.5` sets
  it field by field, within the submenu's bounds; `--center 5` fits the
  scale and shift to what the input carries, as `CENTER` does. In the
  browser tool, each such setting has a button showing its input as the
  module's screen marks it (`+CV2`), which opens the same panel for every
  setting of every app: the submenu's fields, each set at once, and a
  `CENTER` button that reads the input from the stream for a few seconds
  and fits it with the same function as `--center` and the module's
  submenu. Probe protocol 8.
- The simulator's status line now lists the running applet's parameters
  and what it plays, from the same model.
- **An Apps panel in the browser tool**: the applets, the settings of the
  one chosen with their values, ranges and CV marks, set by typing or
  choosing as the panel would, its actions as buttons, what it plays on
  demand, and switching the module to it; values read and typed as in
  `cargo probe`. A setting reads as the module's screen labels it
  (`RATCHET`'s `FIRST` becomes `SPAN` in `MODE SPAN`), the face of a
  setting the screen does not show is greyed (`DIVISION` with `SYNC OFF`)
  but can still be set, and what a set moves besides itself is read back
  and marked. A bipolar value reads with its sign, as on the screen
  (`SHAPE +1.5`).
- **`SHAPE`** in `SUPERSAW`: each voice blends from a sawtooth into a
  square, band-limited all the way, at about the same loudness
  (journal/D-037, revision of 2026-11-19); on the first page, takes an
  input like `DETUNE` and `MIX`, and a picture of the waveform played
  beside its label. The sub-octave stays a sawtooth.
- **`WIDTH`** in `SUPERSAW`: the pulse's width at a full `SHAPE`, 5 to
  50 % (a square), its narrow part upwards where the outputs have the most
  room, at about the same loudness; on the first page after `SHAPE`, takes
  an input. `LEVEL` moves to the second page with `STEREO`.
  `SUPERSAW_WIDTH` sets the width the `aliasing` example measures, which
  now reads the room left before clipping at 250 mV. Squares
  clip from about 1.5 V of `LEVEL`, against 2 V for sawtooths.
  `SUPERSAW_SHAPE` sets the shape the `aliasing` example measures.
- A `publish` stage in the profile: the loop handing the outputs'
  parameters to the audio interrupt, which `cargo probe stats` did not
  show. Probe protocol 7.


### Changed

- **Flashing restarts the module itself**: `cargo xtask flash` sets the
  module's port to 134 baud, Teensyduino's restart into the bootloader,
  which every firmware of this project honours whatever its probe
  protocol; `cargo probe reboot` does the same when the module speaks
  another protocol, and so does the browser tool's *Install* for a module
  whose port was picked even though it answered in another protocol. No
  PROGRAM press, no `reboot` first. The probe messages
  every version needs to tell versions apart keep their encoding from
  protocol 10 on.
- **Ports named by what they carry** on the routing page, the probe and the
  browser tool: `RATCHET` `THRU` and `BURST`, `SUPERSAW` `L/MONO`, `R/MONO`
  and `SUB`, `TONE` `SIN`, `TRI`, `SAW` and `SQR`, instead of the jack each
  goes to by default (`cargo probe route @1 burst=c`). The routing page lines
  its arrows and jacks up in two columns right of the longest name.
- **Four slots, always** (journal/D-046, revision of 2026-11-25): the
  module always runs four applets, an empty slot running `NOTHING`, which
  holds no output and says how to fill it. `up` and `down` visit every
  slot; the menu puts the app picked in the slot shown, `NOTHING`, last,
  empties it; `ADD APP` and `REMOVE APP` are gone. The marks left of the
  title are always drawn, a dot for each slot that runs an app. Probe
  protocol 10: `SelectApp` names a slot (`cargo probe select tone @2`),
  `AddInstance` and `RemoveInstance` are gone; `cargo probe add` fills the
  first empty slot and `remove @N` empties one. In the browser tool, *Add
  beside* is gone: *Run in slot @N* puts the chosen app in the slot shown,
  which its button marks filled in the accent colour; an empty slot is
  dashed.
- **Up to four applets at once** (journal/D-046): the app menu's `ADD APP`
  starts another beside the one shown, on the outputs nobody uses (an applet
  declares the outputs it writes: `RATCHET` A and B, `SUPERSAW` A, B and
  its sub-octave), and `REMOVE APP` stops the one shown. All run all the
  time; `up` and `down` show the next or the previous, round the ends and
  from the routing page too, marked by a column of dots left of the title,
  in line with a list's scroll bar. Every applet's title moved four pixels
  right to make room. The menu scrolls.
- **Instances through the probe** (journal/D-046), probe protocol 9: a
  module and a host tool must be updated together. `cargo probe add`,
  `instances`, `route @N port=jack…`, `focus @N` and `remove @N` do what
  the menu and the routing page do; every command that names an applet
  takes `@N` for the instance at position N, a name still naming the first
  instance of that applet (or a fresh one, to describe one that does not
  run). `cargo probe app` lists the applet's ports. In the browser tool,
  the Apps panel has a button per instance running (show it, ✕ to stop
  it), *Add beside*, and the shown instance's routing as lists.
- **A routing page per applet** (journal/D-046), opened and closed by a
  long press of `up` or `down`: each output port to a jack or `OFF`, never
  one another applet holds (`SUPERSAW`'s `SUB` turned off stops being
  computed and frees C), and the inputs an applet reads by itself to any
  jack of their kind (`RATCHET`'s `CLOCK`, `SCOPE`'s `IN`).
- **`up` and `down` belong to the panel** (journal/D-046): a short press
  moves to the applet on the left or right, a long press (one second) is
  kept for the routing page to come. The applets moved what they did with
  them: `RATCHET` fires a burst by hand on the left encoder's click,
  `DIAGNOSTIC` cycles its output mode on a tap of the left encoder and
  resets its counters when it is held one second, `GFX DEMO` moves to the
  next knob on the left click, and a CV input submenu closes on the right
  click only. The click that launches an applet from the menu no longer
  reaches it.
- **Picking another applet starts it afresh** (journal/D-046): an applet is
  no longer kept, with its settings, while another runs. This makes room
  for several applets at once, each on its own outputs; until the menu can
  add them, one runs as before. The probe sets, acts on and assigns only an
  applet that runs (`cargo probe select` it first); it still describes
  any.

- **`SUPERSAW` computes in `f32`** (journal/D-039): its bank, the same
  voices, curves and parts in single-precision floating point with integer
  phases, replaces the integer one after a trial of both on the module. A
  sample costs the audio interrupt 0.78 to 1.07 µs instead of 1.25 to
  1.37, the preparation under a moving CV about 4.7 µs instead of 7 to 9,
  at the same distance from an ideal supersaw; the samples differ from the
  integer bank's by under a millivolt RMS.
- Preparing new parameters is cheaper: the engine numbers them
  (`Engine::params_revision`), so the firmware compares a revision rather
  than the whole parameters every tick, and the supersaw's preparation
  divides 64 bits by 32 with the core's divider (`oc_core::fixed::div_wide`).
- The engine renders no voice of its own (journal/D-040): each backend
  plays its outputs at its own rate, through an `oc_core::audio::Player`
  (once a tick in the simulator, which writes it with
  `Engine::write_outputs`; once a sample in Rack) or the module's audio
  interrupt, and reports what played (`Engine::set_played`); an
  `oc_core::audio::Follower` decides, for all of them and the firmware's
  `audio::Publisher`, when new parameters need preparing. Parameters that change no longer get prepared
  twice a tick, on the module and in Rack; what the engine shows of the
  outputs (`DIAGNOSTIC`, the probe's stream) is what they played, one tick
  behind, and on the module the interrupt's real samples.
- The outputs are rendered by generators (journal/D-044): `oc_core::audio`
  holds the mechanism and names no applet; `SUPERSAW`'s bank moves into the
  applet (`oc_core::apps::supersaw::bank`), and the types backends use come
  from `oc_core::apps::sound`. Samples are bit for bit the same. An output
  a probe holds now leaves the sound playing beneath it.
- The README describes `RATCHET`'s settings one by one: `SHAPE` is an
  abstract curve from exponential through linear (0) to logarithmic, not
  octaves; `FIRST` and `SPAN` are a duration in milliseconds or, with
  `SYNC ON`, a fraction of `TR1`'s period.
- The audio interrupt no longer prepares its voice: the loop computes an
  `oc_core::audio::Setup` (every phase step and the supersaw's
  coefficients) when the parameters change, outside any critical section,
  and the interrupt only copies it (`Voice::apply`, journal/D-040). On the
  module a CV moving the supersaw's note took the interrupt up to 11 µs of
  its 21; `Voice::set_params` stays for the other backends, unchanged in
  behaviour.

- `SUPERSAW`'s settings are on two pages, with a scroll bar as in
  `RATCHET`: `NOTE`, `DETUNE`, `MIX`, `LEVEL`, then `STEREO`, which takes
  no input.
- Ratchet's scroll bar is now a control of its own,
  `oc_core::gfx::controls::scroll_bar`.
- Two profile stages inside the audio interrupt, `voice` (one sample) and
  `voice_params` (taking new parameters): `audio` spins until the DAC's
  burst echoes, so it hides the voice's computation. `cargo probe stats`
  prints two decimals. The probe protocol is now version 3: host tools and
  firmware must be updated together.
- Criterion benchmarks for the supersaw's squares and its preparation
  (`supersaw_square_sample_to_codes`, `supersaw_setup`), and
  `scripts/profile-supersaw.sh` to profile it on the module.

## 0.6.0 — 2026-11-18 (Rack plugin 2.6.0)

### Added

- **`SUPERSAW`**, the first oscillator (journal/D-037): seven detuned
  band-limited sawtooths (integer PolyBLEP, Szabo's detune and mix curves, a
  one-pole high-pass at the fundamental) on A and B, mono or left and right
  (`STEREO`), a sawtooth an octave below on C; `NOTE`, `DETUNE`, `MIX`,
  `LEVEL`. Every setting but `STEREO` takes an input through the submenu of
  `oc_core::modulation` (journal/D-036): `NOTE` takes `CV1` at one volt per
  octave at start, the others none, so that an unplugged input's noise on
  the module moves nothing; `MUL` on `LEVEL` makes a VCA. The parts are
  falling sawtooths, so that the high-pass's spikes go towards the outputs'
  6 V of room above 0 V rather than their 3 V below: the level reached
  without clipping doubles, to about 2 V, and only rare peaks touch the
  bound at 3 V.
- An `oc-core` example, `aliasing`, measures the supersaw by FFT: the
  folding against naive ramps, the clipping by level, the difference from
  an ideal additive supersaw; with a directory, WAVs of each case and
  clipping pairs to compare by ear.
- `oc_core::audio::supersaw`, the bank the voice renders for the outputs
  that ask for one of its parts.

### Fixed

- `cargo probe stats` (and the browser probe): the stage column is as wide
  as the longest stage's name, so `audio_period` no longer pushes its row's
  numbers out of line.

### Changed

- `oc_core::modulation` (journal/D-036): the input submenu of `RATCHET`
  (`Assign`, `Effect`, `CENTER`, the range seen) and its editor
  (`AssignEditor`, drawn from a `Param` the applet gives) move out of the
  applet, for any applet to reuse; `ratchet::sweep` gives each setting's
  range, `modulation::usable_range` derives the effects' from it. Behaviour
  unchanged.
- `RATCHET`'s screen: a scroll bar left of the settings shows the page, in
  place of the arrows in the title bar; the timeline is shorter (15 pixels),
  and while a burst runs it shows that burst, a playhead above it, the
  triggers sent drawn bold and the repeats `PROB` dropped as a dot.
- `RATCHET`'s inputs (journal/D-035): a click on the right encoder opens the
  setting's input submenu instead of turning through `CVn=` / `CVn+`. It
  picks the input and sets a `SCALE` (−200 to +200 %, 5 % a detent), a `SHIFT` (±10 V,
  50 mV), `MIN` and `MAX` bounds (100 mV) applied to the signal, then its
  `EFFECT`: `SET` (follows it), `ADD` (adds it) or, new, `MUL` (multiplies
  the panel's value, 5 V leaving it unchanged). It is a frame over the main
  screen, the setting and the value a burst would take now in its top edge;
  two bars show the input's signal (once scaled, shifted and bounded, the
  reading as it comes, the range seen over the last 2 to 4 s, the bounds) and the setting it moves (the panel's value, the value now, the stretch between).
  The right encoder's click or `down` closes it. A `CENTER` button sets the
  scale and shift that carry the readings seen onto the range of signal that
  sweeps the setting end to end: centred on 0 V (around the panel's value)
  with `ADD`, from its least to its most value with `SET`, 0 to 10 V with
  `MUL`. A `ratchet` group in `benches/engine.rs` times the main screen
  and the submenu. The main screen names an
  input as an operation on the panel's value, `+CV2` or `*CV2`, and `=CV2`
  alone, in place of a value it no longer uses.

## 0.5.0 — 2026-11-18 (Rack plugin 2.5.0)

### Added

- **Browser probe and flasher** (journal/D-031, tried on a module):
  `cargo xtask web` builds a static page into `dist/web/` that talks to the
  module from Chrome or Edge — the probe over Web Serial (screen, profile,
  stream, held outputs) and the flash over WebHID, from the firmware ELF
  behind the same gate as `cargo xtask flash`, or from an Intel HEX file
  with reduced checks (records, flash range, the boot header).
- `oc-image` (the pre-flash gate, moved from `xtask`, and the flash contents
  of a validated ELF or HEX), `oc-halfkay` (the bootloader's reports), `oc-web`
  (their WebAssembly bindings).
- **`RATCHET`**, the first musical applet (journal/D-032): each rising edge
  on `TR1` is copied to output A and starts a burst of 5 ms triggers on B,
  the incoming one passed through or not (`PASSTHRU`). The burst has a count
  (1 to 32) or runs while the gate stays up; a signed `SHAPE` (−3.0 to +3.0
  octaves: 0 even, below accelerating, above slowing down); `PROB`, the chance
  each repeat fires. `MODE` compares two placements: `FIRST`, a first interval
  then intervals changing geometrically, and `SPAN`, the repeats spread over a
  span. `SYNC ON` makes the first interval or span a fraction of `TR1`'s
  period (×2 to /32, ×1.5, ×4/3, ×3/4 and ×2/3 included), whose rate shows in BPM; the timeline marks where the next trigger
  is due. Each burst setting can take an input, `CVn=` (follows it) or `CVn+`
  (adds it), chosen by a click on the right encoder; inputs are sampled at
  the edge, and a new edge restarts the burst.
- `oc_core::fixed`: base-2 logarithm and exponential in 16.16 fixed point.
- **`TONE`**, a test applet for the audio path (journal/D-033): one pitch on
  the four outputs, a sine, a triangle, a sawtooth and a square; the note on
  the left encoder (C1 to C8), the peak level on the right one (0 to 3 V),
  `CV1` at one volt per octave. VCV Rack plays it at its sample rate.
- `oc_core::audio`: the output parameters an applet publishes (a held level
  or a tone per output, `Engine::params`) and the `Voice` that renders them
  at a fixed rate with 32-bit phases; `oc_engine_audio` in the Rack ABI.

### Changed

- The boot log checks the audio path for 50 ms timed on the cycle counter
  (interrupts and DAC bursts with their rate, the interrupt's duration, the
  period's bounds, the DMA's error status) and, at tick 3 000, counts what
  it did since the boot, screen chunks and frames included.
- **The outputs and the screen run at audio rate** (journal/D-033, lots 7c
  and 7e): at 47 619 Hz the PIT triggers a DMA copy of the four DAC words,
  so the DAC is written at instants the hardware fixes; the DMA's interrupt
  computes the next sample of the engine's output parameters and sends a
  piece of the screen; the 1 kHz loop publishes the parameters and hands
  its frames over. `cargo probe stats` shows the interrupt
  (`audio`, `audio_period`, `frame`). The outputs rest at 0 V while the
  settings are saved.
- `oc_drivers::ssd130x::FrameStream` (a frame in chunks),
  `dac8565::ChangedCodes` and `fifo::words`, for a sender without a
  blocking bus; `Ssd130x::release`; `Profile::merge`.
- The DAC's chip select is LPSPI4's own (PCS0), the shared bus picks the chip
  select and the clock of each device before each transfer, and the DAC and
  the OLED run at 22 MHz (`oled-spi-8mhz` puts the OLED back at 8 MHz); a DAC
  channel is written only when its code changes (journal/D-010, D-033).
- The app menu lists its entries right under its title, to fit a fifth
  applet.
- `oc-probe`'s command line is behind a default `cli` feature;
  `render::screen_grey` gives the screen's pixels to any output.
- `rust-toolchain.toml` also provisions `wasm32-unknown-unknown`.

## 0.4.0 — 2026-11-17 (Rack plugin 2.4.0)

### Added

- **Graphics primitives** (`oc_core::gfx`, journal/D-030): byte-wise
  rectangles, straight lines and inverted areas (the same pixels as
  `embedded-graphics`), lines, circles and discs that can also invert,
  integer trigonometry; controls (knob, selector, inverted value box,
  caption, bars, title bar), plots (trace, min/max waveform, histogram,
  needle scale) and sequencer patterns (steps, dots, Euclidean ring,
  one-octave keyboard), after the screens of Squares-and-Circles.
- **`GFX DEMO`**, a third applet showing them on five pages: fonts, knobs,
  curves, sequencer and meters, animated from the ticks' time; its outputs
  carry the simulated signals.

- **Loop profile.** `oc_core::profile` times each stage of `Engine::tick`
  (acquire, update, outputs, render, present) and the period between ticks,
  with a jitter histogram, on the new `Clock::fine_count` (journal/D-029).
  The firmware backs it with the core's cycle counter and logs it on USB,
  two lines a second after the heartbeat (`TESTING.md` 9.1).

- **Live probe, module side.** The firmware's USB device now has two
  serial ports: the text log, as before, and a binary port speaking the
  probe protocol (`oc-protocol`: postcard over COBS; profile, sample
  stream, forced outputs, screen capture, restart into the bootloader).
  `imxrt-log` is replaced by a `log` backend of the firmware's own. The OLED
  frame is sent and timed page by page. Setting either port to 134 baud
  restarts into the bootloader (journal/D-029).
- `Engine::force_output`, `Engine::raw_codes`, `Ssd130x::flush_page`.
- `TickContext` carries the levels actually written (`cv_out`) and whether a
  probe holds an output; the diagnostic screen's `OUT` row shows them, as
  `OUT*` while an output is held.
- **`oc-probe`**, the host tool over the probe port (`cargo probe`):
  `stats` (the profile as a table), `stream` (inputs, codes, outputs,
  triggers), `out` (hold an output, watch the inputs), `screen` (text or
  PNG, as the module shows it), `reboot` (into the bootloader).
  For level 9: `inputs` (spread of every input), `triggers` (rising edges
  from a sample of every tick, with the pulse widths, flagged when samples
  were lost), `sweep`
  (an output stepped through levels into a patched input).
  Samples carry the module's clock (protocol version 2): durations and
  trigger intervals are real time, since a tick that redraws the screen
  lasts longer than the others.

- **`benches/graphics.rs`**: text and shape drawing against
  `embedded-graphics`, each comparison a group of two, and the demo pages;
  criterion now also writes an HTML report
  (`target/criterion/report/index.html`).

### Changed

- **The USB log carries the boot and events only.** The once-a-second
  heartbeat, the two profile lines and the per-input extents are gone: the
  probe gives them live (`cargo probe info`, `stats`, `inputs`). Read the
  log with `cat` rather than `screen`, which scrolls the first lines out of
  its own window.

- **Text is drawn about ten times faster.** `oc_core::text` lays each glyph
  of the 5x8 font as five column bytes straight into the framebuffer's
  page layout, instead of setting its pixels one at a time through
  `embedded-graphics`; the pixels are the same, checked glyph by glyph
  against `embedded-graphics` in the tests. The diagnostic screen's
  drawing falls from 15.7 to 2.8 us on the host (criterion,
  `cargo bench -p oc-core --bench graphics`) and from about 646 to 88 us on the
  module, so the redraw tick is no longer the loop's tightest (journal/D-009).
  The font is part of the `TextStyle`: `oc_core::text::fonts` carries six
  `embedded-graphics` ASCII fonts (4x6 to 10x20) as generated column tables
  (`UPDATE_FONTS=1 cargo test -p oc-core --test fonts`), each checked pixel
  for pixel against its source; an applet picks its own.
- **`embedded-graphics` is a test dependency only.** `oc-core` draws with its
  own `gfx` and `text` (`gfx::Point`, `text::Alignment`, `text::Baseline`,
  `Ink` as the text colour) and `FrameBuffer` no longer implements
  `DrawTarget`; the tests and benchmarks check against `embedded-graphics`
  through an adapter. The firmware image shrinks by about 1.3 KiB.

### Fixed

- The loop profile counted the last boot-splash tick as its first period
  (about 1.5 ms on the module), since only the statistics were cleared when
  the splash ended, not the start of that tick.

- **The first log lines never reached a terminal.** The log was sent as
  soon as the host enumerated the module, before any program opened the
  port. It now waits for a terminal (DTR), so the boot lines are the first
  ones `screen` shows, however late it starts (journal/D-029).

- **Every redraw stalled the loop for about 2 ms.** The tick that drew
  the screen also sent the whole frame, longer than a period, so the
  module ran at about 947 ticks a second. The engine now draws in one tick
  and sends one page per following tick (`Display::page_count`,
  `Display::present_page`; one page by default, so the simulator and Rack
  are unchanged).

- **Short trigger pulses were missed.** Triggers were sampled once per
  tick, so a pulse that started and ended between two samples was never
  seen (39 % of 0.94 ms pulses on the module). The GPIO edge detector now
  latches each trigger's edge, read once per tick with no interrupt taken;
  the VCV module applies the same rule between two ticks
  (`oc_drivers::triggers::EdgeCapture`, journal/D-019).

- **The firmware loop ran at about 775 Hz, not 1 kHz.** The deadline was
  taken after the input sampling, which stretched every period by its
  cost; the period now starts before it, and periods follow a fixed
  schedule so the spin's own lateness no longer adds up.
- The USB heartbeat line printed the settings detail after `last_us=` and
  the tick period at the end of the line.

## 0.3.0 — 2026-11-16 (Rack plugin 2.3.0)

### Changed

- **The core converts, the backends pass raw codes.** `AnalogIn::read_code`
  and `AnalogOut::write_code` replace the millivolt `read_cv` / `write_cv`;
  `Engine` owns a `Calibration` (`calibration()`, `set_calibration()`) and
  converts both ways. The DAC8565 driver sends codes and no longer holds a
  calibration (journal/D-027).
- **Factory calibration taken from the reference firmware.** CV inputs read
  0 V at ADC code 2730 (two thirds of the range, not mid-scale), 10 V over
  the 4096 codes, so about -3.33 V to +6.67 V instead of -5 V to +5 V. CV
  outputs use a table of one DAC code per octave (-3 V to +7 V, Phazerville's
  model), 10 V over the DAC range, 0 V at code 40984 instead of 43690. On the
  module, every output therefore moves by about 0.4 V for the same request
  compared with 0.2.0 until it is calibrated.
- **Settings and their persistence (core, simulator, Rack).**
  `oc_core::settings` holds the calibration, the startup applet and the screen
  and encoder preferences, encoded with `postcard` and kept in flash by
  `sequential-storage` (wear levelling, CRC, repair after a power cut).
  `Engine::apply_settings` installs them; a reset restarts in the startup
  applet. The simulator keeps them in a flash image (`run --settings FILE`);
  the VCV Rack module keeps them in the patch (`oc_engine_settings_save` /
  `oc_engine_settings_load` in the C ABI, base64 in `dataToJson`), the
  module in four 4 KiB sectors of its own flash at `0x601F_0000`, erased and
  programmed through the i.MX RT1062 boot ROM (`flash_store.rs`, the
  firmware's only `unsafe`). That area overlaps Teensyduino's EEPROM
  emulation: settings another firmware kept there are ignored, then replaced
  on the first save. `cargo xtask` now rejects an image reaching
  `0x601F_0000` (journal/D-028).
- **System settings screen.** `SETUP`, the last entry of the app menu, edits
  the startup app, the contrast, a 180° rotation, a picture shift and each
  encoder's direction, live; `SAVE` keeps and stores them, `EXIT` or the
  `up` + `down` chord puts back what was in force. Held through the splash
  screen, the left encoder switch opens it on the calibration line and
  `up` + `down` in safe mode (screen and encoders at their defaults until
  saved); the splash recalls both gestures. Rotation and shift are applied to
  the pixels in the core, contrast through the new `Display::set_contrast`
  (journal/D-026).
- **Input presence threshold lowered to 50 mV** (from 100 mV), measured on a
  calibrated module: unplugged inputs read within ±10 mV with 17 mV of noise
  (journal/D-024).
- **Settings flash stress test** (test firmware only):
  `cargo xtask flash --features settings-stress` saves the settings 300 times
  at power-up, reading each back, and reports the result and the number of
  sector erases on screen and on every USB heartbeat line; cutting the power
  during the run tests recovery from a cut mid-write (`TESTING.md` 9.5c).
  Normal saves now log the erase count too.
- **Save confirmation.** After a `SAVE` (settings screen or wizard) a box
  over the screen says how it went for 1.5 s: `SETTINGS SAVED`,
  `SAVE FAILED!`, `KEPT UNTIL RESTART` (simulator without `--settings`) or
  `SAVED WITH THE PATCH` (Rack). The backend reports the outcome
  (`Engine::report_save`). The firmware's USB heartbeat line now ends with
  the last settings event (`settings=loaded`, `saved`, …), since the boot
  lines are gone by the time a serial monitor connects.
- **Calibration wizard**, with the Phazerville firmware's steps: start
  fresh, DAC A to D at −3 V and +5 V with a multimeter (the table is redrawn
  through the two points), ADC zero with the inputs unplugged, ADC gain on
  `CV1` at +1 V and +3 V through a patched output, save. Reached from
  `CALIBRATE` in `SETUP`, or by holding the left encoder switch at power-up.
  Captures are averaged over a quarter of a second after the outputs settle,
  and refused when far from the factory values (journal/D-027).
- **Simulator and VCV Rack quantise CV inputs like the module's 12-bit ADC**
  (about 2.44 mV per step): an input of 1.000 V now reads 1.001 V there, as
  it would on the hardware.

## 0.2.0 — 2026-11-16 (Rack plugin 2.2.0)

### Changed

- **Trigger inputs are no longer debounced.** A trigger level is accepted on
  its first 1 kHz sample, so the common 1 ms Eurorack trigger is counted;
  previously anything shorter than 3 ms was dropped. Buttons and encoder
  switches keep their 3-sample debounce. A mechanical push-button patched
  into a trigger jack now counts its bounces (journal/D-019).
- **Input presence is derived from the signal, no longer reported by the
  backend.** The module's jacks cannot detect a cable, so the firmware used to
  claim every input was patched while Rack reported the truth. Now
  `oc_core::presence` decides on every backend from the levels alone: a CV
  input is present (`P`) when it has moved or sat more than 100 mV from 0 V
  within the last 300 ms; trigger inputs offer a first-edge latch or a 2 s
  clock hold. Applets use it for defaults on unused inputs. The simulator's
  `p` key and `[cable]` marker and the scenario `patch` event are gone
  (scenarios containing `patch` lines are rejected with a message: delete
  those lines), and the C ABI's `oc_engine_set_cv_in` lost its `patched`
  argument (journal/D-019, D-024, D-015).
- **Pin claiming moved into `board.rs`.** The firmware's pins are reserved by
  signal group in `crates/oc-firmware/src/board.rs`; a host test fails if any
  other firmware source names a Teensy pin (journal/D-007). Pin 12 (SPI MISO)
  is now in the pinout table.
- The VCV Rack plugin targets macOS 11.0 or later, which removes the libc++
  "selected platform is no longer supported" warning; `--rack-dir` accepts a
  relative path.

### Fixed

- The VCV Rack plugin is relinked whenever the Rust staticlib changes. The
  SDK's link rule only depended on the C++ objects, so a Rust-only change
  left a stale `plugin.dylib` (the splash still said v0.1.0 under a 2.2.0
  manifest).
- `cargo test --all-features` (the CI command) failed 5 of 9 simulator
  scenarios: golden screens are now always compared in braille, whatever the
  `octant` feature selects for the interactive simulator (journal/D-013).

### Changed (toolchain)

- Rust toolchain pinned to **1.100.0** (was the floating `stable` channel) and
  MSRV raised from 1.85 to 1.100 (journal/D-017).

### Added

- Every backend's splash screen shows the build identifier under the version:
  short commit hash, `-dirty` when tracked files differed, read through
  vergen-gix so no `git` binary is needed (journal/D-025);
  the firmware also logs it on USB.
- CI runs `cargo xtask flash --dry-run`, validating the real firmware image
  and logging its SHA-256 (journal/D-016).
- `TESTING.md` Level 9.3 checks trigger inputs for over-counting (exact
  bursts, slow LFO, idle noise).
- An ADR journal (`journal/`), a plan index (`PLAN.md`) and `docs/plan/`;
  `AGENTS.md` is the single guide for every coding agent.

### Documentation

- `README.md`, `AGENTS.md` and `TESTING.md` now state what has been verified
  on a real module (OLED, USB log, boot LED, encoders, buttons) and what has
  not (CV inputs, CV outputs and calibration, triggers).

## 0.1.0 — 2026-09-05

First foundation: cross-compiled Teensy 4.0 firmware, shared `oc-core`
behaviour with a diagnostic and a scope applet behind an `up`+`down` app
menu, native simulator with golden scenarios, VCV Rack 2 module over a
defensive C ABI, and a validated flashing tool.
