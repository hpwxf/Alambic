# D-057 — A fresh applet: a constant written in place, then started, guarded by a token

| | |
|---|---|
| **Identifier** | D-057 |
| **Date** | 2026-12-14 (last revision, [R-new-one-body](#r-new-one-body)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `stack-in-place` (PR #50, issue #38): this entry with the code it describes, `a129c6e`; revisions: see [R1](#r1) to [R4](#r4), and [R-new-one-body](#r-new-one-body) |
| **Relations** | refines D-043's `App` trait; the stack budget of D-038; relies on D-056 (smaller applet states); `oc-core` without `unsafe` (D-002); `Blank`'s traits checked under D-017 ([R4](#r4)) |

## 1. Context

Building an applet at run time (`Self::App(App::new())`) builds it on the stack and then moves it: Rust does not
promise construction in place, and LLVM does not overlap the arms of a `match`. `Instance::new` thus carried a
temporary of every applet, on the deepest path of the loop (D-038, issue #38). Writing a **constant** straight where
the applet lives removes those temporaries (measurements: `docs/plan/avancement/pile-38.md`).

An applet is not always a constant: `MELODY` draws its sequence at start, which a `const fn` cannot do. So there are
two stages: the constant, then a start in place. Between the two lives an applet **not started**, which it must not be
possible to run, display or copy into a slot.

A first attempt (`App::start`, empty by default, called by `Instance::restart`) changed the meaning of
`MelodyApp::new` (no sequence any more) and left the call to `start` to each caller's discipline: nothing prevented
forgetting it. The requirement: an initialisation path safe by construction, independently of the tests.

Two gaps appeared later: inside `apps::fresh` a path could still forget `start` ([R1](#r1)), and `blank` still gave a
bare applet ([R2](#r2)). A constant written per variant was not always fully in place ([R3](#r3)). The guard that
closed the first gap in place could itself be forgotten, which took a lint and still left `ManuallyDrop` open
([R-new-one-body](#r-new-one-body)).

## 2. Options considered

**Who may make and start an applet:**

1. **Encapsulation and a test**: the constant `pub(crate)`, used by `restart` alone; `new()` returns a started
   applet; a test compares `Instance::new(id)` with `XApp::new()` for every applet. No `unsafe`, but the guarantee in
   `oc-core` rests on the test.
2. **Typestate by value**: `Blank<A>` distinct from `A`, `fn start(self: Blank<A>) -> A`. Guaranteed by the type,
   but `start` takes and returns the applet by value: the very move to remove.
3. **Typestate in place through `MaybeUninit`**: the place is a `MaybeUninit<A>` until the applet is started; a
   single function writes it, starts it and returns `&mut A`. `Instance` must then be redone as a hand-written tagged
   union (`app`, `app_mut`, `find`, `Clone`, `Debug`, constants), with `unsafe` in `oc-core`, against D-002, and an
   invariant the compiler no longer checks.
4. **A capability token**: an empty type `fresh::Blank`, its field private, that only `apps::fresh` can make. An
   applet's constant comes from `const fn blank(_: Blank)`, its start from `App::start(&mut self, _: &Blank)`:
   without a token, neither.

**That `start` is called** ([R1](#r1), [R-new-one-body](#r-new-one-body)):

* each path in `fresh` calls it, checked on review;
* the constant leaves `fresh` only in a form that must be started: `Unstarted` by value, an `UnstartedIn` guard in
  place that starts the applet on drop, and `mem::forget` denied (rejected in [R-new-one-body](#r-new-one-body));
* **by value, `Unstarted`; in place, nothing leaves**: one function writes the constant through a function nested
  in it, then starts the applet, and returns nothing, as `critical_section::with` acquires and releases around its
  closure: a `return` in the writing leaves the nested function only.

**What `blank` returns** ([R2](#r2)): a bare applet; **an `Unstarted<Self>`**.

**How the constant is written in place** ([R3](#r3)): the variant around a constant applet
(`Instance::Ratchet(const { .. })`); **a constant of the whole enum**, tag included.

## 3. Decision

**Option 4**, the capability token, in `crates/oc-core/src/apps/fresh.rs`.

**The token** `Blank`: zero-sized, its field private, neither `Clone`, `Copy` nor `Default`. Only `fresh` makes one,
and none of its uses returns or keeps one.

**Each applet** provides:

* `pub const fn blank(token: Blank) -> Unstarted<Self>`: its defaults, nothing computed, wrapped by
  `Unstarted::new(Self { .. }, token)` ([R2](#r2));
* `pub fn new() -> Self`, `fresh::blank(Self::blank).start()`: a ready applet, `MELODY` with its sequence drawn
  ([R1](#r1));
* its own `App::start(&mut self, _: &Blank)`, **with no default implementation**: empty when nothing is computed.

**By value** (`fresh::blank`, for the tests, the benches and `Default`): an `Unstarted<A>`, whose applet is out of
reach but through `Unstarted::start(self) -> A`. Forgetting `start` means having no applet ([R1](#r1)).

**In place** (`Instance::restart`, the firmware's path):

* `write_fresh(instance, id)` is the only function that writes a constant into an `Instance`. It writes it through
  `write`, a function nested in it that nothing else can call, then starts the applet there, and returns nothing: a
  `return` in an arm of `write` comes back to the start ([R-new-one-body](#r-new-one-body)).
* Each arm writes a constant of the whole `Instance`, tag included, copied straight from `.rodata` ([R3](#r3)).
* `Instance::restart` is `write_fresh(self, id)`; `Instance::new` goes through it.

**`Instance::NOTHING`**, the constant of empty slots, is written in `fresh`, outside `write_fresh`: `NOTHING` has no
state and its `start` does nothing.

**What remains possible**, each time explicit and visible on review:

* a `return` added between the two lines of `write_fresh`'s own body, the call to `write` and the start, which the
  compiler accepts, the function returning nothing ([R-new-one-body](#r-new-one-body));
* an applet not started exists bare only inside `Unstarted::start`, inside `write_fresh` between its write and its
  start, in `Instance::NOTHING` and in the tests of `fresh`, all in `fresh.rs` ([R2](#r2));
* the literal `Self { .. }` in the body of each applet's `blank`, which Rust cannot forbid to the module that defines
  the type.

Six `compile_fail` doctests on `fresh.rs` check that no token can be made outside `fresh`, that no applet's `blank`
can be called there, that an `Unstarted`'s applet cannot be taken without starting it, and that `Blank` is neither
`Clone`, `Copy` nor `Default` ([R4](#r4)); a doctest that compiles names `Blank` by the same path, so that the
last three cannot pass on a path that no longer exists. Two tests check the path in place: `tests/fresh.rs`
compares each applet made by `Instance::restart` with the one its `new` makes, and a test in `fresh` checks that the
applets whose start computes something differ from their constant once made, so that a start skipped fails
([R-new-one-body](#r-new-one-body)).

## 4. Why

* **A token rather than encapsulation and a test** (option 1). The guarantee comes from the compiler (a field's
  visibility), not from a test.
* **A token rather than a typestate by value** (option 2). Option 2 moves the applet, the cost to remove.
* **A token rather than `MaybeUninit`** (option 3). No `unsafe` in `oc-core` and no change to `Instance`'s shape.
  Whoever is outside `fresh` can neither obtain an applet not started nor start one; what must be reviewed is a
  module of a few dozen lines, like the firmware's `unsafe` modules.
* **`Unstarted` rather than a call checked on review** ([R1](#r1)). The token says *who* may make and start an
  applet, not *that* `start` is called: a new path in `fresh` that forgot it compiled. By value a true typestate
  applies.
* **In place, one function that hands nothing out rather than a guard** ([R-new-one-body](#r-new-one-body)). The
  guard was needed because the path in place handed out an applet not started; `write_fresh` hands out nothing, so
  there is nothing to forget, and `mem::forget`'s denial and the `ManuallyDrop` it did not cover go with the guard.
  The guard's return type made every exit of the writing start the applet; the nested `write` keeps that without a
  type, a `return` in it leaving it only. What stays open is two lines, seen on review, and the tests above fail
  when the start is skipped. Same code, sizes and stack as with the guard.
* **A nested function rather than one body for the writing and the start** ([R-new-one-body](#r-new-one-body)).
  In one body, an early `return` in an arm compiled and skipped the start; the review saw it, and a mutation
  confirmed it.
* **A nested function rather than a proof type** (a `Started` value only the start makes, which `write_fresh` must
  return) ([R-new-one-body](#r-new-one-body)). That would be a guard again, to cover two lines.
* **`blank` returning `Unstarted` rather than a bare applet** ([R2](#r2)). Where a token existed, a bare applet could
  still be taken and used without being started.
* **A whole-enum constant rather than a variant around a constant** ([R3](#r3)). For a variant whose payload sits
  behind padding after the tag, LLVM copied the constant to the stack, wrote the tag, then copied padding and
  payload from the stack; a whole-enum constant is one copy from `.rodata`.

## 5. What would change our mind

* An applet whose start needs a context (the host, an assignment, the time): `start` would take more than a token,
  and the question of who provides it would return.
* A Rust version that guarantees construction in place (or `const fn` able to draw `MELODY`'s sequence): the token
  and the two-stage start would become unnecessary.
* A path in place that must hand the applet on before it is started (a caller that works on it between the write
  and the start): a guard would return.
* A lint that forbids a `return` in a function: it could close the two lines left to review.
* A leaking token: a function returning one outside `fresh` would void the guarantee; `Blank` must never become
  `Clone`, `Copy` or `Default`.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-05: initial decision

Option 4, after option 1 and with option 3 sketched to show its reach and rejected. `fresh` held the token and the
only paths to a fresh applet: `Instance::restart`, the constant written arm by arm into `*self` then started in
place, and `fresh::started(blank)`, the constant taken by value then started, for `XApp::new()`. Each applet
provided `pub const fn blank(_: Blank) -> Self` and `new()` through `fresh::started`, and wrote its own `start`, with
no default implementation. Known limit: an applet's module can still write `Self { .. }`, in the body of its
`blank`.

<a id="r1"></a>

### R1 — 2026-12-05: forgetting `start` made impossible (`Unstarted`)

* The token said who could make and start an applet, not that `start` was called: inside `fresh`, a new path that
  wrote a constant and forgot `start` compiled. Only review saw it.
* By value: `fresh::blank(make) -> Unstarted<A>`, the applet reachable only through `Unstarted::start`. `new()` is
  `fresh::blank(Self::blank).start()`; `fresh::started` goes.
* In place: `write_blank(instance, id) -> UnstartedIn<'_>`, a guard whose `drop` starts the applet;
  `Instance::restart` becomes `drop(write_blank(self, id))`.
* `clippy::mem_forget` denied in `oc-core`.
* Cost: some forty lines in `fresh.rs`; stack, frames and sizes unchanged (the guard inlined in `restart`, `.rodata`
  +8 bytes). A third `compile_fail` doctest.

<a id="r2"></a>

### R2 — 2026-12-05: `blank` no longer gives a bare applet

`blank(_: Blank) -> Self` still gave a bare applet not started: where a token existed, in `fresh`, it could be taken
and used without being started. `blank(token: Blank) -> Unstarted<Self>` now wraps it through `Unstarted::new(app,
token)`, a `const fn` that takes the token too; `fresh::blank(make)` only provides the token. The arms of
`write_blank` take `.0` inside the `const` block and hand the constant straight to the guard. Stack, frames and sizes
unchanged.

<a id="r3"></a>

### R3 — 2026-12-06: whole-enum constants, recorded on consolidation

Made on 2026-12-05 (`a689a5a`, issue #38) without a revision of this entry. `Instance::Ratchet(const { .. })` was
not fully in place: for a variant whose payload sits behind padding after the tag, LLVM copied the constant to the
stack, wrote the tag, then copied padding and payload from the stack. Each arm of `write_blank` now writes a
constant of the whole `Instance`, as `Instance::NOTHING` already was; `Sound::apply` does the same. Measured:
`Instance::restart` 188 → 16 bytes of frame, `Sound::apply` 208 → 32, the deepest interrupt 656 → 480 bytes
(`docs/plan/avancement/pile-38.md`).

<a id="r4"></a>

### R4 — 2026-12-10: `Blank`'s traits checked (recorded on review)

* Made on 2026-12-07 (`5093f31`, D-017) without a revision of this entry: field 5's warning that `Blank` must
  never become `Clone`, `Copy` or `Default` became three more `compile_fail` doctests, six in all, with a doctest
  that compiles to keep them from passing on a wrong path.
* Found by the code review of 2026-12-09 (issue #89).

<a id="r-new-one-body"></a>

### R-new-one-body — 2026-12-14: one function that hands nothing out, rather than a guard

* `write_blank(instance, id) -> UnstartedIn<'_>` becomes `write_fresh(instance, id)`, which writes the constant
  through `write`, a function nested in it, then starts the applet, and returns nothing: the pattern of
  `critical_section::with`, whose closure a `return` leaves without skipping the release. `Instance::restart` is
  `write_fresh(self, id)`.
* The guard existed because the path in place handed out an applet not started. Nothing is handed out now, so
  nothing can be forgotten: `UnstartedIn` and the denial of `clippy::mem_forget` in `oc-core` go, and with them the
  `ManuallyDrop` the lint did not cover.
* The guard's return type made every exit of the writing start the applet. A first form wrote and started in one
  body, where an early `return` in an arm compiled and skipped the start; the review of 2026-12-14 found it, and
  the nested `write` closes it, checked by mutation. What stays open: a `return` between the two lines of
  `write_fresh`'s body. A proof type that only the start makes was rejected as a guard again; no lint forbids a
  `return`.
* Two tests, each seen to fail with the start removed: `tests/fresh.rs` (each applet made in place against the one
  made by value), and a test in `fresh` that `MELODY`, `NOTES` and `RHYTHM`, whose start draws their steps, differ
  from their constant once made, the other applets' start being empty.
* Measured against `master` (`docs/plan/avancement/pile-38.md`): same code, sizes, stack and frames; the image
  differs only by the order of anonymous constants in `.rodata` and the addresses that point to them.
* The six `compile_fail` doctests are unchanged: none named the guard.
