# D-034 — Release: the firmware at each tag, the web page on GitHub Pages

| | |
|---|---|
| **Identifier** | D-034 |
| **Date** | 2026-11-18 (initial decision, [R0](#r0)) |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Commits** | `55d8c1e` (this entry, `.github/workflows/release.yml`, `.github/workflows/pages.yml`) |
| **Relations** | extends D-017 (CI, the firmware image as an artefact) and D-031 (the probe and flasher in the browser); keeps D-016's pre-flash gate |

## 1. Context

CI (D-017) builds the firmware image on every push, but only as a 90-day artefact attached to a run. A version
(0.5.0 and later) therefore has no lasting image to flash.

D-031's page (probe over Web Serial, flashing over WebHID) is built only locally (`cargo xtask web`). It needs nothing
but a secure context (HTTPS) to work.

The need raised on 2026-11-18: a firmware build at each tag, and the page published on GitHub, as `hpwxf/pdf-shrinker`
does (a Pages deployment by GitHub Actions).

## 2. Options considered

**Where the firmware of a version lives:**

* run artefacts only, as before;
* **a GitHub release per `v*` tag**, with the images attached.

**Which images:**

* the ELF only, the HEX only, or **both**;
* one screen variant, or **every screen variant**.

**When the page is deployed:**

* by hand from `master`, as `pdf-shrinker` does;
* **at each `v*` tag**, and by hand;
* at each push to `master`.

## 3. Decision

Two workflows.

**`.github/workflows/release.yml`**, on a `v*` tag, or by hand with the tag as input:

* checks that the tag is the workspace version;
* builds and measures (`cargo xtask build`, `size`) and passes the pre-flash gate (`cargo xtask flash --dry-run`)
  for each image;
* attaches to a release the ELF and HEX of the default screen (SH1106), the HEX of the SSD1306 and SSD1309 variants,
  and their SHA-256 (`SHA256SUMS`);
* takes the release notes from that version's section of `CHANGELOG.md`.

**`.github/workflows/pages.yml`**, on a `v*` tag, or by hand with a tag or branch as input:

* builds the page (`cargo xtask web`, the `wasm-bindgen` command line at `Cargo.lock`'s version) after testing
  `oc-web` on the host;
* deploys it to GitHub Pages. The published page matches the last version, not an intermediate state of `master`.

A tag set before these workflows existed (`v0.5.0`, on `e645c63`) does not trigger them, since GitHub reads the
workflow from the tagged commit: they are run by hand with the tag. The one-time repository settings are written at
the head of `pages.yml`.

## 4. Why

* **A release per tag rather than run artefacts.** A version's image must stay downloadable, with its digest, beyond
  an artefact's lifetime.
* **The ELF and the HEX rather than one of them.** The ELF keeps every check of the gate (D-016); the HEX is what
  `teensy_loader_cli` and the rest of the Teensy ecosystem take.
* **Every screen variant rather than the default alone.** `ssd1306` and `ssd1309` are the only features meant for
  use. `oled-spi-8mhz` and `settings-stress` are tuning tools, not images to distribute.
* **The page on a tag rather than by hand or on each push.** The page flashes release images; publishing both at
  the same moment keeps them in step. The manual trigger stays, to republish without a new version.

## 5. What would change our mind

* Users of other boards (Teensy 4.1, D-003): images per board.
* The VCV Rack plugin to distribute: it needs the Rack SDK in CI and one build per platform.
* A page that must follow `master` (trials between versions): deployment on push, or a second page.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-18: initial decision

As above: `release.yml` and `pages.yml`, both on a `v*` tag and by hand.
