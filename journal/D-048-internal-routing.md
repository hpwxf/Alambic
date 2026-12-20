# D-048 — Internal routing: an applet's CV outputs as the input of an assignment or an input port

| | |
|---|---|
| **Identifier** | D-048 |
| **Date** | 2026-12-20 (last revision, [R-new-every-port](#r-new-every-port)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `48f3689` (ADR, plan `docs/plan/etape-15-routage-interne.md`); implementation `1d868b9`; `0d40cb2` ([R1](#r1)); `c439365`, `e029434`, `a37eab3` ([R2](#r2)); `e61cc5d` ([R3](#r3), issue #43); branch `replace-warning` ([R5](#r5)); branch `acidity-env-cv` ([R6](#r6)); branch `shared-sources`, step 28 ([R-new-shaped-ports](#r-new-shaped-ports)); [R-new-replace-left](#r-new-replace-left): branch `shared-sources`, with D-new-encoder-switches; [R-new-four-letters](#r-new-four-letters), [R-new-same-start](#r-new-same-start), [R-new-every-port](#r-new-every-port): branch `shared-sources`, step 28 |
| **Relations** | extends D-035 / D-036's `Assign` and its assignment through the trait (D-045); reads the ports of D-046's instances; input ports of D-046's input map read an internal port too ([R2](#r2)); a trigger port routed to `OFF` reads what it declares for it, its `Rest` (D-046, revision of 2026-12-04, [R4](#r4)); assignments kept in the host's pool (D-056); the trigger delay applies to internal trigger inputs too (D-053); D-005's millivolts; the first step of the "future routing" D-043 announced; used by `NOTES` and `RHYTHM` (D-058); the module's own sources beside the applets' ports (D-new-shared-sources); a patch saved before ports were shaped still reads (D-060, D-050) |

## 1. Context

On 2026-11-27, internal routing was asked for: for instance, playing `SUPERSAW` with `MELODY`'s notes. An assignment
(`modulation::Assign`) then read only a jack, `CV1` to `CV4`: it took a cable from output A to `CV1`, so through the
DAC then the ADC (about 20 mV of error at the input, a semitone being about 83 mV), and it took a physical output.

Constraints:

* the assignment is made where a CV's is: the submenu opened by the right encoder's click on a setting;
* every output of an applet can serve, even one no jack receives.

Needs that appeared since:

* `+1a`, the slot and a letter for the port's rank, said nothing of the signal and needed the routing page to read it;
  and a port of another instance was to set a setting, not modulate it ([R1](#r1));
* an input port (a clock, a CV) set on the routing page had to read another applet's output too, "for instance a
  clock read on an output of `RATCHET`" ([R2](#r2));
* with `RHYTHM` clocking `NOTES` through an internal port (issue #43, D-058), the previous tick's value made `NOTES`'s
  pitch change one tick after the trigger: a module downstream that samples the pitch on the gate's edge played the
  previous note for a whole step ([R3](#r3));
* replacing an applet from the menu kept every link to its slot without a word: the others read the new applet's
  ports of the same rank, whatever they carry, and the links it read itself were lost; a warning was asked for, with
  who reads what, and the choice to keep the links, to unplug them, or to give up
  ([R5](#r5));
* a port of another instance, taken as it comes, could not be scaled, shifted, bounded or added; and an applet's
  output could not feed an input or a setting of the same applet, be it a tick late ([R-new-shaped-ports](#r-new-shaped-ports)).

## 2. Options considered

**What a source reads:**

* **the level the applet publishes** (its lane's level, before the calibration and the outputs a probe holds);
* the sample the voice renders, which needs rendering in the engine.

**Which ports:**

* all, an audio port (`SUPERSAW`, `TONE`) reading 0 V;
* **only the ports that carry a level, each port declaring its kind**.

**Where the choice of source lives:**

* **in the `Assign`**: one source among the jacks and the other instances' ports;
* in the instance's input map (D-046): the routing page plugs a CV lane into an internal port, the assignment reads
  that lane.

**The applet itself:**

* **offered, read a tick late** ([R-new-shaped-ports](#r-new-shaped-ports));
* skipped, the first choice.

**When a source is read** ([R3](#r3)):

* always on the previous tick, the first choice;
* on this tick for the slots to the left, the previous for the others;
* **slots updated in the order of their links, a source already updated read on this tick**.

**What a port does to the setting** ([R1](#r1), [R-new-shaped-ports](#r-new-shaped-ports)):

* **modulate it as a jack does** (its operations and its effect, D-035), and then either:
  * `ADD` at start, as a jack did then;
  * `SET` at start, as long as nothing else was set, where a jack kept `ADD`: the effect brought by the source;
  * **`SET` at start, as every input, and the effect kept from one source to the next**
    ([R-new-same-start](#r-new-same-start));
* assign it strictly, as `SET` reads it, the settings kept inert while a port is chosen, the second choice.

**How the screen names a port** ([R1](#r1)):

* the slot and a lowercase letter for the port's rank, `+1a`, the first choice;
* three letters of the name after the slot, `+1:NOT`, the value moved aside, tried first;
* **the whole name once the value is hidden**, `=1:NOTE`.

**And beside a value, under `ADD` or `MULT`** ([R-new-shaped-ports](#r-new-shaped-ports)), where five characters fit:

* the first two letters, which leave `OUT1` and `OUT2` the same;
* **two characters, the last digit kept when there is one**, `+1:NO`, `+1:O2`.

**How long a port's name may be** ([R-new-four-letters](#r-new-four-letters)):

* any length, cut to five letters on the applet's screen and in the submenu, to six on the routing page;
* **four letters, for every output of every applet**, refused by the compiler past that.

**Where an input port reads an internal port** ([R2](#r2)):

* **in the instance's input map**, each lane reading a jack or an internal port;
* an extra "virtual" input per applet.

**How a trigger port reads a level** ([R2](#r2)):

* **a fixed threshold**;
* a threshold set per port;
* the level's rising edge alone.

**How a cycle is cut** ([R3](#r3)):

* **a fixed rule**;
* a cut chosen on the routing page.

**What becomes of the links to a slot whose applet the menu replaces** ([R5](#r5)):

* kept, silently, the first choice;
* unplugged, silently;
* **a page that lists them before the replacement, which keeps them, unplugs them, or cancels**.

**What that page lists** ([R5](#r5)):

* the links the others read of the slot alone, the only ones the choice changes;
* **every link of the slot, both ways, grouped by the other instance**.

**Where the other instance's name goes on that page** ([R5](#r5)):

* above its links, at the left, the first choice;
* on each link's line, `RESO <- 1:ENTROPIC:RAND`;
* **above the column of the other's ends**.

## 3. Decision

**Sources:**

* An `Assign` reads a `Source`: `Jack(CvChannel)` or `Lane { slot, port }`, a port of an instance; since, one of the
  module's cells too (D-new-shared-sources).
* An input port's lane reads an `InputSource` from its instance's map (`InputRoute`): `Jack`, `Lane { slot, port }`,
  or `Off` ([R2](#r2)).
* A port declares what it carries, `PortSignal::Cv` or `PortSignal::Audio`. Only `Cv` ports are offered, the
  reader's own among them ([R-new-shaped-ports](#r-new-shaped-ports)); `AppHost::set_input` refuses the others.
* A source reads the level the applet publishes, before the calibration and the outputs a probe holds. An audio port,
  a port past the last, or one of an empty slot (`-`) reads 0 V; the assignment stays as it is.
* That level is the one the published parameters hold (`Params::held_level`), or, for a port whose jack is rendered at
  the audio rate, the one the applet gives at the tick (`App::level`, `ACIDITY`'s `ENV`:
  [D-051](D-051-acid-applet.md), [R6](#r6)), as for every port of an applet that has more than four.
* An applet computes its CV ports even when they are not routed; `set_routed` only spares audio.
* An applet may have more ports than there are jacks, twelve at most, all offered
  ([R-new-every-port](#r-new-every-port), D-046).
* The host holds the levels on a bus (`apps::bus`) passed to each instance in its `InputSnapshot`, with every slot's
  ports, so that the submenu knows what to offer.

**A port is shaped as a jack is** ([R-new-shaped-ports](#r-new-shaped-ports)): the same operations, the same effect, the same submenu (D-035).

* **It sets at start**, as every input (`Assign::starting`, D-035, [R-new-same-start](#r-new-same-start)), so that the
  setting takes the value it carries (for `NOTE`, C4 at 0 V, one volt per octave). The effect and the shaping stay from
  one source to the next (`Assign::plugged`).
* The same function serves the submenu, the unplugging of a link and the probe's `input=`.

**Names** ([R1](#r1)): a port is named by its slot, 1 to 4, and its name, `1:NOTE`.

* An output's name has four letters at most (`Port::NAME_LETTERS`), so no screen cuts it, but
  for the two characters under `ADD` and `MULT` below
  ([R-new-four-letters](#r-new-four-letters)). A longer one does not compile. An input's (`CLOCK`, `STRIKE`) is free: only
  its own app's routing page and `REPLACE` write it.
* Under `SET`, the applet's screen writes `=1:NOTE` in the place of the panel's value, `=1:--` for a port that no longer exists.
* Under `ADD` or `MULT` the value stays, and the name beside it takes two characters: its first two letters, or the
  first and the digit it ends by (`+1:NO`, `*1:O2`, [R-new-shaped-ports](#r-new-shaped-ports)). The submenu gives it whole.
* The probe reads `1:note` (case ignored) or `1:#1` by rank, and the other fields as a jack's.

**Input ports** ([R2](#r2)):

* A CV input port takes the level as it is.
* A trigger input port is high while the level reaches `INTERNAL_TRIGGER_MV`, 1 V.
* `Off`: a CV port reads 0 V; a trigger port reads what it declares for it, its `Rest`: low, high, or another lane's
  source (D-046, [R4](#r4)).
* On the routing page, the right encoder goes from `OFF` through the four jacks to the offered ports and stops at the
  ends; the row reads `CLOCK <- 1:THRU`. The probe: `cargo probe route @1 clock=1:thru`.

**Update order** ([R3](#r3)), `apps::order`:

* `AppHost::update` updates the four slots in the order of their links: a slot whose input port or assignment reads
  another's port comes after it. The order is rebuilt every tick.
* A source already updated in this tick is read at this tick's value; another, and the reader itself ([R-new-shaped-ports](#r-new-shaped-ports)), at the
  previous tick's.
* A cycle is cut by a fixed rule: among the slots left, the first updated is one whose waiting links are all
  assignments, else the lowest; its waiting links read the previous tick. An assignment is cut before a clock or
  trigger input, and otherwise the link into the lowest slot.
* The graph is per slot, not per port: one `update` computes every port of an applet. Without links, the order is the
  slots' own.

**Replacing an applet** ([R5](#r5)), `crate::replace`:

* When the menu's click picks another applet for a slot that has a link, through an input port or an assignment,
  either way, the page `REPLACE` opens in its place; nothing is replaced yet. A slot without a link is replaced at
  once, as before; a link to itself goes with the applet and is not one to ask about. The module's clock or one of
  its cells reading a port of the slot is such a link too (D-new-shared-sources).
* The title names the applet replaced and the one picked (`ACIDITY>SUPERSAW`), `LINKED` in inverse video at the top
  right. The page lists the links grouped by the other instance, each as the slot's end, an arrow and the other's end
  (`RESO <- RAND`), the other's slot and name (`1:ENTROPIC`) above its ends' column; a trigger port at `OFF` that
  follows a linked lane is included. Then three choices, `KEEP`, `UNPLUG` and `CANCEL`, `CANCEL` first picked.
* `KEEP` replaces the applet: the others' links stay and read the new applet's ports of the same rank, as before.
  `UNPLUG` replaces it and unplugs those links: an input port to `OFF` (`AppHost::unplug`), an assignment's input to
  none as the submenu's none, a shaping set by hand kept inert, an entry left equal to none freed
  (`AssignPool::unplug`).
  `CANCEL`, the left encoder's click or the menu chord changes nothing (D-new-encoder-switches,
  [R-new-replace-left](#r-new-replace-left)).
* The links the replaced applet read itself go with it whatever the choice: the new one starts from its own defaults.
  When nothing reads the slot, `KEEP` and `UNPLUG` do the same, and the page says so.
* The probe (`select_at`) and a patch loaded replace without asking: they say the whole patch. A host replacing the
  applet with the focus closes the page, whose choice would undo it.

**Protocol:** since protocol 11, the serialised `Assign` carries its `Source`, a port's description says whether it
carries a level, and `Request::SetInput` and `Reply::Instance::inputs` carry an `InputSource`.

## 4. Why

* **The published level rather than the rendered sample.** Rendering in the engine is what D-040 removed, and a sample
  at 1 kHz means nothing for an audio port.
* **CV ports only rather than all.** Internal routing replaces a CV cable, which would otherwise go through the ADC.
  A port's kind leaves room for future effects with an audio input.
* **The source in the `Assign` rather than in the input map.** One place to choose what moves a setting, the one
  already known; the input map would need two pages for one idea. No conversion error, no jack taken, and everything
  stays in `oc-core` (D-002): simulator and Rack have nothing to do.
* **The applet itself offered rather than skipped** ([R-new-shaped-ports](#r-new-shaped-ports)). Asked for: an envelope that moves its
  own rate, a contour that starts again at its own end. Its skipping was decided at review without a reason recorded.
* **Its own ports a tick late rather than cut out of the order** ([R-new-shaped-ports](#r-new-shaped-ports)). An applet publishes once
  it is updated, so the last tick is all there is; the order between slots owes it nothing.
* **A port shaped as a jack rather than assigned strictly** ([R-new-shaped-ports](#r-new-shaped-ports)). Half a pitch, an envelope
  turned over, a modulation added to the panel's value were asked for; a module's CV and another applet's level are
  the same thing to the setting that reads them. One submenu, one way to shape.
* **`SET` at start rather than `ADD`** ([R-new-shaped-ports](#r-new-shaped-ports)). What a port is most often picked for is to be taken as it is (a
  pitch, a step count), as [R1](#r1) had it; one turn of `MODE` makes it a modulation.
* **The effect kept rather than brought by the source** ([R-new-same-start](#r-new-same-start)). A port's own default lost
  an effect picked by hand when the list was walked through a jack and back.
* **`=1:NOTE` rather than `+1a` or `+1:NOT`** ([R1](#r1)). The letter said nothing of the signal and needed the
  routing page to translate it; with the panel's value hidden, the whole name fits.
* **Two characters beside a value rather than the value moved aside** ([R-new-shaped-ports](#r-new-shaped-ports)). The value keeps its column, the same on
  every row; the submenu, a click away, gives the whole name.
* **Input ports in the input map rather than a virtual input per applet** ([R2](#r2)). Chosen at review; the reason
  was not recorded.
* **A fixed 1 V threshold rather than one per port or the rising edge** ([R2](#r2)). It is below the 5 V of the
  applets' triggers and gates, and near where the module's input transistors switch.
* **`OFF` for an input port** ([R2](#r2)): a port the patch does not need (a `RESET`) leaves every `TR` jack to the
  other applets.
* **Link order rather than the previous tick** ([R3](#r3)). The previous tick was chosen first as deterministic,
  independent of the slots' order and free of loops; it delays a link by a tick, which issue #43 showed matters. Link
  order keeps determinism and makes a link work whatever the slots, at the price of a rule for cycles.
* **Link order rather than this tick for the slots to the left** ([R3](#r3)). The latter is simple, but a link's
  direction would depend on places, which are not chosen for that.
* **The order rebuilt every tick rather than kept in step with changes** ([R3](#r3)). With four slots it costs less,
  and no change of route or assignment is ever missed.
* **A fixed cut rule rather than a cut chosen on the routing page** ([R3](#r3)). Not recorded beyond the rule itself;
  a chosen cut remains a signal (field 5).
* **A page that asks rather than a silent rule** ([R5](#r5)). Keeping suits replacing a clock by
  another, unplugging suits a slot emptied or given an unrelated applet; only the player knows which, and either
  silent rule surprises in the other case, as keeping did.
* **`CANCEL` first picked rather than `KEEP`** ([R5](#r5)). The click that opens the page is the
  menu's: a second one by habit changes nothing.
* **The other's name above its ends rather than at the left or on each line** ([R5](#r5)). At the left it read as
  the slot's own end's; on each line it does not fit 128 pixels.
* **Both ways rather than the others' links alone** ([R5](#r5)). The links the applet reads are
  lost on either choice; the page is where the player learns it.
* **Four letters rather than a name cut where it does not fit** ([R-new-four-letters](#r-new-four-letters)). Cut, one
  port read `RANDO` on the applet's screen and `RANDOM` on the routing page. A short name reads the same there, in the
  submenu, in a file and in the probe.

## 5. What would change our mind

* The bus passed to each instance costing visibly in ITCM or stack (`cargo xtask size`).
* An effect with an audio input: route `Audio` ports in the voices' path, which will revise D-044 and D-046.
* Two ports of one applet whose two characters are the same: an abbreviation declared by the port
  ([R-new-shaped-ports](#r-new-shaped-ports)).
* An output no four letters name clearly: a longer name beside the short one, for the routing page.
* A feedback of an applet on itself heard as a fault: its own ports named apart in the list ([R-new-shaped-ports](#r-new-shaped-ports)).
* A source whose low level stays above 1 V (a pitch taken as a clock): a threshold per port ([R2](#r2)).
* A wanted cycle whose cut surprises in use: a cut chosen on the routing page ([R3](#r3)).
* A measurable cost of the ordering every tick (`cargo probe stats`): keep it in step with changes of route and
  assignment only ([R3](#r3)).
* The page skipped by habit, or asked for where a link only reads others ([R5](#r5)): ask only
  for the links the choice changes.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-27: initial decision

* A `Source` in the `Assign`; only level ports, each declaring its kind; the previous tick's level for every source;
  the applet itself skipped; the published level, before calibration.
* Names: the effect, the slot and a lowercase letter for the port's rank (`+1a`), distinct from the jacks `A` to `D`;
  the routing page wrote the letter before each output port; the submenu wrote `1:NOTE`; the probe read and wrote
  `1a`.
* Protocol 11. Input ports of the routing page left for a later lot.
* Signals then: a millisecond of delay heard or in the way: this tick's value for the slots to the left (answered by
  [R3](#r3)); the need of an internal trigger, `MELODY` clocked by `RATCHET` (answered by [R2](#r2)).

<a id="r1"></a>

### R1 — 2026-11-27: a port assigns, it does not modulate; it is named by its name

* `+1a` was judged not explicit. A first step put `+1:NOT` on screen, the value moved aside, `1:NOTE` elsewhere; the
  distinction between modulation and assignment replaced it.
* A port assigns strictly, the jack's settings kept inert; `=1:NOTE` on the applet's screen, the panel's value hidden;
  the submenu reduced to `INPUT` and `ASSIGNED`; the probe reads `input=1:note` or `1:#1`; the names come from
  `Reply::Instance` (`names`), still protocol 11, unpublished then.
* The letter `a`–`d` disappears everywhere, routing page included.

<a id="r2"></a>

### R2 — 2026-11-27: input ports read an internal port too

* `InputRoute` plugs each lane into an `InputSource`: a jack of its kind or a level port of another instance; neither
  the applet itself nor an audio port.
* A CV port takes the level, a trigger port is high from `INTERNAL_TRIGGER_MV` (1 V); the level is the previous
  tick's, so an internal clock arrived 1 ms late.
* Routing page: the right encoder from the jacks to the offered ports (`1:THRU`, `1:BURST`…); the row reads
  `CLOCK <- 1:THRU`.
* `OFF` (`InputSource::Off`), asked for on trial: a CV port at 0 V, a trigger port low (`e029434`). The same commit
  replaced `RATCHET`'s `1 A B` lights by a clock mark, the clock possibly coming from any input, and numbered slots
  1 to 4 wherever a person reads them (the probe's `@1` is the first slot).
* Protocol 11, unpublished: `Request::SetInput` carries an `InputSource`, `Reply::Instance::inputs` too; the probe's
  `cargo probe route @1 clock=1:thru` (or `1:#1`).
* Signal then: a fast clock badly served by the tick of delay: this tick's value for the slots to the left (answered
  by [R3](#r3)).

<a id="r3"></a>

### R3 — 2026-12-05: slots updated in the order of their links

* Issue #43 (D-058): `RHYTHM` clocks `NOTES` through an internal port, and the previous tick's value delayed the pitch
  by a tick after the trigger.
* `AppHost::update` updates the slots in link order, rebuilt every tick; a source already updated is read on this
  tick; a cycle is cut by the fixed rule (field 3); an applet reading its own outputs stays forbidden; the graph is per
  slot. Without links, nothing changes.

<a id="r4"></a>

### R4 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found on consolidation:

* A trigger input port routed to `OFF` reads what its port declares for it (`Rest`: low, high or another lane's
  source), not always low (D-046, revision of 2026-12-04); a CV port still reads 0 V.
* The empty applet is `-`, no longer named `NOTHING` (D-054).
* The assignments read by the update order are the host's pool (D-056), not the applets' state.
* The screen keeps at most five letters of a port's name (`SCREEN_PORT_LETTERS`); a signal of [R1](#r1) spoke of
  six.
* The commit of [R3](#r3) is `e61cc5d`, merged; the header named the branch `melody-timing`.

<a id="r5"></a>

### R5 — 2026-12-15: a page before replacing an applet that has links

* Asked for: a warning when the menu replaces an applet present in the internal routing, saying who reads what, with
  the choice to switch keeping the links, to switch unplugging them, or to cancel.
* The page `REPLACE` (`crate::replace`), opened by the menu's click on a slot with a link, either way; `KEEP`,
  `UNPLUG`, `CANCEL`, the last picked first; the links listed by the other instance (`AppHost::wires`), its name
  above its ends.
* On trial: the title `RATCHET -> TONE` said nothing of why the page was up, now `LINKED` at the top right; the other
  instance's name, at the left above its links, read as the slot's own end's, now above the other's ends. One line
  per link, `RESO <- 1:ENTROPIC:RANDOM`, was rejected: it does not fit 128 pixels.
* `UNPLUG` puts the others' input ports reading the slot to `OFF` and takes the input of the assignments that read
  it, their settings kept inert (`AppHost::unplug`, `AssignPool::unplug`). `KEEP` is the former behaviour.
* Found at review: a host's `select_app` left the page open, its choice then undoing the host's; a trigger port
  following a linked lane was not listed; freeing a whole entry lost the settings D-048 keeps for a jack picked
  again.

<a id="r6"></a>

### R6 — 2026-12-19: a level the applet gives

* `ACIDITY`'s `ENV` becomes a `Cv` port though its jack is rendered at the audio rate (D-051): its parameters hold no
  level to read.
* The host asks the applet first (`App::level`, nothing by default), then the parameters as before. A `Cv` port that
  neither gives a level for would be offered and read 0 V: a test goes through every applet's
  (`every_cv_port_of_every_applet_has_a_level`).

<a id="r-new-shaped-ports"></a>

### R-new-shaped-ports — 2026-12-19: a port is shaped as a jack is, an applet reads its own ports

* Asked for with the shared sources (D-new-shared-sources): operations (scale, shift, bounds) on another applet's
  output, as for a CV input; an output of an applet feeding an input or a setting of the same applet, a tick late if
  need be. It answers the signal "the need to transform an internal source" for the scale, the shift and the bounds.
* `Assign::assigns` and `Assign::shaped` go, with the submenu's `ASSIGNED`: a port has the jack's submenu. `SET` is
  now its effect at start rather than its only one (`Assign::plugged`).
* `Bus::offers`, `AppHost::set_assign` and `AppHost::set_input` no longer exclude the reader's slot; `Bus` no longer
  knows its reader. The order between slots is unchanged: a link to itself was already ignored there.
* Under `ADD` or `MUL`, the applet's screen shows the value and two characters of the port's name.
* The same bytes now mean something else: the shaping kept beside a port, without effect until now, would act. The
  patch's format moves to 2 on the module (D-060) and in the file (D-050); format 1 still reads, a port setting there.
* The probe shapes a port as a jack; the browser's lists offer an app its own ports.

<a id="r-new-replace-left"></a>

### R-new-replace-left — 2026-12-19: `REPLACE` left by the left click

* The left click, which did nothing on that page, leaves it as `CANCEL` does, whatever the choice picked, back to the
  applet kept (D-new-encoder-switches). The right click still does the choice picked.

<a id="r-new-four-letters"></a>

### R-new-four-letters — 2026-12-19: an output's name has four letters at most

* Asked for on use. Four ports were longer: `ENTROPIC`'s `RANDOM` becomes `RAND` (D-061), `RATCHET`'s `BURST` `BRST`
  (D-032), `SUPERSAW`'s `L/MONO` and `R/MONO` `L` and `R` (D-037). `SCREEN_PORT_LETTERS` and the two other cuts go, with the
  `letters` argument of `Source::write_name`.
* **No alias for the old names**, as asked. A patch finds an output by its name's hash (D-060): one saved before leaves the
  renamed outputs at `OFF` and loads `IN PART`. What reads a port keeps its source there, kept by rank. A file names both
  (D-050): the lines that cite an old name are skipped and said, and what they set starts as in a fresh applet, its
  input on the jack of its rank.
* Tests: `every_output_has_a_name_of_four_letters_at_most`, `a_patch_saved_before_an_output_was_renamed_loses_its_route_alone`, a
  `compile_fail` example on `Port::NAME_LETTERS`. `Port` sits in a module of its own, its fields private: an applet,
  below `apps`, could otherwise write one around the bound.

<a id="r-new-same-start"></a>

### R-new-same-start — 2026-12-19: a port starts as any other input

Follows D-035's revision of the same day: every input starts with `SET`, and keeps its effect from one source to the
next. [R-new-shaped-ports](#r-new-shaped-ports) had a jack go back to `ADD`.

<a id="r-new-every-port"></a>

### R-new-every-port — 2026-12-20: a port is read whether or not a jack is left for it

* A slot published four levels, one per lane of its sound: an applet could offer no more signals than there are jacks.
  It publishes twelve (D-046), each read as any other.
* An input's list grows with the ports: up to 48 of them with four applets of twelve, where 16 was the most. It stops at
  both ends as before, the jacks, the clock and the cells ahead of the ports.
