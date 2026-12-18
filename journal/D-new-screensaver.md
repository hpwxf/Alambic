# D-new-screensaver — A screensaver drawn a step a tick, nothing set aside for it while it is off

| | |
|---|---|
| **Identifier** | D-new-screensaver |
| **Date** | 2026-12-17 |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `screensaver`: this entry, `oc_core::screensaver` (its `scene`), `Screen::Screensaver`, `ButtonEvents::touched`, `MockDisplay::shown`, `Request::StartScreensaver` |
| **Relations** | a line of the global page of D-054 ([R-new-saver](D-054-global-settings-page.md#r-new-saver)); the engine's one drawing a tick of D-023 (option C+); the frame copied into the mailbox and sent by the audio interrupt of D-033; the stack, the memory budget and the release profile of D-038; the button chord and the swallowed press of D-021; the render cache of D-new-render-cache, its first user |

## 1. Context

An OLED wears where its pixels stay lit. A prototype in Python, outside the repository, drew a screensaver for the
128 × 64 panel: a close-up of the bottom of the still's gourd, a glass arc whose centre is above the screen, the
liquid boiling inside it, flames licking it from under. It measured the wear over its loop: no pixel lit all the
time, none more than 74 % of it, none longer than 1.4 s in a row.

It was asked to integrate it:

* started by hand for now, from a line of the global page (D-054), or from the host (`cargo probe screensaver`,
  protocol 16), refused like the global page while the settings or the wizard hold a draft;
* stopped by a press of any button;
* the usual screen suspended meanwhile;
* no memory set aside for it while it is off;
* no tick of the loop outlasting its period of 1 ms, whatever the applets playing behind it.

What it costs was measured on the host (`cargo bench -p oc-core --bench graphics -- screensaver`, 2026-12-17): a
whole frame 212 µs, against 2 µs for the global page. The engine draws in the loop (D-023), the audio interrupt only
sends the frame (D-033): a long drawing delays the inputs' next reading and the applets' next update, never the
outputs already published. On the module, the first integration's band of sixteen rows took 1.3 ms on average and
2.2 ms at most, 20 to 35 times its cost on the host: ticks were late by up to 1.3 ms.

## 2. Options considered

**Where it lives:**

* **a screen of the engine (`Screen::Screensaver`)**, beside the global page, the applets playing on behind it;
* an applet in a slot.

**What it keeps:**

* **its state in the variant of `Screen`**: the frame's rank, the step done next, the time waited (8 bytes);
* **what a frame's steps hand each other in the engine's render cache** (D-new-render-cache): the flames' paths,
  a band's field of fire;
* every pixel computed again for each band, the fire's field of a band on the stack;
* a field of its own for the whole screen (8 KiB in `u8`), or tables of the scene's constants in `.rodata`.

**Its arithmetic:**

* **integers**: positions in Q8, sines and unit vectors in Q14, a sine by polynomial, a table of 256 sines built on
  the stack for a band the liquid reaches; the prototype's random draws a hash of their seed;
* `f32`, as the prototype.

**What a tick draws:**

* a whole frame in one tick;
* a band of sixteen rows a tick, the frame sent whole after its fourth;
* a band of eight rows a tick;
* **a step a tick, 49 of them a frame**: the frame prepared, then each of sixteen bands of four rows, from the
  bottom up, its fire stamped over two ticks and its pixels drawn in a third;
* bands of unequal heights, thin where the fire is dense.

**Where its drawing is compiled:**

* in `oc-dsp`, at `opt-level = 3`, as the code the release profile compiles for speed (D-038);
* **in `oc-core`, at the size profile**, beside the screen's state.

**What a host shows** (the simulator, Rack, the browser):

* the framebuffer after each tick, a frame partly drawn included;
* **the frame last presented** (`MockDisplay::shown`), as the module's panel shows the frame copied into its mailbox.

**What stops it:**

* **any button going down** (`ButtonEvents::touched`), the press doing nothing else;
* a button's action (`pressed`), which for `up` and `down` fires on their release;
* a turn of an encoder too.

**Its pace:** **twenty frames a second, each the pure function of its rank in a loop of 480 (24 s)**; the engine's
render interval.

## 3. Decision

**A screen of the engine** (`Screen::Screensaver`, `oc_core::screensaver`), started by `SCREENSAVER` on the global
page (D-054, [R-new-saver](D-054-global-settings-page.md#r-new-saver)), or by the host's `Request::StartScreensaver`
(protocol 16), which the engine refuses as busy while the settings screen or the calibration wizard is open. The
applets play on behind it, their inputs and outputs live; the panel's controls reach none of them.

**The scene** is the prototype's, ported in integers, a frame a pure function of its rank in a loop of 480 frames at
twenty a second. Every frequency is a whole number of turns over the loop, so the last frame leads into the first.
Its constants (tongues of flame, bubble sites, sparks) are drawn from a hash of their seed when needed, never stored.
Two departures from the prototype, neither visible on the panel: along a flame's path, a disc of four pixels or more
is stamped one step in three, one of two pixels or more one step in two, each as heavy as the discs it stands for;
the prototype's glint on the wall, which its liquid covered, is gone.

**What it keeps** is its state in the variant of `Screen`, 8 bytes in the engine, and what a frame's steps hand
each other in the engine's render cache (D-new-render-cache), 1 596 bytes shared with whichever screen uses it
next: each flame's path as far as the bands below followed it, and the fire's field of the band under way (6 rows
of 130 cells). Every frame's first step rebuilds both. A band's liquid terms and a table of 256 sines live on the
stack while its pixels are drawn; the deepest path of the stack is unchanged (D-038).

**A step a tick.** When a frame is due (every 50 ms of the ticks' time, one late frame drawn at once, any more
dropped rather than caught up), each tick does the frame's next step into the framebuffer: first the frame's
preparation, then each of sixteen bands of four rows, from the bottom up, its fire stamped over two ticks, a half of
the tongues each, then its pixels drawn in a third. The tick of the 49th sends the frame, as the engine sends any
other; one tick of the 50 between two frames is left. The screensaver draws at its own pace, whatever the render
interval. A band writes every pixel of its rows and none outside them, so a frame needs no clearing.

**Its drawing is compiled at the size profile**, in `oc_core::screensaver::scene`, private to the screensaver;
each step is a function that is not inlined, so that none adds its frame to the loop's.

**A host shows the frame last presented.** `MockDisplay` keeps a copy of the frame at each `present`
(`MockDisplay::shown`); the simulator and Rack show that copy. The module's panel already shows only what the engine
presented, through the mailbox. The probe's capture of the screen reads it the same way, through
`Display::copy_shown`: the mailbox's frame on the module, the copy on a host.

**Any button going down stops it** (`ButtonEvents::touched`, the debounced press of any of the four), and the applet
shows again. That press does nothing else: the engine swallows it, so neither its release, nor its long press, nor
`up`'s or `down`'s action reaches the applet (D-021), nor is it half of a chord with the other of `up` and `down`
pressed while it is held. The chord stops it too. The encoders' turns stop nothing.

**`cargo xtask size` ranks it among the applets** in its estimate of `.text` per applet (D-038), marked
`screensaver`: the functions of a module of `oc_core` or `oc_dsp` whose name begins with `screensaver`, so that a
second one shows without a list to keep.

**No pixel stays lit** over the loop (`crates/oc-core/tests/screensaver.rs`): the fire's dither moves every frame and
stops short of its four highest thresholds, the flames' feet drift, the wall is two rows of dashes running opposite
ways, the gourd sways by ±4 pixels across and ±3 up and down.

## 4. Why

* **A screen of the engine rather than an applet.** An applet would take a slot and its outputs; the screensaver
  belongs to the panel, like the global page it starts from, and the applets must play on behind it.
* **Its state in `Screen` and the render cache rather than a buffer of its own.** Asked for: nothing set aside
  while it is off. The variant overlaps every other screen's, and the 8 bytes are all a frame needs to start from,
  since a frame is a pure function of its rank. The render cache is the one block it adds to the engine (1 596
  bytes of `ENGINE`'s 8 952); the screensaver is its only user today, but the block belongs to whichever screen
  draws over several ticks (D-new-render-cache), not to it. The 8 bytes stay in `Screen`: they are state, which a
  cache another user may reset must not hold.
* **Integers rather than `f32`.** Every backend draws the same pixels, so the golden screens and the wear test hold
  everywhere; and `core` has no square root of `f32`, which the scene needs throughout.
* **A step a tick rather than a band.** Measured on the module (2026-12-17 and 18): a band of sixteen rows a tick,
  2.2 ms at most; eight rows, 1.1 ms; sixteen bands of four rows, 0.9 ms, the stamping of the fire about nine tenths
  of the costliest; that stamping split over two ticks before the tick that draws, 0.43 ms. The preparation's tick
  takes the flames' paths off the first band's. Bands of unequal heights were left: the split already keeps the
  heaviest tick under half the period.
* **The size profile rather than `opt-level = 3`.** Under four `SUPERSAW` with noise on CV1 and CV2, the heaviest
  step took 454 µs at the size profile, 434 µs in `oc-dsp` at `opt-level = 3`; the size profile saves 2.9 KiB of
  ITCM. Split over enough ticks, the drawing needs no more speed.
* **The frame last presented rather than the framebuffer after each tick.** The framebuffer holds a frame partly drawn
  for most of the ticks while a frame is under way; once rotated or shifted (`SETUP`), it is garbled until its
  last band. The module never shows it; neither should a host.
* **Any button going down rather than its action.** `up` and `down` act on their release, the chord's half before; the
  press itself is the first sign of a hand on the panel. The encoders were left out, as asked: a button.
* **Twenty frames a second rather than the render interval.** The scene was designed and measured at that rate; its
  loop then closes at a whole number of frames.

## 5. What would change our mind

* The module's `render` (`cargo probe stats`, `TESTING.md` 9.3t) near the loop's period on the heaviest step, under
  a heavier patch than four `SUPERSAW`: more ticks to stamp a band, past the 50 between two frames, or bands of
  unequal heights.
* The ITCM running short (D-038): the screensaver costs 10.1 KiB of `.text` in `cargo xtask size`'s estimate
  (2026-12-18).
* A start after a time without a touch, asked for later: the engine counts the time since the last press and starts
  the same screen.
* Use showing that a turn of an encoder should wake the panel.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-17: the initial decision

The screensaver of the prototype ported to `oc_core::screensaver`, a screen of the engine started from the global
page, stopped by any button going down, drawn a band of sixteen rows a tick, its state 8 bytes in `Screen`; hosts
show the frame last presented.

<a id="r1"></a>

### R1 — 2026-12-18: a step a tick, under the loop's period

Measured on the module, a band of sixteen rows took up to 2.2 ms, past the loop's period. A frame is now drawn in 49
steps, a tick each: its preparation, then sixteen bands of four rows, each band's fire stamped over two ticks and its
pixels drawn in a third. The flames' paths and a band's field of fire are handed from step to step in the engine's
render cache (D-new-render-cache), and the disc of a flame of two pixels or more is stamped one step in two or three.
The drawing, moved to `oc-dsp` while it was being made faster, is back in `oc-core` at the size profile. The host
can start it (`Request::StartScreensaver`, protocol 16). Under four `SUPERSAW`, the heaviest tick is 497 µs and the
loop's period at most 1 011 µs, as without the screensaver.
