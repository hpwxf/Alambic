# D-new-version-page — A page of what runs and what is stored, and a notice of older formats

| | |
|---|---|
| **Identifier** | D-new-version-page |
| **Date** | 2026-12-21 |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Commits** | branch `panel-fixes`: this entry, the tests and the code in one commit |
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
* rows: the firmware's name and version (`O&C Alambic`, `v` and `x.y.z`), `COMMIT` (D-025's identifier, `-dirty`
  included, its hash cut to seven digits; `-` without one), `USB PROTOCOL` (the module's alone; `-` elsewhere), `SETTINGS` and `PATCHES`, each
  `stored/latest`, `-` for nothing stored, the oldest of the patches;
* a row older than this firmware's format in inverse video;
* the left click goes back to where it was opened from, a long `down` and the menu chord to the applet;
* the right click saves the settings while they are older (`MIGRATE` in the frame's top right gap), and does nothing
  else.

**What is stored:** the backend tells the engine the settings' format its store found
(`Engine::set_stored_settings_format`, `SettingsStore::stored_format`; VCV Rack its document's first byte); a save
reported done makes it this firmware's. The patch directory keeps each slot's first byte
(`PatchDirectory::oldest_format`); a first byte of 0, never a format, counts as none. Only a format below this
firmware's is older: a later firmware's is not. A slot of an older format stays older until saved over or deleted.

**A notice** (`Screen::Notice`) after the splash, while anything stored is older: what is, `LATER` at the left and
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
* **The right click rather than a save at power-up.** The module writes its flash when the player asks (D-028): a
  save at power-up would write it on every start until the save succeeded, unasked.

## 5. What would change our mind

* A firmware with a format that converts itself on reading, with nothing for the player to do.
* More to show than the page's rows: the page would scroll, its rows walked by the left encoder (D-069).

## Revisions

<a id="r0"></a>

### R0 — 2026-12-21: initial decision

* The text above. Asked for: a line `VERSION` of the global page, framed as the assignment page, and a notice after
  the splash that opens it while a format is older.
* Tests: `crates/oc-core/tests/version.rs`, `oc_core::version`'s own.
