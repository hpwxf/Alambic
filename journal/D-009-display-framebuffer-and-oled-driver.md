# D-009 — The screen: a 1 bpp framebuffer in the controller's order, an own driver, SH1106 by default

| | |
|---|---|
| **Identifier** | D-009 |
| **Date** | 2026-11-17 (last revision, [R6](#r6)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `555f492` (`framebuffer.rs`), `ec140ed` (`ssd130x.rs`, SSD1306 by default), `3f50a42` (SH1106 by default), `2deca8a` (features relayed by `xtask`); revisions: see [R1](#r1) to [R6](#r6) |
| **Relations** | the reference screens of D-013; the shared bus of D-010; the screen by pages from D-023 (option C+); the frame sent by the audio interrupt (D-033); drawing primitives and `embedded-graphics` as a test dependency in D-030 |

## 1. Context

The 128×64 monochrome OLED is the module's only visual feedback. The same screen must show in the simulator
(braille / octants) and in Rack (NanoVG). The panel's exact controller was not known: SSD1306, SSD1309 or SH1106
depending on the build.

Needs that appeared later:

* drawing and sending a whole frame in one tick took longer than the tick ([R2](#r2));
* drawing text was most of the drawing's cost ([R4](#r4)), and an applet must choose its own lettering ([R5](#r5));
* the audio interrupt owns the shared bus ([R6](#r6)).

## 2. Options considered

**The image in memory:**

* **A** — `embedded-graphics` with a `DrawTarget` per backend (`SimulatorDisplay` on the host, the `ssd1306` crate
  on the target), as the plan suggested.
* **B** — a single `FrameBuffer` of 1,024 bytes **in the controller's memory order** (pages of 8 rows, one byte = a
  column of 8 pixels), drawn in `oc-core`, pushed as is by the firmware and read byte for byte by the simulator and
  the C ABI.

**The controller driver:**

* **C** — third-party crates, `ssd1306` / `sh1106`;
* **D** — an own driver, `ssd130x`, parameterised by `Controller`, tested against a simulated bus.

**How the frame is sent:**

* whole, in the tick that drew it;
* one page per following tick ([R2](#r2));
* handed to the audio interrupt, which sends it in chunks between samples ([R6](#r6));
* only what changed since the last frame, or half pages ([R3](#r3)): examined, not taken.

**How text is drawn:**

* with `embedded-graphics`, pixel by pixel;
* column by column, a glyph's column copied into the framebuffer's bytes ([R4](#r4));
* in one fixed 5×8 font aligned on the pages, or in a font each applet chooses ([R5](#r5)).

## 3. Decision

**B** and **D**:

* `FrameBuffer` (`oc_core::framebuffer`) is 1,024 bytes in the controller's order; every backend reads the same
  bytes.
* `oc_core::text` draws text column by column (`FrameBuffer::paint_column`) in a `ColumnFont` each applet chooses
  through its `TextStyle`; `text::fonts` holds six fonts generated from `embedded-graphics`' ASCII fonts
  ([R4](#r4), [R5](#r5)). Shapes are `oc_core::gfx`'s (D-030). `embedded-graphics` is the tests' reference only.
* `oc_drivers::ssd130x` drives the panel, parameterised by `Controller`: SH1106 by default, SSD1306 and SSD1309 as
  the `ssd1306` / `ssd1309` features, relayed by `cargo xtask build|size|hex|flash --features` ([R1](#r1)).
* On the module, `present` hands the frame to the audio interrupt, which sends it in chunks between samples
  (`ssd130x::FrameStream`, the same bytes as `Ssd130x`, tested against each other). Initialisation stays blocking,
  before the interrupt starts ([R6](#r6)). The boot splash presents every tick.
* The engine still supports a paged display (`Display::page_count`, `present_page`: drawn in one tick, one page
  sent per following tick, never a half-redrawn page), but no backend uses it today; the simulator, Rack and the
  tests receive the frame in the tick that drew it ([R2](#r2)).

## 4. Why

* **B rather than A.** "128x64 1bpp in the OLED controller order, so the firmware can push it unrepacked and every
  backend reads the same bytes" (`555f492`). A single shared format is what makes the simulator's reference screens
  (D-013) representative of the module.
* **D rather than C.** The own driver "supports both OLED controllers the panel ships with; a test asserts that
  only the charge-pump and pre-charge bytes differ" (`ec140ed`), and keeps `oc-drivers` testable without depending
  on a third-party crate's API choices.
* **SH1106 by default rather than SSD1306** ([R1](#r1)). The module carries an SH1106.
* **Pages, then chunks, rather than a whole frame in a tick** ([R2](#r2), [R6](#r6)). Drawing and sending a whole
  frame took ≈ 0.63 + 1.16 ms, beyond the period. Since D-033, the bus belongs to the audio interrupt, so the
  interrupt sends the frame in pieces short enough to sit between two samples.
* **Column by column rather than pixel by pixel** ([R4](#r4)). Text took ≈ 96 % of the Diagnostic screen's drawing;
  on the module, `render` went from 645.5 to 87.8 µs, with the same pixels as `embedded-graphics`.
* **A font per applet rather than one fixed font** ([R5](#r5)). Page alignment and the 5×8 font were display choices
  of the Diagnostic, not constraints. The cost of the generality was measured small (a text screen 1.06 → 1.72 µs on
  the host).
* **Neither changed-only sending nor half pages** ([R3](#r3)). Half pages lengthen the visible transition, cost the
  bus ≈ 10 % more and shorten a worst tick that already had ≈ 540 µs of margin. Why sending only what changed was
  left aside was not recorded at the time.

## 5. What would change our mind

* A need to send the screen in less bus time (the audio period crowded by the screen's chunks): send only what
  changed since the last frame, as examined in [R3](#r3).
* A grey-level or larger panel: the "controller order" format would stop being universal.

## Open points (review of 2026-11-16)

* The `ssd1306` and `ssd1309` features are mutually exclusive, but nothing enforces it: with both, `ssd1309` wins
  silently. A `compile_error!` on the combination would cost two lines.

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (recorded on 2026-11-16)

* Options B and D, the framebuffer written by `embedded-graphics` in `oc-core`.
* SSD1306 by default, SSD1309 as a feature.
* A signal then: partial rendering (only the changed pages, or one page per ISR period, a lead of D-023) would need
  dirty-page tracking in `FrameBuffer`.

<a id="r1"></a>

### R1 — 2026-08-02: SH1106 by default (`3f50a42`)

* First trial on the module: only about 8 pixel rows seemed alive. The module carries an **SH1106** panel (132
  columns, an offset of 2, refreshed by page), not an SSD1306 in horizontal addressing.
* SH1106 becomes the default; `ssd1306` and `ssd1309` become features.
* The same commit splits SPI writes below the LPSPI's 512-byte frame ceiling (D-010). `2deca8a` relays `--features`
  through `cargo xtask build|size|hex|flash`.

<a id="r2"></a>

### R2 — 2026-11-17, lot 3c2: the frame sent one page per tick

* D-023 (option C+): drawing and sending the whole frame in the same tick cost ≈ 0.63 + 1.16 ms, beyond the period
  (lot 3b's measurement, indicative).
* `Display` gains `page_count` (1 by default) and `present_page`. The engine draws in one tick, then sends one page
  per following tick, and redraws only after the last page: no page is sent half-redrawn.
* The transition is visible: during the ≈ 8 ms of sending, the top shows the new frame and the bottom the old.
  Nothing visible on the Diagnostic, the Scope and `SETUP`.
* A one-page display (simulator, Rack, tests) receives the frame in the tick that draws it: the reference screens
  do not change. The boot splash still sends the whole frame each tick.
* The engine times each page (`Stage::Page`); `TimedPanel` becomes `PagedPanel`.

<a id="r3"></a>

### R3 — 2026-11-17: leads after lot 3c2, not committed

* **Send only what changed**: the core compares the frame with the last one sent and sends only the changed pieces,
  merging neighbours. It saves bus time and the transition, not drawing; useful mostly to D-023's option A. Not
  taken.
* **Half pages rather than pages**: ≈ 80 µs instead of ≈ 145 µs per send, over 16 ticks instead of 8. Not taken:
  the schedule is fixed, so a shorter worst tick changes neither periods, triggers nor outputs; the margin was
  already ≈ 540 µs; the bus works ≈ 10 % more; the transition grows from ≈ 8 to ≈ 16 ms out of 20; and half a page
  still exceeds option A's 60 µs period.
* **Faster text drawing**: the drawing, not the sending, set the margin of the busiest tick, and text was the
  suspect. Taken in [R4](#r4).

<a id="r4"></a>

### R4 — 2026-11-17: text drawn column by column (`oc_core::text`)

* Measured first (host, criterion): text took ≈ 96 % of the Diagnostic screen's drawing; `embedded-graphics` sets
  each glyph pixel apart.
* `oc_core::text`: `FONT_5X8` as a table of columns, each column painted at once (`FrameBuffer::paint_column`).
  Colour, alignment, baseline, multiple lines and the replacement glyph behave as in `embedded-graphics`.
* Same pixels: tests compare both drawings for every glyph, colour, alignment and position; reference screens
  unchanged. Every text goes through `text::draw`.
* Gain on the module (`53ee310`, Diagnostic, indicative): `render` 645.5 → 87.8 µs; worst tick 671 → 169 µs.

<a id="r5"></a>

### R5 — 2026-11-17: the font becomes a parameter

* Page alignment and the 5×8 font were display choices of the Diagnostic, not constraints; an applet must be able
  to choose its display.
* `ColumnFont` (width, height, spacing, baseline, columns of ⌈height / 8⌉ bytes) is part of `TextStyle`.
* `text::fonts`, generated by `tests/fonts.rs` (`UPDATE_FONTS=1 cargo test -p oc-core --test fonts`):
  `FONT_4X6`, `FONT_5X8`, `FONT_6X10`, `FONT_7X13`, `FONT_9X15`, `FONT_10X20`. The test compares the pixels with
  `embedded-graphics` and fails if the file is stale. A font no code uses does not enter the image.
* `embedded-graphics` stays the tests' reference; at run time it was removed afterwards (D-030, revision of
  2026-11-17).

<a id="r6"></a>

### R6 — 2026-11-17: the screen sent in chunks (D-033, lot 7c)

* On the module, the loop no longer sends the frame page by page: `present` hands it to the audio interrupt, which
  sends it in chunks of a few tens of bytes between two samples (`ssd130x::FrameStream`, the same bytes as
  `Ssd130x`, tested against each other).
* Initialisation stays blocking, before the interrupt.
