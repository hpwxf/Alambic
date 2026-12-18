# D-052 — Settings shared by applets in `oc_core::apps::common`

| | |
|---|---|
| **Identifier** | D-052 |
| **Date** | 2026-12-17 (last revision, [R-new-rows](#r-new-rows)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | entry and implementation `e3fbc6a`; `2557b04` (`ACIDITY` renamed in the code); [R1](#r1) `6461a9c`; [R-new-rows](#r-new-rows) on branch `render-factor` |
| **Relations** | follows D-051's revision of 2026-12-04 (`SHAPE` and `WIDTH` shared by `SUPERSAW` and `ACIDITY`); D-043's parameter model; CV inputs through `oc_core::modulation` (D-036, D-045), `Rate` included; applets `TONE` (D-033), `SUPERSAW` (D-037), `ACIDITY` (D-051), `ENTROPIC` (D-061), `MELODY` (D-047), `NOTES` and `RHYTHM` (D-058); `cargo xtask size`'s report per applet (D-038); the encoder's acceleration (D-059); D-063 leaves the attribution unchanged |

## 1. Context

On 2026-12-04, renaming `WAVE` to `SHAPE` in `ACIDITY` (D-051) put a first shared module, `apps/shape.rs`, beside
the applets. It was not the only overlap:

* `NOTE` (C1 to C8, one volt per octave, `SET` from C4) was declared identically in `TONE`, `SUPERSAW` and
  `ACIDITY`;
* so was `LEVEL` (0 to 3 V in steps of 100 mV, 0 to 3 V over 0 to 5 V, `MUL` as a VCA);
* amounts from 0 to 100 % (steps of 1 %, 20 % a volt) were copied into `SUPERSAW` and `ACIDITY`, with their display;
* the note helpers (`frequency`, `note_name`, `frequency_from`…) lived in the `TONE` applet, which `SUPERSAW`,
  `ACIDITY`, `MELODY` and the parameter model imported;
* `SUPERSAW` moved its settings by its own functions (`amount_from`, `level_from`, `width_from`) while `ACIDITY`
  and `MELODY` went through `Rate`;
* each applet bounded its encoder's step by hand.

`cargo xtask size` attributes a function to the applet whose module it carries. A shared module had to be added by
hand to its `NOT_APPLETS` list, or it showed as an applet (it happened to `shape`).

`LEVEL`, `NOTE` and the amounts were to be factored out, and the shared parts kept in a subdirectory, for tidiness
and so that `xtask size` would recognise them.

Later, `xtask size` listed `SNAPSHOT` as an applet: a shared module added flat under `apps/` had been missed again
([R1](#r1)).

## 2. Options considered

**Where shared settings live:**

* **A** — a subdirectory `apps/common/`, one module per setting (`note`, `level`, `amount`, `shape`): each one's
  spec, `Rate`, display and helpers; `xtask size` treats `common` as shared once and for all.
* **B** — shared modules flat under `apps/`, each added to `NOT_APPLETS`: less depth, but a shared module reads like
  an applet in the directory, and each addition touches `xtask`.
* **C** — the whole applet framework in the subdirectory, `param`, `sound` and `bus` included: `NOT_APPLETS` would
  shrink to `common`, but some fifty paths would change in six crates (probe, protocol, simulator), for modules that
  are the applets' model rather than settings they share.

**How `xtask size` tells an applet from shared code** ([R1](#r1)):

* a list of the modules that are not applets (`NOT_APPLETS`);
* a module is an applet when one of its types implements `App`.

## 3. Decision

**Option A**; `param`, `sound` and `bus` stay where they are.

* `oc_core::apps::common` holds what several applets share, each module with its spec, `Rate`, display and helpers:
  `note`, `level`, `amount`, `shape`, and since [R2](#r2) `marks` and `steps`. The list and their users are in
  `crates/oc-core/src/apps/common/mod.rs`.
* What several applets draw alike is drawn there once too ([R-new-rows](#r-new-rows)): a row of a list of settings
  (`row`: label, value, input, the picked row inverted or on a band, as a `Look` lays them out, which the applet's
  own layout reads its edges from) and the title bar's step and tempo (`title`). An applet draws what is its own on
  the row (a curve, marks) itself.
* An applet keeps only what is its own, its starting values included (A4 and 1 V for `TONE`, A2 and 1 V for
  `SUPERSAW`, C2 and 1.5 V for `ACIDITY`).
* Every setting that has a `Rate` goes through it, `SUPERSAW` and `TONE` included: one computation of an input on a
  setting.
* `ParamSpec::turned` gives a detent's step on any number, bounded, and since D-059 accelerated ([R2](#r2)).
* `cargo xtask size` counts as an applet a module of `oc_core::apps` with a type that implements `App`; every other
  module counts as shared, with no list to keep ([R1](#r1)). `common` stays the place of shared settings for what it
  says about the code, no longer for `xtask`.

## 4. Why

* **A rather than B.** A shared module does not read like an applet, and adding one does not touch `xtask`.
* **A rather than C.** C changes some fifty paths in six crates for modules that are the applets' model, not
  settings they share.
* **One `Rate` per setting.** An input moves a setting by one computation, whichever applet carries it.
  Behaviour changed by less than a millivolt or a permille: `Rate` rounds to nearest where `SUPERSAW` and `TONE`
  truncated, and `MUL` on `SUPERSAW`'s `WIDTH` multiplies the whole width (D-051). Reference screens unchanged;
  firmware `.text` 161 668 → 160 756 bytes.
* **Drawing once** ([R-new-rows](#r-new-rows)). Each applet's `render` inlined its own copy of the same row and
  title bar, a few hundred bytes of ITCM each: drawn once, firmware `.text` fell by 1 452 bytes, screens unchanged.
  The extras stay with the applet: passed as closures, they kept half the gain.
* **Implementing `App` rather than a list** ([R1](#r1)). The list was missed twice (`shape`, `snapshot`), the pitfall
  the subdirectory was meant to avoid. The methods `dyn App` keeps are always in the image, so their names identify
  every applet.

## 5. What would change our mind

* A setting of the same name that must differ from one applet to another (a `LEVEL` up to 6 V, a `NOTE` over another
  range): it takes its spec back into the applet rather than parametrise `common`.
* `apps::param` / `apps::sound` paths awkward beside `apps::common`: option C, in one commit.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-04: initial decision

* Option A, with `note`, `level`, `amount` and `shape`; the note helpers moved out of `TONE`.
* `SUPERSAW` and `TONE` through `Rate`; `SUPERSAW` reads and writes its values through the parameter model to turn
  the encoder.
* `ParamSpec::turned`, used by `ACIDITY`, `SUPERSAW` and `TONE`.
* `cargo xtask size`: `common` in `NOT_APPLETS`, and `ACIDITY` named as in the menu.

<a id="r1"></a>

### R1 — 2026-12-06: an applet is a module that implements `App`

* `cargo xtask size` listed `SNAPSHOT` among the applets: `apps/snapshot.rs` (capturing and restoring the patch,
  D-060), added flat under `apps/`, was missing from `NOT_APPLETS`.
* The list goes: `xtask` takes for an applet a module of `oc_core::apps` with a type that implements `App`
  (`<… as oc_core::apps::App>` in a function's name). Every other module (`common`, `param`, `sound`, `bus`,
  `order`, `snapshot`, or a later one) counts as shared without a line to write.

<a id="r2"></a>

### R2 — 2026-12-06: recorded on consolidation, `common` grew

The text had not followed these changes; the code had.

* `common` gained `marks` (bars beside a value showing where a setting puts values drawn evenly, for `MELODY`,
  `NOTES` and `RHYTHM`) and `steps` (the playhead, a pulse on a port, signed values, for `NOTES`, `RHYTHM` and
  `RECORDER`), both on 2026-12-05 with D-058.
* `ENTROPIC` (D-061) uses `level` and `amount`.
* `ParamSpec::turned` takes a `Turn`, the detents with the pace they were turned at (D-059).

<a id="r-new-rows"></a>

### R-new-rows — 2026-12-17: rows and title bars drawn once

* `common` gains `row` (a row of a list of settings, for `CONTOUR`, `ENTROPIC`, `ACIDITY`, `SUPERSAW`, `MORTAR`,
  `WEAVE`, `CATALYST`, `RATCHET` and `RECORDER`) and `title` (the title bar's step, `07/16`, and tempo, `120 BPM`, for
  `MELODY`, `NOTES`, `WEAVE`, `CATALYST` and `RATCHET`): drawing, not settings, shared to save the ITCM each
  applet's inlined copy cost.
* An applet using `row` names its `Look` once and takes every edge of its layout from it (the title's, a curve's
  or marks' place), so that the rows and what must agree with them cannot drift apart.
