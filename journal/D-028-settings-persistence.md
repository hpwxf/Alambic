# D-028 — Settings persistence: standard building blocks of the embedded Rust ecosystem, the Teensy 4.0's flash

| | |
|---|---|
| **Identifier** | D-028 |
| **Date** | 2026-12-22 (last revision, [R-new-settings-off](#r-new-settings-off)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | this entry (`92ab189`); implementation in lots 4b (encoding, storage, `3ac9e65`) and 4e (flash, `fb6f3a1`) of step 4; revisions: see [R1](#r1) to [R8](#r8); [R9](#r9): branch `panel-fixes`; [R10](#r10): branch `screensaver-auto`; [R-new-settings-off](#r-new-settings-off): branch `release-0.9` |
| **Relations** | revises D-002 (one more platform capability), D-003 (`oc-firmware` "without `unsafe`"), D-006 ("not persisted"); serves D-026 and D-027; touches D-004 / D-016 (reserved flash, checked by `xtask`); the settings' content grows with D-053, D-055 and D-059; the patches take a second region with D-060; the page of D-075's encoders' chord ([R9](#r9)); the screensaver's delay of D-070 ([R10](#r10)) |

## 1. Context

The settings of D-026 and D-027 are useful only if they survive a power cut. The Teensy 4.0 has no EEPROM. Its 2 MiB
`FlexSPI` flash holds the image (1,984 KiB at most, D-016). In Teensyduino, the top 64 KiB hold the emulated EEPROM
(60 KiB), then the **restore program** (4 KiB, never to be touched). Target: the Teensy 4.0 only.

What the references do:

* **Phazerville** keeps its calibration in Teensyduino's emulated EEPROM through `PageStorage` (rotating pages,
  generation number, marker, checksum, a write only when the content changes), and its global settings in
  **LittleFS** on 512 KiB of program flash.
* **Squares-and-Circles**: storage not documented.

The same mechanism was wanted on the three backends: a file in the simulator, the patch's JSON in Rack. The question
was whether a standard exists beyond these two firmwares.

Needs that appeared later:

* settings fields added, a format change each time, and a module's calibration to keep across the update
  ([R3](#r3) to [R7](#r7));
* patches saved on the module, which need flash of their own ([R6](#r6), D-060).

## 2. Options considered

There is no single standard, but there are **de facto building blocks** in the embedded Rust ecosystem:

* **interface**: the `NorFlash` / `ReadNorFlash` traits of `embedded-storage` (embedded Rust working group), in
  their asynchronous form `embedded-storage-async` for the store chosen ([R8](#r8));
* **storage**: `sequential-storage` (Tweede golf), a key-value map or a queue over these traits, rotating pages
  (wear levelling), headers and data under CRC, robust to power cuts, asynchronous API first, usable blocking;
  alternatives: `ekv` (Embassy, for many keys), `littlefs2` (a file system, what Phazerville does, a C binding);
* **encoding**: `postcard` (+ `serde`), a compact `no_std` format;
* **writing the i.MX RT flash**: NXP's **ROM API** (a `FlexSPI` NOR driver in ROM, example `fsl_romapi` of the
  MCUXpresso SDK) is the route the manufacturer documents; Teensyduino sends `FlexSPI` commands itself from RAM. No
  Rust crate found implements `NorFlash` for the Teensy 4.

**How to store:**

* **S** — standard blocks: `postcard` to encode the settings, `sequential-storage` over `NorFlash`, one `NorFlash`
  implementation per backend (flash through the ROM API; a file; a memory buffer).
* **M** — a home-made format (header, flat fields, CRC-32) and a home-made circular log in the style of
  `PageStorage`, behind a `Storage` trait of `oc-core`. Fewer dependencies, more code to test ourselves.

**Where the store lives** ([R1](#r1)):

* a seventh platform trait of the `Engine`;
* a store beside the `Engine`, which the backend builds on its flash and whose result it applies.

**What Rack keeps** ([R1](#r1)):

* a 16 KiB flash image exposed by the ABI, in base64 in the patch's JSON;
* the encoded record alone, a few hundred bytes.

**A settings format the firmware no longer writes** ([R3](#r3), [R5](#r5), [R7](#r7)):

* ignored, the module starting on the defaults;
* still read and converted for a while, then removed.

**Where the patches live** ([R6](#r6)):

* the sectors of the emulated EEPROM after the settings';
* program flash below `0x601F_0000`.

## 3. Decision

**S**, with the **ROM API** on the firmware.

**In `oc-core`** (`oc_core::settings`):

* `Settings` gathers what is persisted: calibration, screen, encoder directions and acceleration, the page of the
  encoders' chord, trigger delay, the screensaver's delay (D-053, D-055, D-059, D-075, D-070).
* It is encoded with `postcard` behind a format byte, `FORMAT` (7 today, [R10](#r10)),
  which is also the map's key.
* `SettingsStore<F: NorFlash>` keeps it in a `sequential-storage` map over addresses `0..FLASH_BYTES` (four 4 KiB
  sectors) of the flash it is given, blocking through `embassy_futures::block_on` ([R1](#r1)).
* The store sits beside the `Engine`, not in it: the backend loads at power-up (`load_or_default`, which always
  falls back to the defaults) and passes the result to `Engine::apply_settings` ([R1](#r1)).
* A change to `Settings` that `postcard` cannot read back bumps `FORMAT`; the older format may be read and converted
  for a while, so that a module keeps its calibration ([R3](#r3) to [R7](#r7)): behind a feature of the release that
  wrote it, on by default for the release before except at v0.9.0 (D-077). Format 5, v0.8.0's, and format 6,
  written in development after it, are read so (`formats::v0_8`, feature `formats-0.8`, off by default since v0.9.0,
  [R-new-settings-off](#r-new-settings-off)), by the store and by
  `decode`, what each lacks at its default: the chord at `GLOBAL` ([R9](#r9)), the screensaver's delay at `OFF`
  ([R10](#r10)). The store looks for the highest format it holds, the current one first,
  and reports one it does not read (`SettingsStore::stored_format`), the defaults in use.

**On the firmware** ([R2](#r2), [R6](#r6)):

* `crates/oc-firmware/src/flash_store.rs` implements `NorFlash` on the boot ROM's `FlexSPI` NOR driver, one
  `RomFlash` per `Region` (`Region::SETTINGS`, `Region::PATCHES`), the driver initialised once.
* It is one of the firmware's `unsafe` modules; its facts (API tree address, driver layout, configuration block) are
  in its module comment.
* The settings take the four sectors at `0x601F_0000` (`oc_board::SETTINGS_FLASH_OFFSET`), the patches the eleven
  after them (`PATCH_FLASH_OFFSET`, D-060): the whole of Teensyduino's emulated EEPROM. The restore program's sector
  is never written.
* Compile-time assertions keep both regions above the 1,984 KiB image budget and before the restore program;
  `xtask::validate` (`oc_image::validate`, D-031) rejects an image whose loaded segment reaches `0x601F_0000`.
* A save blocks for tens of milliseconds. It happens only on an explicit request (the system screen's `SAVE`, the
  calibration wizard's save, a patch page action), with the outputs at rest meanwhile.
* If the ROM provides no driver, the module starts on its defaults and saves nothing.

**On the other backends:**

* simulator: a flash image in a file (`run --settings`); without the option, memory only, so that scenarios stay
  deterministic;
* Rack: the encoded record (`settings::encode` / `decode`) through `oc_engine_settings_max_len` / `_save` / `_load`,
  in base64 in the patch's JSON ([R1](#r1)).

## 4. Why

* **Maintained building blocks (S) rather than a home-made log (M).** Wear, a power cut mid-write and integrity
  checks are the hard parts, and they are already tested there.
* **The ROM API rather than `FlexSPI` commands sent from RAM.** It is the route the manufacturer documents, and its
  code runs from ROM while the flash is busy.
* **The store beside the `Engine` rather than a seventh platform trait** ([R1](#r1)). The logic (format, fallback,
  wear) stays in `oc-core` and is tested once; the `Engine` keeps its six traits.
* **The encoded record in Rack rather than a flash image** ([R1](#r1)). A few hundred bytes in the patch's JSON
  instead of 16 KiB.
* **Reads through the ROM's `read` rather than the memory-mapped window** ([R2](#r2)). No cache or AHB buffer can
  then serve stale bytes after a write.
* **The emulated EEPROM rather than program flash** ([R2](#r2), [R6](#r6)). Staying there is what lets the settings
  and patches survive firmware updates; a region below `0x601F_0000` would be program space. The cost is owned: a
  module coming from Phazerville starts here on the defaults (foreign data ignored), and going back to Phazerville
  after a save loses part of its emulated EEPROM (its checksums bring it back to its own defaults).
* **An old format read for a while rather than ignored at once** ([R3](#r3)). Ignoring it would make every updated
  module lose its calibration.
* **Old formats removed once no module holds them rather than kept** ([R5](#r5), [R7](#r7)). The one module that
  held them was saved again in the new format; a module updated from an older firmware starts on the defaults,
  calibration included, as the rule says.

## 5. What would change our mind

* `sequential-storage` too heavy in code size, or too constraining because of its asynchronous API: M.
* A save heard as a disturbing cut: a write spread over several ticks.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision

* S and the ROM API, with a file in the simulator and the patch's JSON in Rack.
* `oc-core` depends only on the storage and encoding crates; one key per section (calibration, system).
* The firmware's `NorFlash` on the ROM API, to be checked in the RT1060 reference manual before any code; each
  `unsafe` block with its `# Safety`, interrupts masked and caches invalidated around the operation; four 4 KiB
  sectors at the bottom of Teensyduino's EEPROM area (`0x601F_0000`–`0x601F_3FFF`); Phazerville's data ignored.
* Rack was to keep a memory buffer through `oc_engine_storage_get/set`.
* A blocking save accepted, only from the system screen, outputs at rest; `cargo xtask size` / `flash` name the
  reserved area and check the image does not reach it.

<a id="r1"></a>

### R1 — 2026-11-16 (lot 4b): the store outside the `Engine`, an encoded record for Rack

* `oc_core::settings::SettingsStore<F: NorFlash>` loads and saves, blocking with `embassy_futures::block_on` on the
  asynchronous API of `sequential-storage` 8.0.2; the backend applies the result through `Engine::apply_settings`.
  The `Engine` keeps its six traits.
* Rack keeps the encoded record (format byte, then `postcard`) through `oc_engine_settings_max_len` / `_save` /
  `_load`, not a 16 KiB flash image.
* Format byte `FORMAT = 1`, also the map's key; a change `postcard` cannot read bumps it and the old record is
  ignored.
* `FLASH_BYTES` = four 4 KiB sectors; `testing::MemoryFlash`, a strict NOR (erase to `0xFF`, a write only clears
  bits), mirrored to a file by the simulator (`run --settings`).
* Tested: blank flash, a round trip after a "power cut", 456 successive saves (sectors reclaimed), foreign data
  ignored then overwritten by a save.

<a id="r2"></a>

### R2 — 2026-11-16 (lot 4e): the Teensy's flash through the ROM API, checked

* Checked first against NXP's `fsl_romapi.{h,c}` and `MIMXRT1062_features.h`, Teensyduino's `teensy4/eeprom.c`,
  `teensy4-fcb` 0.5.0 and `imxrt-boot-gen` 0.4.0: the API tree pointer at `0x0020_001C`, its fifth word the
  `FlexSPI` NOR driver, all functions present on the RT1062, addresses relative to the `FlexSPI` base; the image's
  configuration block (W25Q16JV) carries the write sequences; Teensyduino's emulated EEPROM is 15 sectors at
  `0x601F_0000`; `imxrt-rt` runs `.text` from ITCM with caches off.
* Implementation `SettingsFlash` in `flash_store.rs`: `init` once with an aligned copy of the configuration block,
  every ROM call in `cortex_m::interrupt::free` and followed by `clear_cache`, reads through the ROM's `read`,
  `WRITE_SIZE` and `READ_SIZE` 4, `ERASE_SIZE` 4 KiB.
* `board::SETTINGS_FLASH_OFFSET = 0x1F_0000` with compile-time assertions; `xtask::validate` rejects any loaded
  segment reaching `RESERVED_FLASH_START` (`0x601F_0000`).
* At power-up `load_or_default`, outcome in the USB log (`settings: Loaded|Empty|Failed`); without a ROM driver,
  defaults and no save.
* The cost of overlapping Teensyduino's emulated EEPROM with Phazerville is owned (field 4).
* The signal "ROM API missing, different or faulty on the Teensy's chip: `FlexSPI` commands as Teensyduino does"
  no longer holds: the API was checked and works.
* To measure on the module (`TESTING.md` 9.4, 9.5b): a save read back after a power cut, a hundred saves without
  error, a cut just after `SAVE`.

<a id="r3"></a>

### R3 — 2026-12-04: format 2, format 1 still read

* `Settings` gains the trigger delay (D-053): `FORMAT` becomes 2.
* Ignoring format 1, as the rule said, would make every updated module lose its calibration. Format 1 is therefore
  still read (`SettingsV1`, delay 0) by `SettingsStore::load` (key 2 first, then key 1) and by `decode` (Rack). The
  next `SAVE` writes format 2 beside it.

<a id="r4"></a>

### R4 — 2026-12-04: format 3

* The trigger delay moves to microseconds (D-055): `FORMAT` becomes 3; formats 2 (delay in 1 ms ticks, converted)
  and 1 are still read.
* A module with no stored settings starts, on the firmware only, with a 1 ms delay.
* The older formats are to be removed once the module is saved again.

<a id="r5"></a>

### R5 — 2026-12-04: formats 1 and 2 removed

* The one module that held them was saved again in format 3 (USB log: `settings: Loaded` on `aeebd16`).
* Only format 3 is read; older settings are ignored, as the rule says.

<a id="r6"></a>

### R6 — 2026-12-05: format 5, a second region for patches

* `startup_app` leaves `Settings` (D-026, revision of 2026-12-05): `FORMAT` becomes 5.
* Formats 4 (encoder acceleration, D-059) and 3 are still read and converted, the startup applet ignored, so that the
  module's calibration survives the update. Format 4 had come with D-059 without a revision of this entry.
* The patches (D-060) take the eleven following sectors of the emulated EEPROM (`0x601F_4000`–`0x601F_EFFF`,
  `board::PATCH_FLASH_OFFSET`), through the same ROM driver.
* `SettingsFlash` becomes `RomFlash`, one per region (`Region::SETTINGS`, `Region::PATCHES`), initialised once.
* All of Teensyduino's emulated EEPROM now belongs to this firmware; the restore program's sector stays untouched.

<a id="r7"></a>

### R7 — 2026-12-05: formats 4 and 3 removed

* Once the module was saved again in format 5: only format 5 is read (`SettingsV4`, `SettingsV3` and their
  conversions removed from `settings.rs`, `SettingsStore::load` and `decode`).
* Older settings are ignored, as the rule says; a module updated from an earlier firmware starts on the defaults,
  calibration included.

<a id="r8"></a>

### R8 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found when the entry moved to English:

* The traits are those of `embedded-storage-async`, not `embedded-storage`, since lot 4b: `sequential-storage` 8's
  API is asynchronous ([R1](#r1)).
* `flash_store.rs` is no longer the firmware's only `unsafe` module, as [R2](#r2) said: `reboot.rs` (D-029),
  `adc_chain.rs` (D-055) and `arena.rs` (D-062) followed it.
* The flash offsets live in the `oc-board` crate (`oc_board::SETTINGS_FLASH_OFFSET`, `PATCH_FLASH_OFFSET`) since
  D-007's revision of 2026-11-26, not in the firmware's `board.rs`.
* `xtask::validate` is a re-export of `oc_image::validate` since D-031.
* Saves come from the system screen's `SAVE` and from the calibration wizard (D-026, D-027), and patches from the
  patch page (D-060), not from the system screen alone. The outputs rest during the flash work; since D-033, the
  interrupts masked around each ROM call include the audio interrupt.
* The module checks of [R2](#r2) were done on 2026-11-16 with the `settings-stress` test firmware (`TESTING.md`
  9.5c, `docs/plan/avancement/etape-4.md`): 300 saves read back, several power cuts during the run without a failed
  load.

<a id="r9"></a>

### R9 — 2026-12-20: format 6, format 5 still read

* `Settings` gains `encoder_chord` (D-075): `FORMAT` becomes 6. Format 5 is still read and converted, the chord at
  `GLOBAL`, so that the module keeps its calibration across the update: behind the feature `formats-0.8`, on by
  default, rather than removed once the module has saved format 6 (D-077). The store reports a key
  of a format it does not read, for the page `VERSION`.

<a id="r10"></a>

### R10 — 2026-12-21: format 7, formats 6 and 5 still read

* `Settings` gains `screensaver_delay` (D-070, [R4](D-070-screensaver.md#r4)): `FORMAT`
  becomes 7. Format 6 was never a release's, but modules built from `master` hold it, their calibration in it: it is
  read and converted, the delay at `OFF`, behind `formats-0.8` with format 5, as D-077 puts what was written in
  development after a release (D-077, [R1](D-077-format-support.md#r1)).

<a id="r-new-settings-off"></a>

### R-new-settings-off — 2026-12-22: formats 6 and 5 off by default

* Release 0.9.0 reads by default the settings of format 7 alone (D-077,
  [R-new-release](D-077-format-support.md#r-new-release)): formats 5 and 6 stay read behind `formats-0.8`, which the
  firmware no longer takes by default and VCV Rack and the simulators still do.
