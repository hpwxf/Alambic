# D-060 — Patches saved on the module: eight slots in flash, page `PATCHES`, the last patch at power-up

| | |
|---|---|
| **Identifier** | D-060 |
| **Date** | 2026-12-22 (last revision, [R-new-patches-off](#r-new-patches-off)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `patch-slots`: the entry `62b9be9`, then the code `1c7e63b`; revisions: `7c52af2` ([R1](#r1)), `a7c643c` ([R2](#r2)); [R4](#r4): the entry `4660d6e`, the code `b276d2f` (branch `left-switch`); [R5](#r5): the entry `3c81241`, the code `25947f5` (branch `module-feedback`); `969b724` ([R6](#r6)); [R7](#r7): branch `probe-slots`; [R8](#r8): branch `shared-sources`, step 28; [R9](#r9): branch `shared-sources`, with D-075; [R10](#r10), [R11](#r11): branch `shared-sources`, step 28; [R12](#r12), [R13](#r13): branch `panel-fixes`; [R14](#r14): branch `panel-fixes`; [R-new-patches-off](#r-new-patches-off): branch `release-0.9` |
| **Relations** | carries out the reserve of D-050 (field 5: the patch saved on the module); a line of the page `GLOBAL` (D-054); the persistence of D-028 (a second flash region, `Settings` format 5); removes `START APP` from `SETUP` (D-026); the applets' own state of D-050; the assignments of D-056's pool |

## 1. Context

The module forgets its patch (applets, routes, settings, assignments, own state) at every power-off. Only the probe
can save it, to a file (D-050). On 2026-12-05, saving and reloading the patch on the module itself was asked for:

* in `GLOBAL`, an entry `PATCH SAVE/LOAD` opens a list of slots;
* the left encoder runs through the slots and an `EXIT` line, the right one picks the action (`SAVE`, `LOAD`,
  `DELETE`, `RENAME`), its click does it;
* `RENAME` opens a name editor.

Needs that appeared since:

* putting the module back as it starts without a patch, without a power cycle ([R1](#r1));
* knowing how a patch is found in flash, and what that costs, which the decision left implicit ([R2](#r2));
* `SAVE` offered first on a slot holding a patch, where loading it is the usual wish ([R4](#r4));
* a slot holding a record this firmware does not read (another `FORMAT`, a name it could not have written), which
  the page showed empty and `SAVE` overwrote without asking ([R6](#r6));
* driving the slots and the settings save from the host, to automate the checks of flash writes with the data cache
  on (D-067, `TESTING.md` 9.3o) ([R7](#r7));
* an assignment on a port that changes meaning (D-048), in patches already saved, and the module's clock and cells
  (D-074), which a patch that reads them means nothing without ([R8](#r8));
* one click that leaves every page, from any of its lines (D-075), which leaves nothing for the `EXIT`
  line of the request to do ([R9](#r9));
* patches of the formats before still in a module's slots, which the page `VERSION` shows (D-076), to be
  written again in the current format on the module itself ([R14](#r14)).

## 2. Options considered

**Number of slots:** 4, **8** or 16, in the 44 KiB left free by Teensyduino's EEPROM emulation, between the settings
(`0x601F_0000`, 16 KiB) and the restore program (`0x601F_F000`).

**Keys:**

* by index (setting, port, applet): compact, but wrong as soon as an applet gains or reorders a setting;
* by name, as the TOML file of D-050: robust across updates, at the cost of space;
* **by a 32-bit hash of the name**.

**Form of the record:**

* a `PatchRecord` structure serialised in one block by `serde`;
* **a sequence of small `postcard` values**, written and read one at a time.

**Confirmation:** `DELETE` and a `SAVE` over an occupied slot at once; **a second click**.

**A slot whose record does not read** ([R6](#r6)): shown empty, `SAVE` writing over it at once; **shown apart
(`????`), `SAVE` and `DELETE` offered, both asking first**.

**A bank from Rack whose patch of this format has a name that does not read** ([R6](#r6)): imported as it is;
**refused whole, as a bank cut short is**.

**Power-up:** the startup applet of `SETUP` (D-026); **the last patch loaded or saved**.

**Backends:**

* **the same `NorFlash` everywhere** (the Teensy's flash, a file in the simulator, an image in Rack's JSON);
* a buffer per slot on Rack's side;
* for Rack, **a compact bank** rather than a 44 KiB flash image in base64.

**`PATCH RESET`** ([R1](#r1)): **back to the power-up state without a patch, the flash untouched**; the same, also
clearing the last patch loaded or saved.

**From the host** ([R7](#r7)): the probe reads and writes the record itself, translated to TOML
by the tool (field 5's anticipation); **the probe asks the engine as the page does, and its reply waits for the
backend's outcome**.

**Finding a patch** ([R2](#r2)): **`sequential-storage`'s map without cache**; its position cache
(`KeyPointerCache`).

## 3. Decision

**Content:** D-050's; the calibration and `Settings` are never touched.

* A name (`PatchName`, 10 characters of the font, `PATCH 1` by default) and the slot with the focus.
* Per applet slot: the applet, each output port and its jack, each input port and its source, each setting and its
  value, each assignment other than `Assign::NONE`, the own state (`App::save_state`, 256 bytes at most).
* The module's clock, and each of its cells that is not as it starts (D-074, [R8](#r8)).

**Keys:** `NameKey`, the 32-bit FNV-1a of the name of the applet, the setting or the port. A test checks that no name
collides with another of the same applet. A setting removed since is skipped on loading, and the toast says so
(`PARTIAL`). A choice's value stays its rank; an internal source (`1:NOTE`) stays its slot and its port's rank.

**Record:** a sequence of `postcard` values (a header, then per slot the applet and four length-prefixed lists, then
the own state; after the slots the clock, then the cells, each by its number), written straight into the store's
buffer and read back in place, value by value. No whole structure is ever on the stack. A format byte comes first:
`FORMAT`, 3.

**The clock and the cells** ([R8](#r8)) are each written with their length, field after field. A field this firmware
does not have is passed over, one the patch does not have takes its default, and a kind of cell it does not know leaves
the cell free and counts as passed over (`PARTIAL`): a kind or a setting added later asks for no new format. A source a
patch names is kept even when its port is gone, as an assignment's is; one the module cannot have becomes `OFF`.

**The formats before are read behind a feature of their release** ([R14](#r14),
D-077): `formats-0.8`, off by default since v0.9.0 ([R-new-patches-off](#r-new-patches-off)) but on in VCV Rack,
the simulators and the probe, reads a patch of format 1 (version 0.8.0) or 2 and converts it, in
memory, into a record of the current format (`formats::v0_8::convert_patch`: the shaping of each assignment made
operations, a missing clock the clock as it starts), and only those are ever restored; the core keeps no structure of
the formats before. Such a slot is listed by name; `LOAD` converts, then loads; the page offers `MIGRATE` first, with
`SURE?`, which stores the record converted in its slot, nothing playing changed (`PatchRequest::Migrate`, the toast of
a save). A format this firmware does not read ([R11](#r11)) stays in its slot, listed `????`, and is neither loaded
nor renamed; the firmware that wrote it still reads it. Such a patch also moves to this firmware through a file: loaded on the module by the firmware that wrote it, saved with that version's
`cargo probe save`, then loaded with this version's, which reads the files of every format (D-050). The names changed since
are not translated (D-048, [R9](D-048-internal-routing.md#r9); D-058): `README.md` lists those to write over in the file.

**Storage:** `oc_core::patch::PatchStore`, a `sequential-storage` map as `SettingsStore` is (D-028):

* keys 0 to 7 for the slots, a key for the slot last loaded or saved; a deleted patch is an empty record;
* its two buffers (≈ 7 KiB, `PatchBuffers`) apart, so that the firmware lays them out in place in a constant
  `static` rather than passing them through the start-up stack;
* a patch weighs at most ≈ 3.5 KiB (`RECORD_MAX`) and fits a page; the region takes the **11 free sectors**
  (`0x601F_4000`–`0x601F_EFFF`, 44 KiB) rather than 8, so that eight full patches still leave pages to recycle;
* no cache: a fetch walks the items of the page in use, then of the closed pages before it ([R2](#r2)); the slots'
  names are read once (`directory()`, at power-up or when Rack reads its patch), then kept by the engine
  (`set_patch_directory`).

**Screen:** page `PATCHES`, opened by the line `PATCH SAVE/LOAD` of `GLOBAL`. Eight slots; the chosen
line's action at the right: on a slot holding a patch `LOAD`, `SAVE`, `DELETE`, `RENAME`, `LOAD` shown first
([R4](#r4)), `DELETE` spelt out ([R12](#r12)); `SAVE` alone on an empty slot; `SURE?` at the first
click of `DELETE` and of a `SAVE` that overwrites, a turn
cancelling. A slot whose record this firmware does not read (`SlotContent::Unreadable`: another format, or a name
it could not have written) reads `????` and offers `SAVE` and `DELETE`, both with `SURE?` ([R6](#r6)); a slot of a
format before that it reads offers `MIGRATE`, `LOAD`, `SAVE`, `DELETE`, `RENAME`, `MIGRATE` first and asking first
([R14](#r14)). The right encoder's click does what is picked: a slot's
action, a letter or an action (`RENAME`, `CANCEL`, `DEL`) of the name editor, at its release
([R13](#r13)); the left one's leaves, the page for where it was opened from, `GLOBAL` or the applet by
the encoders' chord, the editor as `CANCEL` does (D-075, [R9](#r9)). A `LOAD` that succeeds goes back to the applet. A toast tells the outcome.

**`PATCH RESET`** ([R1](#r1)): a line of `GLOBAL` under `PATCH SAVE/LOAD`, with `SURE?` as `DELETE`.
`AppHost::reset_patch` puts the module back as it starts without a patch. Nothing is written to flash: the saved
patches and the last one loaded or saved stay, and a power cycle reloads it.

**Requests:** the `Engine` asks (`take_patch_request`), the backend owns the store, and one function of `oc-core`
carries out the request and reports, for the three backends.

**From the host** ([R7](#r7)), protocol 15: `ListSlots` reads the engine's directory;
`SlotOp` (`Save`, `Load`, `Rename`, `Delete`, slots from 0) and `SaveSettings` leave their request with the engine
(`request_patch_from_host`, `request_save_from_host`), which the backend serves between two ticks as the panel's.
The engine keeps the outcome for the host (`take_host_outcome`) only for the host's own request; the server holds the
reply, and the requests behind it, until then, so that the replies keep their order. A request of the panel
waiting makes the host's `Busy`, as does a settings save while the settings screen or the calibration wizard is open:
the engine runs with their draft, which the panel may still discard. One of the host's waiting keeps its place
against a click (`request_patch` never overwrites). A server whose backend serves no flash (`Identity::can_store` false) refuses both at once. The
tool: `cargo probe slots`, `slot save|load|rename|delete`, `settings-save`, and `slot check`, rounds of save, list,
load and compare, rename and delete on an empty slot; it puts back the patch playing and empties the slot when a
step fails.

**Power-up:** the last patch loaded or saved is reloaded; failing that, `AppHost::new`'s state: **every slot empty**
(`-`), as after `PATCH RESET` and a host's reset (`Engine::reset`) ([R5](#r5)). `startup_app` leaves
`Settings` (format 5; only format 5 is read since D-028's revision of 2026-12-05 (bis), [R3](#r3)).

**Backends:**

* the Teensy's flash through the ROM API (D-028's driver, its base a parameter, no new `unsafe` module); while a
  request is served the outputs rest (`serve_flash`);
* the simulator: a file (`run --patches`);
* Rack: a compact bank in the module's JSON (`PatchStore::export` / `import`: the last slot, then each patch preceded
  by its length), reloaded with the last patch when Rack opens its patch. `import` refuses a bank holding a patch of
  a format this firmware reads whose name does not, and keeps one of another format as it is ([R6](#r6)).

**Names read back** ([R6](#r6)): a `PatchName` decodes only as one this firmware could have written: at most
`NAME_LEN` symbols of `NAME_SYMBOLS`, spaces after them.

The page's controls and the name editor are in the main `README.md` and in `crates/oc-core/src/patches.rs`.

## 4. Why

* **A hash of the name rather than an index.** Patches survive the firmware updates, which are frequent, for four
  bytes a key. An index goes wrong as soon as an applet gains or reorders a setting.
* **A hash rather than the name itself.** It costs four bytes a key, a name its length.
* **A stream of small values rather than one `PatchRecord`.** A whole structure (four slots, their settings,
  assignments and states) weighs about 7 KiB. `postcard` and `sequential-storage` return it by value, on a 16 KiB
  stack with 4 to 5 KiB free. The stream costs some reading code and keeps the stack safe.
* **The clock and the cells with their length rather than as values of fixed shape** ([R8](#r8)). Kinds of
  cells are the likeliest thing to be added; each would otherwise make every patch saved since unreadable to the
  firmware before, and need a format of its own.
* **The formats before converted behind a feature of their release rather than read always, or never**
  ([R14](#r14)): D-077.
* **Converted into a record of the current format before the restore rather than restored as they are**
  ([R14](#r14)). The core then restores one format, its structures those of today; what
  is old stays in one module, which a format retired takes away whole.
* **The formats before left to the probe's file rather than read on the module too**
  ([R11](#r11)). Reading them took 2 KiB of ITCM, the older state of `WEAVE` included, under its alert by then (D-038), for patches that
  can be brought over once, on a computer. [R8](#r8) had kept format 1 when it cost a few lines.
* **The format raised rather than the meaning changed under the same number** ([R8](#r8)). An older
  firmware would play a shaped port unshaped without a word; it now shows the slot `????`.
* **The format raised again rather than the operations written beside the old fields** ([R10](#r10)).
  An operation between two others has no place in the old fields, and a firmware of before would misread it; it shows the slot `????`.
* **Eight slots rather than 4 or 16.** Chosen at review; the reason is not recorded.
* **11 sectors rather than 8.** A full patch takes a page; with eight full patches, the spare pages let the map
  recycle.
* **A second click rather than an immediate `DELETE` or overwrite.** Chosen at review; the reason is not recorded.
* **An unreadable slot shown apart and asked for rather than shown empty** ([R6](#r6)). Shown empty, it is written
  over without a word: a patch saved by a later firmware, after a downgrade, or the first patch of a new `FORMAT`,
  would be lost to a click.
* **A bank with a name that does not read refused rather than imported** ([R6](#r6)). A length past `NAME_LEN`
  made `PatchName::pop` index past its last place: the panic of the name editor's `DEL`. A bank this firmware
  wrote never holds one, so it is not one of its banks. A patch of another format is not this firmware's to judge.
* **`LOAD` first rather than `SAVE` on a slot holding a patch** ([R4](#r4)). Loading is what a full slot is most
  often picked for; `SAVE` over it asks `SURE?` anyway.
* **The engine's request rather than the record over the wire** ([R7](#r7)). The firmware adds
  a few arms to the server and three fields to the engine; no backend changes, every one already serves the
  engine's requests. The writes go through the path the panel uses, which is the one to check under the caches.
  The record's bytes stay on the module.
* **The reply held back rather than `Done` at once and the host polling** ([R7](#r7)). The host
  learns how the write went, and a request sent behind it reads the store after it.
* **The last patch at power-up rather than `SETUP`'s startup applet.** The module gives back what was left on it.
* **Empty slots rather than `DIAGNOSTIC` without a patch** ([R5](#r5)). `DIAGNOSTIC` is a development tool
  (D-063): a module with nothing to play should play nothing, its outputs at rest, and say how to pick an app.
* **A compact bank for Rack rather than a 44 KiB image in base64.** The bank holds the last slot and the patches
  only, not the whole region.
* **`PATCH RESET` leaves the flash alone rather than also clearing the last patch** ([R1](#r1)). The reason is not
  recorded; field 5 says what would reverse it.
* **No cache rather than `KeyPointerCache`** ([R2](#r2)). The cache costs a few hundred bytes of RAM and one more
  state to keep right, for rare reads.

## 5. What would change our mind

* A patch that no longer fits a page (a larger own state, more applet slots): split the record per applet slot.
* An audio dropout that bothers during a write (interrupts masked during the erase): a write split over several ticks.
* A need to exchange these patches with the host, beyond driving the slots ([R7](#r7)): the probe
  would read and write this same record, which the tool would translate to TOML.
* A backend that serves the engine's requests later than its next pass, or never while a host waits: a timeout on
  the server's side rather than the tool's patience alone.
* Use showing that `PATCH RESET` should hold for power-up too: clear the last patch loaded or saved.
* A search or a power-up noticeably slow (to read from the USB log's timestamps), or an audio interrupt delayed past
  its margin during a read: the crate's position cache, or a directory of names kept in an item of its own.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-05: initial decision

* Eight slots, keys by FNV-1a hash of the name, a second click (`SURE?`), the last patch loaded or saved at power-up
  and `START APP` removed from `SETUP` (`Settings` format 5, then reading formats 4 and 3).
* The same `NorFlash` on the three backends; for Rack, a compact bank in its JSON rather than an image in base64.
* A `PatchRecord` serialised in one block first; then, reading the code, a stream of small values, for the stack.
* 11 sectors rather than 8.

<a id="r1"></a>

### R1 — 2026-12-05: `PATCH RESET`

* A line `PATCH RESET` under `PATCH SAVE/LOAD` on `GLOBAL`: `SURE?` at the first click, a turn of either encoder
  cancels.
* At the second, `AppHost::reset_patch`: every slot emptied, `DIAGNOSTIC` in the first, the focus on it, a freeze
  dropped; back to the applet, toast `PATCH RESET`.
* Nothing is written to flash; the last patch loaded or saved still comes back at power-up.

<a id="r2"></a>

### R2 — 2026-12-05 (bis): how a patch is found in flash

What the decision left implicit, read in `sequential-storage` 8.0.2 (`map.rs`):

* A log, with no index nor fixed size: each save appends an item (header with length and CRC, a one-byte key, the
  patch's bytes, rounded to a 4-byte word) to the page in use. Saving a slot again makes the previous item stale;
  deleting it appends an empty item.
* A sequential search, uncached: `fetch_item` finds the page in use, reads its items from start to end to compare
  keys, keeps the last match, and goes back through the closed pages.
* The list of names is the engine's: `directory()` makes nine searches at power-up, or when Rack reads its patch.
  A request makes one search (`LOAD`, `RENAME`) or one append (`SAVE`, `DEL`).
* Migration: when the page in use fills, the oldest is erased after its live items are copied forward
  (`migrate_items`). A `SAVE` may pay for one copy and one erase more; the outputs rest meanwhile (`serve_flash`).
* Cost: every read goes through the ROM's `read`, in blocks of 256 bytes, interrupts masked for each block. A walk
  of the whole region (44 KiB) is estimated at a few milliseconds; not measured on the module.

<a id="r3"></a>

### R3 — 2026-12-06: only format 5 read (recorded on consolidation)

* The text said that `Settings` format 5 still read formats 4 and 3. D-028's revision of 2026-12-05 (bis) removed
  them once the module had been saved again in format 5: only format 5 is read
  (`crates/oc-core/src/settings.rs`).

<a id="r4"></a>

### R4 — 2026-12-06: `LOAD` first; the left switch on `EXIT` and the editor's actions

* On a slot holding a patch the right encoder offers `LOAD`, `SAVE`, `DEL`, `RENAME`, `LOAD` shown first; the text
  had `SAVE` first.
* `EXIT` and the name editor's actions take the left encoder's click, the right one's no longer acting there (D-054,
  revision of 2026-12-06).

<a id="r5"></a>

### R5 — 2026-12-06: empty slots by default

* Without a patch to load, after `PATCH RESET` and after a host's reset (`Engine::reset`, Rack's *Initialize*), every
  slot runs `-`; it was `DIAGNOSTIC` in the first slot. Asked after the trial on the module.
* `AppHost::new` is `AppHost::EMPTY`; `Engine::apply_settings` no longer chooses an applet.
* The tests that drive `DIAGNOSTIC` put it in the first slot themselves (`oc_core::testing::mock_engine`, the
  simulator's scenarios and the Rack tests); the scenarios and their reference screens are unchanged.

<a id="r6"></a>

### R6 — 2026-12-09: records that do not read (issue #77)

* A stored name is checked as it is read: at most `NAME_LEN` symbols of `NAME_SYMBOLS`, spaces after them. Bytes
  `[FORMAT, 11, "ABCDEFGHIJ"]`, through a Rack patch or a damaged record, made the name editor's `DEL` panic.
* `PatchStore::import` refuses a bank holding a patch of this `FORMAT` whose name does not read; one of another
  format is kept.
* The directory tells an empty slot from one whose record does not read (`SlotContent`). The page shows it `????`,
  offers `SAVE` and `DEL`, and asks `SURE?` before either; it showed `----` and saved over it at once.

<a id="r7"></a>

### R7 — 2026-12-14: the slots and the settings save from the probe

* Protocol 15: `ListSlots`, `SlotOp` (`Save`, `Load`, `Rename`, `Delete`) and `SaveSettings`, answered `Slot`, and
  `Stored` once the backend has served the request; `Error::Busy` and `Error::NoSuchSlot`. Asked to automate the
  checks of flash writes under the data cache that D-067 left to the hand (`TESTING.md` 9.3o step 8, 9.5b).
* The engine tells the host's request from the panel's: `request_patch_from_host`, `request_save_from_host`,
  `take_host_outcome`, `forget_host_requests` when the session ends. `request_patch`, and so a click on the page,
  no longer overwrites a request waiting. A settings save is refused (`Busy`) while the settings screen or the
  wizard holds a draft.
* `Identity::can_store`: the firmware's and the simulator's servers wait for the outcome; the browser tool's test
  server, whose backend serves no flash, refuses.
* `cargo probe slots`, `slot save|load|rename|delete|check`, `settings-save`. `slot check` refuses a slot that holds
  something; it leaves the module playing what it played, the slot empty and no patch for power-up, after a failed
  step too as far as the module answers.

<a id="r8"></a>

### R8 — 2026-12-19: format 2, format 1 still read

* A port is shaped as a jack is (D-048, its revision of the same day): the shaping an assignment on a port kept
  without effect would now act. `FORMAT` becomes 2; in a patch of format 1, an assignment on a port is loaded as
  `Assign::starting`, the level set as it comes, its inert shaping dropped.
* `patch::reads` says which formats are read, for the directory, `rename_in`, `PatchStore::import` and
  `AppHost::restore`. A patch of format 1 renamed stays in format 1.
* The clock and the cells (D-074) go in the same format, after the slots, which ends where format 1 did:
  both changes land together. A cell with every setting moved weighs 32 bytes; the fullest patch a test could make
  1.6 KiB beside the applets' own states, of the 3.5 a record takes.
* A record of format 1, written by the code before, is kept as a test's fixture
  (`crates/oc-core/tests/patches/format-1.record`).

<a id="r9"></a>

### R9 — 2026-12-19: the right click acts, the left one leaves

* Reverses [R4](#r4)'s clicks with the rule they followed (D-054): the right switch does every line and every action of the
  name editor, the left one leaves the page from any slot, and the editor, the name unchanged
  (D-075).
* The line `EXIT` under the slots goes: the left click leaves.

<a id="r10"></a>

### R10 — 2026-12-19: an assignment's operations

* Follows D-035's revision of the same day. An assignment is written with its source, its effect and its operations, each
  a kind and a value.
* Formats 1 and 2 are read as they sounded. One case differs: in format 2 an assignment on a cell that gives a number kept
  a shift and bounds that did nothing there; as operations they count, in the setting's unit.
* A bound or a shift saved to the millivolt is rounded to the hundredth of a volt; the submenu only made such values.
* A record of format 2, written by the code before, is kept beside format 1's
  (`crates/oc-core/tests/patches/format-2.record`).

<a id="r11"></a>

### R11 — 2026-12-20: the formats before are no longer read

* Asked for: the code of the older formats goes. Reverses that part of [R8](#r8) and
  [R10](#r10); `patch::reads`, `FORMAT_SHAPED` and `FORMAT_PORTS_SET` go, and
  `modulation::ops::Shaping` moves to the probe, which reads the files that hold it.
* `FORMAT` stays 3, though format 2 was never released: numbered 2 again, it would take for its own a patch saved by a
  firmware of this branch.
* `WEAVE` no longer reads its beats saved before the accents either (D-058,
  [R18](D-058-notes-and-rhythm.md#r18)).
* The records of formats 1 and 2 stay as fixtures, of patches kept in their slot and not read
  (`a_patch_of_an_older_format_is_kept_but_not_read`, `crates/oc-core/tests/patch.rs`).

<a id="r12"></a>

### R12 — 2026-12-20: `DELETE` spelt out

* Asked for: the page's action that empties a slot reads `DELETE`, which has room at the right of a line, as `RENAME`
  does. The name editor keeps `DEL` for the action that takes the last letter off, its three actions sharing one line.

<a id="r13"></a>

### R13 — 2026-12-20: the right click on its release, the page opened by the chord

* With D-075's encoders' chord: the page may be opened from the applet's screen, and its left click goes back there.
* The right click acts at its release. Pressed first for the chord made again to leave the page, it loaded or saved at
  once, neither asking; the chord's left press now leaves the page and takes the right switch with it.

<a id="r14"></a>

### R14 — 2026-12-21: the formats before, behind a feature of their release, and `MIGRATE`

* Asked for, with the page `VERSION` (D-076): the reading [R11](#r11) removed comes back behind the
  feature `formats-0.8`, v0.8.0's formats and those after it, on by default (D-077); [R11](#r11)
  holds without it.
* With it, a record of a format before is converted in memory into one of the current format before anything is
  restored, rather than restored by readers of its own: asked for, so that the core keeps no structure of the formats
  before. `MIGRATE` stores the record converted; nothing playing changes. No new `PatchOutcome`: it travels to the
  probe (protocol 15).
* `WEAVE`'s steps saved before the accents are not read back: no patch of a module's slot holds them (R11, the
  acid-jam demo converted then).

<a id="r-new-patches-off"></a>

### R-new-patches-off — 2026-12-22: formats 2 and 1 off by default

* Release 0.9.0 reads by default the patches of format 3 alone (D-077,
  [R-new-release](D-077-format-support.md#r-new-release)): formats 1 and 2 stay read and migrated behind
  `formats-0.8`, which the firmware no longer takes by default; without it a slot of theirs reads `????` ([R11](#r11)
  holds), until a firmware built with it migrates it.
