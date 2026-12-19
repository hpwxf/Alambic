# D-056 — CV assignments in a pool shared by the host, outside the applets' state

| | |
|---|---|
| **Identifier** | D-056 |
| **Date** | 2026-12-19 (last revision, [R-new-none-at-start](#r-new-none-at-start)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | the entry alone: `c1aefc6` (branch `assign-pool`); implementation: `05c336a` and the commits after it; revisions: see [R1](#r1) and [R2](#r2); [R-new-none-at-start](#r-new-none-at-start): branch `shared-sources`, step 28 |
| **Relations** | revises D-045 (where the shared submenu's state and the assignments live) and D-036 (the assignment submenu); relies on D-046 (instance slots) and D-048 (assigning another instance's port); touches D-049 (the freeze copies the applet); the memory budget of D-038; the protocol of D-043 |

## 1. Context

Since D-045, each applet that takes CV inputs kept a `Modulations<N>`: one cell per assignable setting (the
`Assign`, 20 bytes; the last reading, 4 bytes; the name of the port read, 8 bytes), plus the submenu (36 bytes). The
cells were reserved whether the setting had an input or not. `cargo xtask size`, which gives the size of each
applet's state (the firmware's DWARF), showed that array dominating: 420 of `ACIDITY`'s 628 bytes (12 assignable
settings), 260 of `MELODY`'s 500.

The cost does not stay in the applet. `Instance`, the enum that holds any applet, is as large as the largest: four
slots, plus the copy a freeze makes (D-049), and above all an `Instance` built on the stack under
`AppHost::select_at`, the deepest path of the loop (D-038). Every future applet with many assignable settings would
raise that worst case for all. Yet in play an applet has only a few inputs patched: the module has four CV jacks,
and the ports of other instances (D-048) do not change the order of magnitude.

At implementation, reading the pool by walking it cost measurable time on the module, and the freeze's first form
could erase assignments with a full pool ([R1](#r1)).

## 2. Options considered

**Where the assignments live:**

1. **The heap**: assignments allocated on demand. The firmware has no allocator (`.heap` reserved but unused,
   `MEMORY.md`); it would need one and `alloc` in `oc-core`, allocations in the loop (the freeze copies the applet),
   and an allocation failure that panics.
2. **Shared cells in the applet**: `Modulations` keeps at most K active entries, each with its setting's rank. A
   local change, but each applet still pays for K entries, and the limit is per applet.
3. **A pool shared by the host**: `AppHost` keeps a fixed array of entries for all instances, each entry marked with
   its instance and its setting; the applets keep only the submenu.
4. **Compacting `Assign`** (`i16` fields, no port name): a possible complement to the others, without changing the
   principle.

**How a freeze changes assignments:**

* copy the instance's entries under a separate owner at the start of the freeze, give them back on publishing;
* **an overlay of the changed cells only**, published cell by cell ([R1](#r1)).

**How a view finds an entry:**

* walk the pool for each reading;
* **a pool sorted by owner then slot, with no gap, and a slot index built per view** ([R1](#r1)).

## 3. Decision

**Option 3**, a pool shared by the host (`oc_core::modulation::pool`).

**The pool** (`AssignPool`):

* `POOL_ENTRIES` entries, 24: four instances with four entries each, plus eight for the cells a freeze changes.
* An entry holds its owner (the instance's slot, or the freeze's overlay), the setting's rank among the assignable
  ones (D-045), the `Assign`, the last reading, the number its cell gives if it gives one (D-new-shared-sources) and the
  name of the port read.
* It lives in `AppHost`, in the engine's static data (`ENGINE`): off the stack.
* **An entry exists if and only if the assignment differs from `Assign::NONE`.** A setting without an entry reads
  `Assign::NONE`; setting an assignment back to `NONE` frees its entry.
* The entries are kept **sorted by owner then slot, with no gap**: an instance's entries form a span, found by
  halving. Taking or freeing an entry moves those after it, which happens only on an edit ([R1](#r1)).

**A full pool refuses.** On the panel, the input chosen in the submenu is not taken and the submenu says `FULL`. On
the probe, `Refused::Full` (protocol 14). Outside a freeze, an existing assignment can still be changed in place or
removed: only a *new* one is refused.

**What applets see:**

* A view of the pool bound to their instance: `Assignments` to read, for `render`, `observe` and `act`;
  `AssignmentsMut` to write, for `update` ([R1](#r1) for `act`). The `App` trait receives them as arguments.
* A view builds, while walking its span (and the freeze overlay's), an index from slot to entry (`SlotIndex`, at
  most `MAX_SLOTS` = 16 slots per applet), passed by reference: each reading goes straight to its entry ([R1](#r1)).
* `Assignments::none()` is an empty view, for an applet built outside a host and for the probe describing an applet
  that is not running ([R1](#r1)).
* `assign` / `set_assign` belong to `AppHost`, which knows where the entries are.
* No applet starts with an assignment ([R-new-none-at-start](#r-new-none-at-start)): what moves a setting was put
  there by the player, or by the patch loaded.

**The submenu stays in the applet** (`AssignMenu`): it is the state of its panel. It edits a copy of the assignment
and gives it back to the pool, which may refuse it.

**The host reads the entries** on each tick, instance by instance, on the input as the instance sees it (its input
map, D-046), before its `update`.

**A replaced or removed instance** frees its entries; the new one receives its starting assignments.

**The freeze** (D-049), [R1](#r1):

* The applet's copy carries no assignments, and its entries are not copied: it reads the instance's.
* What the panel changes goes into an overlay, under an owner of its own: one entry per changed cell, removal
  included (`Assign::NONE` is kept there).
* Publishing applies the changes cell by cell and frees the overlay; aborting frees it.
* A change frees its overlay entry before taking one, so nothing is lost.
* With a full pool, **any** change during a freeze is refused, even a removal. One leaves the freeze, removes an
  assignment on the panel or the probe, then freezes again. That is what the margin of eight entries above the
  sixteen of ordinary use is for.

**Unchanged:** the probe, the CLI, the web page and the patch files keep their messages (`GetAssign`, `SetAssign`,
D-050); only the `Full` variant is added.

**Tests:** `oc_core::testing::Standalone` holds one applet with its pool, so that an applet's tests call it as
before.

## 4. Why

* **A host pool rather than cells in the applet.** It is the only option that does not grow with the number of
  applets. An applet's state no longer depends on how many of its settings are assignable, `Instance` shrinks
  accordingly, and the memory for assignments is set in one place, on actual use. The price is a wider `App`
  signature and an explicit, global limit on the number of entries patched.
* **A fixed pool rather than the heap.** The firmware has no allocator; adding one would bring allocations into the
  loop and a failure that panics.
* **Cells in the applet rejected** although the cheapest to make: each applet would still pay for its K entries,
  and the limit would be per applet.
* **An overlay rather than a copy for the freeze.** With a full pool, the copy was partial or empty, and a freeze
  followed by its publishing erased assignments ([R1](#r1)).
* **A sorted pool and an indexed view rather than a walk per reading.** Walking the pool for each reading cost, on
  the module with `SUPERSAW` alone, `update` 18.05 → 21.05 µs and `render` 116.3 → 125.2 µs ([R1](#r1)).
* **The index by reference rather than by value.** By value, each reading copied its 16 bytes onto the stack
  ([R1](#r1)).

## 5. What would change our mind

* Real patches that hit the limit: raise `POOL_ENTRIES`, or compact `Assign` (option 4).
* An applet that needs its readings outside `update`, `render`, `observe` and `act`: pass it the view there too,
  rather than give it cells back.
* An allocator adopted for another reason: the pool could become dynamic without changing the applets' interface.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-05: initial decision

Option 3: a pool of 24 entries in `AppHost`, one entry per assignment other than `NONE`, a full pool refusing
(`FULL`, `Refused::Full`, protocol 14). Views `Assignments` / `AssignmentsMut` passed to `update`, `render` and
`observe`; the submenu alone in the applet (`AssignMenu`); starting assignments declared by `default_assigns`
("`NOTE` on `CV1` for the sounds"). The freeze copied the instance's entries under a separate owner, gave them back
on publishing and freed them on abort; with no room for the copy, what fitted was copied and any new assignment
refused. Option 2 (cells in the applet, K = 4 or 6) was the cheapest to make and was rejected for option 3.

<a id="r1"></a>

### R1 — 2026-12-05: at implementation

* **The view goes to `act` too**: `RATCHET`'s `BURST` action starts a burst, which reads its inputs.
  `AppHost::act` passes it, as `AppHost::observe` does; the probe goes through them.
* **`Assignments::none()`**: an empty view for an applet built outside a host (`MELODY` computes its outputs from
  its construction) and for the probe describing an applet that is not running, with no temporary pool on the
  stack of the `DescribeApp` path.
* **`MELODY`** no longer recomputes its outputs when a parameter is set outside a tick: without its inputs they
  would be wrong; the next tick recomputes them.
* **A gap fixed on the way**: in `SUPERSAW`, a setting's slot (`input_slot`) no longer followed its rank among the
  assignable settings since `SHAPE` and `WIDTH` moved (D-052); the probe assigning `LEVEL` modulated `WIDTH`. The
  slots now follow `slot_of`, and a test checks it for `SUPERSAW` and `ACIDITY`.
* **A sorted pool, indexed views**: walking the pool for each reading cost `update` 18.05 → 21.05 µs and `render`
  116.3 → 125.2 µs on the module with `SUPERSAW` alone. The pool is kept sorted by owner then slot, with no gap; a
  view builds a slot index (`SlotIndex`, `MAX_SLOTS` = 16) in the same walk that reads the entries for `update`.
  On a realistic patch (four applets, 12 entries out of 24), the walk cost 2.95 µs of `update` against `master`,
  2 of them for `ACIDITY`, which reads its inputs some fifteen times a tick. The index, passed by reference, brings
  `update` to 40.99 µs against 40.0 for `master`; `render` keeps +2.6 µs with identical applet code, assumed to be
  an effect of code layout.
* **Measurements** (`docs/plan/avancement/budget-memoire.md`): `Instance` from 632 to 280 bytes (the largest state
  is now `MELODY`'s), the deepest stack from 12,264 to 10,376 bytes, the static engine from 6,400 to 5,512 bytes
  despite the pool.
* **The freeze as an overlay**: copying the entries first, then replacing them with the copy's on publishing,
  erased assignments with a full pool (found on the panel). The freeze moves to the overlay of the changed cells;
  a test reproduces the case. What a full pool still allows, in and out of a freeze, is spelled out.

<a id="r2"></a>

### R2 — 2026-12-06: starting assignments, recorded on consolidation

R0 gave `NOTE` on `CV1` as the starting assignment "for the sounds". In the code only `SUPERSAW` and `ACIDITY`
declare it. `TONE` declares none. `ENTROPIC` declares none since D-061, revision of 2026-12-06: a jack carries what
the rest of the patch put there.

<a id="r-new-none-at-start"></a>

### R-new-none-at-start — 2026-12-19: no starting assignment

Asked for on use. `App::default_assigns` goes, with `NOTE` on `CV1` in `SUPERSAW` and `ACIDITY`, the two applets that
declared one ([R2](#r2)). A patch keeps the assignments it was saved with. An applet's first tick no longer depends on
what the pool has left.
