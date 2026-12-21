# D-new-version-page — A page of what runs and what is stored, and a notice of older formats

| | |
|---|---|
| **Identifier** | D-new-version-page |
| **Date** | 2026-12-21 (last revision, [R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `panel-fixes`: this entry, the tests and the code in one commit; [R1](#r1), [R2](#r2): branch `panel-fixes` |
| **Relations** | a line of D-054's global page; draws D-025's build identifier and the protocol version of D-029; compares the formats of D-028 (the settings) and D-060 (the patches) with this firmware's; its frame is the one of D-036's assignment page; its right click saves the settings as `SETUP`'s `SAVE` does (D-026) |

## 1. Context

Formats change while the firmware is not published: the settings went to format 6 with the encoders' chord (D-075),
patches of formats 1 and 2 stay in their slots unread (D-060). Nothing on the module said which formats its flash
held, nor which firmware ran beyond the splash's version and commit, shown for a second and a half. A module updated
without saving its settings again kept them in the older format until a firmware that no longer reads it came, and
started on the defaults then.

## 2. Options considered

**Where to show it:**

* a line of `SETUP`, beside the version its title shows (D-026);
* a page of its own, a line of the global page (D-054);
* the boot log alone.

**What to show:** the firmware (name, version, commit), the protocol, and for the store either the formats found, or
only whether one is older.

**Telling the player:** nothing, the page alone; a notice after the splash while something is older; a toast.

**Migrating the settings:** by `SETUP`'s `SAVE`; by the page's right click; by itself, at power-up.

## 3. Decision

**A page `VERSION`** (`oc_core::version`, `Screen::Version`), the global page's last line:

* drawn in a frame, its title in a gap of its top edge, as the assignment page (D-036);
* the firmware's name in the gap at the left of its top edge, `O&C Alambic`, its version in one at the right,
  `v` and `x.y.z` ([R1](#r1));
* rows: `COMMIT` (D-025's identifier, `-dirty` included, its hash cut to seven digits; `-` without one), `USB
  PROTOCOL` (the module's alone; `-` elsewhere);
* a table, its header `SAVED` and `LATEST` in the 4×6 font, a row each for `SETTINGS` and `PATCHES`: the format
  stored, `-` for nothing stored, the oldest of the patches, beside this firmware's ([R1](#r1));
* a row older than this firmware's format in inverse video;
* a bottom line, in the 4×6 font, while something is older, the settings first: `PRESS RIGHT ENC TO MIGRATE` for
  settings this build reads, `TOO OLD: SAVE IN SETUP` for settings it does not; for a patch alone, `MIGRATE IN
  PATCH SAVE/LOAD` for one it reads (D-060), `TOO OLD: SEE PATCH SAVE/LOAD` for one it does not
  (D-new-format-support; [R1](#r1), [R2](#r2));
* the left click goes back to where it was opened from, a long `down` and the menu chord to the applet;
* the right click saves the settings while they are older and this build reads them, and does nothing else
  ([R2](#r2)).

`SETUP`'s title no longer shows the version and the commit (D-025, R-new-setup-title).

**What is stored:** the backend tells the engine the settings' format its store found
(`Engine::set_stored_settings_format`, `SettingsStore::stored_format`; VCV Rack its document's first byte); a save
reported done makes it this firmware's. The patch directory keeps each slot's first byte
(`PatchDirectory::oldest_format`); a first byte of 0, never a format, counts as none. Only a format below this
firmware's is older: a later firmware's is not; an older one is read or too old as `settings::reads` and
`patch::reads` say ([R2](#r2)). A slot of an older format stays older until saved over, deleted or migrated.

**A notice** (`Screen::Notice`) after the splash, while anything stored is older: the page's table, `LATER` at the left and
`VERSION` at the right; the right click opens the page, whose left click then goes on to the applet; the left click
goes to the applet. Not shown after a power-up gesture (D-026, D-027). The applets play on behind both, the panel
taken from them, and the click that leaves either is swallowed (D-075).

## 4. Why

* **A page of its own rather than a line of `SETUP`.** `SETUP`'s lines are settings, each with a value the right
  encoder changes; these are facts, six of them.
* **The formats found rather than a flag.** A module's flash outlives several firmwares; the number says which one
  wrote it, which the probe and the journal name.
* **A notice rather than the page alone.** The settings of an older format are read only for a while (D-028): a
  player who never opens the page learns it before the firmware that drops the format.
* **A table and a sentence rather than `stored/latest` and `MIGRATE` in the frame** ([R1](#r1)). `5/6` read as a
  fraction, and `MIGRATE` in the top edge as a title, not as what the right click does.
* **The right click rather than a save at power-up.** The module writes its flash when the player asks (D-028): a
  save at power-up would write it on every start until the save succeeded, unasked.

## 5. What would change our mind

* A firmware with a format that converts itself on reading, with nothing for the player to do.
* More to show than the page's rows: the page would scroll, its rows walked by the left encoder (D-069).

## Revisions

<a id="r0"></a>

### R0 — 2026-12-21: initial decision

* The text above. Asked for: a line `VERSION` of the global page, framed as the assignment page, and a notice after
  the splash that opens it while a format is older; then, after a look at the page, the name and the version in the
  frame's top edge, a table and a sentence saying what to do, the right click named, and `SETUP`'s title without
  the version; then the formats too old to read told apart (D-new-format-support).
* Tests: `crates/oc-core/tests/version.rs` (`setup_shows_its_title_alone_the_version_being_the_pages`,
  `settings_too_old_to_read_are_not_migrated_by_the_right_click`), `oc_core::version`'s own
  (`the_call_to_action_says_what_to_do_the_settings_first`, `everything_fits_inside_the_frame`,
  `the_right_click_migrates_only_older_settings_this_build_reads`); reference screen `version_page`.

<a id="r1"></a>

### R1 — 2026-12-21: the name in the frame, a table, a sentence to act

* Asked for after a look at the page: `5/6` and `1/3` said too little, and `MIGRATE` in the top right gap did not read
  as what the right click does. The name and the version move to the frame's top edge, which frees the bottom line; the
  formats become a table, `SAVED` beside `LATEST`; the bottom line says what to do, the right click named.
* `SETUP`'s title drops the version and the commit, which this page shows (D-025, R-new-setup-title).
* Tests: `oc_core::version`'s (`the_call_to_action_says_what_to_do_the_settings_first`,
  `everything_fits_inside_the_frame`), `setup_shows_its_title_alone_the_version_being_the_pages`
  (`crates/oc-core/tests/version.rs`); reference screen `version_page`.

<a id="r2"></a>

### R2 — 2026-12-21: formats too old to read

* With the formats of a release read behind a feature of their own (D-new-format-support), an older format is either
  read, and migrated, or too old: the bottom line tells which (`TOO OLD: SAVE IN SETUP`, `TOO OLD: SEE PATCH
  SAVE/LOAD`), and the right click migrates only settings this build reads. The store reports a settings key it does
  not read.
* Tests: `the_call_to_action_says_what_to_do_the_settings_first`,
  `the_right_click_migrates_only_older_settings_this_build_reads`,
  `settings_too_old_to_read_are_not_migrated_by_the_right_click`.
