# D-063 — One directory and one user guide per applet

| | |
|---|---|
| **Identifier** | D-063 |
| **Date** | 2026-12-15 (last revision, [R-new-appid](#r-new-appid)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | this entry with the move of the single-file applets, the glossary and the presence test; the guides in later commits; [R1](#r1) with the last guides; [R-new-appid](#r-new-appid) with issue #95 |
| **Relations** | applies D-001 (an ADR gives the choices, the guide the usage, [R3](D-001-repository-conventions.md#r3)); the applets of D-043; the size attribution of D-052 unchanged |

## 1. Context

On 2026-12-06, `oc_core::apps` holds thirteen applets, laid out in two ways:

* eight are directories (`acidity/`, `entropic/`, `melody/`, `notes/`, `ratchet/`, `recorder/`, `rhythm/`,
  `supersaw/`);
* five are single files (`diagnostic.rs`, `gfx_demo.rs`, `nothing.rs`, `scope.rs`, `tone.rs`).

Six applets have a user guide, a `README.md` in their directory. Seven have none: `RATCHET`, `RECORDER`, `TONE`,
`SCOPE`, `DIAGNOSTIC`, `GFX DEMO` and `-`.

The existing guides are not checked against the code. `MELODY`'s says its steps are not saved, while they are saved
in the patch since D-050.

Since D-001 [R3](D-001-repository-conventions.md#r3), an entry of the journal keeps the choices and leaves usage
details to the applet's guide. A missing or stale guide therefore leaves those details nowhere.

The journal's glossary, then `journal/GLOSSARY.md`, fixes terms that the guides use too: jack, port, slot, freeze.

The test found an applet by a line starting `impl App for`: `impl super::App for X` or `impl<'a> App for X` escaped
it, and its floor of thirteen applets would not have noticed one missing (issue #95, [R-new-appid](#r-new-appid)).

## 2. Options considered

**Layout:**

* keep both forms: a file while the applet is small, a directory once it grows;
* **every applet a directory**, whatever its size.

**Where a guide lives:**

* **next to the code**, `apps/<name>/README.md`;
* in a documentation tree, `docs/apps/<name>.md`;
* in the repository's `README.md`.

**How guides stay current:**

* a rule in `AGENTS.md` only;
* the rule, and a test that every applet has a guide;
* the rule, and a test that a guide's settings table matches the applet's parameters.

**How the test finds the applets** ([R-new-appid](#r-new-appid)):

* the modules with a line starting `impl App for`, the definition `cargo xtask size` uses (D-052);
* every `AppId` of `AppId::ALL`, its type the one `Instance::new` builds, its module the directory that defines
  that type.

**The empty applet `-` (`nothing`):**

* left out of the rule;
* **held to it**, with a guide of a few lines.

**The development tools `DIAGNOSTIC` and `GFX DEMO`** ([R1](#r1)):

* exempt from the rule while they are kept;
* **held to it**, their guide saying they are development tools that may be removed.

**The glossary:**

* the journal's alone, `journal/GLOSSARY.md`;
* shared by the journal and the guides, `docs/GLOSSARY.md`.

## 3. Decision

**Layout:**

* Every module of `oc_core::apps` with a type that implements `App` is a directory, `apps/<name>/`, holding
  `mod.rs` and `README.md`.
* The module's path does not change (`apps::tone`), so neither does any API nor `cargo xtask size`'s attribution,
  which reads symbol paths (D-052).
* Modules that implement no applet stay as they are (`common/`, `bus.rs`, `fresh.rs`, `order.rs`, `param.rs`,
  `snapshot.rs`, `sound.rs`).
* `-` follows the rule like the others.
* So do the development tools `DIAGNOSTIC` and `GFX DEMO`; their guide opens by saying they are not meant for
  playing and may be removed ([R1](#r1)).

**The guide** (`apps/<name>/README.md`):

* It is written in English, for the user of the module.
* Its sections come in this order, each left out when it does not apply:
  1. what the applet does, with a link to its journal entry;
  2. *Patching*: the ports, their default jacks, what they carry;
  3. *Settings*: one table, with range, default and effect;
  4. *Editing*, for an applet with an editor;
  5. *CV inputs*: the assignable settings and their scales;
  6. *The screen*;
  7. *Through the probe*.
* It uses the terms of the glossary.

**Division with the journal:** the entry says what was chosen and why, and points to the guide. The guide says how
to use the applet, and points to the entry. Neither copies the other.

**Keeping guides current:**

* A change of an applet's behaviour updates its guide in the same commit (`AGENTS.md`).
* A test, `xtask/tests/applet_guides.rs`, checks that every applet module is a directory with a `README.md`,
  without exception ([R1](#r1)). The applets are those of `AppId::ALL`; each one's module is the directory under
  `apps/` whose code defines the type `Instance::new` builds for it, named by the instance's `Debug` text, and no two
  applets share one. The variants of `AppId`, as its derived `Deserialize` lists them, and `ALL` must match, and
  `AppId` carries no `serde` attribute that would make that list differ ([R-new-appid](#r-new-appid)).

**The glossary** moves to `docs/GLOSSARY.md`, shared by the journal and the guides.

## 4. Why

* **Every applet a directory rather than two forms.** One rule needs no judgement about when an applet has grown,
  and the test can check it without exceptions.
* **The guide next to the code rather than in `docs/` or the root `README.md`.** It sits in the change that alters
  the behaviour, where a review sees it. The root `README.md` already links each guide.
* **A presence test rather than a rule alone.** A rule alone did not prevent the gap of seven guides.
* **The applets from `AppId::ALL` rather than from `impl App for` lines** ([R-new-appid](#r-new-appid)). An applet
  reaches the menu only through `AppId`, so none escapes the list, however its `impl` is written; reading the type
  from the instance's `Debug` text needs no API added to `oc-core` for the test.
* **No test of the settings table.** Parsing Markdown against `PARAM_SPECS` would make every wording change a test
  failure. The presence test and the same-commit rule are tried first.
* **`-` held to the rule.** One exception would be the first of many; its guide costs a few lines.
* **The development tools documented rather than exempt** ([R1](#r1)). Exempting them was considered, since they
  may be removed; a guide that says so costs little, and keeps the rule without exceptions.
* **A shared glossary.** The guides and the journal describe the same module; two vocabularies would drift.

## 5. What would change our mind

* Guides that drift from the code despite the rule: test the settings table against the applet's parameters.
* Directories that hold a single `mod.rs` for long and get in the way: allow a file again for applets with no
  submodule, the guide beside it as `<name>.md`.
* Guides that repeat the journal's reasoning: cut them back to usage.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-06: initial decision

As above. The five single-file applets move into directories, the glossary to `docs/GLOSSARY.md`, and the presence
test (`xtask/tests/applet_guides.rs`) lands with its list of seven applets without a guide. The guides follow.

<a id="r1"></a>

### R1 — 2026-12-06: every applet has its guide

* The guides of `RATCHET`, `RECORDER`, `TONE`, `SCOPE`, `-`, `DIAGNOSTIC` and `GFX DEMO` are written.
* `DIAGNOSTIC` and `GFX DEMO` get one too, marked as development tools that may be removed; exempting them was
  considered and rejected.
* The test's list of applets without a guide, now empty, is removed: the test admits no exception.

<a id="r-new-appid"></a>

### R-new-appid — 2026-12-15: the applets from `AppId::ALL` (issue #95)

* The test looked for lines starting `impl App for`; `impl super::App for X` and `impl<'a> App for X` escaped it.
* It now takes every `AppId` of `AppId::ALL`, the type `Instance::new` builds for it (from the instance's `Debug`
  text), and the directory whose code defines that type (the lexer of D-017,
  [R-new-lexer](D-017-ci-and-lint-policy.md#r-new-lexer)), and no two applets may share a directory. The floor of
  thirteen applets goes: the list is the image's menu.
* `AppId::ALL` is written by hand. So that a variant left out of it does not escape the test (and the menu), the
  test also reads the variants from the list the compiler writes: the derived `Deserialize` hands their names to
  `Deserializer::deserialize_enum`, which a deserializer of the test's own records; the names and `ALL` must match.
  A `serde` attribute on `AppId` (`skip`, `rename`, `alias`) would make the list differ from the variants, so the test
  refuses one. `serde` becomes a development dependency of `xtask`, already in the workspace (D-065). The review
  found the way; dropping `Notes` from `ALL` fails the test.
* `cargo xtask size` keeps its own definition of an applet's module (D-052).
