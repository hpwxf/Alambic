# D-016 — `cargo xtask` as the single entry point; flashing = checks, then `teensy_loader_cli`, no USB detection

| | |
|---|---|
| **Identifier** | D-016 |
| **Date** | 2026-12-09 (last revision, [R5](#r5)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `1524760` (`xtask build`, `size`, `hex`), `ec140ed` (`xtask flash`, `validate.rs`), `6f81467` (layout checks), `2deca8a` (features relayed); revisions: `ec140ed` ([R1](#r1)), `86e80dd` ([R2](#r2)), `fb6f3a1`, `63a6608`, `1438b5c`, `6e02676` ([R3](#r3)), and the fix of issue #82 ([R4](#r4)) with its review ([R5](#r5)) |
| **Relations** | HalfKay in ROM (D-007); the layout checklist of D-004; the CI of D-017; the reserved flash of D-028 and D-060; the 134-baud restart of D-029; the gate shared with the browser flasher of D-031; the release images of D-034 |

## 1. Context

Building, measuring, packaging and flashing take a series of steps that are easy to get wrong: the target, the link
script, `objcopy`, the HEX, the loader. The foundation plan wanted `cargo xtask flash` to refuse any suspicious
binary before writing to the module, even though HalfKay makes a "brick" impossible (D-007).

Needs that appeared later:

* A regression of the FCB or the vector table would only show at flash time ([R2](#r2)).
* The browser flasher needed the same checks; the settings and patches took the top of the flash; a module could be
  restarted into its bootloader over USB ([R3](#r3)).
* The command line ran only part of the gate the browser runs: ELFs it passed had a segment the HEX would write
  outside the flash or over the FCB; the HEX `cargo xtask hex` published was not checked at all; the restart could
  open ports that were not the module's ([R4](#r4)).

## 2. Options considered

**The entry point:**

* **A** — shell scripts or a `Makefile`, and `teensy_loader_cli` by hand.
* **B** — an `xtask` crate (clap) as the **single** entry point: `build`, `size`, `hex`, `flash`, `vcv`. Flashing
  validates the ELF, prints its facts and a SHA-256, asks for confirmation (`--yes` for automation, `--dry-run` to
  validate only) and **delegates** the writing to `teensy_loader_cli`, without reimplementing HalfKay's HID
  protocol.
* **C** — reimplement HalfKay's protocol in Rust (`hidapi`): Teensy detection, no external dependency.

**Detecting the Teensy before flashing** ([R1](#r1), [R3](#r3)):

* check for the device (VID `16C0`), as the plan's sixth check;
* no detection, a standing warning that points to the PROGRAM button;
* ask a running module to restart into its bootloader, at 134 baud on its serial ports, then wait for HalfKay.

**Where the real image is validated** ([R2](#r2), [R4](#r4)):

* at flash time only;
* also in CI, with `cargo xtask flash --dry-run`;
* in a test that compares the real ELF and HEX when both are present: `cargo test` runs before the firmware is
  built, in CI as in `cargo xtask ci`, so it is always skipped there.

**What the command line checks before the loader** ([R4](#r4)):

* the ELF alone (`validate_image`), then the HEX `objcopy` made from it, written unchecked;
* the whole gate the browser runs: the ELF laid out as flash contents (`flash_image`), the HEX read back with its own
  checks (`hex_image`), and the two found to hold the same bytes.

**Which ports the restart opens** ([R4](#r4)):

* every port that may be the module's, a port the host lists without USB identifiers included;
* only the ports with the module's USB identifiers, or the one the user names (`--port`);
* those ports only while they belong to one device: the pair is not this project's alone ([R5](#r5)).

**What the loader reads** ([R5](#r5)):

* `dist/oc-firmware.hex`, by path, after the confirmation;
* a private copy of the bytes the gate checked.

## 3. Decision

**B.** `cargo xtask` builds, measures, packages and flashes: `build`, `size`, `hex`, `flash`, `vcv`, and `web` for
the browser tools (D-031). `--features` (the OLED variants) reaches every subcommand, so a variant goes through the
same gate.

**The gate** (`oc_image::validate`, reached as `xtask::validate`, [R3](#r3); the whole of it is
`oc_image::flash::elf_and_hex`, [R4](#r4)):

* every rejection is reported at once;
* ELF class, endianness, `EM_ARM`, ARM ABI;
* loadable size under 1,984 KiB, and no loaded segment reaching the reserved top 64 KiB of the flash
  (`0x601F_0000`.., D-028, D-060, [R3](#r3));
* the FlexSPI Configuration Block segment, the coverage of the segments, the vector table and the reset vector, the
  target;
* the ELF laid out as flash contents: every segment with bytes inside the file and inside the application flash, none
  overlapping another ([R4](#r4));
* the HEX made from it read back (records, boot header) and found to hold the same bytes ([R4](#r4)).

`cargo xtask size` adds a layout checklist (D-004, D-038).

**Flashing** (`xtask/src/flash.rs`):

* `flash` always builds from the sources, then runs the whole gate on the ELF and the HEX it writes; the loader is
  **never** run on a rejected image. `hex` runs the same gate; the HEX of an earlier build is removed first, and a HEX
  the gate refuses after ([R4](#r4), [R5](#r5)).
* It prints the image's facts and the SHA-256 of the ELF and of the HEX.
* It asks for confirmation, and refuses without a terminal unless `--yes`; `--dry-run` stops before any upload.
* It asks a running module to restart into its bootloader by setting its serial ports to 134 baud
  (`oc_probe::port`, D-029, [R3](#r3)); otherwise the operator is told to press PROGRAM. It opens only the ports with
  the module's USB identifiers, or the one named with `--port` ([R4](#r4)); when those identifiers are on more than
  one device, told apart by serial number or, without one, by more than the module's two ports, it opens none and
  asks for `--port` ([R5](#r5)).
* It hands `teensy_loader_cli` a private copy of the HEX bytes the gate checked ([R5](#r5)).
* There is **no USB detection**: the tool never says a device was found.

CI runs `cargo xtask flash --dry-run` on the real image ([R2](#r2)), which compares its ELF and HEX ([R4](#r4)).

## 4. Why

* **B rather than A.** The steps that are easy to get wrong are written once, and every path to the device
  (interactive, `--yes` or `--dry-run`) runs the same gate.
* **B rather than C.** The plan made `teensy_loader_cli` the executor; why HalfKay was not reimplemented was not
  recorded at the time. The browser, which cannot run the loader, has its own HalfKay over WebHID (`oc-halfkay`,
  D-031).
* **No USB detection rather than checking for the device** ([R1](#r1)). "We deliberately avoid a USB/HID dependency;
  without one we cannot probe for a Teensy, so the operator is always steered toward the button rather than given a
  false 'device found' signal."
* **A restart at 134 baud** ([R3](#r3)). Every firmware since lot 3b3 honours that rate, whatever its probe
  protocol, so a flash needs neither a PROGRAM press nor a reboot first. Setting a serial port's rate needs no
  USB/HID dependency.
* **The gate in CI too** ([R2](#r2)). It needs neither a module nor the loader. A regression of the FCB or of the
  vector table shows at the push, not at flash time.
* **The gate in `oc-image`** ([R3](#r3)). The browser flasher runs the very same checks.
* **The whole gate on the HEX written rather than the ELF alone** ([R4](#r4)). The loader writes the HEX: a segment
  the ELF places at its run address, or `objcopy` dropping or moving bytes, shows only once the ELF is laid out and
  compared with the HEX. Checking the ELF alone let through images the browser refuses.
* **The real ELF and HEX compared by the commands rather than by a test** ([R4](#r4)). A test that skips without the
  artefacts never runs in CI, where `cargo test` comes before the build; `hex` and `flash --dry-run` come after it,
  and compare the files they have just written, never stale ones.
* **Only identified ports rather than every candidate** ([R4](#r4)). 134 baud restarts any Teensyduino board into
  HalfKay, and `teensy_loader_cli -w` would then write this firmware into it. A port the host lists without USB
  identifiers may be another board's; only the user can say it is the module's.
* **One device with the module's identifiers rather than any number** ([R5](#r5)). `0x5824:0x27dd` is the pair of the
  Rust embedded USB crates' examples and of `imxrt-log`'s logger, not allocated to this project: a second module, or
  another Rust Teensy 4 firmware, shows it too, and the loader would write whichever enters HalfKay first.
* **A private copy for the loader rather than `dist/`'s file** ([R5](#r5)). The loader reads its file after the
  confirmation; a concurrent `hex`, `flash` or `ci` can rewrite `dist/` in between.

## 5. What would change our mind

* `teensy_loader_cli` disappearing from the package managers: the command line would then need a HalfKay of its own,
  as the browser has.
* Flashing from the command line an image built elsewhere (a CI or release artefact): `cargo xtask flash` always
  rebuilds, so the image it flashes is not the one CI produced. The browser flasher takes such an image (D-031).
* Two devices with the module's USB identifiers on one host being common (several modules on a bench, other Rust
  Teensy 4 firmwares): refusing without `--port` would become a burden, and the module would need identifiers of its
  own, or a serial number that tells modules apart ([R5](#r5)).

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (retrospective, recorded on 2026-11-16)

* **B**: the foundation plan's Key Decision 4, marked as validated: "`cargo xtask flash` as the guard,
  `teensy_loader_cli` as the executor". The plan listed seven checks, among them detecting the device.
* Completed on 2026-08-02: the layout checks (`6f81467`) and `--features` relayed to every subcommand (`2deca8a`).

<a id="r1"></a>

### R1 — 2026-08-01: no device detection (`ec140ed`)

* The plan's sixth check, "Teensy device detected (VID `16C0`)", is dropped.
* A standing warning replaces it, pointing to the PROGRAM button (`warn_about_device()`).

<a id="r2"></a>

### R2 — 2026-11-16: the gate on the real image in CI (lot 3a, `86e80dd`)

* The review of 2026-11-16 found that the real image was validated only at flash time: CI built, measured and
  packaged, but did not run `cargo xtask flash --dry-run`, which needs neither a module nor the loader.
* The `firmware` job now runs it after `hex`. The HEX's SHA-256 shows in the CI log, and can be compared with the one
  a local flash prints (same path, `dist/oc-firmware.hex`).

<a id="r3"></a>

### R3 — 2026-12-06: the gate shared, the reserved flash, the restart at 134 baud (recorded on consolidation)

These changes came with other entries, or with none, and were not recorded here.

* **The reserved flash** (2026-11-16, `fb6f3a1`, D-028): the gate rejects a segment that reaches `0x601F_0000`,
  where the settings live, and the patches since D-060.
* **The gate in `oc-image`** (D-031, 2026-11-17, `63a6608`): the browser flasher runs the same checks;
  `xtask::validate` re-exports it. The browser also accepts a HEX, with a reduced check (D-031, revision of
  2026-11-17, `1438b5c`): it can flash the image CI or a release (D-034) publishes, which answers part of R0's signal
  about an image built elsewhere.
* **The restart at 134 baud** (2026-11-25, `6e02676`, no entry; D-029 still lists it as not done): `cargo xtask
  flash` sets the module's serial ports to 134 baud before the loader. `warn_about_device()` is gone; the messages
  say what was tried, never that a device was found.
* **`cargo xtask web`** (D-031) builds the browser tools.

<a id="r4"></a>

### R4 — 2026-12-09: the whole gate on the command line (issue #82)

* The deep review of 2026-12-09 found that `cargo xtask flash` (and `--dry-run`) ran only `validate_image`, never
  the layout of `flash_image` nor the HEX's checks, and that `cargo xtask hex` ran none. Synthetic ELFs that
  `validate_image` passes and the browser refuses: a second segment loading at `0x0000_1000` (ITCM), one over the FCB
  at `0x6000_0004`, one from `0x5FFF_FFF0` into the flash, one whose bytes lie past the end of the file.
* Now both commands write the HEX and run `oc_image::flash::elf_and_hex` on it and the ELF; a refused HEX is removed.
  The optional tests comparing the real ELF and HEX (`real_firmware_matches_its_hex_when_present`,
  `real_firmware_hex_reads_as_its_elf_when_present`) are gone: CI always skipped them.
* The restart opened every port the host listed without USB identifiers. `serialport` 4.10.1 without `libudev`
  reads those identifiers from `/sys/class/tty` on Linux, so a USB port there has them; ports without them are
  platform UARTs (Linux), every port on FreeBSD and illumos, and a device Windows cannot describe. Such a port is
  now opened only when named with `--port`, new on `flash`; listed alone, they are refused with a request for it.

<a id="r5"></a>

### R5 — 2026-12-09: the review's fixes (issue #82)

* `0x5824:0x27dd` is not the pid.codes test pair, as the code said: it is the pair of `usb-device`'s, `imxrt-usbd`'s,
  `imxrt-hal`'s and `teensy4-bsp`'s examples and of `imxrt-log`'s USB logger. The restart opens the module's ports
  only while they belong to one device; otherwise it asks for `--port`. The firmware declares no serial number, so
  in practice more than two ports with the pair are refused.
* The refusal for ports without identifiers says first that no port of the module was found (unplugged, already in
  its bootloader, another firmware; press PROGRAM): on Linux those ports are platform UARTs, not the module.
* The loader gets a private copy of the bytes the gate checked; `write_gated_hex` removes an earlier HEX before
  anything, so a refused ELF no longer leaves one; `xtask/tests/hex_gate.rs` pins both commands to it.
