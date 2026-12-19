# D-053 — A CV read on a trigger: triggers before the CVs, one global trigger delay

| | |
|---|---|
| **Identifier** | D-053 |
| **Date** | 2026-12-19 (last revision, [R-new-held-cell](#r-new-held-cell)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | triggers read before the ADC: `057fb66`; the global delay, entry and implementation: `5dd01b9` (the delay per port, tried on the branch the same day, was removed from the history before publication); [R2](#r2) `a9472a5`; [R-new-held-cell](#r-new-held-cell): branch `shared-sources`, step 28 |
| **Relations** | issue #42; applies to the input map of D-046 and its internal ports (D-048, revision of 2026-11-27); the captured edge of D-019 and D-023; a row of `SETUP` (D-026), reached from the global settings page (D-054); kept in the system settings (D-028); in time, and the CV conversions made continuous, by D-055 |

## 1. Context

An applet that latches a CV on a clock edge (`MelodyApp::edge`: `TRANSPOSE`, `ROOT`) must read the CV sent with that
edge. On 2026-12-04 each firmware tick converted the four CVs (about 72 µs each, 288 µs in all, blocking) **before**
reading the captured edges. An edge that fell during the conversions was reported in that tick, while a channel
converted before it kept the previous value: about one edge in five on `CV1`, down to almost none on `CV4`. The
result was a wrong note for a whole step, not a timing blur. The source's own settling time adds to it (a sequencer,
a quantiser, a sample and hold upstream).

Internal routes (D-048) do not suffer from it: a trigger and a CV that an applet publishes in the same tick arrive
together, one tick later.

Elsewhere:

* Phazerville reads the triggers at the start of each tick and makes the applets that sample a CV on a clock wait
  `HEMISPHERE_ADC_LAG` (33 ticks, about 2 ms);
* squares-and-circles has a global `TRIG-In-Delay` of 0 to 49.5 ms in steps of 0.5 ms.

Both delay the trigger rather than aim for exactness at the edge.

Two requirements came after the first implementation ([R1](#r1)): a single global setting, kept with the system
settings, and "ideally, the difference between internal and external routing should be inaudible".

## 2. Options considered

**Order within the tick:** read the triggers, then the CVs (free, firmware only); or keep the order and rely on a
delay alone.

**Where the delay lives:**

* in each applet that latches a CV (Phazerville's way);
* per trigger input port, in the instance's input map (D-046), which applets ignore ([R0](#r0));
* global to the module (squares-and-circles' way) ([R1](#r1));
* global, plus a delay per port ([R1](#r1)).

**Where it is stored:** in the system settings (flash); or in the patch ([R1](#r1)).

**What it delays:** the edges alone (a queue of instants); or the level, one bit per tick in a shift register.

**Its unit:** ticks; or time, converted to ticks at the tick's period ([R2](#r2)).

**Sources covered:** the jacks `TR1`–`TR4` only, once before routing; or every trigger input port, jack or internal
port (D-048), which also compensates a chain of applets.

**Non-blocking sampling of the ADC** (the issue's third part): a faster ADC clock, conversions started then read on
the next tick, or a timer → ADC_ETC chain. Left to D-023's leads, then settled by D-055.

## 3. Decision

**Triggers first.** The firmware's loop reads the captured triggers, then the latest CV conversions (`main.rs`). Since
D-055 the hardware converts the CVs continuously, and an edge is paired with a CV converted after it by the delay,
which exceeds a conversion's age ([R3](#r3)). The simulator and Rack read everything at once.

**One global delay** ([R1](#r1)):

* kept in time, `Settings::trigger_delay_micros`, from 0 to 31 ms (`MAX_TRIGGER_DELAY_MICROS`) ([R2](#r2));
* set on the `TRIG DLY` row of `SETUP`, in steps of one tick, the value shown being the one applied ([R3](#r3)); a
  draft while the screen is open, written to flash by `SAVE`, undone by leaving it otherwise; never in a patch file;
* 0 in the core (simulator, Rack), 1 ms on the module (`MODULE_TRIGGER_DELAY_MICROS`, D-055);
* converted to ticks at the engine's tick period, rounded up, at most 63 ticks (`MAX_TRIGGER_DELAY`).

**On every trigger input port**, jack or instance's port:

* each slot keeps a history per trigger lane, a `u64` with one bit per tick (`TriggerHistory`) ([R3](#r3)), and
  reads the bit of the shared delay (`AppHost::set_trigger_delay`, which the engine sets from the setting each tick);
* the history moves on every tick whatever the delay, so a delay changed while playing reads the past at once; a
  slot given another applet starts from a low past;
* the level is delayed, not only the edges: a pulse shorter than a tick, captured (D-019), stays high one tick and
  comes out as it went in, and a delay longer than the clock's period keeps every edge.

**On the `IN` of a cell `S&H`** too (D-new-shared-sources, [R-new-held-cell](#r-new-held-cell)), by the same function
on a `u64` of its own: it takes a CV on an edge, as an applet does. The other cells and the module's clock hear their
triggers at once.

**Not reached by the probe** nor the web page; it is set on the panel.

## 4. Why

* **Triggers first rather than a delay alone.** It fixed the common case for nothing.
* **A delay at the input rather than in each applet.** The applet need not know it; everything stays in `oc-core`
  (D-002), tested once, deterministic for the freeze, the probe and the scenarios.
* **Global rather than per port** ([R1](#r1)). The delay per port was rejected at review, after comparison with
  squares-and-circles' global setting, and withdrawn before publication.
* **In the system settings rather than in the patch** ([R1](#r1)). Asked for at review: in `SETUP`, with its saving
  mechanism. D-050 leaves the system settings alone, so a patch never carries it.
* **Every trigger input port rather than the jacks alone** ([R1](#r1)). A clock patched from `D` into `TR1` and the
  same clock routed internally (`1:THRU`) arrive with the same delay: cable and route sound alike. Only the tick of
  the internal hop, as the tick of the conversion for the cable, still tells them apart.
* **The level in a shift register rather than a queue of edges.** It keeps a delay longer than the period exact for
  a few bytes per instance.
* **Time rather than ticks** ([R2](#r2)). The delay keeps its meaning if the loop's rate changes, and pairs an edge
  with a CV converted after it.
* **A step of one tick rather than 0.5 ms** ([R3](#r3)). At 1 kHz a 0.5 ms step showed a value that was not the one
  applied (D-055).
* A delay shifts everything the applet plays, but a measured tempo does not change, every edge moving together;
  an applet's clock and reset take the same delay (`MELODY`'s armed reset tolerates a gap).

## 5. What would change our mind

* A wrong note still heard at step 8 of `TESTING.md` 9.3 with the triggers read first and a delay of a few ms: the
  source is not the cause; look into the applet.
* A need for more than 31 ms (a slow module upstream): raise the setting's bound, up to 63 ticks of the register;
  beyond, a longer register or a queue of instants.
* A need for a delay on a CV input, or for an advance (a trigger late on its CV): no longer the same tool.
* A need for different delays on two sources (only one of them slow): a delay per port, in addition to the global
  one.
* A chain of internal applets to compensate without delaying the jacks: a setting for the delay's scope.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-04: initial decision

* Triggers read before the ADC in the firmware's loop (`057fb66`): each reported edge preceded the four conversions,
  giving the source 0 to about 288 µs to settle.
* A delay per trigger input port in `InputRoute` (`delays`), 0 to 31 ticks (a `u32` register per lane), 0 by
  default, refused on a CV port; two fields on the routing page's input row (`CLOCK <- TR1 +2ms`); protocol 13
  (`SetInput` with `delay`); the text `TR1 +2ms` in the probe and the patch file.
* Non-blocking ADC: not now, to be settled among D-023's leads; a 2 kHz tick waits for that choice.
* Signal recorded then: a faster tick would change the delay's step and range, the delay counting in ticks; see
  [R2](#r2).

<a id="r1"></a>

### R1 — 2026-12-04: one global delay, in `SETUP`

* Compared with squares-and-circles' global `TRIG-In-Delay`, only a global setting is kept, in the system settings
  with their saving mechanism, not in the input map.
* The delay per port goes, with the routing page's second field, the `delay` / `delays` fields of a protocol 13
  never published (the protocol stays at 12), and the `TR1 +2ms` text; the same-day revisions of D-046, D-048 and
  D-050 are withdrawn.
* `Settings::trigger_delay`, row `TRIG DLY` of `SETUP` (D-054); settings format 2, format 1 still read with a delay
  of 0 (D-028).
* On every trigger input port, jack or internal, each slot reading the shared delay.

<a id="r2"></a>

### R2 — 2026-12-04: the delay counts in time

* The delay is kept in microseconds (`Settings::trigger_delay_micros`, a 0.5 ms step then) and converted to ticks at
  the tick's period, so it keeps its meaning if the loop's rate changes. It also pairs an edge with a CV converted
  after it, the CVs being converted continuously from then on.
* Default 0 in the core (simulator, Rack), 1 ms on the module. Detail in D-055, revision of 2026-12-04.

<a id="r3"></a>

### R3 — 2026-12-06: recorded on consolidation, what D-055 changed

The text had not followed D-055; the code had.

* The history per lane is a `u64` (`TriggerHistory`), 63 ticks at most (`MAX_TRIGGER_DELAY`), so that 31 ms still
  fits at 2 kHz; no longer a `u32`.
* `SETUP` steps the delay by one tick (the engine's period, 1 ms today) and shows the value applied, rounded up to the
  tick; no longer by 0.5 ms.
* The CVs are converted continuously by the hardware; the triggers are still read first, and the delay, above a
  conversion's age, pairs an edge with a CV converted after it.
* Settings formats 1 and 2 are no longer read; the format is 5 today (D-059, D-060).

<a id="r-new-held-cell"></a>

### R-new-held-cell — 2026-12-19: a cell that takes a CV waits too

* A sample and hold outside the applets (D-new-shared-sources) meets the same conversion, a tick older than the edge.
  Delayed as they are, it takes its CV on the tick they hear the same trigger. A port, which it reads a tick after the
  applets do, is delayed a tick less.
* One that follows a CV as long as a gate is high does not wait: delayed, it would hold the CV of after the fall.
* A trigger already high when the cell is set is taken to have been high before: no edge, whatever the delay.
