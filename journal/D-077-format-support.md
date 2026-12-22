# D-077 — The formats of a release, read behind a feature of their own

| | |
|---|---|
| **Identifier** | D-077 |
| **Date** | 2026-12-22 (last revision, [R-new-release](#r-new-release)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `panel-fixes`: this entry, the tests and the code in one commit; [R1](#r1): branch `screensaver-auto`; [R-new-release](#r-new-release): branch `release-0.9`, with release 0.9.0 |
| **Relations** | reads the stored formats of D-028 (the settings) and D-060 (the patches) and VCV Rack's document (D-028); the page `VERSION` (D-076) shows what is read and what is not; replaces the feature `older-patches` of D-060's R14; tested without it by D-017's R13 |

## 1. Context

A module's flash outlives several firmwares: it keeps its settings and patches in the format of the firmware that
wrote them. Each new format left a reader of the one before in the core for a while (D-028's `SettingsV5`, D-060's
formats 1 and 2), then a commit removed it. Which formats a firmware read was written nowhere but in the code, a
module two releases behind lost its calibration and its patches without a word, and the core kept the structures of
formats it no longer wrote.

Released so far: v0.7.0 wrote settings of format 1 and no patch; v0.8.0, settings of format 5 and patches of format
1; v0.9.0, settings of format 7 and patches of format 3 ([R-new-release](#r-new-release)). Between them, formats 2 to
4 and 6 of the settings and 2 of the patches were never released; format 6 is on modules built from `master` before
v0.9.0, their calibration in it ([R1](#r1)).

## 2. Options considered

**How the readers of the formats before are chosen:**

* always in the firmware, removed by a commit when judged old enough (as until now);
* one feature for every format before, off by default (D-060's R14);
* one feature per release: its formats, those written in development after it, and nothing older.

**What the core restores:** each format, by readers of its own; the current format alone, the older ones converted
into it first.

**A format older than all those read:** ignored, the defaults in use, as now; told as such.

**What the firmware of a release reads by default** ([R-new-release](#r-new-release)):

* the current formats and the release before's, every time;
* **the current formats alone at v0.9.0**, the release before's behind its feature; the current and the one before
  from then on.

**The way across from v0.8.0** ([R-new-release](#r-new-release)): an image built with `formats-0.8` shipped with
the release; **built from source by who needs it**.

**A format written in development after a release, never released** ([R1](#r1)):

* **behind the feature of the release before it**, with what that release wrote;
* read by every build, as the current format is.

## 3. Decision

**One feature of `oc-core` per release, `formats-X.Y`**, which reads the formats that release wrote and those written in
development after it, up to the next release. `formats-0.8`: the settings of formats 5 and 6 (format 6 written in
development after v0.8.0, [R1](#r1)) and the patches of formats 1 and 2. `formats-0.9`: nothing yet, v0.9.0's formats
being the current ones; it takes their readers when the next format changes ([R-new-release](#r-new-release)). Each
converts in
memory into the current format (`oc_core::formats::v0_8`): the settings into `Settings`, a patch into a record of the
current format, which alone `AppHost::restore` reads; the core keeps no structure of a format before, the converters
alone do.

**The features add up.** `oc_core::formats` is the one place that knows which release reads what: `reads_settings`,
`convert_settings`, `reads_patch` and `convert_patch` each try every release whose feature is on; the stores and the
restore call them alone. A release's module is added, or retired, with one line in each. The helpers the converters
share sit behind an internal feature, `converters`, which each `formats-X.Y` implies. A converter names the format it
writes, checked against the current one when built: a change of format stops the build until each converter is
brought to it, or chained into the next release's.

**The firmware reads by default the current release's formats and the one before's**: `oc-firmware`'s default
feature, `formats-0.9` today; more with more features, less without its default ones (`cargo xtask build
--no-default-features`). **v0.9.0 is the exception** ([R-new-release](#r-new-release)): its firmware reads by default
its own formats alone, `formats-0.8` kept for a build that asks for it (`cargo xtask flash --features formats-0.8`),
the way across for a module updated from v0.8.0; the release ships no image built with it. Until migrated, what
v0.8.0 left stays in the flash only while nothing is saved over it, which the README's "Updating from v0.8.0" says.
From v0.9.0 on, the development towards the next release reads its own formats and v0.9.0's (`formats-0.9`), and the
next release does the same. **The other backends read every release's formats**
(`all-formats`, which lists them all): the simulators and VCV Rack are not short of room. The workspace takes
`oc-core` without its default features, so that each backend says what it reads; `oc-core`'s own default is the
firmware's.

**At each release**, the formats it writes get a feature of their own, empty until the next format changes, which
the firmware's defaults then take instead of the one before and `all-formats` adds; an older feature stays for a
firmware built to migrate a module that far behind, until removed. An empty feature does not imply `converters`, whose
helpers would be unused; it does with its first converter.

**What is not read is told.** `settings::reads` and `patch::reads` say whether this firmware reads a format. The
settings' store looks for the highest format it holds, the current one first: one it reads is loaded, one older
it does not is reported (`SettingsStore::stored_format`) and the defaults are in use; a patch's first byte gives its
format. The page `VERSION` names it (D-076).

**The formats by firmware**, kept in `README.md` ("Formats by version"):

| Firmware | Settings written | Patches written | Read by the firmware by default |
|---|---|---|---|
| v0.7.0 | 1 | none | 1 |
| v0.8.0 | 5 | 1 | 5; patches 1 |
| v0.9.0 | 7 | 3 | 7; patches 3 (6, 5 and patches 2, 1 with `formats-0.8`, not by default) |

## 4. Why

* **A feature per release rather than one for every format before.** A release is what a player has on a module;
  "the formats of 0.8" says what a firmware reads in the terms of the releases, and two features add up.
* **The one before by default rather than nothing.** A player updates from the release before without losing the
  calibration or the patches, as since D-028; one further behind flashes the firmware with the feature they need,
  where one exists (none for v0.7.0).
* **Every release on the other backends rather than the firmware's choice.** A Rack patch keeps the settings and slots
  of the version that saved it, however old: it loads wherever it can, and the room it costs matters only on the
  module.
* **A format of development behind the release before it rather than read by every build**
  ([R1](#r1)). It is what the feature's rule already says, and the firmware's default:
  a module built from `master` keeps its calibration across the update, and a build that reads no release before
  (`--no-default-features`) reads none of what came between, one rule for both.
* **v0.9.0 without the release before by default** ([R-new-release](#r-new-release)). Asked for, to save room on
  the module alone: the release's firmware starts with its formats alone, and the rule of the current and the one
  before holds from it on; VCV Rack, the browser and the simulators, not short of room, keep `all-formats`. A
  module updated from v0.8.0 is not left behind: a firmware built with `formats-0.8` reads its formats, `VERSION` and
  `MIGRATE` write them again, and the default image then reads them; until then the default image shows them too
  old rather than losing them, as long as nothing is saved over them.
* **Built from source rather than a second image in the release** ([R-new-release](#r-new-release)). Asked for: the
  release publishes only the firmware it supports; the older formats stay a contributor's build, compiled by no CI
  step (`TESTING.md`, "What is not tested yet").
* **A feature for a release before it has anything to read.** The firmware's defaults and `all-formats` name it now,
  so that the first change of format after v0.9.0 fills it and touches nothing else.
* **One dispatch rather than a test of each feature at each use.** A second release's feature would otherwise touch
  every store and every test of a format; with one place, `formats-0.8` and the next coexist without either knowing
  the other.
* **Converted before the restore rather than restored as they are.** The core restores one format, its structures
  today's; what is old stays in one module per release, which a retired release takes away whole.
* **Told rather than ignored.** A module two releases behind otherwise started on the defaults, its patches `????`,
  with nothing to say why.

## 5. What would change our mind

* A format older than every feature still asked for by players: a tool on the host (the probe) converting it, rather
  than a feature on the module.
* The defaults costing more room than the ITCM leaves (`cargo xtask size`): the one before off by default.
* Players updating from a release before who cannot build from source, or a build with an older feature found
  broken at the time it is needed: an image of it in the release, or a CI step that compiles it.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-21: initial decision

* The text above. Asked for: the feature `older-patches` to read the settings' formats too, one feature per firmware
  release, the current one and the one before by default with more forced on demand; the page `VERSION` to tell a
  format older than all those read; a table of the formats by firmware in the documentation.
* Then asked for: by default the firmware reads the current release and the one before (only `formats-0.8` today),
  features of several releases coexist, and the other backends, not short of room, read them all.
* Tests: `crates/oc-core/tests/patch.rs` and `crates/oc-core/tests/version.rs`, `oc_core::settings`'s and
  `oc_core::version`'s own, run with and without the feature (`cargo test --all-features`, `cargo test --package
  oc-core --no-default-features`); `oc-vcv-ffi`'s `settings_too_old_to_read_are_told_not_applied`.

<a id="r1"></a>

### R1 — 2026-12-21: format 6 of the settings, behind `formats-0.8`

* The settings' format becomes 7 (D-028, [R10](D-028-settings-persistence.md#r10)).
  Format 6 was never released, but modules built from `master` hold it, their calibration in it.
* Read behind `formats-0.8`, as the feature's rule puts what was written in development after a release, rather than
  in every build: the firmware's default reads it, the table's row of this firmware reads 7, 6, 5.
* Tests: `oc_core::settings`'s own, with and without the feature.

<a id="r-new-release"></a>

### R-new-release — 2026-12-22: v0.9.0 reads its own formats alone by default

* Asked for, preparing release 0.9.0, to save room on the module: the firmware reads by default the formats it
  writes (settings 7, patches 3) and not v0.8.0's, the other backends still every release's; `formats-0.8` stays,
  for a build that asks for it, and the release ships no image of it; `formats-0.9` is created, on by default, and
  takes v0.9.0's readers until the next release; from then on, the current release's formats and the one before's
  by default.
* `oc-core`'s and `oc-firmware`'s default feature becomes `formats-0.9`, empty, without `converters`;
  `all-formats` takes both, so VCV Rack and the simulators still read v0.8.0's; the probe takes `all-formats` too,
  for the patch files of every release. A module updated from v0.8.0 builds the firmware with `formats-0.8`, and
  saves nothing over its old settings and patches until migrated (README, "Updating from v0.8.0").
* Tests: unchanged, the readers of v0.8.0's formats tested with every feature (`cargo test --all-features`) and the
  default firmware's case by `cargo test --package oc-core --no-default-features`, which reads the same formats as
  the default while `formats-0.9` is empty; the module, `TESTING.md` 9.3w.
