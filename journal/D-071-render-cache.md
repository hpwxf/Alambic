# D-071 — A render cache, handing a frame's drawing on from one tick to the next

| | |
|---|---|
| **Identifier** | D-071 |
| **Date** | 2026-12-20 (last revision, [R-new-page-trace](#r-new-page-trace)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `screensaver`: this entry, `oc_core::render_cache`; [R1](#r1) and [R2](#r2): branch `weave-lean`; [R-new-page-trace](#r-new-page-trace): branch `shared-sources`, step 28 |
| **Relations** | its first user, the screensaver of D-070; the applet in front, `WEAVE` first ([D-073](D-073-weave.md)), and the submenu of its inputs (D-035); the engine in a `static`, the stack and the memory budget of D-038; the arena of D-062, for buffers too large for this one |

## 1. Context

The screensaver of D-070 draws a frame over several ticks, a step each, so that no tick outlasts a
period of the loop. Each step recomputed what the steps before it had already found: the paths of the flames,
walked from their foot every time; a band's fire, needed by the step that draws it, could not be stamped in an
earlier one. Handing that on between two ticks needs memory that lives across ticks, for the time of a frame.

The applet and the screen state are rebuilt or replaced at will, and every `Instance` is as large as the largest
applet (D-038): a few hundred bytes added to one is paid by all. What the screensaver hands on is volatile: each
frame computes it anew in its first step, and nothing has to survive the frame or a change of screen.

The same need may come to others: a screen whose drawing is too long for one tick, or repeats work from one frame
to the next.

## 2. Options considered

**Where the memory lives**:

* **A. In the screensaver's own state** (`Screen::Screensaver`): `Screen` grows by as much for every screen.
* **B. In the arena** (D-062): 256 KiB, leased whole to one instance, in the OCRAM; the screensaver would take it
  from the applet that holds it.
* **C. One block in the engine, for the drawing of the screen in front**: an enum of each user's part, held by the
  engine, taken over by whichever user asks.

**Its size**:

* 4 KiB, room for a future user's buffers;
* 2 KiB, what the screensaver needs with a margin.

## 3. Decision

* **C**: `oc_core::render_cache::RenderCache`, a field of `Engine`, an enum with one variant per user and
  `Empty`; a user asks for its part (`RenderCache::screensaver`), which resets the block when it held another's;
* only the drawing of the screen in front uses it: never the audio interrupt, nor an applet's `update`;
* its size bounded by `render_cache::BUDGET`, 2 KiB, checked at compile time;
* the engine empties it on reset; otherwise it keeps what the last user left until another takes it over;
* a user that finds the block another's resets it (`RenderCache::screensaver` does, to the screensaver's empty
  part); one that finds its own part reuses from it only what it knows to be valid: data that never changes, or
  data marked with what it was computed for (a frame's rank, a table ready), which it checks before reading. Its
  part may come from an earlier session of the same screen, the engine emptying the block only on reset; within a
  frame, a user's steps hand each other their results through it;
* the applet in front is a user ([R1](#r1)): `App::render` and
  `App::render_with_memory` receive the cache, the host lending the engine's, and an applet with nothing to keep
  leaves it; one part per applet, whichever instance is in front, so that its mark says which instance's drawing it
  holds, or all it was computed from;
* the submenu of an input is another ([R-new-page-trace](#r-new-page-trace)), one part for every applet's, marked with
  the parameter whose signal it holds and the rank of its last column; the host draws it in place of the applet's screen,
  which is then neither prepared nor drawn (D-036, [R-new-host-page](D-036-cv-modulation-module.md#r-new-host-page));
* the applet in front may prepare its frame a step a tick ([R2](#r2)): from the tick a frame
  is due, the engine calls `App::prepare` once a tick until it says the frame ready, at most `MAX_PREPARE_TICKS`
  (8) times, then draws; `App::render` draws a whole frame however far the preparation got; ready by default; its
  steps timed as drawing; a preparation left behind when another screen comes in front of the applet's, which then
  keeps its own pace (the screensaver's steps put off on a loaded tick).

## 4. Why

* **C rather than A**: the block is shared by whoever is in front, so its cost is paid once, not by every screen.
* **C rather than B**: the arena belongs to the instance that leased it; the screensaver taking it would make the
  applet behind lose its buffer.
* **2 KiB rather than 4 KiB**: the screensaver keeps there its flames' paths and a band's field of fire (6 rows of
  130 cells); the DTCM's last bank has the room without growing the TCM split (D-038), and a larger budget, up to
  4 KiB, can follow a user that needs it.
* **Measured on the module** (2026-12-18, eight bands a frame, a light patch): the paths kept took a band's render
  from 704 to 629 µs on average (a table of sines kept there too, 619 µs, went back to the stack to leave the
  field its room); it is also what lets a band's fire be stamped over two ticks before the tick that draws it,
  which brought the heaviest step of a frame to 454 µs under four `SUPERSAW` (D-070).

## 5. What would change our mind

* A user's content found reused when no longer valid: a stricter rule, such as the block emptied at every change
  of screen.
* A user wanting more than 4 KiB of such data: send it to the arena.
* A second user in front with the screensaver's frame under way, such as a toast drawn over it: each user's part
  would then need a block of its own.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-18

Initial decision: a block of 2 KiB in the engine for the drawing of the screen in front, reset by a user that finds
it another's, reused by its user only where it knows the content valid; its first user the screensaver's paths of
flames and a band's field of fire.

<a id="r1"></a>

### R1 — 2026-12-18: the applet in front a user

* `WEAVE` kept the layout of its steps' screen in its own state, 168 bytes that made it the largest applet, every
  instance as large (D-038), for what only its drawing in front reads. `App::render` now receives the render cache,
  the host lending the engine's; an applet that has nothing to keep there leaves it. `WEAVE`'s part, its layout and
  all it was laid out from, serves whichever of its instances is in front, and is laid out anew when another's, or
  anything it was laid out from, is drawn ([D-073](D-073-weave.md)).
* The cache passed to `App::render` itself rather than to a method of its own beside it: a drawing without the
  cache would have had to lay out on the stack, and the stack is counted at an applet's deepest method whatever
  calls it; one method less in every applet's table too.

<a id="r2"></a>

### R2 — 2026-12-18: the applet in front prepares its frame a step a tick

* Four `WEAVE` on one clock, their groups starting on the same tick, took 717 µs to update on that tick; a frame that
  had to lay `WEAVE`'s steps out again took 350 µs; the two together, once in 90 s, made a tick of 1 058 µs
  ([D-073](D-073-weave.md)). The screensaver already drew a frame over several ticks (D-070); the applet in
  front may now prepare its frame the same way, in its part of the cache, before the tick that draws it.
* A step a tick through `App::prepare`, rather than `App::render` drawing part of a frame and saying whether it is
  whole as the screensaver does: an applet's drawing stays one call, its preparation computes only what the cache
  keeps, and a frame is never sent half drawn. Bounded, so that a preparation that what it is prepared from keeps
  undoing (a setting moved on every tick) delays its frame by 8 ms at most, drawn then by `App::render` whole.
* Left behind on a change of screen: counted on, it drew the screensaver's first step on the tick it came, however
  loaded, against D-070's rule.

<a id="r-new-page-trace"></a>

### R-new-page-trace — 2026-12-20: the signal of an input's page

* The submenu of an input draws its signal over the last four seconds (D-035), 52 columns of 4 bytes, which only the
  drawing in front reads. In the submenu's state they would have been in every instance.
* The first part that is not computed from the applet's state: what it holds cannot be found again once it is lost, so a
  trace starts anew after another user of the cache: the screensaver, `WEAVE`'s steps, the page of another input. The menu,
  the routing, the global settings and the page of a cell use none of it. The readings of the column
  under way are taken on every tick in the applet's own state, for a frame may come less often than a pulse lasts.
