# D-070 — A screensaver drawn a step a tick, nothing set aside for it while it is off

| | |
|---|---|
| **Identifier** | D-070 |
| **Date** | 2026-12-21 (last revision, [R-new-idle-start](#r-new-idle-start)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `screensaver`: this entry, `oc_core::screensaver` (its `scene`), `Screen::Screensaver`, `ButtonEvents::touched`, `MockDisplay::shown`, `Request::StartScreensaver`; branch `saver-half` ([R2](#r2)): the fire's field by blocks, a loaded tick's step put off, the trials in `docs/screensaver/`; branch `panel-fixes` ([R3](#r3)): a turn of an encoder stops it; branch `screensaver-auto` ([R-new-idle-start](#r-new-idle-start)): it starts by itself after a delay without a touch of the panel |
| **Relations** | a line of the global page of D-054 ([R6](D-054-global-settings-page.md#r6)); the engine's one drawing a tick of D-023 (option C+); the frame copied into the mailbox and sent by the audio interrupt of D-033; the stack, the memory budget and the release profile of D-038; the button chord and the swallowed press of D-021; the render cache of D-071, its first user; its delay a line of `SETUP` (D-026, [R-new-saver-line](D-026-system-settings-screen.md#r-new-saver-line)), kept in the settings (D-028, [R-new-format-seven](D-028-settings-persistence.md#r-new-format-seven)) |

## 1. Context

An OLED wears where its pixels stay lit. A prototype in Python, outside the repository, drew a screensaver for the
128 × 64 panel: a close-up of the bottom of the still's gourd, a glass arc whose centre is above the screen, the
liquid boiling inside it, flames licking it from under. It measured the wear over its loop: no pixel lit all the
time, none more than 74 % of it, none longer than 1.4 s in a row.

It was asked to integrate it:

* started by hand, from a line of the global page (D-054), or from the host (`cargo probe screensaver`,
  protocol 16), refused like the global page while the settings or the wizard hold a draft;
* started by itself too, after a time without a touch of the panel, the time set in `SETUP`
  ([R-new-idle-start](#r-new-idle-start));
* stopped by a press of any button, and by a turn of an encoder ([R3](#r3));
* the usual screen suspended meanwhile;
* no memory set aside for it while it is off;
* no tick of the loop outlasting its period of 1 ms, whatever the applets playing behind it.

What it costs was measured on the host (`cargo bench -p oc-core --bench graphics -- screensaver`, 2026-12-17): a
whole frame 212 µs, against 2 µs for the global page. The engine draws in the loop (D-023), the audio interrupt only
sends the frame (D-033): a long drawing delays the inputs' next reading and the applets' next update, never the
outputs already published. On the module, the first integration's band of sixteen rows took 1.3 ms on average and
2.2 ms at most, 20 to 35 times its cost on the host: ticks were late by up to 1.3 ms.

Once a frame was split into 49 steps, its heaviest took 0.45 ms on the module under four `SUPERSAW`, about half the
period: an applet's heavy update landing on that step could still overrun. Cheaper ways to draw the fire were then
tried on the module, each picked while the screensaver runs, and weighed by eye against what each saves
(`docs/screensaver/`, "Évolutions"; [R2](#r2)).

## 2. Options considered

**Where it lives:**

* **a screen of the engine (`Screen::Screensaver`)**, beside the global page, the applets playing on behind it;
* an applet in a slot.

**What it keeps:**

* **its state in the variant of `Screen`**: the frame's rank, the step done next, the time waited (8 bytes);
* **what a frame's steps hand each other in the engine's render cache** (D-071): the flames' paths,
  a band's field of fire;
* every pixel computed again for each band, the fire's field of a band on the stack;
* a field of its own for the whole screen (8 KiB in `u8`), or tables of the scene's constants in `.rodata`.

**Its arithmetic:**

* **integers**: positions in Q8, sines and unit vectors in Q14, a sine by polynomial, a table of 256 sines built on
  the stack for a band the liquid reaches; the prototype's random draws a hash of their seed;
* `f32`, as the prototype.

**How the fire's field is computed:**

* a value per pixel, each disc's sum at its centre;
* each disc stamped or not by a coin toss each frame, twice as heavy;
* the dither of the fire white noise, drawn again each frame, rather than the moving Bayer matrix;
* points sprinkled at random in each disc, neither summed nor thresholded;
* **a value per block of 2 × 2 pixels**, at the block's centre, spread over its four pixels before the band is
  drawn.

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

**When it starts by itself** ([R-new-idle-start](#r-new-idle-start)):

* never: by hand or from the host only;
* **after a delay without a touch of the panel, from an applet's own screen or the boot's notice only**: the
  applet's screen comes back on waking, as after a start by hand;
* from an applet's own screen alone, the notice included among the pages it waits on;
* from any screen, the page it covers remembered and shown again on waking.

**What a touch of the panel is** ([R-new-idle-start](#r-new-idle-start)):

* **any button down, held or going down, and any detent of either encoder**;
* a button's press alone, a button held down for a minute counting as untouched;
* the CV and trigger inputs, or the probe's requests, too.

**Where the time is counted** ([R-new-idle-start](#r-new-idle-start)):

* **in the engine, from the ticks' elapsed time**, the clock every backend already gives it;
* in each backend, from its own clock.

**The delay** ([R-new-idle-start](#r-new-idle-start)):

* **a few named values, `OFF` then 1, 2, 5, 10, 30 and 60 minutes, `OFF` by default**, a line of `SETUP` kept with
  the settings;
* any number of minutes, a step a detent;
* a fixed delay, always on.

**Its pace:** **twenty frames a second, each the pure function of its rank in a loop of 480 (24 s)**; the engine's
render interval.

**A tick already loaded** when its step comes:

* the step done all the same;
* the frame's first step on the tick after a frame is due rather than on that tick;
* **the step put off to the next tick when the tick has already used half its period**, the frame late by as much.

## 3. Decision

**A screen of the engine** (`Screen::Screensaver`, `oc_core::screensaver`), started by `SCREENSAVER` on the global
page (D-054, [R6](D-054-global-settings-page.md#r6)), by the host's `Request::StartScreensaver`
(protocol 16), which the engine refuses as busy while the settings screen or the calibration wizard is open, or by
itself after a delay without a touch of the panel (below, [R-new-idle-start](#r-new-idle-start)). The
applets play on behind it, their inputs and outputs live; the panel's controls reach none of them.

**The scene** is the prototype's, ported in integers, a frame a pure function of its rank in a loop of 480 frames at
twenty a second. Every frequency is a whole number of turns over the loop, so the last frame leads into the first.
Its constants (tongues of flame, bubble sites, sparks) are drawn from a hash of their seed when needed, never stored.
Three departures from the prototype: along a flame's path, a disc of four pixels or more is stamped one step in
three, one of two pixels or more one step in two, each as heavy as the discs it stands for; the fire's field is
computed a block of 2 × 2 pixels at a time, a disc's value at the block's centre (a disc at least a pixel in
radius), spread over the block's four pixels before the band is drawn, so that its outline moves by two pixels where
the prototype's moved by one ([R2](#r2)); the prototype's glint on the wall, which its liquid covered, is gone. The outline and
the dither are still read pixel by pixel.

**What it keeps** is its state in the variant of `Screen`, 8 bytes in the engine, and what a frame's steps hand
each other in the engine's render cache (D-071), 1 596 bytes shared with whichever screen uses it
next: each flame's path as far as the bands below followed it, and the fire's field of the band under way (6 rows
of 130 cells, a block's value in one of its cells until the band is drawn). Every frame's first step rebuilds
both. A band's liquid terms and a table of 256 sines live on the
stack while its pixels are drawn; the deepest path of the stack is unchanged (D-038).

**A step a tick.** When a frame is due (every 50 ms of the ticks' time, one late frame drawn at once, any more
dropped rather than caught up), each tick does the frame's next step into the framebuffer: first the frame's
preparation, then each of sixteen bands of four rows, from the bottom up, its fire stamped over two ticks, a half of
the tongues each, then its pixels drawn in a third. The tick of the 49th sends the frame, as the engine sends any
other; one tick of the 50 between two frames is left. The screensaver draws at its own pace, whatever the render
interval. A band writes every pixel of its rows and none outside them, so a frame needs no clearing.

**A loaded tick puts its step off** ([R2](#r2)). A step runs only if the tick, by the time it
comes, has used less than half its period (`Clock::now_micros` since the tick began: the inputs taken in and the
applets updated); otherwise the next tick does it, and the frame is late by a tick. The tick left between two frames takes up one such delay; more make the frame late, and the next ones catch up
on their own spare tick, the screensaver dropping a frame rather than owing more than two. Under a load that never
leaves half a period, the screensaver holds its frame and the loop keeps its period.

**Its drawing is compiled at the size profile**, in `oc_core::screensaver::scene`, private to the screensaver;
each step is a function that is not inlined, so that none adds its frame to the loop's.

**A host shows the frame last presented.** `MockDisplay` keeps a copy of the frame at each `present`
(`MockDisplay::shown`); the simulator and Rack show that copy. The module's panel already shows only what the engine
presented, through the mailbox. The probe's capture of the screen reads it the same way, through
`Display::copy_shown`: the mailbox's frame on the module, the copy on a host.

**Any button going down stops it** (`ButtonEvents::touched`, the debounced press of any of the four), and the applet
shows again. That press does nothing else: the engine swallows it, so neither its release, nor its long press, nor
`up`'s or `down`'s action reaches the applet (D-021), nor is it half of a chord with the other of `up` and `down`
pressed while it is held. The chord stops it too. **So does a turn of either encoder** ([R3](#r3)),
the rest of that turn swallowed with it: the encoders reach the applet once they have been still for
`WAKE_QUIET_MICROS` (150 ms), their pace counted afresh.

**It starts by itself** ([R-new-idle-start](#r-new-idle-start)) once the panel has gone untouched for the delay
`SETUP`'s `SCR SAVER` sets (D-026, [R-new-saver-line](D-026-system-settings-screen.md#r-new-saver-line)): `OFF`, the
default, or 1, 2, 5, 10, 30 or 60 minutes (`settings::ScreensaverDelay`), kept in the settings (D-028). The engine
counts the time since the panel was last touched in the ticks' elapsed time (`idle_micros`, 4 bytes of the engine): a
touch is any button down, held or going down, or any detent of either encoder, read as they come from the backend,
before any page or the screensaver swallows them; neither the CV and trigger inputs nor the probe count. Once the delay
has passed, it starts the screensaver only over an applet's own screen (`Screen::App`, the applet's editor or submenu
included, which the applet keeps) or the notice of older formats the boot shows (`Screen::Notice`, D-076), which waking
dismisses as `LATER` does; over any other page of the engine (the menu, `GLOBAL`, `SETUP`, the wizard, the routing page,
`PATCHES` and its name editor, the shared sources, `VERSION`) it waits until the page is left, a left click that is
itself a touch. A host's action (an applet chosen, a patch loaded, from the probe or VCV Rack's menu) neither wakes it
nor counts as a touch. Waking is as after a start by hand, the press or the turn swallowed, and the applet's screen is
back as it was. The time starts afresh after the boot splash and after `Engine::reset`, and while the screensaver shows
it keeps counting, without effect.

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
  draws over several ticks (D-071), not to it. The 8 bytes stay in `Screen`: they are state, which a
  cache another user may reset must not hold.
* **Integers rather than `f32`.** Every backend draws the same pixels, so the golden screens and the wear test hold
  everywhere; and `core` has no square root of `f32`, which the scene needs throughout.
* **A step a tick rather than a band.** Measured on the module (2026-12-17 and 18): a band of sixteen rows a tick,
  2.2 ms at most; eight rows, 1.1 ms; sixteen bands of four rows, 0.9 ms, the stamping of the fire about nine tenths
  of the costliest; that stamping split over two ticks before the tick that draws, 0.43 ms. The preparation's tick
  takes the flames' paths off the first band's. Bands of unequal heights were left: the split already keeps the
  heaviest tick under half the period.
* **The field by blocks of 2 × 2 rather than by pixel.** Measured on the module under four `SUPERSAW` with noise on
  CV1 and CV2 (2026-12-18, 40 s each, in one session): the heaviest step 384 µs against 466 µs, `render` 167 µs on
  average against 185 µs, for about 400 bytes of `.text` once the bands' seams are kept exact; on the panel, the flames look as they did, their outline stepping by two pixels
  where it leans. Once split, the stamping is no longer most of the heaviest step: with no disc stamped at all it
  stays at 299 µs, the paths and the band's drawing the rest. The coin toss saved as much (386 µs) but broke the
  flames into pieces that jump from frame to frame; the particles (376 µs) lost the flames' shape; the white-noise
  dither saved nothing and made the fire grainy. None of them changed the ITCM by more than 40 bytes.
* **A loaded tick's step put off rather than done or started a tick later.** An applet's heavy update can come at
  any step of a frame: starting the frame a tick later only moves the step it lands on. Half the period is what a
  step is split to stay under; the screensaver is not critical, and a frame a few milliseconds late does not show.
  The engine sees only its own tick: on the module, the inputs' sampling before it, and after it the parameters
  prepared for the audio interrupt or an applet started from the host, are not counted, and a step may still share
  a period with them.
* **The size profile rather than `opt-level = 3`.** Under four `SUPERSAW` with noise on CV1 and CV2, the heaviest
  step took 454 µs at the size profile, 434 µs in `oc-dsp` at `opt-level = 3`; the size profile saves 2.9 KiB of
  ITCM. Split over enough ticks, the drawing needs no more speed.
* **The frame last presented rather than the framebuffer after each tick.** The framebuffer holds a frame partly drawn
  for most of the ticks while a frame is under way; once rotated or shifted (`SETUP`), it is garbled until its
  last band. The module never shows it; neither should a host.
* **Any button going down rather than its action.** `up` and `down` act on their release, the chord's half before; the
  press itself is the first sign of a hand on the panel.
* **A turn of an encoder too rather than the buttons alone** ([R3](#r3)). On the module, a hand
  that reaches for the panel turns an encoder as often as it presses a button, and a screensaver that stays while
  the encoders turn looks hung. The turn that wakes it is swallowed, as the press is: a setting changed behind the
  screensaver would be changed unseen. A hand turns a few detents over tens of milliseconds: swallowing the
  waking tick's alone let the rest of the turn through, accelerated; 150 ms of stillness ends a turn without
  delaying a deliberate one.
* **After a delay rather than by hand alone** ([R-new-idle-start](#r-new-idle-start)). Asked for: a module left
  playing for an hour wears its panel on whatever the applet shows, and a hand that reaches for the panel is what
  says someone is looking. `OFF` by default rather than a delay: nothing changes for a module whose settings say
  nothing of it, in particular after the update.
* **From an applet's screen only rather than from any page** ([R-new-idle-start](#r-new-idle-start)). Waking then
  comes back to the applet, as it already does: nothing else needs remembering, no page's draft (`SETUP`, the
  wizard, a patch name) is left half done under the screensaver, and the host's start keeps its refusal over them.
  A page is left by a click, which starts the count again.
* **The boot's notice too rather than the pages alone** ([R-new-idle-start](#r-new-idle-start)). It opens with no
  hand near the panel, at every power-up while anything stored is older, and holds no draft: a module powered with
  no one at it would keep it lit for good, the wear the screensaver is for. The review found it.
* **A host's action not a touch rather than one** ([R-new-idle-start](#r-new-idle-start)). Asked for: the panel
  alone counts. A host that changes the applet behind the screensaver is not looking at the panel; VCV Rack's own
  panel, its buttons and knobs, goes through the controls and counts.
* **A button held counts as a touch rather than its press alone** ([R-new-idle-start](#r-new-idle-start)). A hand
  holding a switch (`CONTOUR`'s gate by hand) is using the panel; the screensaver starting under it would also take
  the button from the applet.
* **The panel alone rather than the inputs or the probe** ([R-new-idle-start](#r-new-idle-start)). A patch plays
  its inputs all the time: they would keep it off forever; the probe's requests are a host's, not a hand on the
  panel.
* **In the engine rather than in each backend** ([R-new-idle-start](#r-new-idle-start)). The ticks' elapsed time is
  what the engine already counts the screensaver's frames and a turn's quiet in, the same on every backend: the
  simulators and VCV Rack have it with no code of their own, and the tests drive it with the mock clock.
* **A few named delays rather than any number of minutes** ([R-new-idle-start](#r-new-idle-start)). Six steps cover
  a minute to an hour; a list of names the right encoder steps through stops at either end (D-069).
* **Twenty frames a second rather than the render interval.** The scene was designed and measured at that rate; its
  loop then closes at a whole number of frames.

## 5. What would change our mind

* The module's `render` (`cargo probe stats`, `TESTING.md` 9.3t) near the loop's period on the heaviest step, under
  a heavier patch than four `SUPERSAW`: more ticks to stamp a band, past the 50 between two frames, or bands of
  unequal heights.
* The ITCM running short (D-038): the screensaver costs 10.1 KiB of `.text` in `cargo xtask size`'s estimate
  (2026-12-18).
* Frames put off often enough to show, under a patch whose ticks often use half the period: a smaller step.
* The loop's period overrun on a tick that draws a step, by work the engine does not see (parameters prepared after
  the tick, an applet started from the host): the backend's own time counted from the loop's start.
* A page left open long enough to wear the panel: start over pages too, the page remembered and shown again on
  waking ([R-new-idle-start](#r-new-idle-start)).
* A faulty switch held down for good keeping the screensaver off: count a button's press alone.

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
render cache (D-071), and the disc of a flame of two pixels or more is stamped one step in two or three.
The drawing, moved to `oc-dsp` while it was being made faster, is back in `oc-core` at the size profile. The host
can start it (`Request::StartScreensaver`, protocol 16). Under four `SUPERSAW`, the heaviest tick is 497 µs and the
loop's period at most 1 011 µs, as without the screensaver.

<a id="r2"></a>

### R2 — 2026-12-18: the fire's field by blocks, a loaded tick's step put off

Four cheaper ways to draw the fire were tried on the module and on the panel: a coin toss per disc, a white-noise
dither, particles, a field by blocks of 2 × 2 pixels. The blocks are kept: the heaviest step falls from 466 to
385–390 µs, the flames look as they did. A step now runs only on a tick that has used less than half its period, else on the
next one. The trials, their measurements and the computation are explained in `docs/screensaver/`.

<a id="r3"></a>

### R3 — 2026-12-18: a turn of an encoder stops it

Used on the module, a turn of an encoder left the screensaver on, which looked hung: the signal of field 5 that a
turn should wake the panel. A turn of either encoder now stops it as a button's press does, and does nothing else:
the rest of the turn is swallowed until the encoders have been still for 150 ms (`WAKE_QUIET_MICROS`), their pace
counted afresh. The review found the first draft, which swallowed the waking tick's detents alone, let a turn's
later detents through. Tests: `a_turn_of_either_encoder_stops_it_and_does_nothing_else`,
`a_turn_of_several_detents_that_stops_it_does_nothing_else` in `crates/oc-core/tests/screensaver.rs`.

<a id="r-new-idle-start"></a>

### R-new-idle-start — 2026-12-21: it starts by itself after a delay

* Asked for: the screensaver starts by itself after a time without a touch of the panel, the time set in `SETUP`;
  the signal of field 5, "a start after a time without a touch, asked for later", now taken.
* `SETUP` gains `SCR SAVER` (D-026), `OFF` by default, then 1, 2, 5, 10, 30 or 60 minutes, kept in the settings,
  whose format becomes 7 (D-028, D-077).
* The engine counts, in the ticks' elapsed time, how long the panel has gone untouched: any button down, held or
  going down, or a detent of either encoder; not the inputs, not the probe. Past the delay, over an applet's own
  screen or the boot's notice only, it starts `Screen::Screensaver`, as `SCREENSAVER` does; waking is unchanged,
  and dismisses the notice as `LATER` does.
* Rejected: from any page, the page remembered (a draft half done under it, and the host's refusal over `SETUP`
  to keep); a button's press alone (a hand holding a switch); any number of minutes; a host's action as a touch.
* The review of the change found the boot's notice, a page that opens with no hand near the panel, keeping the
  screensaver off for good on a module with an older patch: it starts over the notice too. It also asked for a
  test of the count after `Engine::reset` and of the line driven through `SETUP`, both added.
* Tests: `crates/oc-core/tests/screensaver.rs`, `it_starts_after_the_delay_and_not_before`,
  `any_touch_of_the_panel_starts_the_count_again`, `the_inputs_and_the_probe_are_no_touch`,
  `it_never_starts_over_a_page`, `started_by_itself_it_wakes_to_the_applet`, `off_never_starts_it`,
  `the_boot_splash_starts_the_count`, `the_delay_is_off_until_set_then_a_few_minutes`,
  `chosen_in_setup_and_saved_it_starts_by_itself`, `over_the_boot_notice_it_starts_and_wakes_to_the_applet`,
  `after_a_reset_the_count_starts_again`.
