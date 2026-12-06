# D-031 — Host tools in the browser: probe over Web Serial, flashing over WebHID, the core in WebAssembly

| | |
|---|---|
| **Identifier** | D-031 |
| **Date** | 2026-12-06 (last revision, [R4](#r4)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `web-tools` (`63a6608`); [R1](#r1) `c4074ae`; [R2](#r2) `1438b5c`; [R3](#r3) records `e4df940`; [R4](#r4): see that revision |
| **Relations** | **complements** D-016 (a second flashing path, the same gate) and D-029 (a second client of the probe); **revises** D-003 (three more crates); the page's deployment is D-034; its applet panel belongs to D-043 and D-045 |

## 1. Context

Probing the module (`oc-probe`) or flashing it (`cargo xtask flash`) needs the pinned Rust toolchain and
`teensy_loader_cli`. For a musician who only wants to install a published version, or see what the module does,
that is a high step. The question raised on 2026-11-17: can the probe and the flasher run in a browser, ideally in
WebAssembly?

What the browser offers:

* **Web Serial** (CDC ports) and **WebHID** (HID devices), in Chromium only (Chrome, Edge, Opera; neither Firefox
  nor Safari);
* a secure context only (https or `localhost`), and a port picked by a user gesture;
* the Teensy's HalfKay bootloader is a HID device with a vendor usage page (16C0:0478), outside WebHID's block list.

What the repository already offers:

* `oc-protocol` is `no_std` and allocation-free;
* `oc-probe`'s client knows only a byte stream;
* `validate_image` is a pure function over bytes;
* the probe can restart the module into its bootloader (D-029), so flashing does not need the PROGRAM button.

Two needs appeared since:

* the HEX file is what CI publishes and what the whole Teensy ecosystem uses ([R2](#r2));
* a module running a firmware of another probe protocol refuses the page's `Hello`, so the probe cannot restart it
  ([R3](#r3)).

## 2. Options considered

**The tool's form:**

* **W1** — a static page and WebAssembly: the protocol, the gate and the HalfKay cutting compiled to wasm; a page
  and a little JavaScript for the browser's asynchronous APIs.
* **W2** — everything in JavaScript: the protocol (postcard, COBS) and the gate rewritten.
* **W3** — a desktop application (Tauri, Electron): no Chromium limit, but an installation.

**The I/O loop** (`oc-probe`'s `Client` blocks on `std::io::Read + Write`, impossible on a page's main thread):

* an asynchronous client in Rust (`wasm-bindgen-futures`, an async transport trait);
* **an I/O-free core** in wasm (encode a request, push received bytes, return decoded messages), the asynchronous
  loop in JavaScript.

**What the web flasher accepts:**

* the ELF only: D-016's gate applies as it is, the image to write follows from the `PT_LOAD` segments;
* the HEX only: what `cargo xtask hex` publishes, but no structural check beyond addresses;
* **both**, the HEX with reduced checks ([R2](#r2)).

**How a module reaches its bootloader** ([R3](#r3)):

* the PROGRAM button;
* the probe's restart request (D-029), which needs a session in the page's protocol;
* a line rate of 134 baud set on the port, Teensyduino's gesture, which needs no session.

## 3. Decision

**W1 with an I/O-free core**, in three crates (D-003):

* **`oc-image`**: `xtask`'s gate moved as it was (`xtask::validate` re-exports it), the flash image taken from the
  `PT_LOAD` segments, and the reading of an Intel HEX file with its boot header check ([R2](#r2));
* **`oc-halfkay`**: the cutting into HalfKay reports, pure and tested on the host; sending them stays with the
  transport;
* **`oc-web`**: the `wasm-bindgen` bindings. `oc-probe` puts its command line (`serialport`, `clap`, `png`, `toml`)
  behind a default `cli` feature, so `oc-web` reuses its rendering without an operating-system dependency.

**The page** (`web/`) has no JavaScript build tool. `cargo xtask web` compiles `oc-web` for
`wasm32-unknown-unknown`, runs the `wasm-bindgen` command line (its version checked against `Cargo.lock`) and copies
the static files into `dist/web/`. It is written for a user who is not a developer; the command-line equivalent of
each function sits in a "For developers" box ([R1](#r1)).

**HalfKay**, as `teensy_loader_cli` does it for `TEENSY40` ([R1](#r1), `crates/oc-halfkay/src/lib.rs`):

* reports of a 64-byte header (a 24-bit little-endian address relative to `0x6000_0000`) and 1 024 bytes of data,
  no report identifier;
* erased blocks skipped, except the first, whose write erases the chip;
* 45 s allowed to each of the first five reports, for the erase;
* the boot request (address `0xFF_FFFF`) retried like a block, and the page waits for HalfKay to leave the bus.

**What is flashed** ([R2](#r2)):

* an ELF passes D-016's full gate; it stays the recommended format;
* an Intel HEX passes reduced checks: syntax, checksums, the end record, every byte in the application flash and
  written once, and the boot header the ROM reads (FCB, IVT, boot data; `crates/oc-image/src/boot.rs`);
* the page says when the checks are reduced, shows the SHA-256 of the file (the one `cargo xtask flash` prints),
  and asks for an explicit confirmation.

**The probe's answers** ([R4](#r4)): the page matches them to its requests by their order, as `oc-probe` does. A
request that fails (no answer in time, a refusal, a capture not whole) leaves the session out of step: the requests
sent after it fail with it, and the next one sends a hello first and drops every answer before its reply. A
capture is drawn only if its eight pages come in order.

**Reaching the bootloader** ([R3](#r3)): the probe's restart request when the module speaks the page's protocol;
otherwise, or when the request is refused, the port opened at 134 baud.

`cargo xtask flash` stays the developers' reference path ([R1](#r1)).

## 4. Why

* **W1 rather than W2.** W2 means two implementations of the protocol and the gate to keep in agreement.
* **W1 rather than W3.** W3 needs an installation, which is what the page is meant to avoid.
* **An I/O-free core rather than an asynchronous client in Rust.** The code that decides what goes on the wire is
  then the code the command-line tools and the firmware already test (`crates/oc-web/src/lib.rs`).
* **The ELF and the HEX rather than the ELF only** ([R2](#r2)). The HEX is CI's artefact (D-016, D-017) and the
  format of Teensyduino, the Teensy Loader and the other O&C firmwares (Phazerville). Its reduced checks are said,
  not hidden; the ELF keeps the full gate.
* **The boot header checked on the HEX rather than addresses alone** ([R2](#r2)). The header is common to every
  Teensy 4.0 firmware, and is the one structure a HEX still carries.
* **`teensy_loader_cli`'s timings rather than shorter ones** ([R1](#r1)). A 5 s erase wait on the first block failed
  on the module ("Failed to write the report").
* **The 134 baud fallback rather than the PROGRAM button** ([R3](#r3)). Without a session, *Install* only waited for
  the button; a line rate restarts a module whatever its probe protocol.

## 5. What would change our mind

* Web Serial or WebHID dropped from Chromium, or real use coming mostly from Firefox or Safari: W3.
* The I/O-free core forcing a non-trivial session logic (retries, synchronisation) to be duplicated in JavaScript:
  an asynchronous client in Rust shared with `oc-probe`.
* A HEX from Teensyduino or Phazerville wrongly refused by the boot header check: loosen the check, do not bypass
  it ([R2](#r2)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-17: initial decision (proposed)

* W1, an I/O-free core in wasm, flashing from the ELF only, in the three crates `oc-image`, `oc-halfkay` and
  `oc-web`; `oc-probe`'s command line behind a `cli` feature; `cargo xtask web` builds `dist/web/`.
* Status `proposed`, pending a full flash and a probe session from Chrome on the module: WebHID against HalfKay had
  never been tried.
* Signals then: HalfKay refusing WebHID's reports would keep flashing in `xtask` and the page a probe only; releases
  carrying only the HEX would make the page accept it.

<a id="r1"></a>

### R1 — 2026-11-17: tried on the module, adopted

* From Chrome (macOS) on `localhost`, the probe conforms: connection, screen capture (continuous too), profile,
  sample stream, output A held at 1 000 mV (multimeter) then released.
* The restart into the bootloader by the probe works. HalfKay's descriptor (read with `ioreg`) has no report
  identifier and a 1 088-byte output report, which the page sends.
* Three differences with `teensy_loader_cli`, fixed: 45 s for each of the first five blocks instead of 5 s for the
  first; erased blocks skipped, except the first; the boot request retried, and the page waits for HalfKay to leave.
* A full install from the page then succeeded. Chrome serves a stale `app.js` from its cache after `cargo xtask web`:
  reload without cache.
* The page is rewritten for a non-developer, with a "For developers" box.
* Status `adopted`. The signal "HalfKay refuses WebHID's reports" is obsolete.

<a id="r2"></a>

### R2 — 2026-11-17: the HEX accepted, with reduced checks

* The page accepts an Intel HEX too, in the same pull request, as field 5 of R0 foresaw.
* Checks: syntax (records 00 to 05), checksums, the end record (a truncated download), every byte in
  `FLEXSPI_BASE`..`RESERVED_FLASH_START`, no address written twice, and the boot header (FCB at `0x6000_0000`, IVT at
  `0x6000_1000`, boot data starting at `0x6000_0000` and no larger than the application flash).
* `oc-image` reads the HEX and checks the header on the flash image; a single entry point recognises the format.
  `FlashImage` carries the format, digest, entry point and warnings instead of ELF facts.
* Tried: CI's HEX installed from the page on the module. The real HEX of `cargo xtask hex` gives the same flash
  image as its ELF, byte for byte (`real_firmware_hex_reads_as_its_elf_when_present`). A Teensyduino HEX was not
  tried.
* The signal "releases carrying only the HEX" is obsolete.

<a id="r3"></a>

### R3 — 2026-12-06: the restart at 134 baud (recorded on consolidation)

* Recorded on consolidation of a change of 2026-11-25 (`e4df940`) made without a revision of this entry.
* Cause: the probe protocol's version check (D-029), with the protocol bumps of D-046. A module on a firmware of
  another protocol refused the page's `Hello`; the page dropped the port, and *Install* only waited for PROGRAM.
* The page now keeps the port picked, says the module speaks another protocol, and *Install* restarts it by opening
  that port (or one allowed earlier) at 134 baud, the rate the firmware already honoured
  (`crates/oc-firmware/src/usb.rs`). A refused restart request falls back the same way. `d73c4b4` shows the refusal
  in bold red.

<a id="r4"></a>

### R4 — 2026-12-06: back in step after a failed request

* The page matched each answer to the oldest request waiting. A request given up after its timeout, or refused
  before its last answer, left answers that the next requests took as theirs, for the rest of the session.
  `oc-probe` opens a session per command and never met it.
* Now: a hello resynchronises the session after any failed request (field 3), and a capture must bring its pages
  0 to 7 in order. What cut the captures was a loss below the browser, avoided by pacing the module's probe
  port: D-029 [R9](D-029-live-probe.md#r9).
