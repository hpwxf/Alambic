# D-077 — The formats of a release, read behind a feature of their own

| | |
|---|---|
| **Identifier** | D-077 |
| **Date** | 2026-12-21 (last revision, [R-new-dev-formats](#r-new-dev-formats)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `panel-fixes`: this entry, the tests and the code in one commit; [R-new-dev-formats](#r-new-dev-formats): branch `screensaver-auto` |
| **Relations** | reads the stored formats of D-028 (the settings) and D-060 (the patches) and VCV Rack's document (D-028); the page `VERSION` (D-076) shows what is read and what is not; replaces the feature `older-patches` of D-060's R14; tested without it by D-017's R13 |

## 1. Context

A module's flash outlives several firmwares: it keeps its settings and patches in the format of the firmware that
wrote them. Each new format left a reader of the one before in the core for a while (D-028's `SettingsV5`, D-060's
formats 1 and 2), then a commit removed it. Which formats a firmware read was written nowhere but in the code, a
module two releases behind lost its calibration and its patches without a word, and the core kept the structures of
formats it no longer wrote.

Released so far: v0.7.0 wrote settings of format 1 and no patch; v0.8.0, settings of format 5 and patches of format
1. Between them and after, formats 2 to 4 and 6 of the settings and 2 of the patches were never released; format 6
is on modules built from `master`, their calibration in it ([R-new-dev-formats](#r-new-dev-formats)).

## 2. Options considered

**How the readers of the formats before are chosen:**

* always in the firmware, removed by a commit when judged old enough (as until now);
* one feature for every format before, off by default (D-060's R14);
* one feature per release: its formats, those written in development after it, and nothing older.

**What the core restores:** each format, by readers of its own; the current format alone, the older ones converted
into it first.

**A format older than all those read:** ignored, the defaults in use, as now; told as such.

**A format written in development after a release, never released** ([R-new-dev-formats](#r-new-dev-formats)):

* **behind the feature of the release before it**, with what that release wrote;
* read by every build, as the current format is.

## 3. Decision

**One feature of `oc-core` per release, `formats-X.Y`**, which reads the formats that release wrote and those written in
development after it, up to the next release. `formats-0.8`: the settings of formats 5 and 6 (format 6 written in
development after v0.8.0, [R-new-dev-formats](#r-new-dev-formats)) and the patches of formats 1 and 2. Each converts in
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
feature, `formats-0.8` today, the first release with this mechanism; more with more features, less without its
default ones (`cargo xtask build --no-default-features`). **The other backends read every release's formats**
(`all-formats`, which lists them all): the simulators and VCV Rack are not short of room. The workspace takes
`oc-core` without its default features, so that each backend says what it reads; `oc-core`'s own default is the
firmware's.

**At each release**, the formats it writes become its own feature when the next format changes, which the firmware's
defaults then take instead of the one before and `all-formats` adds; an older feature stays for a firmware built to
migrate a module that far behind, until removed.

**What is not read is told.** `settings::reads` and `patch::reads` say whether this firmware reads a format. The
settings' store looks for the highest format it holds, the current one first: one it reads is loaded, one older
it does not is reported (`SettingsStore::stored_format`) and the defaults are in use; a patch's first byte gives its
format. The page `VERSION` names it (D-076).

**The formats by firmware**, kept in `README.md` ("Formats by version"):

| Firmware | Settings written | Patches written | Read by the firmware by default |
|---|---|---|---|
| v0.7.0 | 1 | none | 1 |
| v0.8.0 | 5 | 1 | 5; patches 1 |
| this one | 7 | 3 | 7, 6, 5; patches 3, 2, 1 (`formats-0.8`) |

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
  ([R-new-dev-formats](#r-new-dev-formats)). It is what the feature's rule already says, and the firmware's default:
  a module built from `master` keeps its calibration across the update, and a build that reads no release before
  (`--no-default-features`) reads none of what came between, one rule for both.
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

<a id="r-new-dev-formats"></a>

### R-new-dev-formats — 2026-12-21: format 6 of the settings, behind `formats-0.8`

* The settings' format becomes 7 (D-028, [R-new-format-seven](D-028-settings-persistence.md#r-new-format-seven)).
  Format 6 was never released, but modules built from `master` hold it, their calibration in it.
* Read behind `formats-0.8`, as the feature's rule puts what was written in development after a release, rather than
  in every build: the firmware's default reads it, the table's row of this firmware reads 7, 6, 5.
* Tests: `oc_core::settings`'s own, with and without the feature.
