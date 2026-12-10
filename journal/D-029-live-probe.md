# D-029 — Live probe: profiling in the core, a second, binary USB CDC port, the host tool `oc-probe`

| | |
|---|---|
| **Identifier** | D-029 |
| **Date** | 2026-12-10 (last revision, [R12](#r12)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `706410a` (this entry, proposed); `1a7d0c6` (3b1, profiling), `5528472` (3b2, protocol), `18a6cb4` → `22fb58a` (3b3, firmware), `d5365bb` (3b4, host tool), `1c11495` → `6f51553` (3b5, measurements, adopted); revisions: see [R1](#r1) to [R7](#r7); [R8](#r8): the entry `de94f20`, the code `fd605d7` (branch `module-feedback`), the inbox `ec3ca82`; [R9](#r9): see that revision; [R10](#r10), [R11](#r11): the fix of issue #82 and its review; [R12](#r12): the fix of issue #83 (branch `probe-session`) |
| **Relations** | revises D-002 (one more capability on `Clock`), D-003 (two more crates), D-011 (two CDC ports, no `imxrt-log`); serves D-023 (lot 3b's measurement); touches D-016 (restart into the bootloader without the button); the client reused in the browser by D-031; the audio interrupt's stages from D-033; requests added by D-043, D-045, D-046, D-050 and later |

## 1. Context

The module's host diagnostics were a text log on USB CDC (`imxrt-log`, D-011): one-way lines, one per second. Lot 3b
had to measure the real cost of an OLED frame and the loop's jitter (D-023). The planned method (GPIO and
oscilloscope, `docs/audio/synthese-audio-sur-ornament-and-crime.md` § 13) needed two probes, free pins and reading
by eye.

What was asked: a richer interface to capture fine information at run time, usable for profiling too, as a tool of
the project, working both ways (sending commands, receiving information) while the module runs.

Constraints:

* no UART (D-011);
* no SWD probe reachable on the Teensy 4.0;
* a cooperative loop with no executor (D-008);
* `oc-core` stays `no_std` and free of `unsafe`.

Needs that appeared later:

* the first lines of the log, written at boot, never reached the host ([R5](#r5));
* the periodic log lines repeated what the probe gives ([R6](#r6));
* a browser on macOS lost the end of any burst longer than about 900 bytes ([R9](#r9));
* a port the host lists without USB identifiers could be another board's, which 134 baud restarts ([R10](#r10)).

## 2. Options considered

**Transport:**

* **T1** — two CDC ports on one composite USB device: the first keeps the text log (readable by `screen` or `cat`),
  the second carries a binary protocol for the host tool.
* **T2** — one port, everything framed: the log becomes a message type; the host tool becomes mandatory.
* **T3** — one port, text commands: a mini-shell; simple, fragile for streams and histograms.

**Encoding:**

* `postcard` (already used, D-028) with the COBS framing it provides (`to_slice_cobs`, `CobsAccumulator`);
* `postcard-rpc`: its server needs an Embassy executor or asynchronous I/O.

**USB stack:**

* `usb-device` + `usbd-serial` on `imxrt-usbd`, the crates `imxrt-log` already pulled in;
* `imxrt-log`, which owns the USB peripheral and cannot share it.

**Time measurement:**

* the Cortex-M7 cycle counter (DWT `CYCCNT`, 600 MHz, 32 bits, about 7 s before wrapping): a read costs a few
  cycles, resolution 1.7 ns;
* the microsecond clock alone.

**Presence in the image:**

* always built;
* behind a feature, like `settings-stress`.

**Where the host tool lives:**

* new crates `oc-protocol` and `oc-probe`;
* an `xtask` subcommand.

**Which ports the tool opens without being named one** ([R10](#r10), [R11](#r11)): the options and the choice are
D-016's (field 2, "Which ports the restart opens"), since the restart into the bootloader is where a wrong port
does harm; the probe's search follows the same rule.

**Fine counter on a clock without one** ([R1](#r1)):

* derived from `now_micros`;
* zero, leaving the profile empty.

**When the log port sends** ([R5](#r5)):

* as soon as the host has configured the device;
* only once a program has opened the port (DTR raised).

**What the log carries** ([R6](#r6)):

* periodic lines (heartbeat, profile, input extents) and events;
* the boot and events only.

**How fast the probe port sends** ([R9](#r9)):

* a packet whenever the endpoint is free, as fast as the loop polls;
* a budget of bytes per loop period;
* a reply cut into pieces the host asks for one by one (a screen page per request).

**What a hello of another version does to an open session** ([R12](#r12)):

* nothing but its refusal, the session left open;
* the session closed as when the host leaves, the replies queued dropped;
* the session ended, the replies queued kept.

**How the host tool comes back in step after a request left without its whole answer** ([R12](#r12)):

* draining the port for a while;
* a request number carried by every message;
* a hello, every answer dropped up to its own.

## 3. Decision

**T1**, `postcard` + COBS, `usb-device` + `usbd-serial`, DWT `CYCCNT`, the probe **always built**, in two new
crates.

**Profiling** (`oc_core::profile`):

* Named stages are timed in fine counts, with min / max / mean / count statistics and a histogram of the loop
  period, tested on the host.
* The engine times its own stages; a backend adds what happens outside it (sampling, publishing, USB, the audio
  interrupt, the CV conversions' age), through `Engine::profile_mut` ([R7](#r7)).
* The fine time comes from `Clock::fine_count` and `fine_per_micro`, **zero by default** ([R1](#r1)): the firmware
  plugs in `CYCCNT`; a clock without a fine counter leaves the profile empty. Only the module measures.
* The profile is reset at the end of the splash screen ([R1](#r1)).

**Protocol and server** (`oc-protocol`, `no_std`, `forbid(unsafe_code)`):

* the messages both ways, their framing, and a protocol version (`oc_protocol::VERSION`), bumped whenever the
  messages change;
* the server (`server.rs`), generic over the `Engine` and tested against `mock_engine` ([R2](#r2));
* every request that changes behaviour goes through the engine (`Engine::force_output`, `Engine::raw_codes`, the
  applets' model), so the three backends could serve it and it is tested once;
* a reply is never dropped ([R8](#r8)): a request waits in the server's inbox until the outgoing queue has room for
  the largest answer (`REPLY_ROOM`); a stream sample, which may be lost, is queued only if it leaves that room; the
  firmware reads a USB packet only when the inbox can keep it, which holds the host back;
* a hello of another protocol version is refused and ends a session already open, as closing does but keeping the
  replies queued ([R12](#r12)); a state sent in pieces (D-050) is kept for the target its first piece named only;
* a backend closes the session when the host leaves if `Server::needs_close`: a session open, or a host heard since
  the last close ([R12](#r12)), so that a refused hello's replies are not read by the next host.

**Firmware** ([R2](#r2), [R5](#r5), [R6](#r6)):

* `crates/oc-firmware/src/usb.rs` wires a composite device with two `CdcAcmClass`, "Alambic log" and
  "Alambic probe"; the `Server` lives in a `ConstStaticCell`, off the stack.
* Each port sends only once DTR is raised; the log's lines wait in a 4 KiB queue.
* The probe port sends at most 256 bytes a loop period (`PROBE_BYTES_PER_TICK`, [R9](#r9)), 256 KB/s: a screen
  capture leaves in about 5 ms, a stream at every tick (about 50 KB/s) keeps its 1,000 samples a second. The log
  port is not paced.
* The log carries the boot and events (settings loaded or saved, errors, restart), no periodic line.
* Restart into the bootloader: a `SET_LINE_CODING` at 134 baud on either port makes the firmware execute
  `bkpt #251` outside secure mode (`reboot.rs`, its own `unsafe` module); on a locked chip the probe answers
  `Unsupported`. The mechanism is documented in `usb.rs` and `reboot.rs`.

**Host tool** (`oc-probe`, [R3](#r3)):

* a `Client` generic over `Read + Write`, which finds the probe port by sending a hello to each candidate: a port
  with the module's USB identifiers on a single device, never one the host lists without them unless the user names
  it (`--port`, [R10](#r10), [R11](#r11); why: D-016, field 4); a request left without its whole answer (a timeout, a
  port failure, an answer of another shape) makes the next one send a frame delimiter and a hello first and drop every
  answer up to the hello's, the late ones included, as the browser page does ([R9](#r9), [R12](#r12));
* the measurements of the hardware checklist as pure functions (`oc_probe::measure`, [R4](#r4));
* the command line, behind its `cli` feature ([R7](#r7)), with the alias `cargo probe`; its commands are listed in
  `docs/agents/tools.md` and by `cargo probe --help`;
* `serialport` without `libudev`, which reads the USB identifiers from `/sys/class/tty` on Linux instead
  ([R10](#r10)).

## 4. Why

* **T1 rather than T2.** The log stays readable without any tool; the costs of the second port were measured
  small ([R4](#r4)). The switch to T2 is kept as a signal (field 5).
* **T1 rather than T3.** Text commands are fragile for streams and histograms.
* **`postcard` + COBS rather than `postcard-rpc`.** Its server needs an executor or asynchronous I/O, which the
  cooperative loop does not have.
* **`usb-device` + `usbd-serial` rather than `imxrt-log`.** `imxrt-log` owns the USB peripheral and cannot share
  it between two ports.
* **The cycle counter rather than the microsecond clock.** A read costs a few cycles and resolves 1.7 ns.
* **Always built rather than behind a feature.** A separate debug image would change the very timings to be
  measured, and the channel does nothing while no host talks to it.
* **`oc-protocol` + `oc-probe` rather than an `xtask` subcommand.** An `xtask` subcommand would mix building and
  live instrumentation.
* **A fine counter at zero by default rather than derived from `now_micros`** ([R1](#r1)). The tests'
  `VirtualClock` advances at each read of `now_micros`; a default that read it would move every tick's time and
  change the tests and reference screens.
* **The server in `oc-protocol` rather than in the firmware** ([R2](#r2)). `oc-firmware` has no tests; the server
  is tested against `mock_engine`, and the firmware keeps only the USB wiring.
* **Sending once DTR is raised rather than on configuration** ([R5](#r5)). Lines sent before a program opened the
  port never arrived; holding them keeps the boot lines first, whenever the terminal opens.
* **The boot and events only rather than periodic lines** ([R6](#r6)). The probe gives the same figures on demand
  (`cargo probe info`, `stats`, `inputs`).
* **A budget per loop period rather than sending as fast as the loop polls** ([R9](#r9)). A burst longer than
  what the host's tty holds (about 900 bytes on macOS) loses its end when the reader wakes late, as a browser
  does; nothing on the host can recover it.
* **A budget per loop period rather than replies the host asks for piece by piece** ([R9](#r9)). Pacing covers
  every reply (a capture, an applet's description) and the stream at once, without changing the protocol.
* **256 bytes a period rather than 512 or 1,024** ([R9](#r9)). Bytes leave in packets of at most 512: 1,024 would
  send two back to back, above the 931 bytes a browser was seen to get of a burst; 512 would cross that ceiling as
  soon as the reader missed one period; 256 leaves three. A margin, not a measured maximum.
* **The session ended, the replies queued kept, rather than left open or closed** ([R12](#r12)). Left open, the new
  host's requests were served in a layout it does not speak and the first host's outputs stayed forced. Closed, the
  queues dropped would take replies already owed to requests sent before the hello, which the host matches by order.
* **The host back in step by a hello rather than by draining the port** ([R12](#r12)). A drain waits a whole
  timeout and still misses a reply later than it; the module drops no reply and answers in order, so every late
  answer comes before the hello's.
* **A hello rather than a request number in every message** ([R12](#r12)). A number would change every message and
  the protocol's version for a case a hello already settles.

## 5. What would change our mind

* **Switch to T2 (one framed port)** as soon as one of these appears: USB MIDI (or another USB function) wanting
  its endpoints; a nuisance in use (two ports to tell apart). The log then becomes a message type of the protocol,
  shown by `oc-probe log`. Costs of T1 seen so far: a 141-byte configuration descriptor (no enumeration without
  `control-buffer-256`), and `oc-probe` searching for the right port. A panic message is no argument for T1: after a
  panic nothing serves USB any more, so it leaves on neither port.
* If the restart into the bootloader needed more than the documented gesture, it would leave the probe (the
  PROGRAM button suffices, D-016).
* **A need above 256 KB/s on the probe port** ([R9](#r9)): measure 512 and 768 bytes a period in a browser before
  raising the budget. Audio is not such a need: one channel at the DAC's rate (47,619 Hz, 16 bits) is 95 KB/s,
  four are 381 KB/s, and audio belongs on a USB Audio Class function (isochronous, paced by the bus, no tty on the
  host), which is the T2 signal above.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: proposed

* T1, `postcard` + COBS, `usb-device` + `usbd-serial`, DWT, always built.
* Profiling in `oc-core`, the fine counter a default capability of `Clock` derived from `now_micros`;
  `oc-protocol` and `oc-probe` as new crates; commands in the core; the restart gesture of Teensyduino (134 baud)
  to be checked against the Teensy 4 core's sources before any `unsafe`.
* Full scope for the first version (profiling, value stream, test commands, screen capture, restart).
* Status `proposed`, adopted lot by lot as D-026 to D-028.
* Signal: if the two-port USB stack cost more than a few percent of a 1 ms period when polled, or if macOS did not
  see both ports, T2 on one port.

<a id="r1"></a>

### R1 — 2026-11-16 (lot 3b1): a fine counter absent by default, a profile that starts after the splash

* `Clock::fine_count` and `fine_per_micro` are zero by default rather than derived from `now_micros` (field 4).
  `VirtualClock` provides its own fine counter, its time read without advancing it; the simulator and Rack get a
  deterministic profile that measures nothing.
* The profile is reset at the end of the splash screen, which redraws every tick (D-020).
* `Present` times only the sending (`Display::present`); the per-page detail waits for lot 3b3.
* Until the host tool, the firmware writes the profile on the USB log, two lines a second (`profile_log.rs`).
* The two arguments of the `tick=… last_us=…` log line, swapped since lot 4e, are put back in order.

<a id="r2"></a>

### R2 — 2026-11-16 (lot 3b3): the server in `oc-protocol`, the restart checked against the sources

* The probe server lives in `oc-protocol` (`server.rs`), generic over the `Engine` and tested against
  `mock_engine`: session and version, profile, sample stream, forced output, screen in eight pages, restart
  request, a close that releases the outputs. The firmware keeps the USB wiring (`usb.rs`); the byte queue
  (`queue.rs`) serves both ports.
* Commands in the core: `Engine::force_output` (ignored during the splash and by the calibration wizard; `reset`
  releases everything) and `Engine::raw_codes`. The screen capture reads the framebuffer as sent.
* USB stack: `usb-device` + `usbd-serial` on the BSP's `imxrt-usbd`, `BusAdapter::new`; a composite device with
  IAD, two `CdcAcmClass`, "Alambic log" and "Alambic probe"; the `Server` (about 4.6 KiB) in a `ConstStaticCell`.
* Restart into the bootloader checked against `teensy4/usb.c`: outside secure mode (`HW_OCOTP_CFG5 & 0x02`),
  `bkpt #251`, answered by the bootloader chip; the trigger is a `SET_LINE_CODING` at 134 baud. Both are taken over
  in `reboot.rs`, the firmware's second `unsafe` module. The secure variant (a jump into NXP's ROM) is not; the
  probe answers `Unsupported` on a locked chip.
* OLED pages: `Ssd130x::flush_page`, each page sent and timed (`Stage::Page`) through a `TimedPanel` wrapper.

<a id="r3"></a>

### R3 — 2026-11-16 (lot 3b4): the host tool, tested against the real server

* `oc-probe`: a `Client` generic over `Read + Write`, which keeps aside the samples met while waiting for a reply;
  `port` finds the probe port by a hello to each candidate; `render` shows the profile as a table, the screen as
  text (half blocks) or PNG. Commands `ports`, `info`, `stats`, `stream`, `out`, `screen`, `reboot`.
* Tests: the client against the real `oc_protocol::server` on `mock_engine`, through a loop that runs the engine
  while the host waits. They found a deadlock (waiting for a sample during a stream never returned), fixed before
  any trial on the module.
* `serialport` without `libudev`: that feature needs system headers on Linux, hence in CI; without it the port list
  may lack USB identifiers, and the tool tries every port. MPL-2.0 licence, file-level: no effect on our code.
* The screen capture undoes rotation and shift on the module, so it reads like the front panel.
* Not done: `cargo xtask flash` asking for the restart itself; `cargo probe reboot` then `cargo xtask flash` stands
  in for it.

<a id="r4"></a>

### R4 — 2026-11-17 (lot 3b5): adopted after a trial on the module

* Hardware checklist measurements in the tool (`oc_probe::measure`, pure functions tested on the host): `inputs`,
  `triggers`, `sweep` (`TESTING.md` 9.1b to 9.3b).
* Samples carry the module's clock (`Sample.micros`, protocol **version 2**): a tick does not always last 1 ms, and
  durations counted in ticks were about 5 % off.
* An output held by the probe shows on the front panel (`OUT*` in the diagnostic applet).
* The criteria of the R0 signal, seen on the TLM module (one unit, indicative values): macOS sees both ports; serving
  USB costs about 2 µs a tick on average (max about 7 µs); the 134-baud restart replaces pressing PROGRAM. T1 is kept;
  the R0 signal no longer holds, the switch to T2 noted on 2026-11-17 stays (field 5).
* What the probe measured instead of the oscilloscope: an OLED page (about 145 µs), a frame (about 1.16 ms), the
  rendering (about 0.63 ms), the sampling (about 0.29 ms), loop jitter outside rendering under about 8 µs. Detail:
  `git show 2a713a2:docs/plan/etape-3b-sonde.md`, summary in `docs/plan/avancement/etape-3.md`.

<a id="r5"></a>

### R5 — 2026-11-17: the log waits for a terminal to open the port

* The first log lines (boot, early errors) never appeared, even with `screen` opened as soon as the port showed. The
  firmware sent once the host had configured the device, before any program opened the port; what the host did
  with those bytes was not established.
* The log port now sends only when DTR is raised, like the probe port. Boot lines stay at the head of the 4 KiB
  queue; once it is full, new lines are lost.
* Still out of reach: a panic's message. Keeping it across a restart is prepared in
  issue #64, not decided.

<a id="r6"></a>

### R6 — 2026-11-17: a log of the boot and events, no periodic lines

* Removed: the heartbeat `tick=… last_us=… settings=…` (`cargo probe info` / `stats`), the two profile lines
  (`profile_log.rs`; `cargo probe stats`), the per-input extents `cvN mv=… code=…` (`cargo probe inputs`), and
  `oc_core::signal::Extent`, used only by them.
* The settings state repeated on each heartbeat (step 4) is no longer needed now that the log waits for the port to
  open.
* Recommended reading: `cat` rather than `screen`, which pushes the first lines out of its own window.
* Firmware effect: `.text` 113,980 → 107,248 bytes, `.rodata` 25,536 → 25,152 (`cargo xtask size`).

<a id="r7"></a>

### R7 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found when the entry moved to English:

* The audio interrupt is profiled: the backend records `Stage::Audio`, `Voice`, `VoiceParams`, `AudioPeriod` and
  `Frame` since D-033 (2026-11-17) and D-039, and `Stage::AdcAge` since D-055. The R0 signal "if the audio moves to
  DMA and interrupts, profiling must measure the ISR itself" was met: the named stages stayed, new ones were added.
* `oc-probe`'s command line is behind a `cli` feature since D-031 (2026-11-17), so that `oc-web` reuses the client
  without `serialport`.
* The probe serves far more than R3's commands: the applets' model (D-043), CV assignments (D-045, D-056),
  instances and routes (D-046, D-048), the patch file (D-050). The protocol version is 14. The list of commands
  is left to `docs/agents/tools.md`.

<a id="r8"></a>

### R8 — 2026-12-06: no reply dropped

* Seen on the module, in the browser page: a manual screen capture sometimes missing bands of lines, and the
  *Apps* panel, after a click on slot 1, listing every slot one place to the left (`2 ACIDITY` shown as
  `1 ACIDITY`) while the parameters below stayed those of slot 1.
* Cause: a reply that did not fit the outgoing queue (4 KiB) was dropped. The host matches replies to requests by
  their order and number, so the next request's first reply completed this one: a capture drew another message as
  a page, the list lost its first slot. Several requests served from one packet, or a stream at every tick, fill
  the queue: a capture takes 1,072 bytes, `ENTROPIC`'s description 1,277.
* Now: requests wait in an inbox (`Server::serve_waiting`) until 1,536 bytes are free (`REPLY_ROOM`, checked
  against every applet's description in `oc-protocol/tests/server.rs`); samples leave that room; the firmware reads
  a packet only when `Server::has_room_for` it. The inbox holds two high-speed USB packets (1 KiB): first 256 bytes,
  less than the packet the firmware reads whole, it left the probe and the page without any answer. The page also
  refuses a capture or a list of slots that is not whole (`Instances::is_whole`) rather than draw it.

<a id="r9"></a>

### R9 — 2026-12-06: the probe port paced

* Seen in the browser page only, never with `cargo probe screen` (30 captures out of 30): captures with the title
  band or the bottom band black, or a piece of the title drawn at the end of page 6.
* Measured in Chrome on macOS, the page's reading reproduced: a capture's 1,072 bytes, sent in one burst, arrived
  cut at 931; 2 captures out of 25 whole with Web Serial's default `bufferSize` (255), 12 with 8 KiB, 8 with
  1 MiB, none better with hardware flow control. A read never brought more than 931 bytes: the end of the burst
  was lost below the browser (the tty or the CDC driver, not told apart) before the browser read. A frame cut that way joined the next capture's
  bytes and decoded as a valid page, which explains the title at the end of page 6.
* Now: the probe port sends at most 256 bytes a loop period (`PROBE_BYTES_PER_TICK` in `usb.rs`; why 256, field
  4). Measured: 40 captures out of 40 whole with a 255-byte buffer, 40 out of 40 with 8 KiB, 40 out of 40 with a
  stream at every tick alongside (1,000 samples a second, no error); a capture takes about 5 ms.
* [R8](#r8)'s change checked apart, on an image paced but without it: 40 captures out of 40 whole, alone or with a
  stream at every tick, so the browser symptoms R8 started from most likely came from this loss, not from a full
  queue. Four or six captures asked in one write still brought 30 pages, not 32 or 48: the queue full, the server
  dropped the rest. With R8 kept, 32 and 48 every time, with or without a stream. Pacing drains the queue more
  slowly, which makes R8's room for the replies more needed, not less.
* The browser page also comes back in step after a request that failed (D-031): the next request sends a hello
  first and drops every answer before its reply.

<a id="r10"></a>

### R10 — 2026-12-09: only identified ports opened (issue #82)

* The deep review of 2026-12-09 found that every port listed without USB identifiers was a candidate, so `cargo
  xtask flash` and `cargo probe reboot` could set another Teensyduino board to 134 baud and put it in HalfKay. R3's
  premise that Linux without `libudev` lists no identifiers does not hold for `serialport` 4.10.1: it reads them from
  `/sys/class/tty` (`posix/enumerate.rs`, `read_usb_port_info`); ports without them are platform UARTs on Linux,
  every port on FreeBSD and illumos, and a device Windows cannot describe.
* Now `oc_probe::port::Candidates` sorts the ports, and `to_open` returns the module's only; with none of them and
  some unidentified, it refuses and asks for `--port`. Tested as a pure function (`crates/oc-probe/tests/port.rs`).

<a id="r11"></a>

### R11 — 2026-12-09: one device only (issue #82, review)

* The module's pair, `0x5824:0x27dd`, is shared with any Rust Teensy 4 firmware built from the embedded USB crates'
  examples or logging through `imxrt-log`. `Candidates::to_open` now also refuses, asking for `--port`, when the pair
  is on more than one device (serial numbers, or more ports than the module's two); the choice and its reason are
  D-016's ([R5](D-016-safe-flash-and-xtask.md#r5)).

<a id="r12"></a>

### R12 — 2026-12-10: a session ended by another version, the host back in step (issue #83)

* The deep review of 2026-12-09 found three gaps. A hello of another version during an open session was refused
  but left the session open: that host's next requests were served in a layout it does not speak, and the first
  host's forced outputs stayed. It now ends the session as `Server::close` does (stream stopped, outputs released, a
  state half sent forgotten), keeping the replies already queued so that they stay in order
  (`a_hello_of_another_version_ends_an_open_session`).
* `SetState` pieces begun for one applet and ended for another loaded the first's bytes into the second, which
  accepted them when both ran the same applet. The server now keeps the target of the first piece; a piece for
  another is refused (`OutOfRange`) and starts nothing (`a_state_s_pieces_reach_only_the_applet_they_began_for`).
* `oc-probe`'s `Client` had no way back after a timeout: the late reply answered the next request, a value of
  another parameter read as this one's. A request left without its whole answer now makes the next one resynchronise
  first: a hello, and every answer dropped up to the last hello owed, so that the late answer of a hello that timed
  out is not taken for the new one's (`a_late_answer_is_not_taken_for_the_next_one`,
  `a_late_hello_is_not_taken_for_the_next_answer`). Why a hello rather than draining: field 4.
* From the review of the fix: a request cut by a failed write has no frame end, so the resync's hello became its
  rest, was lost, and the count of hellos owed never came back to zero; the merged frame could even decode as a
  request. A lone frame delimiter now goes before the resync's hello
  (`a_request_cut_short_neither_swallows_the_resync_nor_acts`). The firmware closed on the host leaving only while
  in session, so a refused hello's replies waited for the next host: it now asks `Server::needs_close`
  (`another_version_is_refused`). A session ending forgets a state half sent
  (`a_state_half_sent_is_forgotten_when_its_session_ends`).
