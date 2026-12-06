# D-030 — Graphics primitives in `oc-core` (`gfx`) and a demonstration applet

| | |
|---|---|
| **Identifier** | D-030 |
| **Date** | 2026-12-06 (last revision, [R6](#r6)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `288db18` (this entry, plan); implementation in step 5 (lots 5a to 5d), closed on 2026-11-17; revisions: see [R1](#r1) to [R6](#r6) |
| **Relations** | extends D-009 (framebuffer, text by columns, font as a parameter); adds an applet to D-021; keeps D-005 (no floating point in drawing); measured through D-029; the scroll bar shared with D-032 and D-037; the pictograms of D-046; the demo's guide under D-063 |

## 1. Context

The applets drew with `embedded-graphics` (lines, rectangles) and `oc_core::text` (text). The musical applets to come
would need an interface vocabulary: knobs, values, curves, sequencer patterns. The screens of Squares-and-Circles
(S&C, `squares-and-circles/`, a capture of 2026-11-17) were taken as the reference for what a 128 × 64 screen can
show. A demonstration applet was wanted that tries fonts, knobs and simulated curves, and draws out useful
primitives.

Two constraints came from step 3:

* drawing counts within the tick (D-023, option C+) and is measured (`cargo probe stats`, stage `render`);
* text by columns (D-009) showed that writing whole bytes in the page layout far outperforms placing pixel by
  pixel.

Needs that appeared later:

* every shape must be able to invert what it covers ([R1](#r1));
* `embedded-graphics` no longer needed at run time once `gfx` and `text` were in place ([R3](#r3));
* a control first written inside one applet is wanted by another ([R5](#r5)).

## 2. Options considered

**Where the primitives live:**

* **G1** — a module `oc_core::gfx` of functions on `FrameBuffer`: bases and composed controls, tested on the host,
  shared by every applet;
* **G2** — each applet draws with `embedded-graphics`, with no common layer: nothing to write, but each applet
  redoes its controls and pays for pixel-by-pixel drawing.

**Lines and circles** ([R1](#r1)):

* through `embedded-graphics`, as long as measurement does not justify better;
* written in `gfx`.

**Trigonometry** (a knob's needle, a Euclidean ring):

* floating point (the Cortex-M7 has an FPU);
* an integer sine table.

**The demonstration applet:**

* in the menu, always;
* behind a build feature.

**`embedded-graphics` in `oc-core`** ([R3](#r3)):

* a run-time dependency, `FrameBuffer` a `DrawTarget`;
* a test dependency only, the reference the primitives are checked against.

## 3. Decision

**G1**, the whole catalogue in the first version, and the demonstration applet `GFX DEMO` always in the menu, on the
three backends.

**Bases** (`oc_core::gfx`):

* Straight shapes (horizontal and vertical lines, rectangles, inverted areas, dotted lines) write whole framebuffer
  bytes through masks and light the same pixels as `embedded-graphics`.
* Lines and circles are written in `gfx` too (Bresenham, midpoint circle, disc in horizontal lines), so that every
  shape can invert what it covers (`Ink::Invert`); each point is inked once, so inverting twice restores the image
  ([R1](#r1)).
* Trigonometry is integer: a sine in 1/256 of a turn (`gfx::trig`).

**Controls**, built on the bases and on `text`, in `gfx::controls`, `gfx::plots` (`Area`), `gfx::patterns` and
`gfx::pictogram` ([R2](#r2), [R6](#r6)). A value over a range is a `Ratio`. `gfx` keeps what several applets use; a
control first written in an applet moves there when a second one needs it ([R5](#r5)).

**`embedded-graphics`** is a test dependency of `oc-core` only ([R3](#r3)):

* `oc-core` has its own `gfx::Point`, `text::Alignment`, `text::Baseline`, and `Ink` as the text's colour (on, off,
  inverted);
* `FrameBuffer` does not implement `DrawTarget`; tests and benches draw the reference through an adapter,
  `tests/common/mod.rs` (`Reference`);
* an applet that wanted `embedded-graphics` would add it behind a feature, with a `DrawTarget` for `FrameBuffer`.

**Benchmark** ([R4](#r4)): `benches/graphics.rs` compares each primitive with `embedded-graphics`, and times the
demo's pages.

**`GFX DEMO`**: five pages that show the catalogue and serve as drawing loads to measure; its outputs carry the
simulated signals ([R2](#r2)). Pages, controls and outputs are in its guide,
`crates/oc-core/src/apps/gfx_demo/README.md`.

## 4. Why

* **G1 rather than G2.** Shared controls are written and tested once, and straight shapes written as bytes cost far
  less than pixel-by-pixel drawing ([R4](#r4)).
* **Lines and circles in `gfx` rather than through `embedded-graphics`** ([R1](#r1)). `embedded-graphics` cannot
  invert what it covers, which a needle over a lit area needs.
* **Integer trigonometry rather than floating point.** No floating point in `oc-core` (D-005).
* **The demo in the menu rather than behind a feature.** Like `DIAGNOSTIC` and `SCOPE`, on the three backends: a
  showcase of the primitives and a measuring bench.
* **`embedded-graphics` for tests only rather than at run time** ([R3](#r3)). Once `gfx` and `text` covered every
  use, it only added code to the firmware; as a reference it still checks that our shapes light the right pixels.
* **Five pages rather than four** ([R2](#r2)). The sequencer and the tuner did not fit together under the title
  bar (128 × 53 usable pixels).

## 5. What would change our mind

* A primitive that costs too much of the tick on the module (`render` per page): a dedicated fast path, as for
  text, or drawing spread over several ticks. Arbitrary lines stay pixel by pixel on both sides; that is the one
  shape with nothing gained ([R4](#r4)).
* A control that two applets want differently: it becomes configurable or goes back into the applet.
* A need for antialiased or grey-level rendering: out of reach of a monochrome screen, not to be imitated.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-17: initial decision

* G1, with a rule: a base writes whole bytes when the shape allows (straight lines, rectangles, inverted area), and
  relies on `embedded-graphics` otherwise (arbitrary line, circle) until measurement justifies better.
* Integer trigonometry (a sine table).
* A catalogue drawn from the S&C capture: bases; controls (knob, selector, value box, caption over a value, bars,
  bipolar bar); curves (scope trace, min / max waveform, polyline, histogram, graduated scale with a needle);
  sequencer (row of steps, dots, Euclidean ring, one-octave keyboard); layout (title bar with a page indicator).
* A four-page demo applet in the menu, always, left encoder for the page, right for the value. Inspiration only:
  S&C's drawing code is not in the repository, its API (MIT) only consulted.
* The lot plan: `git show bbc914f:docs/plan/etape-5-gfx.md`.

<a id="r1"></a>

### R1 — 2026-11-17 (lot 5a): lines and circles written here, to be able to invert

* The arbitrary line and the circle, planned through `embedded-graphics`, are written in `gfx` (Bresenham, midpoint
  circle, disc in horizontal lines), so that every shape can invert what it covers.
* Each point is inked once; inverting twice restores the image (tested).
* Straight shapes (`fill_rect`, `hline`, `vline`, `rect`) write bytes through masks and light the same pixels as
  `embedded-graphics` (tested, edges and clipping included).
* Integer sine in 1/256 of a turn, within one unit of the real sine (`tests/trig.rs`).

<a id="r2"></a>

### R2 — 2026-11-17 (lots 5b and 5c): five pages, simulated outputs

* Five pages instead of four: fonts, knobs, curves, sequencer, meters.
* The outputs carry the simulated signals (A the LFO, B the Euclidean gate, C the first knob, D the tuner's
  needle), so a scope on the module follows them.
* `AppId::Gfx` last, so that a startup applet saved before it still reads back (a serialised enum).
* Controls in `gfx::controls`, `gfx::plots` (`Area`), `gfx::patterns`, values over a range through `Ratio`;
  `polyline` inks each shared point once.
* Reference screens `gfx_*.scn`, one per page; drawing cost per page on the host 1.5 to 3.1 µs (criterion,
  indicative), the order of `DIAGNOSTIC` (2.6 µs).

<a id="r3"></a>

### R3 — 2026-11-17: `embedded-graphics` becomes a test dependency

* `oc-core` no longer depends on it at run time: `gfx::Point`, `text::Alignment`, `text::Baseline` and `Ink` take
  its place; the menu's and `SETUP`'s highlight bands and the save message's frame go through `gfx`; the
  `settings-stress` test firmware writes through `text::draw`.
* `FrameBuffer` no longer implements `DrawTarget`; the reference is drawn through `tests/common/mod.rs`
  (`Reference`); shape comparisons became integration tests (`tests/gfx.rs`).
* Firmware effect (`cargo xtask size`): `.text` 114,932 → 113,980 bytes (−952), `.rodata` 25,872 → 25,536 (−336).
  `embedded-graphics` is no longer built for the firmware, the simulator or the Rack module.

<a id="r4"></a>

### R4 — 2026-11-17 (step 5 closed): a benchmark for graphics

* `benches/graphics.rs` gathers every comparison with `embedded-graphics`, as pairs (`embedded_graphics`,
  `oc_core`), and the demo's pages; `benches/engine.rs` no longer depends on `embedded-graphics`. Criterion's HTML
  reports enabled (`html_reports`).
* Clean measurement on the host, indicative: a 5×8 text screen 13.29 → 1.32 µs; a 100 × 40 filled rectangle
  3.69 → 0.041 µs; a 100 × 40 outline 357 → 51 ns; a radius-10 circle 432 → 205 ns, disc 491 → 274 ns; 16 fanned
  lines 6.14 → 4.98 µs.
* Arbitrary lines stay pixel by pixel on both sides (about × 1.2): the one shape with nothing gained, of no
  consequence while no page draws many.
* Step 5 closed: `GFX DEMO`'s pages checked by eye on the module, the curves page at 105 µs of drawing, periods
  unchanged (`docs/plan/avancement/etape-5.md`).

<a id="r5"></a>

### R5 — 2026-11-19: the scroll bar becomes a control

* `RATCHET`'s scroll bar (D-032), a private method of the applet, is needed by `SUPERSAW` too (settings on two
  pages). It moves to `gfx::controls::scroll_bar`, the same drawing to the pixel (`RATCHET`'s reference screens
  unchanged), tested by property in `tests/gfx.rs`.

<a id="r6"></a>

### R6 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found when the entry moved to English:

* `gfx` grew past the R0 catalogue without a revision here: list layout primitives and a window-sized scroll bar
  (`row_highlight`, `scroll_track`, `scroll_window`, 2026-11-22), the instance marks (`instance_marks`, D-046,
  2026-11-24), and a fourth module, `gfx::pictogram`, the routing page's signal pictograms (D-046, revision of
  2026-12-06).
* `AppId::Gfx` is no longer last ([R2](#r2)): every later applet comes after it. The startup applet that made the
  order matter left `Settings` with D-060 (D-028, revision of 2026-12-05); the index still keys the probe's
  requests (`AppId::from_index`).
* `GFX DEMO` sits in the menu's `TOOLS` column (D-021, revision of 2026-11-26). Since D-063 its guide marks it as a
  development tool that may be removed.
