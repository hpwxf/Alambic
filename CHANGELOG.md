# Changelog

Firmware and workspace versions follow `0.<minor>.<patch>`; the VCV Rack
plugin, which Rack 2 requires to have major version 2, ships as
`2.<minor>.<patch>` of the same release (checked by
`xtask/tests/versions.rs`). Architectural decisions behind each change are
in `journal/`, in English; each change links the pull requests behind it,
where the detail is.

## 0.9.0 — 2026-12-22 (Rack plugin 2.9.0)

**Updating from 0.8.0:** the settings and the patches change format, and the
release's default image reads only its own. Flashed straight over 0.8.0, the
module starts on the default settings, its calibration not loaded, and shows
every patch `????`. Until they are migrated, save no settings (`SETUP`'s
`SAVE`, the calibration wizard) and do not save over or delete a `????`
slot: a firmware that reads them would load the new settings instead. To
keep them, build and flash the firmware with `cargo xtask flash --features
formats-0.8` (add `,ssd1306` or `,ssd1309` for those screens), from the
source of v0.9.0, migrate the settings on `VERSION` and each patch with
`MIGRATE`, then flash the release's default image (*Changed*, below;
journal/D-077). A slot that ran `RHYTHM`, now `WEAVE`, and the outputs
renamed since are passed over. The probe speaks protocol 24: use the `cargo probe` and the
module tool of this release.

### Added

- **`CONTOUR`**, first app of a new `MODULATION` column: an envelope in nine
  models (`ADSR` to `DOUBLE`), held by a gate or triggered for a free or
  clock-synced length, and a two-quadrant CV modulator, on four CV ports,
  `ENV`, `INV`, `MOD` and `EOC` (journal/D-066)
  ([#116](https://github.com/hpwxf/Alambic/pull/116)).
- **`CATALYST`**, in `TRIGGERS`: four lanes of triggers derived from one
  pattern of the `NUMERIC`, `MOTHER` or `EUCLID` bank, with accents, in the
  style of the Multi Repetitor; its catalogue of patterns beside its guide
  (journal/D-068) ([#130](https://github.com/hpwxf/Alambic/pull/130)).
- **`MORTAR`**, in `SOUND`: a percussion voice, one drum an instance, the
  kick in nine models (`808`, `909`, `FM`, `ACOUSTIC`, `HARD`, `BASS`,
  `LAYER`, `SIMMONS`, `RESONANT`), struck by `TRIG` and accented by `ACC`
  (journal/D-072) ([#137](https://github.com/hpwxf/Alambic/pull/137)).
- **The module's clock and twelve cells**, read by any app without a cable:
  `CLK`, internal (30 to 300 BPM) or following a trigger, read by any
  trigger input at a ratio from `/64` to `x24`, with its reset `RST`; the
  cells `G1` to `G12` (`NUM`, `VOLT`, `LFO`, `ENV`, `S&H`, `VCA`), read by
  any input as a jack is. Set on `CLOCK & CELLS`, saved in the patch,
  reached by `cargo probe clock` and `cargo probe cells` (journal/D-074)
  ([#143](https://github.com/hpwxf/Alambic/pull/143),
  [#148](https://github.com/hpwxf/Alambic/pull/148)).
- **A screensaver**: the still's fire and boiling liquid in a loop of 24 s
  that leaves no pixel lit throughout; started from the global page, by
  `cargo probe screensaver`, or by itself after `SETUP`'s `SCR SAVER` delay
  (`OFF` by default); a button or a turn stops it and does nothing else
  (journal/D-070) ([#135](https://github.com/hpwxf/Alambic/pull/135),
  [#136](https://github.com/hpwxf/Alambic/pull/136),
  [#139](https://github.com/hpwxf/Alambic/pull/139),
  [#147](https://github.com/hpwxf/Alambic/pull/147)).
- **The page `VERSION`**: the firmware's version, commit and USB protocol,
  and the formats stored against this firmware's, with what to do; a notice
  after the splash while anything stored is older (journal/D-076)
  ([#144](https://github.com/hpwxf/Alambic/pull/144)).
- **The encoders' chord**: both encoder switches held on an app's screen
  open the page `SETUP`'s `ENC CHORD` names, `GLOBAL` by default
  (journal/D-075) ([#144](https://github.com/hpwxf/Alambic/pull/144)).
- **The page `REPLACE`**: replacing an app that others read, or that reads
  them, lists the links first and offers `KEEP`, `UNPLUG` or `CANCEL`
  (journal/D-048) ([#129](https://github.com/hpwxf/Alambic/pull/129)).
- An app reads its own ports, a tick late, and publishes up to twelve
  outputs, which the other apps read whether a jack gets them or not
  (journal/D-046, D-048)
  ([#143](https://github.com/hpwxf/Alambic/pull/143)).
- The app menu says, on its bottom row, what the highlighted app does
  ([#139](https://github.com/hpwxf/Alambic/pull/139)).
- VCV Rack: *Save patches…* and *Load patches…* exchange the module's
  patches with the browser simulator's file, so that a demo of the browser
  plays in Rack (journal/D-015)
  ([#145](https://github.com/hpwxf/Alambic/pull/145)).
- The browser simulator shows the guide of the app with the focus beside the
  module, and gives each output's scope its own span, 10 ms to 10 s
  (journal/D-064) ([#128](https://github.com/hpwxf/Alambic/pull/128),
  [#130](https://github.com/hpwxf/Alambic/pull/130),
  [#133](https://github.com/hpwxf/Alambic/pull/133)).
- The browser simulator draws the patch running as a map: the applets, the
  clock, the cells and the jacks, and every trigger, assignment and output
  between them, drawn by Mermaid, loaded from jsDelivr when first drawn;
  its text can be copied. Live, each link glows with the level it carries
  and flashes on each trigger. A rhythm grid places each strike of the
  rhythms the patch's trigger inputs read in the bar (journal/D-064)
  ([#153](https://github.com/hpwxf/Alambic/pull/153)).
- The browser simulator's *Load patches…* also loads a patch file, the
  `.toml` of `cargo probe save` or of a demo, in place of what the module
  runs, as `cargo probe load` does (journal/D-064)
  ([#153](https://github.com/hpwxf/Alambic/pull/153)).
- `cargo probe slots`, `cargo probe slot save|load|rename|delete|check` and
  `cargo probe settings-save` drive the module's patch slots and settings
  from a computer (journal/D-060)
  ([#124](https://github.com/hpwxf/Alambic/pull/124)); `cargo xtask patches
  export` turns a patches image into patch files
  ([#131](https://github.com/hpwxf/Alambic/pull/131)).
- For contributors: `cargo xtask ci`, the definition of done as CI runs it
  (journal/D-017) ([#71](https://github.com/hpwxf/Alambic/pull/71)); `cargo
  xtask deps` and weekly RustSec advisories (journal/D-065)
  ([#72](https://github.com/hpwxf/Alambic/pull/72)); `cargo xtask adr check`
  and `land` (journal/D-001)
  ([#118](https://github.com/hpwxf/Alambic/pull/118)); `cargo xtask size`
  refuses float, panic and `Debug` formatting and maps the DTCM
  (journal/D-038) ([#117](https://github.com/hpwxf/Alambic/pull/117),
  [#120](https://github.com/hpwxf/Alambic/pull/120),
  [#122](https://github.com/hpwxf/Alambic/pull/122),
  [#144](https://github.com/hpwxf/Alambic/pull/144)).

### Changed

- **Older formats behind a feature** (journal/D-077): the firmware now reads
  by default only the formats v0.9.0 writes, settings format 7 and patches
  format 3. v0.8.0's (settings 5, patches 1) and those written in
  development after it (settings 6, patches 2) are read only by a firmware
  built with the feature `formats-0.8` (`cargo xtask flash --features
  formats-0.8`, from the source; the release ships no such image). A module
  updated straight from v0.8.0 with the default image starts on the default
  settings, its calibration not loaded and its patches shown `????`, until
  migrated with that build (see the warning above). VCV
  Rack and the simulators still read v0.8.0's formats, and `cargo probe
  load` the patch files of every format. A new feature `formats-0.9`, on by
  default, will hold the readers of v0.9.0's formats once the next format
  changes ([#144](https://github.com/hpwxf/Alambic/pull/144),
  [#151](https://github.com/hpwxf/Alambic/pull/151)).
- **`RHYTHM` becomes `WEAVE`**, in `TRIGGERS`, in four voices: the first
  drawn and edited, the three others derived from it by `MODIFY` and a
  `FACTOR` each, every voice with its trigger, gate and accent output;
  `ACCENTS`, `UNEDIT`, `FLOW` in place of `SKEW`, `GRID` named for a clock
  of beats, `LOOP` gone. A patch naming `RHYTHM` no longer finds it
  (journal/D-073, D-058) ([#138](https://github.com/hpwxf/Alambic/pull/138),
  [#141](https://github.com/hpwxf/Alambic/pull/141),
  [#143](https://github.com/hpwxf/Alambic/pull/143)).
- **One role per encoder**, on every page and in every app: the right one
  turned changes the value, clicked enters or does; the left one turned
  picks, clicked leaves, the one way out of any page; no page lists `EXIT`
  any more, and an app acts on a click at its release (journal/D-075)
  ([#143](https://github.com/hpwxf/Alambic/pull/143),
  [#144](https://github.com/hpwxf/Alambic/pull/144)).
- **The input submenu is a page**: `SRC`, `MODE` (`SET`, `ADD`, `MULT`) and
  up to four operations in the order given, in place of `SCALE`, `SHIFT`,
  `MIN` and `MAX`, the input traced before and after them; every source
  starts at `SET`, and `CENTER` is gone (journal/D-035, D-036)
  ([#143](https://github.com/hpwxf/Alambic/pull/143)).
- **The panel's freeze is withdrawn**, for the 11 KiB of ITCM it took; the
  right encoder's long press still draws a step anew in the step editors
  (journal/D-049) ([#143](https://github.com/hpwxf/Alambic/pull/143)).
- No app starts with an input assigned: `SUPERSAW`'s and `ACIDITY`'s `NOTE`
  no longer take `CV1` (journal/D-056)
  ([#143](https://github.com/hpwxf/Alambic/pull/143)).
- An output's name has four letters at most: `RAND`, `BRST`, `L` and `R`
  (journal/D-048) ([#143](https://github.com/hpwxf/Alambic/pull/143)).
- `ACIDITY`'s `ENV` is a CV the other apps can read (journal/D-051)
  ([#142](https://github.com/hpwxf/Alambic/pull/142)).
- The global page opens on `CLOCK & CELLS` and gains `SCREENSAVER` and
  `VERSION`; on the patch page, `DEL` is spelt `DELETE` (journal/D-054,
  D-060) ([#143](https://github.com/hpwxf/Alambic/pull/143),
  [#144](https://github.com/hpwxf/Alambic/pull/144)).
- The left encoder stops at either end of an app's settings shown a page at
  a time, and goes round a list on one screen (journal/D-069)
  ([#134](https://github.com/hpwxf/Alambic/pull/134),
  [#144](https://github.com/hpwxf/Alambic/pull/144)).
- Titles are drawn proportional
  ([#139](https://github.com/hpwxf/Alambic/pull/139)).
- VCV Rack's panel follows the module's face, 10 HP wide instead of 14
  (journal/D-015) ([#145](https://github.com/hpwxf/Alambic/pull/145)).
- The browser simulator's demos are *Ambient*, *Electro* and *Groove*; *Acid
  jam* is withdrawn (journal/D-064)
  ([#143](https://github.com/hpwxf/Alambic/pull/143)).
- **Probe protocol 24** (14 in 0.8.0): a probe or module tool of another
  version refuses the module
  ([#124](https://github.com/hpwxf/Alambic/pull/124),
  [#135](https://github.com/hpwxf/Alambic/pull/135),
  [#138](https://github.com/hpwxf/Alambic/pull/138),
  [#143](https://github.com/hpwxf/Alambic/pull/143),
  [#148](https://github.com/hpwxf/Alambic/pull/148)).
- **Faster and leaner on the module**: the instruction and data caches are
  on, a tick's mean falling from 66.9 to 53.8 µs (journal/D-067)
  ([#123](https://github.com/hpwxf/Alambic/pull/123)); `ACIDITY`'s and
  `ENTROPIC`'s levels held on their bits (journal/D-039, D-061)
  ([#115](https://github.com/hpwxf/Alambic/pull/115)); FlexRAM split 10 / 6
  (journal/D-038) ([#116](https://github.com/hpwxf/Alambic/pull/116)); the
  patch buffers in OCRAM
  ([#122](https://github.com/hpwxf/Alambic/pull/122)); a panic no longer
  formats its message (journal/D-018)
  ([#120](https://github.com/hpwxf/Alambic/pull/120)); the USB log names
  words rather than `Debug`
  ([#144](https://github.com/hpwxf/Alambic/pull/144)).
- Dependencies updated within their semver ranges: among them `cortex-m`
  0.7.10, whose `asm::delay` now waits as long as asked (the module
  starts about a second later, its boot delays at their nominal length),
  and `imxrt-usbd` 0.4.3, which no longer panics on a
  host's stall request for an unused endpoint; `postcard` kept below 1.2,
  whose varint encoder adds 6 KB to the firmware (journal/D-065)
  ([#149](https://github.com/hpwxf/Alambic/pull/149)).
- Before USB goes into a module the case powers, the README and the module
  tool's page say to check that the Teensy's VUSB and VIN are kept apart
  ([#70](https://github.com/hpwxf/Alambic/pull/70)).
- The README is for those who play the module; the contributor's pages are
  `docs/developing.md` and `docs/simulator.md`, and `TESTING.md` splits what
  runs by itself from what needs a person
  ([#146](https://github.com/hpwxf/Alambic/pull/146)).

### Fixed

- The click that closed a page reached the app shown next: `RATCHET` opened
  its CV submenu by itself (journal/D-021)
  ([#105](https://github.com/hpwxf/Alambic/pull/105)).
- `MELODY` and `WEAVE` lost the edges of a long gate on short steps, an
  envelope or `NOTES` reading it stuck
  ([#143](https://github.com/hpwxf/Alambic/pull/143)).
- `ACIDITY`'s level jumped by 1.7 dB as `DRIVE` left 0 % (journal/D-051)
  ([#106](https://github.com/hpwxf/Alambic/pull/106)).
- `ENTROPIC`: `WALK` froze after `BYTE`, `DIST`'s Gaussian clipped, `CHAOS`
  fell into short cycles, `RAND` depended on the tick's length
  (journal/D-061) ([#108](https://github.com/hpwxf/Alambic/pull/108)).
- A patch saved and loaded back by the probe came back otherwise: a sharp
  `ROOT` as its natural, `RECORDER`'s `IN2` on `CV1` (journal/D-050)
  ([#100](https://github.com/hpwxf/Alambic/pull/100),
  [#143](https://github.com/hpwxf/Alambic/pull/143)); the probe's session
  keeps in step after a late answer (journal/D-029)
  ([#110](https://github.com/hpwxf/Alambic/pull/110)).
- What the flash, a Rack patch or a file holds is checked as read: a patch
  name the firmware never writes made the name editor panic, an unreadable
  slot was overwritten without `SURE?`, an impossible calibration was
  installed (journal/D-060, D-006)
  ([#101](https://github.com/hpwxf/Alambic/pull/101)).
- No overflow panic on the per-tick path
  ([#99](https://github.com/hpwxf/Alambic/pull/99)); the flash is read at
  start-up before the audio path runs (journal/D-033)
  ([#103](https://github.com/hpwxf/Alambic/pull/103)).
- `cargo xtask flash` could restart another Teensyduino board into its
  bootloader, and checked the image less than the browser flasher
  (journal/D-016, D-029)
  ([#102](https://github.com/hpwxf/Alambic/pull/102)).
- VCV Rack: an autosave could export the patches torn by the audio thread
  (journal/D-015) ([#98](https://github.com/hpwxf/Alambic/pull/98)).
- The browser simulator: a recording started mid-session replays the inputs
  in force, the CV sliders take the module's range (journal/D-013, D-064)
  ([#111](https://github.com/hpwxf/Alambic/pull/111)); it plays on an iPhone
  in silent mode ([#127](https://github.com/hpwxf/Alambic/pull/127)).

## 0.8.0 — 2026-12-07 (Rack plugin 2.8.0)

### Added

- **`ACIDITY`**, in `SOUND`: a TB-303-style voice, a PolyBLEP saw or pulse
  through a diode ladder filter, its envelope, a VCA, accent, slide and
  `DRIVE` (journal/D-051) ([#39](https://github.com/hpwxf/Alambic/pull/39),
  [#41](https://github.com/hpwxf/Alambic/pull/41),
  [#46](https://github.com/hpwxf/Alambic/pull/46),
  [#47](https://github.com/hpwxf/Alambic/pull/47),
  [#68](https://github.com/hpwxf/Alambic/pull/68)).
- **`MELODY`**, in a new `SEQUENCE` column: a looping sequence of up to 32
  random but controllable notes in a scale, with a chord, a gate, a random
  rhythm and a step editor; pitches shown as a note and cents
  (journal/D-047) ([#32](https://github.com/hpwxf/Alambic/pull/32),
  [#33](https://github.com/hpwxf/Alambic/pull/33),
  [#49](https://github.com/hpwxf/Alambic/pull/49)).
- **`NOTES` and `RHYTHM`**: `MELODY`'s pitches and its rhythm as two apps
  linked by internal routing (journal/D-058)
  ([#51](https://github.com/hpwxf/Alambic/pull/51)).
- **`ENTROPIC`**, in `SOUND`: seventeen noises in the manner of a noise
  plethora, through a resonant filter and a bit crusher, and `RANDOM`, a CV
  (journal/D-061) ([#55](https://github.com/hpwxf/Alambic/pull/55),
  [#58](https://github.com/hpwxf/Alambic/pull/58)).
- **`RECORDER`**: records up to two CVs or gates into a 256 KiB arena in
  OCRAM and plays them back, free or on a clock (journal/D-062)
  ([#56](https://github.com/hpwxf/Alambic/pull/56)).
- **Internal routing**: an app's input or a setting's input reads another
  app's CV output without a cable (`1:NOTE`); probe protocol 11
  (journal/D-048) ([#34](https://github.com/hpwxf/Alambic/pull/34)).
- **Patches on the module**: eight in flash on the page `PATCHES`, the last
  one loaded or saved back at power-up, `PATCH RESET` (journal/D-060)
  ([#54](https://github.com/hpwxf/Alambic/pull/54)).
- **Patch file**: `cargo probe save` and `load` exchange the module's whole
  patch as TOML; probe protocol 12 (journal/D-050)
  ([#36](https://github.com/hpwxf/Alambic/pull/36)).
- **The global page**, on a long press of `down`: `PATCH SAVE/LOAD`, `PATCH
  RESET`, `SETUP`, `CALIBRATE` (journal/D-054)
  ([#44](https://github.com/hpwxf/Alambic/pull/44),
  [#60](https://github.com/hpwxf/Alambic/pull/60)).
- A trigger delay in `SETUP`, 0 to 31 ms (journal/D-053, D-055)
  ([#44](https://github.com/hpwxf/Alambic/pull/44)); right encoder
  acceleration, `ENC ACCEL` (journal/D-059)
  ([#52](https://github.com/hpwxf/Alambic/pull/52)).
- **The simulator in a browser, with sound**, at `/sim/`, with its demos
  (journal/D-064) ([#69](https://github.com/hpwxf/Alambic/pull/69)).
- **A user guide per applet** and the glossary `docs/GLOSSARY.md`; the
  journal is in English (journal/D-063)
  ([#59](https://github.com/hpwxf/Alambic/pull/59)).
- The app menu in two columns, categories and apps
  ([#31](https://github.com/hpwxf/Alambic/pull/31)); VCV Rack's encoders are
  endless ([#30](https://github.com/hpwxf/Alambic/pull/30)); `cargo xtask
  size` estimates each applet's share of the code (journal/D-038)
  ([#37](https://github.com/hpwxf/Alambic/pull/37)).

### Changed

- Every slot starts empty (`-`) until a patch is loaded or saved: the module
  no longer starts on `DIAGNOSTIC` (journal/D-060, D-054)
  ([#54](https://github.com/hpwxf/Alambic/pull/54),
  [#62](https://github.com/hpwxf/Alambic/pull/62)).
- The CV inputs are converted continuously in hardware; the loop reads them
  without waiting (journal/D-055)
  ([#44](https://github.com/hpwxf/Alambic/pull/44)).
- CV assignments live in one pool of 24 the host keeps; probe protocol 14
  (journal/D-056) ([#48](https://github.com/hpwxf/Alambic/pull/48)).
- **Freeze**: a long press of the right encoder edits a copy of the shown
  app while it plays on, the next one publishes the changes (journal/D-049)
  ([#35](https://github.com/hpwxf/Alambic/pull/35)).
- Slots count from 1 to 4 everywhere, the probe's `@1` first; `RATCHET`'s
  clock may come from any input (journal/D-048)
  ([#34](https://github.com/hpwxf/Alambic/pull/34)).
- The routing page: a pictogram of what each port carries (journal/D-046)
  ([#58](https://github.com/hpwxf/Alambic/pull/58)), the right encoder
  stopping at the ends ([#33](https://github.com/hpwxf/Alambic/pull/33)),
  opened by a long press of `up` only
  ([#32](https://github.com/hpwxf/Alambic/pull/32)); a ring marks the
  settings an input can move
  ([#32](https://github.com/hpwxf/Alambic/pull/32)).
- The start-up builds no applet under the engine: the estimated stack drops
  from 12,408 to 10,056 bytes (journal/D-038)
  ([#32](https://github.com/hpwxf/Alambic/pull/32),
  [#33](https://github.com/hpwxf/Alambic/pull/33)).

### Fixed

- The simulator's tick lasted 1.24 virtual milliseconds, so a clock at 120
  BPM read as 97 (journal/D-013)
  ([#69](https://github.com/hpwxf/Alambic/pull/69)).
- The simulator's TUI and `replay` panicked once an applet had replaced
  `DIAGNOSTIC` ([#33](https://github.com/hpwxf/Alambic/pull/33)).
- The probe dropped replies from a busy module and desynchronised the
  browser tool (journal/D-029)
  ([#62](https://github.com/hpwxf/Alambic/pull/62),
  [#63](https://github.com/hpwxf/Alambic/pull/63),
  [#67](https://github.com/hpwxf/Alambic/pull/67)).

## 0.7.0 — 2026-11-25 (Rack plugin 2.7.0)

### Added

- **The applets through the probe**: `cargo probe apps`, `app`, `get`,
  `set`, `act` and `select`, an Apps panel in the browser tool, the
  parameters in the simulator's status line; probe protocol 7: a module and
  a host tool must be updated together (journal/D-043)
  ([#10](https://github.com/hpwxf/Alambic/pull/10),
  [#21](https://github.com/hpwxf/Alambic/pull/21)).
- **CV inputs through the probe**: `cargo probe assign` and the browser
  tool's input panel, `CENTER` included; probe protocol 8 (journal/D-045)
  ([#17](https://github.com/hpwxf/Alambic/pull/17),
  [#20](https://github.com/hpwxf/Alambic/pull/20)).
- **`SHAPE` and `WIDTH` in `SUPERSAW`**: each voice from a sawtooth to a
  pulse, band-limited; its settings on two pages (journal/D-037)
  ([#9](https://github.com/hpwxf/Alambic/pull/9)).
- Profile stages `publish`, `voice` and `voice_params`, benchmarks of the
  supersaw and `scripts/profile-supersaw.sh`
  ([#9](https://github.com/hpwxf/Alambic/pull/9),
  [#11](https://github.com/hpwxf/Alambic/pull/11),
  [#14](https://github.com/hpwxf/Alambic/pull/14)).

### Changed

- **Up to four applets at once, in four slots always**: a routing page per
  applet on a long press, `up` and `down` moving between slots, an empty
  slot running `NOTHING`, an applet picked starting afresh; probe protocols
  9 and 10 (`add`, `instances`, `route`, `focus`, `remove`, `@N`)
  (journal/D-046) ([#22](https://github.com/hpwxf/Alambic/pull/22),
  [#25](https://github.com/hpwxf/Alambic/pull/25)).
- Ports named by what they carry (`THRU`, `BURST`, `L/MONO`, `SUB`…) on the
  routing page, the probe and the browser tool
  ([#27](https://github.com/hpwxf/Alambic/pull/27)).
- **Flashing restarts the module itself**, whatever its probe protocol,
  through Teensyduino's 134 baud
  ([#28](https://github.com/hpwxf/Alambic/pull/28)).
- **`SUPERSAW` computes in `f32`**: a sample costs 0.78 to 1.07 µs instead
  of 1.25 to 1.37, as close to an ideal supersaw (journal/D-039)
  ([#9](https://github.com/hpwxf/Alambic/pull/9),
  [#11](https://github.com/hpwxf/Alambic/pull/11)).
- The voice is prepared in the loop, not in the audio interrupt, and each
  backend plays its outputs through generators (journal/D-040, D-044)
  ([#9](https://github.com/hpwxf/Alambic/pull/9),
  [#11](https://github.com/hpwxf/Alambic/pull/11)).
- `TONE`'s settings and inputs
  ([#12](https://github.com/hpwxf/Alambic/pull/12)), the version in
  `SETUP`'s title (journal/D-025)
  ([#13](https://github.com/hpwxf/Alambic/pull/13)), scroll bars in the app
  menu and `SETUP` ([#18](https://github.com/hpwxf/Alambic/pull/18)).

## 0.6.0 — 2026-11-18 (Rack plugin 2.6.0)

### Added

- **`SUPERSAW`**, the first oscillator: seven detuned band-limited sawtooths
  on A and B, mono or stereo, a sawtooth an octave below on C; `NOTE` takes
  `CV1` at one volt per octave at start (journal/D-037)
  ([#8](https://github.com/hpwxf/Alambic/pull/8)).
- The `aliasing` example measures the supersaw by FFT
  ([#8](https://github.com/hpwxf/Alambic/pull/8)).
- Each tag publishes the firmware and the browser tool on GitHub Pages
  ([#4](https://github.com/hpwxf/Alambic/pull/4)).

### Changed

- `RATCHET`'s inputs in a submenu: the input, `SCALE`, `SHIFT`, `MIN`,
  `MAX`, then `SET`, `ADD` or `MUL`, and `CENTER` (journal/D-035)
  ([#6](https://github.com/hpwxf/Alambic/pull/6)); moved to
  `oc_core::modulation` for any applet (journal/D-036)
  ([#7](https://github.com/hpwxf/Alambic/pull/7)).
- `RATCHET`'s screen: a scroll bar for the page, the running burst on the
  timeline ([#5](https://github.com/hpwxf/Alambic/pull/5)).

### Fixed

- `cargo probe stats`' columns stay in line
  ([#6](https://github.com/hpwxf/Alambic/pull/6)).

## 0.5.0 — 2026-11-18 (Rack plugin 2.5.0)

### Added

- **Browser probe and flasher**: `cargo xtask web` builds a page that probes
  the module over Web Serial and flashes it over WebHID, from Chrome or Edge
  (journal/D-031) ([#1](https://github.com/hpwxf/Alambic/pull/1)).
- **`RATCHET`**, the first musical applet: a burst of triggers after each
  clock, its count, shape, probability and placement, synced to `TR1` or not
  (journal/D-032) ([#2](https://github.com/hpwxf/Alambic/pull/2)).
- **`TONE`**, a test of the audio path: a sine, a triangle, a sawtooth and a
  square at one pitch (journal/D-033)
  ([#3](https://github.com/hpwxf/Alambic/pull/3)).

### Changed

- **The outputs and the screen run at audio rate**: a DMA writes the DAC at
  47,619 Hz, its interrupt computes the next sample and sends a piece of the
  screen; the outputs rest at 0 V while the settings are saved
  (journal/D-033) ([#3](https://github.com/hpwxf/Alambic/pull/3)).
- The DAC and the OLED run at 22 MHz on the shared bus, `oled-spi-8mhz`
  putting the OLED back at 8 MHz (journal/D-010, D-033)
  ([#3](https://github.com/hpwxf/Alambic/pull/3)).
- `oc-probe`'s command line is behind a default `cli` feature
  ([#1](https://github.com/hpwxf/Alambic/pull/1)).

## 0.4.0 — 2026-11-17 (Rack plugin 2.4.0)

### Added

- **Graphics primitives** (`oc_core::gfx`) and **`GFX DEMO`**, showing them
  on five pages (journal/D-030).
- **Live probe**: a second USB serial port speaking the probe protocol, and
  `cargo probe` (`stats`, `stream`, `out`, `screen`, `reboot`, `inputs`,
  `triggers`, `sweep`); a profile of the loop's stages (journal/D-029).
- Benchmarks of text and shape drawing, `benches/graphics.rs`.

### Changed

- The USB log carries the boot and events only; the probe gives the rest
  live.
- Text is drawn about ten times faster, in six fonts; `embedded-graphics` is
  a test dependency only (journal/D-009).

### Fixed

- The first log lines never reached a terminal: the log now waits for one
  (journal/D-029).
- Every redraw stalled the loop for about 2 ms, and the loop ran at about
  775 Hz: one page is sent a tick, and periods follow a fixed schedule.
- Short trigger pulses were missed: each trigger's edge is latched
  (journal/D-019).

## 0.3.0 — 2026-11-16 (Rack plugin 2.3.0)

### Added

- **`SETUP`**, the system settings: start-up app, contrast, rotation, shift,
  encoders' direction; held through the splash, the left switch opens the
  calibration, `up` + `down` safe mode (journal/D-026).
- **Calibration wizard**, with the Phazerville firmware's steps
  (journal/D-027).
- **Settings kept**: on the module in four flash sectors at `0x601F_0000`,
  in a file in the simulator, in the patch in Rack. Settings another
  firmware kept there, in Teensyduino's EEPROM emulation, are ignored, then
  replaced on the first save (journal/D-028).

### Changed

- **The core converts, the backends pass raw codes** (journal/D-027).
- **Factory calibration taken from the reference firmware**: the inputs read
  about −3.33 to +6.67 V. On the module, every output moves by about 0.4 V
  for the same request compared with 0.2.0 until it is calibrated.
- The input presence threshold is 50 mV (journal/D-024); the simulator and
  Rack quantise CV inputs as the module's 12-bit ADC does.

## 0.2.0 — 2026-11-16 (Rack plugin 2.2.0)

### Added

- The build identifier under the version on every splash screen
  (journal/D-025); CI validates the firmware image with `cargo xtask flash
  --dry-run` (journal/D-016).
- The journal (`journal/`), `PLAN.md` and `AGENTS.md`, the one guide for
  every coding agent.

### Changed

- **Trigger inputs are no longer debounced**: a 1 ms trigger counts
  (journal/D-019).
- **Input presence is derived from the signal** on every backend: the
  simulator's `p` key and the scenario `patch` event are gone (scenarios
  holding `patch` lines are refused: delete those lines), and the C ABI's
  `oc_engine_set_cv_in` lost its `patched` argument (journal/D-019, D-024,
  D-015).
- Pins are claimed in `board.rs` alone, checked by a test (journal/D-007).
- The Rust toolchain is pinned to 1.100.0, the MSRV with it (journal/D-017);
  the VCV Rack plugin targets macOS 11.0 or later.

### Fixed

- The VCV Rack plugin is relinked whenever the Rust library changes.
- `cargo test --all-features` compares the reference screens in braille
  (journal/D-013).

## 0.1.0 — 2026-09-05

First foundation: cross-compiled Teensy 4.0 firmware, shared `oc-core`
behaviour with a diagnostic and a scope applet behind an `up`+`down` app
menu, native simulator with golden scenarios, VCV Rack 2 module over a
defensive C ABI, and a validated flashing tool.
