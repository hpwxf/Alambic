# D-064 — Browser simulator: the simulator in an audio worklet, heard through Web Audio

| | |
|---|---|
| **Identifier** | D-064 |
| **Date** | 2026-12-20 (last revision, [R-new-composed-demo](#r-new-composed-demo)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `a6a7f14` (this entry, `oc-websim`, the split of `oc-sim`), `ddac0ee` (the page, `cargo xtask web`, CI); revisions: `ba2a895` ([R2](#r2)); [R3](#r3) with the guide panel; [R4](#r4) with `CATALYST`'s catalogue and the panel's Back; [R-new-composed-demo](#r-new-composed-demo): branch `shared-sources`, with the demo `duet` |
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
  ([R-new-composed-demo](#r-new-composed-demo)), loaded through the module's own server over a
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
composed for the page ([R-new-composed-demo](#r-new-composed-demo)), listed with the inputs and the routes they need
(`web/sim/demos/index.json`). `cargo xtask web` loads each through the module's probe server (`oc_protocol::server`)
over a `Simulator`, as `cargo probe load` does on the module, refuses one it does not load whole, saves it in the first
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
  visit. The module stays import-free and small: no TOML reader in it. The module's flash holds the saved slots only,
  not the patch playing, and would need a new probe request.
* **A demo composed as well as captured** ([R-new-composed-demo](#r-new-composed-demo)): asked for to show the shared
  sources at work; its links are written in the file's comments, which a capture does not have.
* **Built in the boot splash rather than playing** ([R-new-composed-demo](#r-new-composed-demo)): nothing plays there, so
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
* **A monitor rather than raw outputs**: a CV output carries a constant level, a pitch or a held voltage, which
  would push the speakers and click on every change. Four outputs do not fit two channels without a choice of where
  each goes.

## 5. What would change our mind

* A browser that cannot run the engine in its worklet within the block's period: the engine would move to a worker
  feeding the worklet.
* `wasm-bindgen` generating glue that loads in a worklet: the raw ABI could give way to it, as in `oc-web`.
* A need to hear the outputs with their constant part, for a DC-coupled interface: the high-pass filter would
  become a choice per output.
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

<a id="r-new-composed-demo"></a>

### R-new-composed-demo — 2026-12-20: a demo composed for the page

* Asked for: a demo of what the module does now, its shared sources first (D-new-shared-sources), playing by itself at
  120 BPM. `duet` is a patch file written for the page, not captured on a module, with its links explained in comments.
* Its `NOTES` redraws steps as it plays. The build read the patch, stored it and read it again with the applets
  playing, so a step redrawn in between made it fail ("the patch saved from the image differs"). It now happens in the
  boot splash, where nothing plays (`a_demo_that_never_repeats_builds_as_its_file_has_it`, `xtask/src/demos.rs`).
* A demo that claims something is tested on it, from its image: `the_duet_holds_two_uneven_rhythms_at_120_bpm`,
  `the_duet_changes_a_few_notes_at_a_time`, `the_duet_lowers_one_voice_under_the_other`,
  `the_links_of_the_duet_move_what_they_feed`.
