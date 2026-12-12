# Avancement — étape 25 : applet `CONTOUR` (D-new-contour-envelope-applet)

Étape en cours (branche `contour-applet`, PR #116). Plan :
[etape-25-contour.md](../etape-25-contour.md).

## Fait

| Lot | Contenu | État |
|---|---|---|
| 25a | ADR D-new-contour-envelope-applet (`journal/D-new-contour-envelope-applet.md`), index `journal/README.md`, plan `etape-25-contour.md`, `PLAN.md` | ✅ |
| 25b | `oc_core::apps::contour::{engine, preview}` : 9 modèles (`ADSR`, `AD`, `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`, `DOUBLE`), courbe continue `CURVE`, `MODE` `GATE`/`TRIG`, `RETRIG` `CONT`/`RESET`/`LOCK`, sorties `ENV`/`INV`/`MOD`/`EOC`, silhouette compressée en racine carrée et mise en évidence du segment ; 15 tests unitaires | ✅ |
| 25c | `ContourApp` (`mod.rs`, `view.rs`, `README.md`), catégorie `Category::Modulation` et `AppId::Contour` (index 13), 3 pages fixes / 16 paramètres CV, `CLOCK` avec repli sur `GATE` via `Tempo`, déclenchement manuel sur clic gauche, observables sonde (`ENV NOW`, `MOD NOW`, `PHASE`) ; 3 tests `Standalone`, 5 tests d'intégration (`tests/contour.rs`), scénarios `contour` et `contour_bounce` (+ mise à jour `app_menu_open`, `internal_clock`, `internal_routing`, `internal_routing_closed`), `README.md`, `docs/agents/code-map.md`, `TESTING.md` 9.3r | ✅ |
| 25d | Partage FlexRAM 10 / 6 (320 Kio ITCM / 192 Kio DTCM) dans `crates/oc-firmware/build.rs`, `crates/oc-firmware/MEMORY.md`, révision R15 de D-038 et `journal/README.md` ; `cargo xtask ci` passe sans avertissement | ✅ |

## Empreinte (`cargo xtask size`, 2026-12-12, branche `contour-applet`)

Sur `master` après PR #115, l'ajout de `CONTOUR` dépassait l'ITCM 8 / 8 (256 Kio) de 9 556 o alors que la DTCM
n'utilisait que 64,5 Kio. Après passage de `FLEXRAM_BANKS` à 10 ITCM / 6 DTCM (D-038 R15, `__flexram_config
0xfffffaaa`) :

| | Valeur |
|---|---|
| `CONTOUR`, code estimé par ses symboles | 18 962 o (18,5 Kio), 41 fonctions |
| `CONTOUR`, état | 268 o (`Instance` inchangé à 608 o, `ENTROPIC` le plus gros) |
| `.text` (ITCM, 320 Kio) | 0x42554 (271 700 o, 265,3 Kio) ; 55 980 o (54,7 Kio) libres |
| DTCM (192 Kio) | 66 056 o (64,5 Kio) utilisés ; 127,5 Kio libres |
| pile estimée | ≈ 12 184 o / 16 384 o (4 200 o libres) ; interruption audio inchangée à 520 o |
| taille flash chargeable (`xtask flash --dry-run`) | 363 772 o |

## Tests

* `crates/oc-core/src/apps/contour/` : 18 tests unitaires (12 moteur `engine.rs`, 3 aperçu `preview.rs`, 3 `Standalone`
  `mod.rs`).
* `crates/oc-core/tests/contour.rs` : 5 tests d'intégration (sorties `ENV`/`INV`/`MOD`/`EOC` et VCA CV deux quadrants
  signé, VCA audio interne `1:ENV` → `SUPERSAW:LEVEL`, chaînage `1:EOC` → `2:GATE`, `CLOCK` prioritaire sur `GATE` pour
  `SYNC ON`, silhouettes distinctes et observables des 9 modèles).
* `crates/oc-sim/tests/scenarios/` : `contour.scn` et `contour_bounce.scn` (42 scénarios au total), plus adaptation des
  scénarios de navigation arrière dans le menu (`internal_clock`, `internal_routing`, `internal_routing_closed`) et
  `app_menu_open.screen`.
* `cargo xtask ci` : passe intégralement (`fmt`, `deps`, `clippy` hôte / ARM / wasm32, tous les tests dont
  `xtask/tests/applet_guides.rs`, `build`, `size`, `hex`, `flash --dry-run`, `bench --no-run`).

## Reste

* **25e** : revue en contexte neuf (`docs/agents/review.md`, y compris la partie matérielle pour D-038 R15) et
  corrections éventuelles.
* **25f** : essai matériel sur le module (`TESTING.md` 9.3r : les 9 modèles, `GATE`/`TRIG`/`SYNC`/`RETRIG`, `VACTROL`
  maintenu sous `GATE`, VCA interne et chaînage `EOC`, `MOD` bipolaire, `cargo probe stats`) puis clôture de l'étape 25.

## Réserves

* Non encore relu par un contexte neuf ni essayé sur le module (`TESTING.md` 9.3r).
* Comportement de `VACTROL` maintenu sous `GATE` à confirmer à l'essai sur le module (D-new-contour-envelope-applet § 5).
* Enveloppe calculée à 1 kHz : absence de bruit de pas sur des attaques/déclins très courts (< 5 ms) routés en VCA
  interne à vérifier à l'oreille sur le module.
* Rack : non recompilé ni écouté ici.
