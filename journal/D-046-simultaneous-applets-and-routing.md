# D-046 — Several applets at once: instances, ports routed to the physical I/O, focus on the panel

| | |
|---|---|
| **Identifier** | D-046 |
| **Date** | 2026-12-20 (last revision, [R-new-unrouted-start](#r-new-unrouted-start)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `dd8d0fd` (ADR and plan), `faee549` (13b), `e99e4c6` (13c), `527f0bc`, `f161c84` (13d), `c0fdc86` (13e), `8586de7` (13f), `8911df1`, `73739a5` (13g), adoption with `etape-13.md`; [R10](#r10) to [R15](#r15) later; [R16](#r16) recorded on consolidation; [R-new-clock-rows](#r-new-clock-rows): branch `shared-sources`, step 28; [R-new-routing-left](#r-new-routing-left): branch `shared-sources`, with D-new-encoder-switches; [R-new-ratio-line](#r-new-ratio-line), [R-new-every-input](#r-new-every-input), [R-new-tied-ratio](#r-new-tied-ratio), [R-new-more-ports](#r-new-more-ports), [R-new-unrouted-start](#r-new-unrouted-start): branch `shared-sources` |
| **Relations** | step 3 of D-043's trajectory; revises D-021 (one resident per app, `up` / `down` on release without a timer), D-043 (`AppHost`, what the probe names), D-044 (one `Params` for the four outputs) and D-040 (a `Setup` per instance); moves D-029's probe hold after routing; prepares D-038's arena; reopens D-042 if `audio` nears half the period; internal routing in D-048; the patch saved by D-050 and D-060; the long press on `down` taken by D-054; `-` named by D-054; the module's clock read by the input ports (D-new-shared-sources) |

## 1. Context

One applet ran. `AppHost` kept one instance of each app (D-021) and a cursor; only the current app was updated, and
its `update` rendered a `Params` describing **the four outputs**: a generator renders `[MilliVolts; 4]` at once
(`Generator::next`, D-044), and `MAILBOX` carried one `Setup`. The firmware names no app, but the whole output path
assumed one app owns them all.

`up` and `down` acted on release, without a timer, and served the apps: `RATCHET` fired a burst on `up`,
`DIAGNOSTIC` and `GFX DEMO` changed mode, the assignment submenu closed on `down`. The `up` + `down` chord opened the
menu.

What was set on 2026-11-24:

1. **Several applets at once**, two first, perhaps more, possibly **the same one several times**. They share the
   inputs and **divide the outputs, without overlap**.
2. **A routing page per applet**, opened by `up` / `down`, the length of the press telling it from a change of
   applet. It routes the applet's I/O from and to the physical I/O; later from one applet to another. An output can
   be **switched off** (`SUPERSAW`'s `SUB`), which frees room for another applet.
3. **One applet on screen.** `up` / `down` go from one to the next. A small indicator shows the current applet's
   position and the total.
4. **Saving** this state comes later. The arena is a lead for the instances. A dynamic `Setup` is not urgent while
   the fixed size holds.
5. The probe follows: settings and assignments per instance.

Needs that appeared since:

* empty slots, added and removed, complicated the pool, the menu and the protocol ([R10](#r10));
* the long press on `down` was wanted for something else ([R11](#r11)), then given to the global settings page
  ([R13](#r13));
* reaching `OFF` on the routing page took searching ([R12](#r12));
* `ACIDITY` needed "normalised" inputs: a gate left open, a strike that follows the gate ([R14](#r14));
* telling audio ports from CV ports on the routing page ([R15](#r15)).

## 2. Options considered

**Instances:**

* **A** — one resident per `AppId` (D-021) and a list of active ones: simple, but never the same app twice;
* **B** — a fixed pool of `MAX_INSTANCES` slots, each an enum of the image's apps, the size of the largest;
* **C** — instances placed in the arena (D-038, I), in OCRAM, of any size.

**Free slots** ([R10](#r10)): slots left empty, with `ADD APP` / `REMOVE APP`; every slot always running an applet,
an empty one running `NOTHING` (now `-`).

**Outputs:**

* **A** — each app keeps its four outputs, a mask chooses what passes;
* **B** — the app declares its **output ports**; the generator still renders `[MilliVolts; 4]`, read as local
  lanes; a **route** per instance sends each lane to a physical output or nowhere;
* **C** — a generator with `k` lanes: more exact, more invasive.

**Voices:** a `Voice` and a `Setup` per instance, `MAILBOX` carrying one per slot; a variable-size `Setup` (arena).

**Inputs:** each instance reads all the physical inputs; an input map per instance.

**What an input reads at `OFF`** ([R14](#r14)): always low; what the port declares (`Rest`): low, high, or another
lane's source.

**Update:** the instance with the focus only (D-021); every instance every tick.

**Gestures:**

* **a** — a short press on `up` / `down`: previous / next instance; a long press: the routing page;
* **b** — the short press stays with the app, the long press changes instance, routing through the menu.

**The routing page's value** ([R12](#r12)): wrapping round; stopping at both ends, `OFF` last; stopping at both ends,
`OFF` first.

**Showing a port's signal** ([R15](#r15)): a text label (`AUD` / `CV`) on the right; a pictogram at the head of the
row.

## 3. Decision

**Instances: B**, four slots always occupied ([R8](#r8), [R10](#r10)). `AppHost { slots: [Slot; MAX_INSTANCES],
focus }`, `MAX_INSTANCES = 4`; the position is the slot. A free slot runs `-` (`AppId::Nothing`, no port, no
setting). `select_at` replaces a slot's applet with a fresh one: the old one's outputs are freed, the new one's ports
take the free outputs in order, but those that start routed nowhere ([R-new-unrouted-start](#r-new-unrouted-start)). The pool starts from `Slot::EMPTY`, a constant. `AppId` is the **kind** (the image's
catalogue); the instance is a slot. Large buffers go in the arena (D-038, D-062), not in the slots.

**Outputs: B** ([R1](#r1)). `App::output_ports` declares the ports, up to `MAX_OUTPUT_PORTS`, twelve
([R-new-more-ports](#r-new-more-ports)). A `Route` per instance sends each to `A`–`D` or nowhere, **without overlap**: an
output held by another instance is refused (`Refused::Taken`); an output nobody holds is at 0 V. The app learns which
ports reach a jack (`App::set_routed`) and does not prepare the others. The probe's hold applies to the physical
outputs, after routing.

* Up to four ports are the lanes of the sound the app publishes, a port's index being its lane.
* With more, every port carries a level the app gives (`App::level`), and the host plays the ones routed to a jack: four
  at most, as there are jacks.
* Either way a level no jack gets never reaches the audio side, and changes nothing there. What makes a sound does, routed
  or not, so that its phase goes on.

**Voices** ([R1](#r1)): a `Voice` per slot (`Voices`); one `Follower` per patch, which redoes only the setups of the
slots whose parameters changed (`Changes`); see D-040.

**Inputs** ([R5](#r5), [R14](#r14)): an input map per instance (`InputRoute`), applied to the `InputSnapshot` it
receives. `App::input_ports` declares what the app reads itself (`InputPort`: name, kind, lane, starting source,
`Rest`). A trigger input at `OFF` reads its declared `Rest`: `Low`, `High` (a gate left open) or `Follows(n)` (lane
`n`'s source). A CV input at `OFF` reads 0 V. CV assignments read a `Source`, a jack or an instance's port
(D-048), not the map. Both kinds read one of the module's cells, and a trigger input its clock at a ratio, or the clock's
reset (D-new-shared-sources, [R-new-clock-rows](#r-new-clock-rows)). `OFF` is a routing choice, not an empty jack: the module cannot tell (D-019,
D-024).

**Update:** every instance every tick; only the instance with the focus receives the panel and draws ([R2](#r2)).

**Gestures: a** ([R3](#r3), [R8](#r8), [R11](#r11), [R13](#r13)):

* a short press on `up` / `down`: the instance to the left / right, wrapping round, on an applet's screen and on its
  routing page;
* a long press (1 s, `LONG_PRESS_TICKS`) on `up` opens and closes the routing page;
* a long press on `down` opens and closes the global settings page (D-054);
* the chord opens the menu, which replaces the applet of the slot with the focus;
* the apps lose `up` / `down`: `RATCHET`'s manual burst on the left encoder's click, outside its submenu, which that
  click closes (D-035).

**The indicator** ([R4](#r4), [R8](#r8), [R10](#r10)): drawn by the engine after the app, always, at the title's
common place, as wide as the scroll bar (`SCROLL_WIDTH`): the focus across the width, a dot for a slot running an
applet, nothing for `-`; on the routing page too. The title is at `LIST_LEFT` on every app.

**The routing page** ([R5](#r5), [R12](#r12), [R15](#r15)): an engine screen (`oc_core::routing`), `ROUTE <APP>`, one
row per port, outputs then inputs; the left encoder picks the row (wrapping), the right one turns the value and stops
at both ends. An output goes `OFF`, then the free jacks; an input goes `OFF`, showing its `Rest` (`OFF`, `OPEN`,
`=GATE`), the jacks of its kind, for a trigger `CLK` then `RST`, the cells that give a level, the instances' ports
(D-048), then the first free cell (`G3:NEW`) ([R-new-clock-rows](#r-new-clock-rows)). A row that reads the clock names
its ratio (`CLKx4`) and has a line of its own under it to turn it, `RATIO x4`, there only while it does, as on a
cell's page ([R-new-ratio-line](#r-new-ratio-line)), an elbow tying it to the row in place of a pictogram
([R-new-tied-ratio](#r-new-tied-ratio)). The right click opens the page of the clock or the cell read,
from the ratio's line too, and the page comes back to the same line; the left one closes the routing page
(D-new-encoder-switches, [R-new-routing-left](#r-new-routing-left)). A pictogram of the signal heads each row
(`gfx::pictogram`): a sine for `Audio`, a staircase for `Cv`, a pulse for a trigger input.

**The probe** ([R6](#r6), [R10](#r10)): requests on an app name a target (`Target::App`, `Target::Instance`);
`ListInstances`, `Focus`, `SetRoute`, `SetInput`; `SelectApp` names a slot. An instance's answer says what each of its
input ports reads, up to one per lane, four triggers and four CVs ([R-new-every-input](#r-new-every-input)). The CLI and
the web page follow (`@N`, one tab per instance).

## 4. Why

* **B rather than A or C for instances.** Several instances of the same app need more than one resident per kind.
  Four slots fit in about 1.2 KiB in the engine: the arena is not needed for the instances themselves, only for
  their large buffers.
* **Four slots rather than two** ([R8](#r8)). The computation holds (`audio` 6.37 µs at most with four `SUPERSAW`s,
  under half the period), and four outputs bound the playing instances to four anyway; the price is fixed (`.text`
  +2.5 KiB, `.data` +888 bytes, stack +1.4 KiB).
* **Slots always occupied rather than empty slots** ([R10](#r10)). One concept less: no position apart from the
  slot, no add / remove, the menu only replaces. Requested after the step.
* **Ports and routes rather than a mask or `k`-lane generators.** The generators stay as D-044 made them; a route is
  data per instance.
* **More ports than lanes by the levels rather than by a wider generator** ([R-new-more-ports](#r-new-more-ports)). The
  audio side stays as it is, four lanes a voice, whatever an applet publishes; only levels need more ports than jacks.
* **Every instance every tick rather than the focus only.** They all play.
* **Gestures a rather than b.** The short press, the more frequent gesture, changes instance; the long press, the
  less frequent, opens the routing page. The "no timer" rule of D-021 falls, replaced by a tick count, deterministic
  on the three backends.
* **The long press on `up` alone for routing** ([R11](#r11)). The long press on `down` was kept for another use,
  which became the global settings page ([R13](#r13)).
* **Bounds rather than wrapping on the routing page's value, `OFF` first** ([R12](#r12)). A fast turn down always
  reaches `OFF`, the end that is always free.
* **A declared `Rest` rather than always low** ([R14](#r14)). `ACIDITY`'s `STRIKE` follows `GATE`'s source: rerouting
  `GATE` takes the strike with it, otherwise the clock would re-strike tied notes.
* **A pictogram rather than a text label** ([R15](#r15)). More immediate; it shows the signal on inputs whose jack no
  longer says it (`OFF`, `OPEN`, `=GATE`).
* **The map computed once the instance is in place** ([R14](#r14)). Read before, it cost a copy more on the stack
  (+1 KiB under `AppHost::select_at`).

## 5. What would change our mind

* `audio` near half the period with several instances: rendering in blocks (D-042), or lighter voices.
* The ITCM under 16 KiB free: D-038.
* An app with a large state that would swell every slot: its buffer in the arena.
* A long press confusing in use, or too slow: gestures **b**.
* The indicator hiding what an app draws: a reserved column the apps avoid.
* Assignments that must follow the input map (an instance one wants to rewire as a block): `Assign` naming one of the
  instance's inputs rather than a source.
* A `up` long press confused in use with the start of the chord ([R11](#r11)): give the long press back to both
  buttons.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-24: initial decision (proposed)

Instances **B**, `MAX_INSTANCES` tried at 2 then 4; outputs **B**; a `Voice` and a `Setup` per instance; an input map
per instance, CV assignments still on the physical jacks; every instance every tick; gestures **a**, the long press
at 1 s; an indicator of four pixels left of the app's name, the name at a common place; `ADD APP` / `REMOVE APP` in
the menu; a routing page as an engine screen; probe protocol 9; acceptance criteria (one instance unchanged; two
`SUPERSAW`s on the module under half the period; overlap refused; cost measured).

<a id="r1"></a>

### R1 — 2026-11-24, lot 13b: outputs as ports, one instance

`Params<G>` carries the sound only; `Route`, `Routed`, `Patch`, `Voices`, `Changes`; one `Follower` per patch;
`App::output_ports`. `tests/voice_samples.rs` goes through the whole path, checksums unchanged. `.text` +3 848 bytes;
routing costs about 9 ns a sample on the host.

<a id="r2"></a>

### R2 — 2026-11-24, lot 13c: the instances

A pool of slots, position apart from slot; `select`, `add`, `remove`, `set_focus`, `set_route` (`Refused::Taken`);
every instance runs every tick; `App::set_routed`; the probe aims at an app's first instance. A deliberate departure
from D-021: choosing another app starts it fresh.

<a id="r3"></a>

### R3 — 2026-11-24, lot 13d (first part): the gestures

`ButtonReader` counts a press's length (`long_pressed`, `tapped`), `LONG_PRESS_TICKS = 1 000`; short `up` / `down`
move the focus without wrapping; the apps' gestures moved (D-021).

<a id="r4"></a>

### R4 — 2026-11-24, lot 13d (second part): the menu and the indicator

`ADD APP` and `REMOVE APP` in the menu, which scrolls; every app's title at `gfx::controls::TITLE_LEFT`; the indicator
(`gfx::controls::instance_marks`), hidden with one instance.

<a id="r5"></a>

### R5 — 2026-11-24, lot 13e: the routing page

`oc_core::routing::RoutingPage`, opened and closed by a long press on `up` or `down`; the input map (`InputRoute`)
and `App::input_ports`; the CV assignments stay on the physical jacks.

<a id="r6"></a>

### R6 — 2026-11-24, lot 13f: the probe, protocol 9

`Target::App` / `Target::Instance`; `ListInstances`, `AddInstance`, `RemoveInstance`, `Focus`, `SetRoute`,
`SetInput`; the CLI's `@N`; the web page's instances (tried in Chrome later).

<a id="r7"></a>

### R7 — 2026-11-24, lot 13g (host): `MAX_INSTANCES` at 4

From 2 to 4: `.text` +2 516 bytes, `.data` +888 bytes, stack +1 360 bytes (3 376 free). Criterion does not decide;
the module does.

<a id="r8"></a>

### R8 — 2026-11-24, lot 13g (module): measurements, `MAX_INSTANCES` at 4, gestures adjusted

* Four `SUPERSAW`s: `audio` 4.49 µs on average, 6.37 at most; `publish` grows about 9 µs per modulated `SUPERSAW`,
  not instrumented.
* `MAX_INSTANCES = 4` kept.
* At the user's request: short `up` / `down` wrap round, on the routing page too; the indicator as wide as the scroll
  bar, drawn on the routing page; the title at `LIST_LEFT`.

<a id="r9"></a>

### R9 — 2026-11-25: adoption

The criteria are met: one instance unchanged; four `SUPERSAW`s under half the period, `stack-depth` without warning,
21.7 KiB of ITCM free; overlap refused and a free output at 0 V tested. The step closes on the user's trials,
"relatively functional"; the voice-by-voice listening and the gestures of `73739a5` have no detailed record.
Follow-ups noted then: the copies of `Params` left in `Setup`, `Voice` and the bank (taken up by D-040's revision of
2026-11-25), and `publish`'s cost.

<a id="r10"></a>

### R10 — 2026-11-25: four slots always occupied, `NOTHING`

* `MAX_INSTANCES` applets at all times, a free slot running `NOTHING` (`EMPTY SLOT`, `HOLD UP+DOWN: APPS`); empty
  slots are visited by `up` / `down`.
* `NOTHING` in the menu's list; `ADD APP` and `REMOVE APP` go.
* Protocol 10: `SelectApp` names a slot; `AddInstance` and `RemoveInstance` go; the CLI keeps `add` and `remove @N`
  above `SelectApp`.
* `AppHost { slots, focus }`, `select_at`, `Slot::EMPTY` as a constant (built slot by slot it added 4 KiB to the
  stack); the indicator always drawn.

<a id="r11"></a>

### R11 — 2026-11-26: the routing page on the long press of `up` alone

* The long press on `down` is kept for another use; it does nothing on an applet's screen nor on the routing page.
* Usage stated on 2026-11-27: it would open the applet's options page. Since D-049 the right encoder's long press is
  the freeze. Obsolete since [R13](#r13).

<a id="r12"></a>

### R12 — 2026-11-27: the routing page's value at its bounds

The right encoder stops at both ends instead of wrapping; then `OFF` moves first: `OFF`, `A`, `B`, `C`, `D`. The left
encoder still wraps.

<a id="r13"></a>

### R13 — 2026-12-04: the long press on `down` opens the global settings

On an applet's screen and on its routing page (D-054). An applet's options page will find another gesture.

<a id="r14"></a>

### R14 — 2026-12-04: each port declares its starting source and what it reads at `OFF`

* For `ACIDITY`'s `GATE` and `STRIKE`: `InputPort` declares its starting source; a fresh instance's map follows its
  ports (`InputRoute::for_ports`); existing ports keep the identity.
* `Rest`: `Low`, `High`, `Follows(n)`, for trigger inputs only. The routing page shows `OFF`, `OPEN` or `=GATE`; the
  probe, CLI, web page and patch files keep `OFF`, the protocol unchanged.
* No cable detection: `OFF` is a routing choice.
* `Slot::new` computes the map once the instance is in place (+1 KiB of stack otherwise).

<a id="r15"></a>

### R15 — 2026-12-06: a signal pictogram at the head of each routing row

`PortSignal` (D-048) was not shown. Three pictograms (`oc_core::gfx::pictogram::Pictogram`): a sine (`Audio`), a
staircase (`Cv` or a CV input; a single step suggested a gate), a short pulse (trigger input). A text label was
rejected for the pictogram. The name and columns shift by 11 pixels. Nothing changes for the probe, the CLI, the web
page or patches.

<a id="r16"></a>

### R16 — 2026-12-06: the text in force brought up to date (recorded on consolidation)

* `NOTHING` is named `-` and comes first in the menu since D-054; `AppId::Nothing` is no longer the last variant,
  later applets following it.
* The startup applet of `SETUP`, which [R0](#r0) and [R10](#r10) mention, is gone: the last patch is reloaded at
  power-up (D-060, D-026).
* The patch is saved since D-050 (file) and D-060 (module); the relation "comes later" is met.
* CV assignments read a `Source` since D-048, a jack or another instance's port, still not the input map.
* The protocol is at version 14 (D-056).

<a id="r-new-clock-rows"></a>

### R-new-clock-rows — 2026-12-19: the module's clock and cells on the routing page

* `InputSource` gains `Clock(Ratio)` and `ClockReset`, last, for trigger inputs only (`Refused::NoSuch` on a CV one).
* They come after the jacks rather than after the ports: the clock is wanted more often than a port, and its place
  does not move with the patch.
* The ratio is a second field of the row rather than 17 more entries of the list: `CLK` is one detent past `TR4`
  whatever its ratio. The right click switches the encoder between the two. The encoder passing over `CLK` and back
  finds the ratio it left, as long as the row stays picked.
* The left click, which did nothing on this page, opens the clock's page (D-new-shared-sources), a cell's too.
* `InputSource::Global` comes with the cells, for both kinds of input. Only a cell that gives a level is listed: a
  number means nothing to a port.
* The text wrote the list of an input as the jacks alone, `OFF` first or not being left unsaid; it now gives the
  whole order, with the ports of D-048.

<a id="r-new-routing-left"></a>

### R-new-routing-left — 2026-12-19: the left click leaves the routing page, the ratio has its place

* The left click opened the source a row reads, the right one switched the right encoder between the row's source and its
  ratio. The right click now opens, the left one leaves (D-new-encoder-switches), so the ratio is reached by the left
  encoder instead: a detent after the source of a row that reads the clock, one before the next row. Back from the next
  row, the ratio comes first.

<a id="r-new-ratio-line"></a>

### R-new-ratio-line — 2026-12-20: a ratio has its own line

* Reported in use: `CLKx2` did not show how its ratio is turned, and the left encoder seemed to jump onto `x2` rather
  than go to the next line. A row held two places, seen only once the second was lit.
* A row that reads the clock is now followed by a line, `RATIO x2`, which a detent of the left encoder picks as any
  other. The page of a cell already did so ([R2](D-new-shared-sources.md#r2) of D-new-shared-sources).
* The line comes and goes as the input is turned onto the clock and off it; the row picked stays picked, and the columns
  do not move. Picked on the last line of the screen, the row goes up by one, so that its ratio shows with it.
* The row still names the ratio, as everywhere an input is named, and as a cell's page does.
* `RoutingPage::on_ratio` goes; `RouteRow::Ratio` names the line.

<a id="r-new-every-input"></a>

### R-new-every-input — 2026-12-20: the probe hears of every input port

* `Reply::Instance` had a place for four inputs, one per jack of a kind, while an applet may read one per lane, four
  triggers and four CVs. `RECORDER` has six: `cargo probe save` did not hear of the last two and wrote `CV1` for both, so
  a patch saved with `IN2` on `CV2` loaded with it on `CV1`. Version 0.8.0 does the same, and its files do not tell:
  `README.md` says to write those two inputs by hand.
* `inputs` has `oc_core::apps::MAX_INPUT_PORTS` places, eight: protocol 22. A test of the core refuses an applet with
  more.

<a id="r-new-tied-ratio"></a>

### R-new-tied-ratio — 2026-12-20: the ratio's line is tied to its row

* Reported in use: nothing said that `RATIO` belongs to the line over it, on a cell's page above all, where it read as
  one more setting.
* An elbow from the row over it heads the line, `Pictogram::UNDER`, in the place of a port's pictogram: the names and
  the columns stay where they were.

<a id="r-new-more-ports"></a>

### R-new-more-ports — 2026-12-20: an applet has more output ports than there are jacks

* `WEAVE` and `CATALYST` have twelve and nine signals for four ports, hence an `OUTn` setting per port to pick one. A
  signal no port picked could not be read by another applet, and a port's name said nothing of what it carried. The limit
  came from the sound's four lanes, though a port read by another applet needs no lane.
* Twelve ports at most, `MAX_OUTPUT_PORTS`: three signals for each of `WEAVE`'s four voices. The routes, the levels an
  instance publishes and the probe's answer have that many places; the audio side keeps four.
* **A level no jack gets no longer reaches the audio side.** The whole sound was handed over before: a level that changed
  prepared it again, routed or not (D-040). `Params::heard_along` leaves those levels out, `ENTROPIC`'s `RAND` too; a sound
  is still prepared, routed or not.
* Protocol 23: `Reply::Instance` lists twelve output ports.
* Cost, against four ports: `.text` +0.3 KiB, DTCM +160 bytes, the stack unchanged, as checking an input no longer copies
  every level (`AppHost::offers`). Nine ports would save 48 bytes of DTCM.

<a id="r-new-unrouted-start"></a>

### R-new-unrouted-start — 2026-12-20: a port may start routed nowhere

* An applet took a free jack for each of its ports, in their order, while any was left. With nine ports, `CATALYST` took
  the four jacks and left none to the applet it plays.
* `Port::unrouted` marks a port that starts at `OFF`: the next one takes the jack. Every port of `CATALYST` but its first
  lane's two is one, at the user's request (D-068, [R-new-lane-by-lane](D-068-catalyst-applet.md#r-new-lane-by-lane)); no
  other applet has any, and they start as before.
