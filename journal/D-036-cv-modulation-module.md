# D-036 — A shared module for modulation by a CV input (`oc_core::modulation`)

| | |
|---|---|
| **Identifier** | D-036 |
| **Date** | 2026-12-20 (last revision, [R-new-host-page](#r-new-host-page)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `0b5a9ee` (this entry, the extraction, `RATCHET` wired to it); [R-new-no-sweep](#r-new-no-sweep): branch `shared-sources`, step 28; [R-new-op-module](#r-new-op-module), [R-new-trace-module](#r-new-trace-module), [R-new-host-page](#r-new-host-page): branch `shared-sources`, step 28 |
| **Relations** | takes D-035's mechanics out of `RATCHET` for other applets (D-021); `oc-core` as the only holder of behaviour (D-002); drawn with `gfx` / `text` (D-030); second user `SUPERSAW` (D-037); extended by D-045, D-048 and D-056 ([R1](#r1)) |

## 1. Context

D-035 gave `RATCHET` a submenu to assign its inputs: the chain `clamp(cv × SCALE + SHIFT, MIN, MAX)`, the effect
`SET` / `ADD` / `MUL`, a sliding range seen, `CENTER`, a frame over the screen, two bars. All of it lived in
`apps/ratchet/mod.rs`, mixed with the burst's settings.

The need raised on 2026-11-18: extract the mechanics, to reuse them in other applets.

Needs that appeared since ([R1](#r1)): the probe reaching every applet's inputs (D-045), an input reading another
instance's port (D-048), the assignments kept outside the applets (D-056).

## 2. Options considered

**What to share:**

* **a module `oc_core::modulation`**: the types and the logic without a screen (`Assign`, `Effect`, the range seen),
  and an editor (`AssignEditor`) that follows the panel and draws the frame; the applet supplies only what depends
  on its parameter;
* a trait every parameter implements (name, value, range, applying the effect), and a generic editor over it;
* nothing, until a second applet needs it.

**Who draws the submenu's page** ([R-new-host-page](#r-new-host-page)):

* each applet, at the head of its own `render`;
* **the host**, in place of the applet's screen, from what the applet says of its parameter;
* the applet under a page the host lays over it.

## 3. Decision

**The module, without a trait.** The applet hands the editor a description of its parameter by value (`Param`: name,
value shown, positions on its bar) at each drawing.

**The host draws the page** ([R-new-host-page](#r-new-host-page)). An applet gives its submenu (`App::assign_menu`) and
the description of the parameter it is open on (`App::input_param`); `AppHost` draws either the page or the applet's
screen, and prepares the next frame of the one it draws. The choice is written once, in `dyn App`'s `draw` and
`make_ready`, which `testing::Standalone` goes through too.

**`oc_core::modulation`** (`crates/oc-core/src/modulation/`) holds:

* `Effect`, `UNIT_MV`, `multiplied` (`MULT` on an integer value);
* `Assign`: input, effect, operations; shaping, reading;
* `Ops` (`modulation::ops`), the operations in their order ([R-new-op-module](#r-new-op-module)); the formula before them is
  the probe's, for its older files (D-050);
* `modulation::trace`, the input's signal over the last seconds: what its applet gathers on every tick (`Readings`) and
  the columns the drawing keeps (`Trace`, [R-new-trace-module](#r-new-trace-module));
* `Rate`, a parameter's bounds, value at 0 V and volts-to-units ratio, for applets that describe their settings by it
  ([R1](#r1));
* `Source`, the input: a CV jack or an instance's port (D-048, [R1](#r1));
* the mark of a setting's input at the right of its row (`+CV1`, `=1:NOTE`, or a ring for none, [R1](#r1)).

**`modulation::editor`**: `AssignEditor`, the open submenu's state (line picked, readings since the last column);
`follow` tracks the panel and says whether it stays open; `observe` adds a reading; `render` draws the whole page: frame,
lines, signal and course ([R-new-op-module](#r-new-op-module), [R-new-trace-module](#r-new-trace-module)).

**`modulation::slots`** and **`modulation::pool`** ([R1](#r1)): a parameter's slot is its rank among its applet's
assignable parameters (D-045); the assignments of every instance live in the host's pool, and the applet keeps only
its submenu, an `AssignMenu` (D-056).

**What stays with the applet:**

* which parameters take an input (`ParamSpec::assignable`);
* each one's `SET` range, its mapping from volts to value;
* applying the effect to its value (`RATCHET`'s `count_from`, `time_from`, …);
* the value's text and its position on the bar;
* opening the submenu, following it and reading its input in `update`, and drawing its own screen, which it is never
  asked for while the submenu is open ([R-new-host-page](#r-new-host-page)).

The mechanics' tests are in `crates/oc-core/tests/modulation.rs`.

## 4. Why

* **A module rather than a trait per parameter.** A trait would make every parameter an object, while in `RATCHET`
  they are fields of one struct (`Burst`). A description by value is computed on demand and borrows nothing.
* **Extracting now rather than at the second applet.** Not recorded at the time. `SUPERSAW` took it up the same day
  (D-037).
* **The meaning of a parameter left to its applet rather than to the module.** The engine would otherwise have to
  know what every parameter means (D-045).

* **The page drawn by the host rather than by each applet** ([R-new-host-page](#r-new-host-page)). The page takes the
  whole screen and the render cache the applet may keep its own drawing in (D-071): drawing both loses the one or the
  other. Left to the applets, that rule was the same test written eleven times, twice in `WEAVE`.

## 5. What would change our mind

* An applet whose parameters do not fit `Param` (several bars, a value that is not a scalar): widen `Param`, or move
  to the trait.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-18: initial decision

* `oc_core::modulation` with `Effect`, `UNIT_MV`, `Assign`, `AssignLine`, `multiplied`, `usable_range`, `Window`, and
  `modulation::editor` with `AssignEditor`; no trait.
* The applet kept its `Assign`s, where it chose.
* `RATCHET`'s behaviour unchanged: same reference screens and tests.
* Signal then: the need to persist assignments (D-028) would put `Assign` in the serialised settings.

<a id="r1"></a>

### R1 — 2026-12-06: the module as other decisions grew it (recorded on consolidation)

Changes made by other decisions without a revision of this entry:

* D-045 (2026-11-22): an applet's inputs are reached through the `App` trait; a parameter's slot is its rank among
  the assignable ones (`modulation::slots`).
* 2026-11-26 (`2aea88e`): `draw_input` marks a setting an input can move, a ring while it has none, shared by every
  applet with assignable settings.
* D-048 (2026-11-27): the input is a `Source`, a jack or another instance's port, which assigns strictly.
* D-051 (2026-12-03): `Rate` describes a setting's response to an input, for `ACIDITY` and `MELODY`.
* D-056 (2026-12-05): the assignments move to the host's pool (`modulation::pool`); the applet keeps only its
  `AssignMenu`.
* `Assign` is serialised in the patch (D-050). The signal "persist assignments" is obsolete.

<a id="r-new-no-sweep"></a>

### R-new-no-sweep — 2026-12-19: the editor without the signal that sweeps its parameter

Follows D-035's revision of the same day: `CENTER` gone, the editor no longer takes `sweep`, and `usable_range` and
`Assign::center` go. `App::assign_sweep` stays, for a cell's number in a setting's unit (D-new-shared-sources).

<a id="r-new-op-module"></a>

### R-new-op-module — 2026-12-19: the operations and the page that edits them

Follows D-035's revision of the same day. `modulation::ops` holds the chain, apart from what reads an input; the editor
draws over the whole screen. What an applet supplies does not change.

<a id="r-new-trace-module"></a>

### R-new-trace-module — 2026-12-20: the signal kept in the render cache

Follows D-035's revision of the same day. An applet hands `AssignMenu::render` the render cache it is lent (D-071), and
draws nothing under the submenu: `WEAVE`, which keeps its steps' layout there, would otherwise have taken it back on every
frame. `Window` goes.

<a id="r-new-host-page"></a>

### R-new-host-page — 2026-12-20: the host draws the page

* Asked for on reading the change before it, where eleven applets each gained the same lines to draw the page in place of
  their screen. Nothing changes on the screen.
* An applet's `render` is its own screen alone again, and uses `RenderCache` only if it keeps something there.
* `Param` holds its value's text rather than borrowing it, so that an applet can return it.
* Tests: `the_host_draws_the_page_and_asks_nothing_of_the_applet_under_it`,
  `every_setting_has_a_page_that_follows_its_input` (`crates/oc-core/tests/input_page.rs`).
