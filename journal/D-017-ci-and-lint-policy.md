# D-017 — GitHub Actions CI, `clippy::pedantic` on the host and on ARM, a pinned toolchain equal to the MSRV

| | |
|---|---|
| **Identifier** | D-017 |
| **Date** | 2026-12-21 (last revision, [R-new-core-alone](#r-new-core-alone)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `1524760` (`ci.yml`, workspace lints, `rust-toolchain.toml`), `8bdd9bc` (a clippy fix that blocked `-D warnings`); revisions: `f862a9e`, `86e80dd` ([R1](#r1)), `27e3de1` ([R2](#r2)), `f180fb1` ([R3](#r3)), `63a6608`, `38fd01d` ([R4](#r4)), `82bc193` ([R6](#r6)), `a7febcf` ([R7](#r7)), `5093f31` ([R8](#r8)), and the review fixes after them ([R9](#r9)), the commits of D-065 ([R10](#r10)), the change adding `cargo xtask adr` ([R11](#r11)), issue #95 ([R12](#r12)); [R-new-core-alone](#r-new-core-alone): branch `panel-fixes` |
| **Relations** | the definition of done of D-001; the crates outside `default-members` of D-003; no `RUSTFLAGS` (D-004); the reference screens of D-013; the gate of D-016; the licence of D-022; vergen's toolchain for D-025; the browser tools of D-031 and their publication (D-034); the dependency policy of D-065 |

## 1. Context

The foundation plan wanted CI to compile the three targets and run the tests and the benchmarks, with
`deny(warnings)`, `clippy::pedantic` and `rustfmt`. The firmware is outside `default-members` (D-003), so a bare
`clippy` does not see it. `RUSTFLAGS` cannot serve to deny warnings (D-004).

Needs that appeared later:

* CI failed on `master`, and the local definition of done differed from what CI runs ([R1](#r1)).
* A floating `stable` toolchain, with `-D warnings` and `pedantic`, made CI irreproducible over time; the declared
  MSRV was tested nowhere ([R2](#r2)).
* macOS runners are slow and billed at a much higher rate ([R3](#r3)).
* The two lists drifted apart again after [R5](#r5): CI gained a `clippy` run for `oc-websim` on wasm32 (D-064) that
  `AGENTS.md` does not list. Kept equal by hand, they part at each change of the workflow ([R6](#r6)).
* Rules of `AGENTS.md` that a lint can check were prose: a one-line justification on every `#[allow]` (84 of 145
  had none), a `SAFETY:` comment on every `unsafe` block, a doc on every `pub` item, `unsafe` in five modules. And
  nothing said that a panic on the module stops it ([R7](#r7)).
* The rule tests read code a line at a time, cut at the first `//`: the character literal `'"'` opened a string that
  hid the rest of its line, `unsafe` included, and raw strings and nested block comments fooled them the same way
  (issue #95, [R12](#r12)).

## 2. Options considered

**The scope of CI:**

* **A** — a minimal CI: `rustfmt` and the host tests.
* **B** — a complete CI: `rustfmt`; `clippy --all-targets --all-features -D warnings` on the host **and** `clippy` for
  the firmware on `thumbv7em-none-eabihf`; tests on Linux and macOS; the firmware image (`build`, `size`, `hex`)
  published as an artefact; benchmarks compiled (`--no-run`).

**The toolchain** ([R2](#r2)):

* the floating `stable` channel;
* a pinned version, as `make_sound`'s D-016 (Rust 1.98.1), and a dedicated MSRV job;
* a pinned version that is also the declared MSRV.

**Keeping the local and CI commands equal** ([R6](#r6)):

* by hand, a reviewer comparing `AGENTS.md` with the workflow ([R1](#r1), [R5](#r5));
* one list in `xtask`, run by `cargo xtask ci`, and a test that fails when the workflow or `AGENTS.md` lists another
  command.

**Silencing a lint** ([R7](#r7)):

* `#[allow]` with a justification in a comment, checked on review;
* `#[expect(lint, reason = "…")]`, required by `clippy::allow_attributes` and `allow_attributes_without_reason`, so
  that a silencing that no longer applies fails.

**How the rule tests read the code** ([R12](#r12)):

* a line at a time, cut at the first `//`, string contents emptied;
* a parser, `syn`, as a development dependency of `xtask`;
* a lexer of their own;
* `proc-macro2`'s lexer, the one `syn` reads with, already in the graph through the derives.

**`unwrap` and the module** ([R7](#r7)):

* allowed, a panic being caught by the panic handler (D-018);
* `clippy::unwrap_used` outside tests, `expect` stating its invariant where a failure is a bug.

**The macOS tests** ([R3](#r3)):

* at every push;
* on demand.

**The reference screens under `--all-features`** ([R1](#r1)):

* CI testing without `--all-features`;
* the reference screens always in braille (D-013).

## 3. Decision

**B**, in `.github/workflows/ci.yml`:

* `rustfmt --check`;
* the dependency policy, `cargo xtask deps` (D-065, [R10](#r10)); what depends on the day (the RustSec advisories,
  the exceptions' revisit dates) runs in a workflow of its own, `advisories.yml`, outside this list;
* the journal, `cargo xtask adr check` (D-001, [R11](#r11)): numbers and revision anchors without gap or
  repeat, provisional identifiers within their grammar and naming something, none bound for `master` nor cited in a
  commit message not yet pushed;
* `cargo clippy --all-targets --all-features -- -D warnings` on the host;
* `cargo clippy` for `oc-firmware`, `oc-board` and `oc-realtime` on `thumbv7em-none-eabihf`, `-D warnings`
  ([R4](#r4));
* `cargo clippy` for `oc-websim` on `wasm32-unknown-unknown`, `-D warnings` (D-064, [R6](#r6));
* `cargo test --all-features` on Linux; on macOS only when run by hand, "macos" ticked ([R3](#r3));
* `cargo test --package oc-core --no-default-features`, then `cargo clippy` the same way, the core alone, without
  the formats of the releases before ([R-new-core-alone](#r-new-core-alone));
* the firmware image: `cargo xtask build`, `size`, `hex`, then `flash --dry-run` (D-016), the HEX uploaded as an
  artefact ([R1](#r1));
* the benchmarks compiled, `cargo bench --no-run`.

Warnings are denied per invocation; `RUSTFLAGS` is never set (D-004).

**The toolchain** ([R2](#r2)): `rust-toolchain.toml` pins **1.100.0**, and `rust-version` is **1.100**. One version
holds for local development and CI, and it is the declared minimum. Raising it is a deliberate commit: both values
change, and the new lints are fixed. The toolchain also carries the `wasm32-unknown-unknown` target for the browser
tools (D-031, [R4](#r4)).

**Workspace lints** (root `Cargo.toml`): `clippy::pedantic`, `missing_debug_implementations`, `missing_docs`,
`unreachable_pub`, `rust_2018_idioms`, `clippy::allow_attributes`, `allow_attributes_without_reason`,
`undocumented_unsafe_blocks` and `unwrap_used` (allowed in tests by `clippy.toml`), all as warnings ([R7](#r7)). Only
`module_name_repetitions` is allowed workspace-wide; any other lint is silenced on the narrowest item with
`#[expect(lint, reason = "…")]` (inner, `#![expect]`, for a module or a test crate), or an inner
`#![allow(lint, reason = "…")]` where an expectation cannot hold ([R9](#r9)).
`xtask/tests/unsafe_rule.rs` lists the files allowed the `unsafe` keyword ([R7](#r7)).
It, `pin_rule.rs` (D-007) and `applet_guides.rs` (D-063) read code through `proc-macro2`'s lexer, which knows every
literal and nested block comments, flattened into tokens with their lines by `xtask/tests/common/mod.rs`
([R12](#r12)).
Two more rules are checked
rather than written: `compile_fail` doctests keep `Blank` from being `Clone`, `Copy` or `Default` (D-057), and
`cargo xtask build` refuses a `RUSTFLAGS` set in the environment (D-004) ([R8](#r8)).

**The local definition of done** is the CI commands (D-001, [R1](#r1)), kept in one list, `xtask::ci::STEPS`, which
`cargo xtask ci` runs in order and `AGENTS.md` copies. `xtask/tests/ci_steps.rs` fails when a `run:` of
`.github/workflows/ci.yml` or a line of `AGENTS.md`'s list is not in it, or the reverse ([R6](#r6)).

The VCV Rack plugin stays out of CI: its SDK is downloaded by hand (`190fb3f`).

## 4. Why

* **B rather than A.** The plan asked for every target, the tests and the benchmarks under `deny(warnings)`. The
  firmware needs its own `clippy` job, outside `default-members`.
* **A pinned toolchain rather than `stable`** ([R2](#r2)). A floating channel with `-D warnings` and `pedantic`
  breaks CI with no change of code: clippy 1.100 did exactly that.
* **The MSRV equal to the pinned version rather than a dedicated job** ([R2](#r2)). Every job then tests the MSRV.
  The newer toolchain also admits dependencies that need it (vergen 10 needs 1.96, D-025).
* **macOS on demand rather than at every push** ([R3](#r3)). Its runners are slow and billed at a much higher rate.
  Local development, on macOS, and a manual run before a release cover it.
* **Braille references rather than a CI without `--all-features`** ([R1](#r1)). CI must keep compiling every feature
  (D-013).
* **One list checked by a test rather than two lists kept equal by hand** ([R6](#r6)). By hand, they drifted twice
  in three weeks ([R4](#r4), and the wasm32 run after [R5](#r5)); a test fails at the change that parts them.
* **`#[expect]` rather than `#[allow]`** ([R7](#r7)). An `allow` outlives the code it excused: the switch found 16
  of 145 silencing nothing any more.
* **`unwrap_used` outside tests rather than `unwrap` allowed** ([R7](#r7)). A panic on the module stops the sound and
  the panel until a reset; the libraries and the firmware had no `unwrap` left outside tests, so the lint costs
  nothing today and keeps it so.
* **A test listing the `unsafe` files rather than the compiler alone** ([R7](#r7)). `deny(unsafe_code)` is lifted by
  any module's `#![allow]`; the list makes a new one visible in the diff of a test.
* **`proc-macro2`'s lexer rather than a line at a time, `syn` or a lexer of their own** ([R12](#r12)).
  A line at a time missed `unsafe` after `'"'`. The rules need tokens outside comments and literals, not a syntax
  tree, so `syn` would bring a parser for no check a lexer cannot make. A lexer of their own, some 250 lines, did the
  work, but is code to keep right as the language grows; `proc-macro2` (1.x, under `syn` and every derive) was
  already in the graph, so it adds a development dependency of `xtask` and nothing to vet (D-065).
* **Warnings denied per invocation rather than through `RUSTFLAGS`.** The variable replaces the target's flags from
  `.cargo/config.toml` and drops `-Tt4link.x` (D-004).
* **The plugin out of CI.** Its SDK is not fetched automatically.

## 5. What would change our mind

* A regression specific to macOS (paths, `make` and the SDK, the sysroot's `llvm-tools`) found late: what the macOS
  job on demand gives up ([R3](#r3)).

* `cargo xtask ci` taking long enough locally that it is skipped before a push: split it into a fast and a full
  list, both checked the same way ([R6](#r6)).
* A rule that needs the syntax tree (which item a token belongs to, what a macro expands to): `syn` then, rather than
  writing a parser over the tokens ([R12](#r12)).

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (retrospective, recorded on 2026-11-16)

* **B** (`1524760`), with the floating `stable` channel; `rust-version = "1.85"` declared in the workspace.
* The workspace lints as above; the VCV plugin out of CI.
* What would have changed our mind: CI breaking with no change of code because a new `stable` adds a `pedantic`
  lint; a contributor on the declared MSRV who cannot compile, since the MSRV was checked nowhere.

<a id="r1"></a>

### R1 — 2026-11-16: CI green again, done = the CI commands, the gate in CI (lot 3a)

* The review of 2026-11-16 found CI red: `cargo test --all-features` enabled `octant`, and 5 of the 9 scenarios
  failed against their braille reference screens. The documented local command (`cargo test`) enabled no feature
  and passed: the local definition of done and CI differed.
* The reference screens are now always rendered in braille (D-013, revision of 2026-11-16, `f862a9e`).
* "Done" is the CI commands, listed in `AGENTS.md` (D-001).
* The `firmware` job runs `cargo xtask flash --dry-run` (D-016, revision of 2026-11-16, `86e80dd`).

<a id="r2"></a>

### R2 — 2026-11-16: the toolchain pinned, the MSRV equal to it (`27e3de1`)

* `rust-toolchain.toml` moves from `stable` to **1.100.0**, and `rust-version` from 1.85 to **1.100**.
* On the way, clippy 1.100 failed `-D warnings` on unchanged code (`manual_is_multiple_of`, `collapsible_if` with
  the 2024 edition's `let` chains, `assert_is_empty`): eight mechanical fixes, with no change of behaviour, in the
  same commit.
* This settles the review's point on the toolchain and the MSRV; `cargo deny` stays open.

<a id="r3"></a>

### R3 — 2026-11-16: macOS tests on demand (`f180fb1`)

* The test job runs on Linux only by default.
* `test-macos` runs only when launched by hand (`workflow_dispatch`, "macos" ticked).
* What is lost by default: a regression specific to macOS is no longer seen at every push.

<a id="r4"></a>

### R4 — 2026-12-06: ARM clippy on three crates, the WebAssembly target (recorded on consolidation)

These changes came with other entries and were not recorded here.

* **The ARM `clippy` job covers `oc-board` and `oc-realtime`** with `oc-firmware` (`38fd01d`), since they left the
  firmware (D-007 and D-033, revisions of 2026-11-26); like it, they build for the target only.
* **The toolchain carries `wasm32-unknown-unknown`** (D-031, `63a6608`). CI tests `oc-web` on the host, but does not
  build the web page for that target (`cargo xtask web`): the Pages workflow does, at each `v*` tag or by hand
  (D-034).
* `AGENTS.md`'s definition of done lists the format, both `clippy` runs, the tests, and `cargo xtask build` and
  `size`. CI also runs `cargo xtask hex`, `flash --dry-run` and `cargo bench --no-run`.

<a id="r5"></a>

### R5 — 2026-12-06: the definition of done is CI's again

* `AGENTS.md`'s definition of done gains `cargo xtask hex`, `cargo xtask flash --dry-run` and `cargo bench --no-run`,
  the three commands [R4](#r4) found CI running and it did not: the two lists are the same again.

<a id="r6"></a>

### R6 — 2026-12-07: one list of commands, checked against the workflow

* The wasm32 `clippy` run of `oc-websim`, in CI since D-064, was missing from `AGENTS.md`'s definition of done: the
  drift [R5](#r5) had closed, open again.
* The commands now live once, in `xtask::ci::STEPS`; `cargo xtask ci` runs them in order, and
  `xtask/tests/ci_steps.rs` compares them with the workflow's `run:` lines and with `AGENTS.md`'s list.

<a id="r7"></a>

### R7 — 2026-12-07: lints for the rules in prose

* `missing_docs`, `clippy::allow_attributes`, `allow_attributes_without_reason`, `undocumented_unsafe_blocks` and
  `unwrap_used` (allowed in tests) join the workspace lints.
* The 145 `#[allow]` become `#[expect(…, reason)]`: 61 took their reason from a comment beside them, 79 from a comment
  below or from the code, and 16 were silencing nothing and went, three of them keeping their design note as a
  comment (`large_enum_variant`, D-044, D-046). The inner `#![allow]` gained their reasons.
* The lints found a doc comment split by a constant inserted into it (`oc-board`'s `DAC_SPI_HZ`), and a `SAFETY:`
  comment one line too far from its block (`oc-vcv-ffi`).
* `xtask/tests/unsafe_rule.rs` lists the eight files allowed the `unsafe` keyword.

<a id="r8"></a>

### R8 — 2026-12-07: two more rules checked

* Three `compile_fail` doctests on `Blank` fail when it becomes `Clone`, `Copy` or `Default` (checked by deriving
  `Clone`: the doctest failed).
* `cargo xtask build`, which `size`, `hex` and `flash` go through, refuses to start when `RUSTFLAGS` or
  `CARGO_ENCODED_RUSTFLAGS` is set.

<a id="r9"></a>

### R9 — 2026-12-07: what the review of R6 to R8 found

* `cargo xtask build` refused only a non-empty `RUSTFLAGS`; cargo applies an empty one too. It now refuses either
  variable set at all, and `xtask/tests/rustflags.rs` runs the real binary to check it.
* The `compile_fail` doctests on `Blank` would pass on a path that no longer exists, rustdoc not checking their error
  code; a doctest that compiles now names the path.
* Five more inner `#![allow]` were not needed: three silenced nothing (`similar_names` in `oc-image`, a lint each in
  `splash.rs` and the entropic tests), two held as expectations. Every inner silencing is now `#![expect]` but the
  test module several files share. Notes lost with the 16 stale attributes of [R7](#r7) are back as comments.
* `xtask/tests/ci_steps.rs` compared the commands as a set across jobs: deleting the Linux tests would have passed,
  the macOS job supplying them. Each step must now run unconditionally, no step may `continue-on-error` or set
  `RUSTFLAGS`, and `AGENTS.md`'s list must keep the order. `unsafe_rule.rs` reads every file git tracks and ignores
  string contents.

<a id="r10"></a>

### R10 — 2026-12-09: the dependency policy (D-065)

* `cargo xtask deps` joins the list, second after `rustfmt`: licences, sources, path dependencies and the form of
  `deny.toml`'s exceptions, from the workspace alone. What depends on the day, the RustSec advisories and the
  exceptions' revisit dates (`cargo xtask deps --dates`), runs in `advisories.yml`, outside the list and the
  definition of done, so that a commit replays the same on any day.
* This closes the open point of the review of 2026-11-16 (no dependency policy).

<a id="r11"></a>

### R11 — 2026-12-13: the journal checked (D-001)

* `cargo xtask adr check` joins the list, third, after `cargo xtask deps`: the journal's numbers, and the provisional
  identifiers a parallel line writes (D-001). It reads the files git would commit, the
  branch targeted and the messages not yet pushed, so it is a command rather than a test; the part that reads only
  the files also runs as a test on the tree (`cargo test`).

<a id="r12"></a>

### R12 — 2026-12-15: the rule tests read code through a lexer (issue #95)

* `xtask/tests/common/mod.rs` gives the rule tests the tokens of Rust code, comments dropped and literals emptied:
  strings, byte and C strings, raw strings with any number of `#`, characters and bytes with their escapes, lifetimes
  and labels, raw identifiers (`r#unsafe` is not the keyword), block comments nested to any depth.
  `xtask/tests/lexer.rs` checks it on snippets.
* It was first a lexer of the tests' own, some 250 lines. Asked whether crates.io had one, the line replaced it with
  `proc-macro2`'s, already in the graph, behind the same interface; the lexer's tests pass unchanged. A file that does
  not lex fails the rule reading it, with the file, the place and the line's text.
* It replaces the line-by-line reading of `unsafe_rule.rs` and `pin_rule.rs` (D-007). `applet_guides.rs` uses it to
  find where a type is defined (D-063).
* Checked by tests on snippets, each seen failing against the former reading first: `if c == '"' { unsafe { … } }`, a
  raw string holding `"`, `unsafe` after a nested block comment.
* `unsafe_rule.rs` no longer leaves itself out: its own cases spell the keyword in literals only.
* A raw identifier keeps its `r#` for `unsafe_rule.rs`, where `r#unsafe` is not the keyword; the rules that compare
  names read it by its name (`common::names`): `r#p13` is the pin `p13`.
* `syn` was weighed and not taken (field 4).

<a id="r-new-core-alone"></a>

### R-new-core-alone — 2026-12-21: the core tested without its features too

* `oc-core` gains a feature per release whose formats it reads, `formats-0.8` on by default (D-new-format-support):
  under `--all-features` alone, the core without them, which refuses those formats, would no longer be tested.
  `cargo test --package oc-core --no-default-features` runs it as such, after the tests of every feature, and
  `cargo clippy --package oc-core --all-targets --no-default-features` lints it.
