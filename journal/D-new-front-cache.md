# D-new-front-cache — A cache for the screen in front, rebuilt by whoever finds it empty

| | |
|---|---|
| **Identifier** | D-new-front-cache |
| **Date** | 2026-12-18 |
| **Author** | Pascal Havé |
| **Status** | proposed |
| **Commits** | branch `screensaver`: this entry, `oc_core::cache` |
| **Relations** | its first user, the screensaver of D-new-screensaver; the engine in a `static`, the stack and the memory budget of D-038; the arena of D-062, for buffers too large for this one |

## 1. Context

The screensaver of D-new-screensaver draws a frame in several ticks, a band each, so that no tick outlasts a period
of the loop. Each band recomputed what the bands before it had already found: the paths of the flames, walked from
their foot every time. Keeping that between two ticks needs memory that lives across ticks.

The applet and the screen state are rebuilt or replaced at will, and every `Instance` is as large as the largest
applet (D-038): a few hundred bytes added to one is paid by all. What the screensaver wants kept is volatile: wrong
or lost, it is recomputed, and nothing has to survive a change of screen.

The same need may come to others: an applet whose rendering repeats work from one frame to the next.

## 2. Options considered

**Where the memory lives**:

* **A. In the screensaver's own state** (`Screen::Screensaver`): `Screen` grows by as much for every screen.
* **B. In the arena** (D-062): 256 KiB, leased whole to one instance, in the OCRAM; the screensaver would take it
  from the applet that holds it.
* **C. One block in the engine, for the screen in front**: an enum of each user's part, held by the engine, taken
  over by whichever user asks.

**Its size**:

* 4 KiB, room for a future user's buffers;
* 2 KiB, what the screensaver needs with a margin.

## 3. Decision

Left to settle: the screensaver's measurements on the module, with and without what it keeps there, before the
branch lands. Proposed:

* **C**: `oc_core::cache::Cache`, a field of `Engine`, an enum with one variant per user and `Empty`; a user asks
  for its part (`Cache::screensaver`), which resets the block when it held another's;
* its size bounded by `cache::BUDGET`, 2 KiB, checked at compile time;
* the engine empties it on reset; otherwise it keeps what the last user left until another takes it over;
* a user never relies on what it holds for correctness: whatever it finds there, it draws the same.

## 4. Why

* **C rather than A**: the block is shared by whoever is in front, so its cost is paid once, not by every screen.
* **C rather than B**: the arena belongs to the instance that leased it; the screensaver taking it would make the
  applet behind lose its buffer.
* **2 KiB rather than 4 KiB**: the screensaver needs about 0.8 to 1.3 KiB; the DTCM's last bank has the room
  without growing the TCM split (D-038), and a larger budget can follow a user that needs it.

## 5. What would change our mind

* An applet wanting more than 2 KiB of such data: raise the budget, or send it to the arena.
* The cache found not to pay its way on the module: the screensaver's measurements with and without it.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-18

Initial decision, proposed: a block of 2 KiB in the engine for the screen in front, its first user the
screensaver's paths of flames.
