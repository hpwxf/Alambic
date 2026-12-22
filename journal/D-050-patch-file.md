# D-050 — Save and restore the module's patch through the probe, in a TOML file

| | |
|---|---|
| **Identifier** | D-050 |
| **Date** | 2026-12-22 (last revision, [R-new-no-global-table](#r-new-no-global-table)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | ADR and implementation in one commit; [R1](#r1) with D-060; [R2](#r2) recorded on consolidation; [R3](#r3) with its fixes (issue #75); [R4](#r4) with D-029's R12 (issue #83); [R5](#r5): branch `shared-sources`, step 28; [R6](#r6), [R7](#r7): branch `shared-sources`, step 28; [R8](#r8): branch `panel-fixes`; [R9](#r9): branch `readme-v0.9`; [R-new-no-global-table](#r-new-no-global-table): branch `cells-only` |
| **Relations** | read and written by the probe (D-029) and its app model (D-043, D-045, D-046, D-048); adds to `App` an own state (`MELODY`'s steps, D-047; `NOTES`'s and `RHYTHM`'s, D-058); protocol 12; touches neither the calibration nor the system settings (D-027, D-028); the patch saved on the module itself in D-060; `-` named by D-054 |

## 1. Context

The request (2026-11-27): an accessory that saves the module's state through the probe, then restores it later, in
a simple local file: a list of instructions or, better, a structured file. The module did not keep its patch (apps,
routes, settings, assignments) from one power-up to the next.

The probe already read almost everything: the apps per slot, their output and input routes, each parameter's value,
each assignable parameter's input. It lacked what is not a parameter: `MELODY`'s steps (their places and rhythms).

A file saved did not always load back as it was ([R3](#r3)): which errors of the module or the port a load passes
over, and which end it, had to be settled, and a file could name a slot twice.

A port read by a setting can now be shaped (D-048): the fields a file kept beside it without effect would act. The
module has a clock and cells of its own, which its applets read (D-074) ([R5](#r5)).

## 2. Options considered

**Content:**

* what the protocol gives, `MELODY`'s steps dropped on load;
* everything, steps included, through an extension of the protocol.

**Format:** TOML by names; JSON by names; a list of `cargo probe` commands to replay.

**Keys:**

* by index: fragile when a setting is added;
* by names (`MELODY`, `LENGTH`, `CLOCK`), as the probe already reads them.

**Loading:**

* replace the four slots;
* merge the file's slots with what is running.

**What the module refuses, or a port that fails, while loading** ([R3](#r3)):

* every error reported in the list of what was skipped, the load going on;
* a value, a route, an input, an assignment or a state the module refuses reported and skipped, anything else
  ending the load.

**A slot named twice** ([R3](#r3)): one of the two entries kept; the patch refused.

**An app's own state:**

* hidden parameters (`STEP 1` to `STEP 32`);
* an opaque state the app serialises itself (`postcard`), exchanged in pieces, which the host tool, sharing
  `oc-core`, can read back for the apps it knows.

**A piece for another target than the pieces before it** ([R4](#r4)):

* the pieces before forgotten and the assembly started again from it;
* the piece refused, nothing started.

## 3. Decision

Everything, steps included; TOML by names; the four slots replaced, never the calibration nor the system settings;
an own state per app. Commands `cargo probe save` and `cargo probe load`; the file's layout is in
`crates/oc-probe/src/patch.rs`.

**The file** (`format = 3`; 2 and 1 are still read, [R6](#r6), in 1 an input on a port taken as a port just picked, [R5](#r5)):

* keys by names, values written as the probe writes and reads them back (`"16"`, `"MAJOR"`, `"A4"`, `"1:THRU"`,
  `"x0.50"`);
* `focus` first, then one `[[slot]]` per slot (`slot` 1 to 4, `app`), with its tables `outputs`, `inputs`,
  `params`, `assigns` and `state`;
* an input in `assigns` with its `input`, its `mode` and its `ops`, a list in their order, `["MULT 0.50", "MAX +5.00"]`,
  left out when there is none ([R6](#r6));
* a table `[clock]` and one `[[cells]]` per cell in use ([R9](#r9), [R-new-no-global-table](#r-new-no-global-table)) (`cell = "G1"`), each with the settings its page shows, under
  the names it gives them (`KIND = "ENV"`, `IN = "CLKx4"`, `HOLD = "80MS"`), a time, a rate or a level written whole
  where the page rounds it. A table left out, a setting left out, is as the module starts
  ([R5](#r5)).

**Own state:**

* `App::save_state` writes the state serialised by `postcard` (at most `STATE_MAX`, 256 bytes); `App::load_state`
  reads it back and bounds it; nothing by default;
* an app keeps there what is not a parameter: its drawn steps (`MELODY`, `NOTES`, `RHYTHM`), its position and draws
  staying its own;
* the tool writes `MELODY`'s steps as readable arrays (`places`, `plays`, `ties`), the state of any other app in
  hexadecimal.

**Protocol 12**: `Request::GetState { app, offset }` answers `Reply::State` (the total and at most 64 bytes from
`offset`); `Request::SetState { app, offset, length, bytes, last }` sends a piece of at most 32 bytes, which the
server assembles and has the app read on the last one; a piece that does not follow the one before, or names another
target than the first piece, is refused and starts nothing ([R4](#r4)). New variants go last (stable ranks).

**Loading:**

1. the four slots take the file's apps (`-` for an absent one, [R2](#r2));
2. every output is cut;
3. the clock and the cells, put back as the module starts then set, now that the apps whose ports they may read
   are there ([R5](#r5)); then, slot by slot, the file's routes;
4. the parameters are set twice (crossed bounds);
5. the assignments and the inputs, once every app is there (they may read another's port);
6. the own state;
7. the focus last.

What is skipped, reported in a list, the rest loaded ([R3](#r3)):

* a slot outside 1 to 4, an app, a port or a setting the module does not know (a setting removed since);
* a text that does not read as its value;
* a setting of the clock or of a cell that does not read, or that the module refuses (a link to a port that is gone): it
  stays as the module starts, the others loaded; the whole cell if it is its `KIND`;
* settings of the clock or of a cell that contradict each other, the last on its page taken;
* a table the tool does not know, in the file or in a slot, most likely misspelt;
* a value, a route, an input, an assignment or a state the module refuses; a value refused in the first of the two
  rounds is set again in the second, and reported only if refused there too.

What ends the load, as an error ([R3](#r3)):

* a patch naming a slot or a cell twice, refused before the module is touched, and by `Patch::from_toml` on reading;
* the port failing or not answering in time;
* any other refusal of the module.

**On the module** ([R1](#r1)): the same content, loaded in the same order (`AppHost::restore`), is kept in the flash
by D-060 as a `postcard` value stream; the TOML file stays the exchange with the host. The two formats are not
converted into each other.

## 4. Why

* **TOML by names rather than JSON, a command list or indices.** A file one reads and edits by hand, independent of
  the internal order of settings. The reasons against JSON and a command list were not recorded at the time.
* **Everything rather than the parameters alone.** The request is to restore the module's state; `MELODY`'s steps
  are part of it.
* **An opaque own state rather than hidden parameters.** The state stays the app's business and goes through a
  generic channel; the probe's path, already tested, serves the rest.
* **`format = 1` brought up to date on reading rather than refused** ([R5](#r5)). Files are kept and
  shared; the difference is one rule, applied once, in `Patch::from_toml`. Read on a computer, it costs the module nothing,
  and the file is how a patch saved before comes to a firmware that no longer reads it (D-060,
  [R7](#r7)); its shaping becomes operations by the core's conversion of v0.8.0's patches, which the probe builds
  with (`oc_core::formats::v0_8::Shaping`, [R8](#r8)).
* **Pieces of 32 bytes rather than a free-length slice.** The requests carry no free-length slice.
* **A piece for another target refused rather than starting the assembly again** ([R4](#r4)). A piece past offset
  0 cannot start a state; started again, it would be assembled after nothing and read as a whole.
* **Replacing the slots rather than merging.** Not recorded at the time.
* **A refusal skipped, a failing port ending the load, rather than every error skipped** ([R3](#r3)). A refusal
  concerns one setting, and the module answered it. A timeout leaves a reply that may come late, which the next
  request would take as its own, every answer after it mis-paired; a state cut by a failure is left half
  assembled on the module.
* **A slot named twice refused rather than one of the two kept** ([R3](#r3)). Which one the file meant cannot be
  told; loading both applied the first's settings to the second's app.

## 5. What would change our mind

* An own state larger than 256 bytes (an app with samples): more pieces, or a larger buffer.
* The web page wanting the same file: move the TOML reading and writing into a module outside the `cli` feature.
* A need to move a patch between the module's flash and a file: let the probe read and write the module's record
  ([R1](#r1)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-27: initial decision

As above, the four slots replaced, `NOTHING` for an absent slot, protocol 12. Signal of change since obsolete: the
patch saved on the module itself, a standing reserve, with the same content serialised by `postcard` in the flash
(answered by [R1](#r1)).

<a id="r1"></a>

### R1 — 2026-12-05: the patch saved on the module itself

* D-060 lifts the reserve: the module keeps eight patches in its flash, as a stream of `postcard` values, not this
  file's TOML, which stays the exchange with the host.
* The content is this one, loaded in the same order (`AppHost::restore`); the own state goes through the same
  `App::save_state` / `load_state`.

<a id="r2"></a>

### R2 — 2026-12-06: `NOTHING` is `-` (recorded on consolidation)

* D-054 (2026-12-04) renamed the empty slot `NOTHING` to `-`. The file names an absent slot's app as `-`
  (`AppId::Nothing.name()`).
* Since D-058, `NOTES` and `RHYTHM` keep their steps in their own state too, written in hexadecimal.

<a id="r3"></a>

### R3 — 2026-12-09: refusals skipped, a failing port ends the load, a slot named twice refused

* Issue #75: the loading dropped every error of its settings, a timeout included, so that a setting the module
  refused in the second round was not reported and a late reply was taken by the next request; routes, inputs,
  assignments and the state reported a port failure as a skip and went on.
* A refusal of the module is now reported and skipped, the rest of the file loaded; a port that fails or does not
  answer, or any other refusal, ends the load.
* Two `[[slot]]` entries with the same `slot` both loaded, the first's settings applied to the second's app. Such a
  patch is now refused, read from a file or not.

<a id="r4"></a>

### R4 — 2026-12-10: a state's pieces tied to their target (issue #83)

* Pieces begun for one app and ended for another loaded the first's bytes into the second, which accepted them
  when both ran the same app. The server keeps the target of the first piece and refuses a piece for another one
  (`OutOfRange`); a session that ends forgets a state half sent. Detail in D-029
  ([R12](D-029-live-probe.md#r12)).

<a id="r5"></a>

### R5 — 2026-12-19: format 2, format 1 still read

* Follows D-048's revision of the same day: a port is shaped as a jack is. `format = 2`; in a file of `format = 1`
  the fields beside a port become neutral, with `effect = "SET"`, which is what they did.
* The input is now read before its other fields: it brings the effect such an input starts with, which the file's
  `effect` then replaces; the command line does the same, whatever the order its fields are typed in.
* `[clock]` and `[[global]]` (D-074), in the same format: a file without them, and so any of before, reads
  as a module whose clock and cells are as it starts. `cargo probe clock` and `global` set them one by one, with the
  same names and texts (`oc_probe::shared`).
* A clock or a cell is sent whole, then a setting at a time if that fails. At first one link to a port that was gone lost
  the tempo with it, where the module's own patch keeps the link.
* `[clok]` used to load in silence, the clock as it starts. Refusing the file would do as well for a typing error, but
  not for a table a later version adds; it is said with what is skipped.
* The protocol moves to 18: a module from before would give the probe a port's inert fields, which a file of format 2
  would then bring to life.

<a id="r6"></a>

### R6 — 2026-12-19: an input's operations

Follows D-035's revision of the same day. `scale`, `shift`, `min`, `max` and `effect` give way to `mode` and `ops`. A file
of format 1 or 2 is read as the module reads a patch of those formats (D-060); a file that mixes both ways for one input is
mistaken, and that input passed over. A tool of before refuses format 3, rather than load inputs without their shaping.

<a id="r7"></a>

### R7 — 2026-12-20: the older files still read, by the probe alone

Follows D-060's revision of the same day: the module no longer reads the formats before, the file still does. What turns a
scale, a shift and two bounds into operations is the probe's (`crates/oc-probe/src/shaping.rs`).

<a id="r8"></a>

### R8 — 2026-12-21: one conversion of a shaping, the core's

* The probe turned a file's `scale`, `shift`, `min` and `max` into operations with a copy of its own of the formula
  the core keeps to convert v0.8.0's patches (D-060). It now builds the core with `formats-0.8` and uses its
  `Shaping`; the copy and its file go, its two tests move beside the core's
  (`it_becomes_the_operations_that_do_the_same`, `one_no_firmware_wrote_is_refused_and_stops_nothing`,
  `crates/oc-core/src/formats/v0_8.rs`).

<a id="r9"></a>

### R9 — 2026-12-21: `[[cells]]`

* The cells' tables are `[[cells]]`, as the cells are named everywhere (D-074, R12). No release wrote
  `[[global]]` (they came after v0.8.0), so the file's format keeps its number; a file written with them still
  reads the same, without a word, and the tool writes `[[cells]]` alone. `cargo probe clock` and `cells` set them
  one by one.

<a id="r-new-no-global-table"></a>

### R-new-no-global-table — 2026-12-22: `[[global]]` no longer read

* `[[global]]`, the cells' tables' first name, is no longer read: it is a table the tool does not know, said on
  loading and passed over, as a misspelt one is. No release wrote it (R9), so no file a user kept from a release
  is lost; a file written between the two names is renamed by hand. Asked for by the user, with the command's
  old name (D-074, R-new-no-global-name).
* The repository's own patch files, the browser simulator's demos, are rewritten rather than left to what the tool
  still reads (D-064, R-new-demos-current).
