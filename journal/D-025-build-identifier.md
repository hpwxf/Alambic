# D-025 — Build identifier (short hash and `-dirty`) on the boot screen of the three backends and in `SETUP`'s title

| | |
|---|---|
| **Identifier** | D-025 |
| **Date** | 2026-12-21 (last revision, [R-new-setup-title](#r-new-setup-title)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `b2565ff` (this entry), `e8d5f85` (implementation), `0a684ce` (the `ls-files` fix); revisions: `3fbe809`, `526b33d` ([R1](#r1)), `3855d77`, `496cc7a` ([R2](#r2)); [R-new-setup-title](#r-new-setup-title): branch `panel-fixes` |
| **Relations** | revises D-003 (one more crate); serves D-016 (knowing which image runs); drawn by the boot screen of D-020 and the system screen of D-026; reported by the probe of D-029 |

## 1. Context

The boot screen showed `O&C Alambic v0.2.0`. The version does not say **which image** runs: between two versions every
build shows the same thing, and the Rack plugin had already run a stale binary without anything showing it
(`9ccebca`). The need: under the version, the commit's short hash, with `-dirty` if the working tree differs from that
commit, on the three backends.

Constraints:

* `oc-core` is `no_std` and must stay deterministic: its tests and the reference screens cannot depend on the commit
  being built;
* the firmware is cross-compiled, the simulator and the plugin are host builds;
* a build outside a git repository (an archive) must stay possible.

The version and identifier were later wanted in the system screen's title too ([R2](#r2)).

## 2. Options considered

**Where the value is computed:**

* **A** — a `build.rs` in `oc-core` that sets the value for `env!`. One source, but any change of the identifier
  recompiles the core and everything that depends on it, and the value enters the reference screens and the tests.
* **B** — a `build.rs` in each of the three end crates (`oc-firmware`, `oc-sim`, `oc-vcv-ffi`), which pass the string
  to the core at start-up (`Engine::set_build_id`). The core only draws it; empty by default, so the tests stay
  deterministic. But the git logic is copied three times.
* **C** — B, with the logic in a small host crate, `oc-buildinfo`, a `[build-dependencies]` of the three end crates.

**How the repository is read** ([R1](#r1)):

* the `git` binary (`git rev-parse`, `git status`), as first written;
* `vergen-gix` (gitoxide, pure Rust);
* `vergen-git2` (libgit2, C code, a C compiler required);
* `vergen-gitcl` (the `git` binary, like the first implementation);
* `built` with `gix` (writes a Rust file rather than environment variables).

**Where the core keeps the value** ([R2](#r2)):

* in `SplashScreen`, as first written;
* in `Engine`, passed to each screen that draws it;
* a global constant read by `env!` in a crate `oc-core` depends on (option A again);
* resolved at link time (`extern "Rust"` declared by a dedicated crate, defined by a macro in each binary).

## 3. Decision

**C**, reading the repository with **vergen-gix** ([R1](#r1)):

* `crates/oc-buildinfo` (host, `std`) exposes `emit()`, called by the `build.rs` of `oc-firmware`, `oc-sim` and
  `oc-vcv-ffi`. It sets `OC_BUILD_ID` to the short `VERGEN_GIT_SHA`, suffixed `-dirty` when `VERGEN_GIT_DIRTY` is set
  (tracked files only). Outside a git repository the value is empty and only the version shows. An `OC_BUILD_ID` from
  the environment always wins.
* vergen-gix runs with its `emit_and_set` feature, its documented API.
* vergen reruns the script only when `HEAD` or the current ref moves. `oc-buildinfo` adds `rerun-if-changed` on the
  workspace's source paths and on `.git/index`, found without the `git` binary (a `.git` directory, or a `gitdir:` file
  in a worktree). Never a directory a build writes into, or every build would retrigger the next.
* `oc-core` has no `build.rs`. `Engine` holds the identifier once (`Engine::set_build_id`, kept by `Engine::reset`)
  and passes it to each render that draws it ([R2](#r2)). An empty string draws nothing.
* The boot screen draws it under the version (D-020), and the page `VERSION` beside `COMMIT` (D-new-version-page).
  The system screen's title shows `SETUP` alone, `SAFE MODE` at its right in safe mode
  ([R-new-setup-title](#r-new-setup-title)).
* Each backend sets it at start-up: the firmware's `main.rs` (and its USB log), the simulator's interactive session,
  `oc_engine_new` for VCV Rack. `Simulator::new` and the headless replay do not: the reference scenarios stay
  independent of the commit ([R3](#r3)).
* The probe reports it in its identity, beside the version (D-029, [R3](#r3)).

## 4. Why

* **C rather than A.** With A, the identifier would recompile the core at every commit and enter the reference screens
  and the tests.
* **C rather than B.** The git logic is written once.
* **vergen-gix rather than the `git` binary** ([R1](#r1)). The build no longer needs `git` (checked with a `PATH`
  without it), and reading the repository (worktrees, submodules, packs) is left to gitoxide rather than code of our
  own.
* **vergen-gix rather than vergen-git2, vergen-gitcl or `built`** ([R1](#r1)). The comparison recorded what tells them
  apart: vergen-git2 needs a C compiler, vergen-gitcl the `git` binary, and `built` writes a Rust file rather than
  environment variables. No further reason was recorded.
* **`emit_and_set` rather than `emit_to`.** The former is documented; the latter is `#[doc(hidden)]`.
* **Our own rerun paths.** vergen alone leaves the identifier clean after an edit that is not staged.
* **`Engine` rather than `SplashScreen` or a global constant** ([R2](#r2)). One copy serves every screen that draws
  it. A constant would make the reference screens depend on the commit, as in option A.
* **`Engine` rather than a link-time resolution** ([R2](#r2)). The latter keeps the core free of `unsafe`, but needs a
  definition in each of the some forty binaries that link `oc-core`, tests and doctests included (the trial is kept on
  the branch `experiment/link-time-build-id`).

## 5. What would change our mind

* A need for bit-for-bit reproducible builds (the same image from two identical trees): the identifier is compatible,
  but `OC_BUILD_ID` would then be imposed by CI rather than computed. The environment variable already wins.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision

* C. `oc-buildinfo` ran `git rev-parse --short HEAD`, suffixed `-dirty` when
  `git status --porcelain --untracked-files=no` was not empty, with `GIT_OPTIONAL_LOCKS=0` so that `git status` did not
  rewrite `.git/index` and loop the script.
* The script reran on `.git/HEAD`, `.git/index`, the refs, and every tracked file (`git ls-files`).
* `SplashScreen` held a `build_id`, set by `Engine::set_build_id`.
* Signal then: a build visibly slowed by rerunning on every tracked file; made obsolete by [R1](#r1), which watches
  source paths instead.

<a id="r1"></a>

### R1 — 2026-11-16: vergen-gix rather than the `git` binary

* Hand-written git detection was compared with common crates (code read on 2026-11-16): vergen-gix 10.0.3,
  vergen-git2, vergen-gitcl, `built` 0.8.1.
* Measured on vergen-gix in a throwaway project: 145 crates, about 15 s for a clean build, and one defect: vergen
  reruns the script only on `.git/HEAD`, the current ref and `build.rs`, so an unstaged edit left
  `VERGEN_GIT_DIRTY=false`.
* vergen-gix with `emit_and_set`; `oc-buildinfo` composes `OC_BUILD_ID` and fixes the rerun with the workspace's
  source paths and `.git/index`.
* Price accepted: an unstaged documentation edit turns `-dirty` only at the next `git add` or commit; 145 more crates
  to compile, once per profile.

<a id="r2"></a>

### R2 — 2026-11-22: the version and identifier in `SETUP`'s title

* The identifier moves from `SplashScreen` to `Engine`, held once, kept by `Engine::reset`; neither `SplashScreen` nor
  `SystemScreen` keeps a copy.
* The title shows `SETUP` on the left and `v<version> <identifier>` on the right; nothing on the right without an
  identifier; `SAFE MODE` takes its place in safe mode. In the 5×8 font, `SETUP` and `v0.6.0 a1b2c3d-dirty` fit in
  128 px, and a test checks the current version.
* Rejected: a global constant read by `env!` (option A's reasons); a link-time resolution (a definition in some forty
  binaries).

<a id="r3"></a>

### R3 — 2026-12-06: recorded on consolidation

* The probe's identity carries the identifier since the probe was served (D-029, `fcd683d`, 2026-11-16); this entry
  did not say so.
* The text said the simulator's headless `replay` sets the identifier; it never did (`e8d5f85`). Corrected in field 3.

<a id="r-new-setup-title"></a>

### R-new-setup-title — 2026-12-21: `SETUP`'s title without the version

* The page `VERSION` (D-new-version-page) shows the version, the commit and more, on a page of their own: `SETUP`'s
  title no longer repeats the version and the identifier ([R2](#r2)'s right side); `SAFE MODE` keeps its place.
  `SystemScreen::render` takes no identifier.
