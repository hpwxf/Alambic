# D-022 — `MIT OR Apache-2.0` licence, never written down as a decision

| | |
|---|---|
| **Identifier** | D-022 |
| **Date** | 2026-12-06 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `1524760` (`license = "MIT OR Apache-2.0"` in `[workspace.package]`), `40e8c3f` / `f12fd71` (`plugin.json`: `"license": "MIT"`) |
| **Relations** | D-061 takes no code from a GPL-3 source because of it; the dependency policy left out of D-017 (`cargo deny`) |

## 1. Context

The code derives technical facts (the pinout, the DAC8565's command bytes) from a reference firmware published under
its own licence. It is linked against the Rack SDK, whose licence frames plugins, and it relies on third-party crates.
No `LICENSE-*` file exists in the repository.

## 2. Options considered

* **A** — `MIT OR Apache-2.0`, the Rust ecosystem's convention, compatible with a Rack plugin.
* **B** — `GPL-3.0-or-later`, in line with the VCV ecosystem and with some derived Ornament & Crime firmwares.

## 3. Decision

* **A** for every crate of the workspace (`[workspace.package]`); the root `README.md` says "Dual-licensed under MIT or
  Apache-2.0, at your option".
* The Rack plugin's manifest (`plugin.json`) declares `MIT` alone.
* D-061 applies it: no code of Befaco's Noise Plethora (GPL-3) is taken, only its organisation; the algorithms are
  written here ([R1](#r1)).

## 4. Why

* **A rather than B.** Not recorded at the time: the value appears in the first commit's `Cargo.toml`, without a
  comment.
* **`MIT` alone in `plugin.json`.** Not recorded at the time.

## 5. What would change our mind

* Distributing the plugin through the VCV library, whose licence terms for plugins linked against the SDK are to be
  read again before publishing.
* Taking **code**, not facts, from a derived Ornament & Crime firmware under the GPL: A would become untenable for the
  files concerned.

## Open points (review of 2026-11-16)

* The decision is implicit and to be confirmed. There are no `LICENSE-MIT` / `LICENSE-APACHE` files (`make_sound` has
  them), and `plugin.json` (`MIT`) contradicts the workspace (`MIT OR Apache-2.0`).
* The dependencies' licences are not checked: there is no `cargo deny` (D-017).
* The licence of the reference firmware that `oc-board` and `oc-drivers`' `dac8565.rs` derive from is to be noted in
  their provenance, even though only technical facts were taken ([R1](#r1)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision (retrospective, taken on 2026-08-01)

* A for every crate, from the first commit; the Rack plugin's manifest says `MIT` alone.
* What was proposed, and why, was not recorded at the time.

<a id="r1"></a>

### R1 — 2026-12-06: recorded on consolidation

* The pinout the third open point names moved from the firmware's `board.rs` to the `oc-board` crate (D-007, revision
  of 2026-11-26).
* D-061 applied the second signal of field 5 without crossing it: `ENTROPIC` is organised after Befaco's Noise
  Plethora, whose code is GPL-3, and takes none of it (2026-12-06). Field 3 now says so.
* The three open points are unchanged: no licence file, `plugin.json` still `MIT`, no `cargo deny`.
