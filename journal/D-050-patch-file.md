# D-050 — Save and restore the module's patch through the probe, in a TOML file

| | |
|---|---|
| **Identifier** | D-050 |
| **Date** | 2026-12-06 (last revision, [R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | ADR and implementation in one commit; [R1](#r1) with D-060; [R2](#r2) recorded on consolidation |
| **Relations** | read and written by the probe (D-029) and its app model (D-043, D-045, D-046, D-048); adds to `App` an own state (`MELODY`'s steps, D-047; `NOTES`'s and `RHYTHM`'s, D-058); protocol 12; touches neither the calibration nor the system settings (D-027, D-028); the patch saved on the module itself in D-060; `-` named by D-054 |

## 1. Context

The request (2026-11-27): an accessory that saves the module's state through the probe, then restores it later, in
a simple local file: a list of instructions or, better, a structured file. The module did not keep its patch (apps,
routes, settings, assignments) from one power-up to the next.

The probe already read almost everything: the apps per slot, their output and input routes, each parameter's value,
each assignable parameter's input. It lacked what is not a parameter: `MELODY`'s steps (their places and rhythms).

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

**An app's own state:**

* hidden parameters (`STEP 1` to `STEP 32`);
* an opaque state the app serialises itself (`postcard`), exchanged in pieces, which the host tool, sharing
  `oc-core`, can read back for the apps it knows.

## 3. Decision

Everything, steps included; TOML by names; the four slots replaced, never the calibration nor the system settings;
an own state per app. Commands `cargo probe save` and `cargo probe load`; the file's layout is in
`crates/oc-probe/src/patch.rs`.

**The file** (`format = 1`):

* keys by names, values written as the probe writes and reads them back (`"16"`, `"MAJOR"`, `"A4"`, `"1:THRU"`,
  `"x0.50"`);
* `focus` first, then one `[[slot]]` per slot (`slot` 1 to 4, `app`), with its tables `outputs`, `inputs`,
  `params`, `assigns` and `state`.

**Own state:**

* `App::save_state` writes the state serialised by `postcard` (at most `STATE_MAX`, 256 bytes); `App::load_state`
  reads it back and bounds it; nothing by default;
* an app keeps there what is not a parameter: its drawn steps (`MELODY`, `NOTES`, `RHYTHM`), its position and draws
  staying its own;
* the tool writes `MELODY`'s steps as readable arrays (`places`, `plays`, `ties`), the state of any other app in
  hexadecimal.

**Protocol 12**: `Request::GetState { app, offset }` answers `Reply::State` (the total and at most 64 bytes from
`offset`); `Request::SetState { app, offset, length, bytes, last }` sends a piece of at most 32 bytes, which the
server assembles and has the app read on the last one. New variants go last (stable ranks).

**Loading:**

1. the four slots take the file's apps (`-` for an absent one, [R2](#r2));
2. every output is cut, then the file's routes are set;
3. the parameters are set twice (crossed bounds);
4. the assignments and the inputs, once every app is there (they may read another's port);
5. the own state;
6. the focus last.

An unknown name (a setting removed since) is reported and skipped, the rest loaded.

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
* **Pieces of 32 bytes rather than a free-length slice.** The requests carry no free-length slice.
* **Replacing the slots rather than merging.** Not recorded at the time.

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
