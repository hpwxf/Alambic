# D-065 — Dependency policy: `cargo xtask deps` for licences and sources, `cargo deny` for advisories

| | |
|---|---|
| **Identifier** | D-065 |
| **Date** | 2026-12-22 (last revision, [R-new-heapless-postcard](#r-new-heapless-postcard)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `7a7a0cb` (this entry, `xtask/src/deps.rs`, `deny.toml`, `advisories.yml`, the lock updated), `6d2c4de` ([R1](#r1)), and the fix of [R2](#r2); [R-new-heapless-postcard](#r-new-heapless-postcard): branch `deps-update` |
| **Relations** | closes the open point of D-017 (no dependency policy, its [R10](D-017-ci-and-lint-policy.md#r10)) and that of D-022 on the dependencies' licences (its [R2](D-022-license.md#r2)); a step of the single list of commands of D-017 (`xtask::ci::STEPS`); follows `make_sound`'s D-008 (licence) and D-016 (CI), and `home3d`'s D-006 (a rule a tool can check is checked by a tool, an `xtask` step rather than an installed tool) |

## 1. Context

Nothing checked the packages of `Cargo.lock`: neither RustSec advisories, nor licences, nor where crates come from.
D-017 and D-022 had noted it since the review of 2026-11-16. The firmware is distributed (the HEX images of the
releases, D-034), and so is the browser tool (Pages). A licence that is not compatible, or an unsound crate in their
graph, ships with them.

A first run of `cargo deny check` (cargo-deny 0.20.2, RustSec database of 2026-12-07) found:

* two vulnerabilities in `serde_json` 1.0.151 (RUSTSEC-2026-0649, RUSTSEC-2026-0650), through `cbindgen` (build of
  `oc-vcv-ffi`) and `criterion` (dev): nothing distributed;
* a yanked version, `pin-project-lite` 0.2.17, in the firmware's graph (`imxrt-hal`);
* nine unsound advisories on `heapless` (RUSTSEC-2026-0574 to RUSTSEC-2026-0582), each on 0.7.17 (through
  `postcard`, so `oc-core` and the firmware) and on 0.8.0 (through `usb-device`, in the firmware, and `faster-hex`,
  through `gix` at build time); fixed only from 0.9.4, which neither `postcard` 1.1 nor `usb-device` 0.3 accepts;
* one unsound advisory on `lru` 0.18.1 (RUSTSEC-2026-0253) and one on `rustix` 1.1.4 (RUSTSEC-2026-0486), both fixed
  by a compatible version;
* `bare-metal` 0.2.5 deprecated (RUSTSEC-2026-0110), through `cortex-m` 0.7, with no replacement version;
* licences: all allowed, two MPL-2.0 crates (`cbindgen`, `serialport`, host tools); sources: crates.io only;
* two crates, `oc-sim` and `oc-vcv-ffi`, without `publish = false` while they depend on a path crate without a
  version.

Two days later the database had a new entry: `serde` 1.0.229 yanked. The advisories change with the day, not with the
code. Licences, sources and path dependencies depend only on the workspace.

`cargo metadata` lists every package of the lock, optional dependencies never enabled included (`terminfo`, under
WTFPL, an unused backend of `ratatui`); `cargo tree --all-features` lists the packages actually built, with their
licence.

## 2. Options considered

**What checks licences, sources and path dependencies**:

* **A** — nothing automatic; a manual review when a dependency is added.
* **B** — `cargo deny check` for everything, a step of the definition of done.
* **C** — an `xtask` step, `cargo xtask deps`, over the workspace's own tools; `cargo deny` for the advisories only.

**What lists the packages and their licences, for C**:

* `cargo metadata`: every package of the lock;
* `cargo tree --all-features --target all`: the packages some feature and some target actually build.

**What checks advisories**:

* `cargo audit`: RustSec on `Cargo.lock`, with no notion of target;
* `cargo deny check advisories`: filtered by the targets actually built (`[graph] targets`).

**Where advisories run**:

* a step of the definition of done (`xtask::ci::STEPS`): every contributor needs `cargo-deny` and the network, and
  the result depends on the day;
* a workflow of their own, outside the list: on push, on pull requests and weekly.

**Scope of unsound advisories**:

* cargo-deny's default, `unsound = "workspace"`: fails only on a direct dependency of a workspace crate;
* `unsound = "all"`: fails wherever the crate sits in the graph.

**How exceptions expire**: cargo-deny has no expiry date on an exception (an advisory is ignored by its `id`, a
yanked version by its crate, each with an optional `reason`).

* a review date written in `reason` (`[revisit YYYY-MM-DD]`), checked by a tool;
* no date; exceptions reviewed when the lock changes.

**Where the dates are checked**, if they are:

* in `cargo xtask deps`, so in the definition of done: an exception come due fails every pull request, and an old
  commit no longer replays (`git bisect`);
* beside the advisories, in their workflow: the definition of done stays the same on any day; it checks only that
  each exception carries a date.

**What fixes an advisory**:

* the lock updated, when a fixed version is compatible;
* an exception, when none is and nothing reaches the functions named.

## 3. Decision

* **C**: `cargo xtask deps` (`xtask/src/deps.rs`), a step of the definition of done, second in
  `xtask::ci::STEPS` (D-017, [R10](D-017-ci-and-lint-policy.md#r10)). Each check is a pure function over a tool's
  output or a file's text, tested; the command gathers them and reports every breach before failing. It checks:
  * the licence expression of every package `cargo tree --workspace --all-features --target all --edges
    normal,build,dev` lists, against an allow-list of permissive licences, MPL-2.0 for `cbindgen` and `serialport`
    only;
  * every package of `Cargo.lock` comes from crates.io, or is a workspace crate (`cargo metadata --no-deps`): a path
    dependency outside the workspace fails;
  * a workspace crate that depends on a path crate without a version, dev-dependencies aside (`cargo publish`
    drops them), is `publish = false`;
  * every exception of `deny.toml` ends its reason with a well-formed `[revisit YYYY-MM-DD]`, and the exceptions
    are a list;
  * crates built in several versions are printed as notes, not failed.

  It reads nothing that changes with the day.
* **What depends on the day**, in `.github/workflows/advisories.yml` (on push to `master`, on pull requests, every
  Monday), locally on demand (`TESTING.md`, level 0b):
  * the advisories, `cargo deny check advisories`, cargo-deny 0.20.2; `deny.toml` holds `[graph]` (the five targets
    built) and `[advisories]`: `yanked = "deny"`, `unmaintained = "all"`, `unsound = "all"`, the exceptions;
  * the exceptions' revisit dates, `cargo xtask deps --dates`: a date past fails, and so does a date more than a
    year ahead.
* **Fixes**: the lock updated first (`serde_json`, `pin-project-lite`, `lru`, `rustix`, then `serde`);
  `publish = false` on `oc-sim` and `oc-vcv-ffi`; exceptions, revisited on 2027-03-09, for `bare-metal` and the nine
  `heapless` advisories, which stand for `heapless` 0.7 alone since `usb-device` 0.3.3 took 0.9.4 and `faster-hex` 2.1
  dropped it ([R-new-heapless-postcard](#r-new-heapless-postcard)): `postcard` 1.1 pulls it in through its default
  feature `heapless-cas`, which `sequential-storage` turns on, and uses `heapless::Vec` and `heapless::String`
  alone, of elements without a `Drop`, and none of the functions named.
* **A compatible version refused for its cost** ([R-new-heapless-postcard](#r-new-heapless-postcard)): bounded in the
  root `Cargo.toml`, its reason beside it, so that no later `cargo update` takes it back unseen: `postcard` below
  1.2, whose inlined varint encoders add about 6 KB to the firmware's ITCM for nothing it uses.

## 4. Why

* C rather than A: a manual review sees neither an advisory published after the crate was added, nor a transitive
  dependency's licence.
* C rather than B (`home3d`'s D-006): a step of the definition of done needs no tool to install and gives the same
  result on every machine and every day; the toolchain's own commands give licences and sources, so only the
  advisories need cargo-deny.
* The revisit dates beside the advisories rather than in `cargo xtask deps`: in the definition of done, an
  exception come due would fail every pull request until `master` changes, and a commit replayed later (`git
  bisect`) would fail for a reason it does not hold. Beside the advisories, a date come due is news like a new
  advisory, and the definition of done still checks that every exception has a date.
* A date at most a year ahead rather than any date: a date never reached would make the exception permanent, the
  signal of field 5.
* `cargo tree` rather than `cargo metadata` for the licences: `cargo metadata` would fail on crates that are never
  built. `--target all` rather than the five targets: stricter, and one call.
* `cargo deny` rather than `cargo audit` for the advisories: it knows the targets, so it ignores what only another
  platform compiles.
* Advisories in a workflow of their own rather than in the definition of done: a new advisory is news, not a breach
  of the change at hand (the yanked `serde` arrived with no change); a weekly run sees it without any change, and a
  workflow apart from `ci.yml` runs weekly without replaying the whole CI.
* `unsound = "all"` rather than the default: every crate of the firmware's graph that carries an advisory is
  transitive (`heapless` 0.7 through `postcard`), so the default would report none of them.
* A bound in `Cargo.toml` rather than a version held in the lock ([R-new-heapless-postcard](#r-new-heapless-postcard)):
  the lock is updated first whenever an advisory is fixed, and would take the refused version back with it.
* An exception come due fails rather than warns: a warning is read by nobody.
* The lock updated rather than an exception, wherever a compatible version is fixed: an exception keeps the defect.
* Duplicates reported rather than failed: most come from the embedded HAL (`embedded-hal` 0.2 and 1.0) and from
  `gix`, out of the project's hands.

## 5. What would change our mind

* The advisories workflow red more often than it teaches something: made non-blocking for pull requests, or
  `unsound` back to the default.
* Exceptions renewed date after date without review: the check would then be worth only its licences and sources.
* A dependency whose licence is only in a file (`license-file`), which `cargo tree` prints empty: the step fails on
  it, and the licence check would move to `cargo deny check licenses`, with the tool to install.
* A `sequential-storage` release that takes `postcard` without its default features, or a `postcard` release whose
  defaults drop `heapless` 0.7: the nine exceptions go ([R-new-heapless-postcard](#r-new-heapless-postcard)).
* The ITCM no longer tight, or `postcard` 1.2's features needed: its bound goes.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-09: initial decision

* Licences, sources, path dependencies and dated exceptions by `cargo xtask deps`, a step of the definition of done;
  RustSec advisories by `cargo deny` in a workflow of their own, unsound ones across the whole graph. The lock
  updated, two crates marked `publish = false`, exceptions for `bare-metal` and `heapless`.

<a id="r1"></a>

### R1 — 2026-12-09: the review's fixes

* The exceptions' dates leave `cargo xtask deps` for `cargo xtask deps --dates`, beside the advisories: checked in the
  definition of done, a date come due would have failed every pull request and every commit replayed later. The
  definition of done keeps the check that each exception has a date; `--dates` also refuses a date more than a year
  ahead.
* A package of the lock without a source that is not a workspace crate (a path outside the workspace) now fails; it
  passed as a workspace crate.
* Dev-dependencies left out of the path rule (`cargo publish` drops them); a list of exceptions that is not a list
  fails rather than passes; a date with a sign no longer reads.

<a id="r2"></a>

### R2 — 2026-12-09: `cargo tree` read without colour

* On its first CI run, `cargo xtask deps` failed on 121 packages: `ci.yml` sets `CARGO_TERM_COLOR=always`, and cargo
  then colours `cargo tree`'s `(*)` marker even into a pipe. The parser refused the escape codes, so the failure was
  loud rather than a pass. The command now asks cargo for plain text (`CARGO_TERM_COLOR=never`, which also overrides
  `CLICOLOR_FORCE` and a `[term] color` in a cargo configuration), and `xtask/tests/deps_colour.rs` runs the real
  binary with each of the two variables forcing colour.

<a id="r-new-heapless-postcard"></a>

### R-new-heapless-postcard — 2026-12-22: `heapless` 0.7 alone, `postcard` bounded below 1.2

* The lock updated (`cargo update`, 173 crates): `usb-device` 0.3.3 takes `heapless` 0.9.4, so `heapless` 0.8 leaves
  the graph; the nine exceptions stay, for `heapless` 0.7, which `postcard` 1.1 pulls in through `heapless-cas`, a
  default feature `sequential-storage` turns on. Field 5's signal on `usb-device` is spent; the one left names
  `sequential-storage` and `postcard`.
* `postcard` 1.2.0, compatible, measured at +6084 B of `.text` (inlined varint encoders, same wire format): refused,
  and bounded below 1.2 in the root `Cargo.toml` rather than held in the lock, which the next advisory's update would
  undo.
