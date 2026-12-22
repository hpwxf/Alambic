# D-064 — Browser simulator: the simulator in an audio worklet, heard through Web Audio

| | |
|---|---|
| **Identifier** | D-064 |
| **Date** | 2026-12-22 (last revision, [R-new-demos-current](#r-new-demos-current)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `a6a7f14` (this entry, `oc-websim`, the split of `oc-sim`), `ddac0ee` (the page, `cargo xtask web`, CI); revisions: `ba2a895` ([R2](#r2)); [R3](#r3) with the guide panel; [R4](#r4) with `CATALYST`'s catalogue and the panel's Back; [R5](#r5): branch `shared-sources`; [R6](#r6) and [R7](#r7): branch `patch-map`; [R-new-demos-current](#r-new-demos-current): branch `cells-only` |
| **Relations** | a third host of the simulator of D-013, on the single core of D-002; plays the outputs at the host's rate as Rack does (D-015, D-040, D-042); built and published with the browser tools of D-031 and D-034; the speed-critical levels of D-038 |

## 1. Context

The terminal simulator (D-013) runs the real engine but makes no sound: it plays the outputs once a tick, at 1 kHz.
Only the Rack module renders the outputs at an audio rate, and it has not been listened to. An applet's sound can
therefore be heard on the module only.

The need raised on 2026-12-06: a simulator equivalent to the terminal one, in a browser, that plays the outputs
through the computer's speakers. It must:

* run the same engine and the same simulator behaviour (presses, chord, scenarios, settings and patch flash);
* take its inputs from sliders and buttons, as the terminal does, and from generators built into the page (a
  low-frequency oscillator per CV input, a clock per trigger input);
* keep the settings and the patches across reloads, and exchange them as the terminal simulator's files;
* be published with the probe and flasher (D-034).

The review of 2026-12-09 found the page copying a value of the core, the CV input range, with wrong values, and the
worklet replaying gestures into the instance after a crash ([R2](#r2)).

A visitor of the page meets the applets with no module and no documentation at hand: the screen alone does not say
what a setting or a port does. Each applet's guide (D-063) says it, in the repository only
([R3](#r3)).

A demo captured on a module shows what was played on it, not what the module can do: the shared sources
(D-074) need demos written for the page, their links explained ([R5](#r5)).

A patch links its applets, the clock, the cells and the jacks in more ways than one screen shows: a visitor sees
one applet's page at a time, never the whole of what drives what ([R6](#r6)).

## 2. Options considered

**Where the engine runs:**

* **in an `AudioWorklet`**, ticked by the audio clock: one tick every thousandth of a second of samples;
* on the main thread, timed by `requestAnimationFrame` or a timer, the samples handed to the audio thread through
  a queue;
* on the main thread with a `SharedArrayBuffer` ring towards the worklet.

**How JavaScript calls the WebAssembly module:**

* **a raw ABI**: exported functions over integers, buffers whose address the module gives, no import;
* the `wasm-bindgen` glue, as `oc-web` (D-031).

**Where the page takes the core's values from** ([R2](#r2)):

* constants copied into JavaScript;
* **exports of the module**.

**What the browser host reuses:**

* **`oc-sim`'s `Simulator`**, the terminal interface moved behind a default feature `tui`;
* `oc_core::testing` directly, the simulator's behaviour written again;
* `oc-vcv-ffi` compiled to WebAssembly.

**How a patch becomes a demo of the page:**

* **built with the page**: the patch file of `cargo probe save`, or one composed for the page
  ([R5](#r5)), loaded through the module's own server over a
  `Simulator`, saved as a patches image the page boots with;
* the patch file loaded in the browser, `oc-probe`'s client and a TOML reader compiled into the module;
* the module's patches image, read from its flash.

**How a CV output reaches the speakers:**

* **a monitor**: each output sent to the left, the right, both or neither channel, its constant part removed by a
  high-pass filter, a common gain and a soft clip;
* each output as is on its own channel.

**How the page shows the guide of the applet on screen** ([R3](#r3)):

* **built with the page**: `cargo xtask web` renders each applet's `README.md` to HTML beside the page; a panel
  shows the guide of the applet with the focus, which the module reports with its levels;
* a link to the guide as GitHub renders it in the repository;
* the Markdown rendered in the browser, by a script of the page.

**How a visitor loads a patch file** ([R7](#r7)):

* **the TOML read in the module**, by `oc-probe`'s own reader, then loaded through the server as `cargo probe
  load` does, from the button that loads a patches image, which tells the two apart;
* a button of its own;
* the TOML read by a script of the page and sent as requests.

**How the page shows the whole patch** ([R6](#r6)):

* **a flowchart drawn by Mermaid**, its text written in Rust from the patch the simulator runs, read by the probe's
  client over the module's own server in memory; Mermaid loaded from a CDN when the map is first drawn, or kept in
  the repository, or fetched by the build;
* a Graphviz drawing: its layout is better, but it runs in the browser only as a module of its own of several
  megabytes, and its text pastes nowhere;
* a drawing of the page's own, laid out by hand: a layout engine to write and keep.

## 3. Decision

A crate **`oc-websim`** (`cdylib` and `rlib`) wraps `oc-sim`'s `Simulator` in a `WebSim`. It holds:

* a `Player` at the audio context's rate. `WebSim::render` interleaves the ticks with the samples by an integer
  accumulator: exactly 1 000 ticks a second at any rate, with no drift;
* the input generators (`inputs.rs`), evaluated once a tick and applied as simulator events, so a recording replays
  them;
* the monitor (`monitor.rs`) and a min / max capture of each output for the page's scopes.

`oc-sim` keeps its terminal interface, its command line and its reference screens behind the feature `tui`, on by
default. Without it the crate builds for `wasm32-unknown-unknown`. `Simulator` gains:

* `advance`, a tick that plays nothing, for a host that plays at its own rate;
* `patch` and `set_played`;
* images of the settings and the patches kept by the host (`keep_settings_image`, `keep_patches_image`,
  `take_unsaved`).

The engine runs in an **`AudioWorklet`**. The page sends it the gestures by `postMessage`. It sends back, about sixty
times a second, the screen's pixels, the levels, the scopes and the images to keep.

The module **imports nothing**. The worklet instantiates it from the bytes the page fetched. `abi.rs` exports
functions over integers. Its state is a single global the exports borrow; it dereferences no pointer received from
JavaScript. JavaScript reads and writes buffers whose address the module returns; it calls the export before it
reads `memory.buffer`, since a call may grow the memory. What the page needs of the core comes from the module,
never copied into JavaScript: the CV inputs' range (`oc_sim_cv_min`, `oc_sim_cv_max`). A render gives at most
`MAX_FRAMES` frames and says how many (`oc_sim_rendered`); the worklet renders a longer block in parts. The inbox
makes room for no more than the largest flash image ([R2](#r2)). The only `unsafe` is the
`#[unsafe(no_mangle)]` attribute, confined to `abi.rs` under `#![allow(unsafe_code)]`; the crate denies it
elsewhere. `cargo xtask web` checks that the module imports nothing.

A panic traps. The worklet drops the instance and the gestures queued for it, and drops those sent until a boot; the
page greys the panel and offers *Restart*, which boots a new instance ([R2](#r2)).

The page is `web/sim/`. `cargo xtask web` builds it into `dist/web/sim/` with the probe, and Pages publishes it there.
The settings and the patches live in `localStorage` as flash images. They are exported and imported as the files of
`cargo sim run --settings` and `--patches`.

The page offers **demos**: patch files (`web/sim/demos/<id>.toml`), captured on a module by `cargo probe save` or
composed for the page ([R5](#r5)), listed with the inputs and the routes they need
(`web/sim/demos/index.json`). `cargo xtask web` loads each through the module's probe server (`oc_protocol::server`)
over a `Simulator`, as `cargo probe load` does on the module, refuses one it does not load whole or not written in the
tool's current `format`, a file the list does not name and a demo it lists without its file
([R-new-demos-current](#r-new-demos-current)), saves it in the first
patch slot, and checks that a simulator started on the image saves the same patch. All of it happens in the boot splash,
the applets at rest, so that an applet that redraws its steps keeps those of the file. *Play the demo*, or the address
`sim/?demo=<id>`, boots the module on that image with the demo's inputs set; the demo's patches stay in the session and
never replace those the browser keeps.

The page shows the **guide of the applet on screen** in a panel beside the module ([R3](#r3)).
The module reports the index of the applet with the focus (`AppId::index`), and whether the app menu is open, in its
status block. `cargo xtask web`
renders every applet's guide (D-063) to `sim/guides/<directory>/`, with the images it shows, and writes
`sim/guides/index.json`, which maps each index of `AppId::ALL` to its guide; it finds an applet's guide by the name in
its title, and fails on an applet without a guide or with two, a guide that names no applet, a link other than to
another guide, a companion page or an address (an anchor included: headings carry no identifier), or an image outside
the guide's directory. A guide's **companion page**, another Markdown file beside it that it links to (`CATALYST`'s
`PATTERNS.md`), is rendered beside the guide's page as `<name>.html`, by the same rules, its link to `README.md`
leading back to the guide ([R4](#r4)). The panel follows the focus, not the app menu's cursor; while the app menu is open, and before
the module runs, it shows the list of the guides, the applets on offer. The panel never adds a step to the page's
history: a link to another page of the guides opens in it, replaced, and its own **Back** button walks back through
the pages it left, then to the list of the guides, where it stops; a guide the module chooses starts that history afresh
([R4](#r4)).

The page draws the **patch map** on demand ([R6](#r6)): *Draw the
patch* asks the worklet, which calls `oc_sim_patch_map`. `oc-websim` reads the patch the simulator runs as `cargo probe
save` reads a module's, `oc_probe::patch::save` over the module's own server, through a cable in memory that never
ticks: every request of the session reads, and the server answers a read as it receives it, so the time, the sound
and the patch stay as they were, and a request left unanswered fails the map rather than wait. `oc_probe::map::mermaid`
writes the patch as a Mermaid flowchart: a node per slot, the clock, each cell in use with its settings, each jack
read or written; an edge per link, grey for an input, red and dashed for an assignment with its mode or its
operations, blue for an output to its jack. It works from the patch file's structure, so it draws a file as well.
The page loads Mermaid the first time it draws, from jsDelivr, at a pinned version checked against its digest
(Subresource Integrity), and offers the text to copy.

*Load patches…* also takes a **patch file** ([R7](#r7)): a file that is text in UTF-8 with
no zero byte is one, anything else a patches image as before. `oc_sim_load_patch_file` reads it with
`oc_probe::patch::Patch::from_toml` (`oc-probe`'s feature `file`, which its command line takes too) and loads it
through the server over the cable that never ticks (`oc_websim::patch_file`): what the module runs is replaced, its
slots and the patches the browser keeps are not; what the module lacks is passed over and listed in the page's note,
and a text that is no patch file changes nothing.

The map is **live** while *Live* is ticked: each edge has an identifier (`e0@-->`), and a comment of the map names
the source it carries as the patch file does (`%% source e0 1:TRG1`); `oc-websim` adds the place of each source in
its signals block (`%% signal 1:TRG1 0`). `oc_websim::signals` takes, after every tick, the level of each slot's
output port, each cell, each input jack, the clock at each of its ratios and its reset, and counts each one's rises
above the level an input reads as a trigger; `oc_sim_signals` hands the block to the worklet, which sends it with
each view and resets the counts. The page dims an edge at rest, lights it with its source's level and flashes it on
a rise; a source's node and an output jack glow the same way, and the clock's node flashes on its beat, which the
map names (`%% beat 76`), whatever ratio its edges read. The map reads the patch without the applets' own state,
which draws no link.

The **rhythm grid** follows the sources the patch's trigger inputs read: the map says which edges reach one (`%%
trigger e3`), from the applets' descriptions (a port's `trigger`), a cell's `IN` as an `ENV` or a `S&H`, an `LFO`'s
`RESET`, the clock's `SOURCE` and `RESET`, a `S&H`'s `IN` when it samples rather than tracks; a level read, a `S&H`'s `SOURCE` or an `LFO`'s `SYNC`, is no rhythm. A
row each signal, however many edges carry it or name it (`CLK` and `CLKx1`), the bar of four beats in sixteenths, and each rise placed where it fell. The block carries, after
the counts, the clock's place in the bar (the phase of `CLK/4`) and each rise since the last read with its place in
the bar, at most 128 a read; a rise while the clock stands is counted but not placed. The page keeps the bar playing
and, faint, the bar before until a red playhead passes it.

`oc-websim` compiles at `opt-level = 3`: the tick and the per-sample path run in the audio callback (D-038).

## 4. Why

* **The worklet rather than the main thread**: the audio clock times the ticks, so a tick falls on its sample and
  a busy page does not starve the sound. A main-thread engine fed through a queue drifts against the audio clock and
  needs a buffer as long as the longest stall. A `SharedArrayBuffer` needs cross-origin isolation headers, which
  GitHub Pages does not send.
* **A raw ABI rather than `wasm-bindgen`**: the worklet's scope has no `TextDecoder`, which the glue calls when it
  loads. An import-free module instantiates anywhere with an empty import object. The exchange is a handful of
  integers and byte buffers, where the glue brings nothing.
* **`Simulator` rather than `oc_core::testing` directly**: the presses that survive debouncing, the chord, the
  scenarios, the settings and patch flash are the simulator's behaviour. Writing them again would give two
  simulators that can disagree. Rather than `oc-vcv-ffi`: its ABI takes pointers that must be dereferenced, and
  Rack's host has neither the simulator's presses nor its scenarios.
* **Exports rather than constants in JavaScript** ([R2](#r2)): a copy drifts from the core unseen (the range was
  −3.3 V to +6.6 V where the core reads −3 333 to +6 665 mV); an export is the core's value, tested once.
* **Demos built with the page**: the patch goes through the same server and the same client as on the module, so the
  demo plays what the module plays from the same file, and a patch the simulator cannot load fails the build, not the
  visit, and the image is built before the visit. The module's flash holds the saved slots only, not the patch
  playing, and would need a new probe request.
* **A visitor's patch file read in the module** ([R7](#r7)): asked for, on the button that
  already loads patches, the format told apart; the reader is the probe's own, so the page reads what `cargo probe
  load` reads, formats before included, and passes over what it does. A script of the page would be a second reader
  to keep in step. The reader costs the module about 490 KiB (990 to 1 480 KiB), most of it `toml`'s parser and
  its `serde` code at the module's `opt-level = 3`.
* **A demo composed as well as captured** ([R5](#r5)): asked for to show the shared
  sources at work; its links are written in the file's comments, which a capture does not have.
* **Built in the boot splash rather than playing** ([R5](#r5)): nothing plays there, so
  the image holds the steps of the file.
* **A companion page beside the guide rather than the catalogue inside it** ([R4](#r4)):
  D-063 fixes a guide's sections, and a long catalogue would bury them.
* **The panel's own Back rather than the browser's** ([R4](#r4)): the browser's back walks
  the page's history too, and one press too many leaves the simulator.
* **Guides built with the page rather than linked on GitHub** ([R3](#r3)): GitHub shows
  `master`'s guide, which may describe an applet the published module does not have yet; the guide built with the
  page is the one of the same commit, and the page works offline. Rather than rendered in the browser: a Markdown
  reader would be a script of the page to keep, where the build already runs Rust, and a broken link fails the build
  rather than the visit.
* **The applet from the module rather than from the screen or the page's own count**: the focus is the engine's
  state, which the page cannot read from the pixels; an index of `AppId::ALL` with the build's own map keeps the
  names out of JavaScript, as the input range is.
* **The map from the probe's reading rather than from the engine directly** ([R6](#r6)):
  the patch as `cargo probe save` reads it is the one the module, the simulator and a file share, with the names
  the file gives; a second reading of the engine would be a second description of the patch to keep in step. The
  client and its tables cost the module about 210 KiB (751 to 961 KiB).
* **Mermaid rather than Graphviz** ([R6](#r6)): asked for after
  both were tried on the demos; its text pastes into a Markdown file, where GitHub draws it.
* **The levels and the rises rather than the levels alone** ([R6](#r6)): a trigger lasts a
  few milliseconds and the page sees sixty views a second; a level would show most triggers never. The sources are
  read after the tick, from the bus the applets read, so the map shows what an input of the patch reads.
* **Each rise placed by the module rather than by the page** ([R6](#r6)): the page sees a
  rise a view after it fell, up to 17 ms, a sixteenth at 220 BPM; the place in the bar at the tick is exact. Four
  beats a bar: the patch has no metre, and `CLK/4` is the bar the clock gives.
* **From a CDN, loaded on demand** ([R6](#r6)): chosen by the user over a copy of 2.5 MB in
  the repository and a download by the build. The page keeps working offline but for the map; the digest refuses a
  file changed on the CDN; nothing is fetched until a visitor asks for a map.
* **A monitor rather than raw outputs**: a CV output carries a constant level, a pitch or a held voltage, which
  would push the speakers and click on every change. Four outputs do not fit two channels without a choice of where
  each goes.

## 5. What would change our mind

* A browser that cannot run the engine in its worklet within the block's period: the engine would move to a worker
  feeding the worklet.
* `wasm-bindgen` generating glue that loads in a worklet: the raw ABI could give way to it, as in `oc-web`.
* A need to hear the outputs with their constant part, for a DC-coupled interface: the high-pass filter would
  become a choice per output.
* The CDN failing visitors, or a visitor wanting the page entirely offline: Mermaid would be fetched by the build
  and published with the page.
* A patch in another metre than four beats: the grid would take the bar's length as a setting.
* More than 128 rises in a sixtieth of a second: the block would carry more, or the worklet would read it more
  often.
* Visitors wanting the guide of the applet under the app menu's cursor, to choose one: the engine would report the
  menu's selection too.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-06: initial decision

* `oc-websim` over `oc-sim`'s `Simulator`, the terminal interface behind the feature `tui`; the engine in an
  `AudioWorklet`, an import-free module, a raw ABI; generators of the inputs and a monitor of the outputs; the page in
  `web/sim/`, published with the probe; settings and patches in `localStorage`.

<a id="r1"></a>

### R1 — 2026-12-07: demos built from a module's patch

* The page offers demos: a patch captured with `cargo probe save`, loaded by `cargo xtask web` through the probe
  server over the simulator, saved as a patches image and checked; *Play the demo* or `sim/?demo=<id>` boots on it,
  the trigger inputs and routes the demo needs set. The first one is the patch on the module on 2026-12-07, TR1's
  jack replaced by the page's clock.

<a id="r2"></a>

### R2 — 2026-12-10: the input range from the module, a sturdier worklet (issues #84, #85)

* The page copied the CV input range (−3.3 V to +6.6 V) where the core reads −3 333 mV to +6 665 mV: the sliders
  never reached the rails. The module exports the core's range (`oc_sim_cv_min`, `oc_sim_cv_max`); the sliders take
  it when the module starts.
* `oc_sim_render` caps at `MAX_FRAMES` while the worklet read as many frames as it asked: `oc_sim_rendered` says how
  many were given, and the worklet renders a longer block in parts.
* `oc_sim_inbox` made room for any length the page passed: it returns null above the largest flash image, the page
  writes nothing, and the import is refused for its size.
* After a trap the worklet queued every gesture and replayed them into the next instance; the text said it started a
  new instance by itself, where the user's *Restart* does. The queue is dropped on a trap and gestures dropped until a
  boot; the page greys the panel.
* The page's recording flag outlived a new instance: a boot while recording downloads the session so far when the
  module still runs, and says it was lost after a crash; `ready` resets the button.
* Buttons held by a key or the pointer are released when the window loses the focus.

<a id="r3"></a>

### R3 — 2026-12-15: the guide of the applet on screen

* The page shows, in a panel beside the module, the guide of the applet with the focus, and the list of the guides
  while the app menu is open. The status block carries the applet's index (`AppId::index`) and whether the menu is
  open; `cargo xtask web` renders every applet's `README.md` to HTML under
  `sim/guides/`, with its images and a map from index to guide (`index.json`), and fails on a guide missing or
  doubled, a guide naming no applet, a link other than to another guide or an address, or an image outside the
  guide's directory.
* Rather than GitHub's rendering, which shows `master`'s guide, possibly ahead of the published module.

<a id="r4"></a>

### R4 — 2026-12-16: a guide's companion pages, the panel's own Back

* A guide may link to another Markdown file beside it, a companion page: `cargo xtask web` renders it to
  `<name>.html` beside the guide's page, by the same rules, and its link to `README.md` leads back to the guide.
  The first is `CATALYST`'s catalogue of patterns, `PATTERNS.md`, too long for its guide and wanted from the page.
* Rather than the catalogue inside the guide, whose sections D-063 fixes and which it would bury.
* A link followed in the panel stepped the page's history, so the browser's back button, pressed once too often,
  left the simulator running. Links to the guides now open in the panel, replaced, and a Back button walks the
  panel's own history down to the list of the guides; rather than the browser's back, which cannot tell the
  panel's steps from the page's.

<a id="r5"></a>

### R5 — 2026-12-20: demos composed for the page

* Asked for: demos of what the module does now, its shared sources first (D-074), playing by themselves
  on the module's own clock. A demo may be a patch file written for the page rather than captured on a module, its
  links explained in comments.
* A demo's `NOTES` may redraw steps as it plays. The build read the patch, stored it and read it again with the applets
  playing, so a step redrawn in between made it fail ("the patch saved from the image differs"). It now happens in the
  boot splash, where nothing plays (`a_demo_that_never_repeats_builds_as_its_file_has_it`, `xtask/src/demos.rs`).

<a id="r6"></a>

### R6 — 2026-12-22: the patch map

* Asked for: a view of the whole patch, its applets, the clock, the cells and the routing, as a diagram; Mermaid's
  drawing preferred to Graphviz's once both were shown on the demos. Mermaid from a CDN, loaded on opening, chosen by
  the user.
* Added the option "how the page shows the whole patch" to field 2, the patch map to field 3, its reasons to field 4,
  two signals to field 5; then the live map: its signals block, its comments, the page lighting the drawing; then
  the rhythm grid: the clock watched at each ratio, each rise placed in the bar.
* The map is written by `oc_probe::map` (`crates/oc-probe/tests/map.rs`) and read off the simulator by
  `oc_websim::map`, whose test loads a patch and checks the map shows it with the simulator's tick count unchanged
  and each source's place. `oc_websim::signals`' tests count each rise once until read and give every source a
  place of its own, and place each rise in the bar where it fell, none while the clock stands; the session through
  the exports counts the clock's beats.

<a id="r7"></a>

### R7 — 2026-12-22: a patch file loaded by the page

* Asked for: loading a patch file, the `.toml` of `cargo probe save` or of a demo, in the simulator, from the
  button that loads a patches image, which tells the two formats apart.
* Field 2 gains the option; field 3 the load and how the page tells a patch file from an image; field 4 its reason
  and its cost, and the reason for the demos built with the page loses "no TOML reader in it", no longer true.
* `oc-probe`'s patch file moves from its `cli` feature to a feature `file`, which `cli` takes. `oc_websim::patch_file`'s
  tests load a demo, pass over an applet and a table the module does not know and say them, and leave the patch as
  it was for a text that is no patch file; the session through the exports loads a file and refuses one.

<a id="r-new-demos-current"></a>

### R-new-demos-current — 2026-12-22: the demos in the tool's current form

* The repository's demos are kept in the form the tool writes, not left to what it still reads: `cargo xtask web`
  refuses a demo written in an older `format` (reading would bring it up to date and hide it), as it refuses one
  loaded with anything passed over, a table under a name the tool no longer reads among them (D-050,
  R-new-no-global-table). When the format or a name changes, the demos are rewritten in the same change. `tone`
  and `empty`, written in format 1, are now in format 3, their images unchanged.
* The list and the files are checked both ways: a demo `index.json` lists without its file is refused, as a file it
  does not list already was; the page would have offered a demo that is not there.
* The checks are `build`'s own, and the test builds the repository's demos through it (`every_demo_builds`,
  `xtask/src/demos.rs`), so CI, which does not run `cargo xtask web`, refuses what the tool refuses. Asked for by the
  user, with the cells' old names (D-074, R-new-no-global-name).
