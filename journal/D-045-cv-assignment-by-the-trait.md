# D-045 — CV assignment through the `App` trait: one shared mechanism, reached by the probe

| | |
|---|---|
| **Identifier** | D-045 |
| **Date** | 2026-12-19 (last revision, [R-new-op-probe](#r-new-op-probe)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `cab6b5d` (entry and plan); `fc4c04c` (core, 12b), `06c97b8` (protocol 8, 12c), `0cc4889` (CLI, 12d), `8b44f2b` (web page, 12e), `e25b47d` (stack, 12f); adopted in `1a6d35b`; [R1](#r1) `169b13d`; [R2](#r2) `c1aefc6`; [R-new-fit-by-hand](#r-new-fit-by-hand): branch `shared-sources`, step 28; [R-new-op-probe](#r-new-op-probe): branch `shared-sources`, step 28 |
| **Relations** | extends D-035 (the assignment submenu) and D-036 (its mechanics in `oc_core::modulation`); extends D-043's model (the `App` trait, the probe's protocol); revised by D-056 (the assignments in the host's pool); its `Assign` reads another instance's port since D-048; assignments saved in the patch by D-050 and D-060 |

## 1. Context

On 2026-11-22 the probe set an app's parameters through the `App` trait (`param_specs`, `get`, `set`, D-043), and
`ParamSpec::assignable` already said that a parameter takes a CV. The assignment itself (`modulation::Assign`: input,
`SCALE`, `SHIFT`, `MIN` / `MAX`, effect) could only be read and set on the panel. The web page showed a CV mark with
nothing behind it.

On the module the submenu was shared (`modulation::editor::AssignEditor`, D-036), but the state around it was copied
into each of the three apps that took CVs (`TONE`, `RATCHET`, `SUPERSAW`): an array `assigns: [Assign; N]`, an
`assigning: Option<AssignEditor>`, the last CVs, the accessors, the reading of an input, opening, `follow`,
`observe` and drawing the submenu.

In all three apps, an `Assign`'s slot was **the parameter's rank among the `assignable` ones** of its `PARAM_SPECS`
(`RATCHET`: `COUNT` 0, `FIRST` 1, `SHAPE` 2, `PROB` 3; the faces `GATE` and `DIVISION` take none). A parameter's
index was therefore enough to name its assignment, with no table of its own in each app.

Later, the assignments left the applets' state for a pool kept by the host ([R2](#r2)).

## 2. Options considered

**How the probe reaches an assignment:**

* **A** — per app, through probe parameters: each app exposes its assignments as more parameters (`NOTE CV`,
  `NOTE SCALE`…). No protocol change, but six more parameters per assignable setting, names invented per app, and
  the page cannot tell that they form a subpanel.
* **B** — through the trait, the slot being the rank among the `assignable` parameters. The submenu's state and its
  dispatch move to a shared type of `modulation`. The protocol gains `GetAssign` / `SetAssign` and an `Assign`
  reply.
* **C** — a registry of modulations in the engine, outside the apps, applied before `update`. That is the shape of
  internal routing, but a CV's effect on a value (`MULT` on a count, `SET` on a note) is the app's own (D-036): the
  engine would have to know what each parameter means.

**Where `assign` / `set_assign` live:** default methods of the trait; methods of `dyn App` (12b); methods of
`AppHost`, once the host keeps the assignments ([R2](#r2)).

## 3. Decision

**B.**

* An assignment's slot is its parameter's rank among the `assignable` ones (`modulation::slots::slot_of`); the
  parameter's index names it.
* The host keeps the assignments in its pool and reaches one by instance and parameter index: `AppHost::assign` /
  `set_assign` ([R2](#r2), D-056).
* The trait gives `assign_sweep(index)`, the signal that sweeps the parameter end to end. The applet keeps the state
  of its submenu (`AssignMenu`) and what a CV does to its values (D-036).
* An assignment's input is a jack or an instance's port (`Source`, D-048) ([R3](#r3)).
* A value from the probe passes the bounds the submenu stops at (`Assign::check`, as `ParamSpec::check` for a
  parameter); an operation's are those it has on a number whatever the input, since the submenu keeps it from one input to
  the next; a full pool refuses (`Refused::Full`, D-056).

**The probe:**

* `GetAssign` and `SetAssign` (`crates/oc-protocol/src/lib.rs`); `DescribeApp` sends each assignable parameter's
  `Assign` after its `Spec`, so the page needs one exchange.
* The CLI: `cargo probe assign`, with `input=`, `mode=` and the operations by name, in the order typed (`mult=0.5 max=3`),
  which replace those the setting had; `ops=none` removes them ([R-new-op-probe](#r-new-op-probe)).
* The web page shows a field per line of the submenu: `INPUT`, `MODE`, `OP1` to `OP4` ([R-new-op-probe](#r-new-op-probe)).
* Neither fits an input to its signal: `CENTER` is gone ([R-new-fit-by-hand](#r-new-fit-by-hand)).

**The web page** builds one CV subpanel, instantiated under each assignable setting.

## 4. Why

* **B rather than A.** One mechanism serves the panel, the probe, the CLI and the page, with no code of its own in
  each app; A multiplies parameters and names, and hides that they form a subpanel.
* **B rather than C.** The app keeps what a CV does to its values (D-036); C would make the engine know what each
  parameter means.
* **The rank among the `assignable` rather than a table per app.** The three apps already placed their assignments
  that way; the parameter's index is enough.
* **Not default methods of the trait.** Each app's vtable would carry a copy: about 1.9 KiB of `.text` for seven
  apps, measured in 12b.
* **The host's pool rather than each applet's array** ([R2](#r2)). The reasoning is D-056's.

## 5. What would change our mind

* An app whose assignment does not follow the rank among the `assignable` (two parameters sharing an input, a
  parameter with two inputs): an explicit table from parameter to slot.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-22: initial decision, adopted

* Option B. The trait gained `assigns()` / `assigns_mut()` (the app's slice of assignments) and `assign_sweep`;
  `assign` / `set_assign` were methods of `dyn App`, derived once. The submenu's state moved to a shared type,
  `modulation::slots::Modulations`.
* Protocol 8 (`GetAssign`, `SetAssign`, the `Assign` reply); the CLI's `cargo probe assign`; one web subpanel.
* Adopted on the two criteria set at the proposal: reference screens identical after the sharing (12b), and the CLI
  setting an assignment on the module (12d). The web subpanel and `--center` under an LFO were tried on the module
  on 2026-11-24.
* Signal recorded then: routing between apps asking for a modulation from elsewhere than a CV input would bring C
  back; see [R3](#r3).

<a id="r1"></a>

### R1 — 2026-11-24: `CENTER` in the web page

The page gains the CLI's `CENTER`: it reads the stream at every tick for a few seconds, keeps the samples over a
span of the module's clock as `cargo probe` does, and fits the input by `oc_probe::apps::centered`, hence by the same
`Assign::center`. Firmware unchanged; the decision unchanged.

<a id="r2"></a>

### R2 — 2026-12-05: the assignments leave the applet (D-056)

* The assignments and their readings are no longer kept by each applet in a `Modulations<N>`, one cell per
  assignable setting, but by the host, in a shared pool where an entry exists only for an assignment other than
  `Assign::NONE`.
* A slot is still the setting's rank among the `assignable` ones.
* The probe keeps `GetAssign` / `SetAssign`, which go through `AppHost` instead of `dyn App`, and gains the refusal
  `Full`.
* The applet keeps only its submenu's state (`AssignMenu`).

<a id="r3"></a>

### R3 — 2026-12-06: recorded on consolidation, an input from another instance (D-048)

* Internal routing (D-048, 2026-11-27) gave `Assign::input` a `Source`: a jack or another instance's port.
* The signal of [R0](#r0) was met without C: the assignment gained a more general source, and the app still decides
  what it does to its values.

<a id="r-new-fit-by-hand"></a>

### R-new-fit-by-hand — 2026-12-19: no `CENTER` from the host either

Follows D-035's revision of the same day. [R1](#r1)'s button and `cargo probe assign --center` go, with the readings the
page collected for them; the `Assign` reply no longer carries the signal that sweeps its parameter (protocol 19). Field 2
weighed where `CENTER` ran for the probe: on the module, with a window of readings per slot, or on the host, which was
taken.

<a id="r-new-op-probe"></a>

### R-new-op-probe — 2026-12-19: the operations from the host

Follows D-035's revision of the same day: an `Assign` carries its operations in their order (protocol 21). The command
line takes the whole chain at once rather than a line by its number, for the order is what it says; `effect=`, `scale=`,
`shift=` go. The page edits a line at a time, as the submenu does, and shows what the module made of it, a blank line
closed up.
