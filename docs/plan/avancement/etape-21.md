# Avancement — étape 21 : applet `RECORDER` (D-062, terminée le 2026-12-06)

Plan : `etape-21-recorder.md`, retiré (`git show bf843f8:docs/plan/etape-21-recorder.md`).

## Bilan

**21** — applet `RECORDER` (2026-12-06) : ✅ arena de 256 Kio en OCRAM (`oc_core::arena`, bail unique, `Engine::tick_with`) ; `RECORDER` : deux voies CV ou gate, `REC` / `PLAY` / `RESET`, `CLOCK` pour la vitesse et le *sample & hold*, plage éditée, aperçu en fin d'arena ; 7,8 Kio, état 152 o ; essayé sur le module (TESTING 9.3q) (D-062). Réserve : pas de relevé `cargo probe stats`

## Lots

| Lot | Contenu | État |
|---|---|---|
| 21a | ADR D-062 ; révision de D-038 (arena réalisée, bail unique) ; plan ; `PLAN.md` | ✅ |
| 21b | `oc_core::arena` (`ARENA_WORDS`, `Memory`) ; `App::uses_memory`, `update_with_memory`, `render_with_memory` ; bail dans `AppHost` (rendu au remplacement) ; `Engine::tick_with` ; firmware `arena.rs` (`.uninit.arena`, module `unsafe`), simulateur et Rack en `Box<[i16]>` | ✅ |
| 21c | `RecorderApp` (`AppId` 12, `SEQUENCE`) : `take.rs` (trames, aperçu en fin d'arena recalculé par morceaux de 2 048 trames, position 16.16 sans dérive) ; ports `CLOCK`, `REC`, `PLAY`, `RESET`, `IN1`–`IN4` ; `TRANSPORT`, `MODE`, `VOICES`, `RATE`, `SPEED`, `RATIO`, `SAMPLE`, `LOOP`, `n KIND` ; édition de la plage ; tests `tests/recorder.rs` (21) | ✅ |
| 21d | scénario `recorder` ; tests du menu (`RECORDER` dernier) ; docs (`README.md`, `AGENTS.md`, `code-map.md`, `MEMORY.md`, TESTING 9.3q) ; `cargo xtask size` : `RECORDER` 7,7 Kio, état 168 o, `.uninit` 256 Kio, 47,4 Kio d'ITCM libres, pile 4 880 o libres | ✅ |
| 21e | deux voix au plus, quatre lignes de réglages par page, le clic droit lit ou arrête en édition, le titre `RECORDER` suivi d'un symbole d'état (révision de D-062) ; `RECORDER` 7,8 Kio, état 152 o | ✅ |
| 21f | rebasée sur `master` après `ENTROPIC` : `AppId::Recorder` à l'index 12, TESTING 9.3q ; essai sur le module (TESTING 9.3q) | ✅ essayé sur le module (utilisateur, 2026-12-06) |

## Empreinte (`cargo xtask size`, 2026-12-06, branche `recorder`)

| | Valeur |
|---|---|
| `RECORDER`, code estimé par ses symboles | 7 904 o (7,7 Kio), 28 fonctions ; 7 964 o après la révision à deux voix |
| `RECORDER`, état | 168 o, puis 152 o à deux voix (`Instance` reste à 488 o, `RHYTHM` le plus gros) |
| `.text` | 0x34298 (213,1 Kio) ; 47,4 Kio d'ITCM libres ; 0x34418, 47,0 Kio libres à deux voix |
| `.uninit` (arena) | 0x40000 (256 Kio) à `0x2020_eeac`, en OCRAM |
| pile | ≈ 11 504 o au plus profond, 4 880 o libres ; méthode d'applet la plus profonde : `RHYTHM` (`render_with_memory` par défaut) |

## Tests

* `crates/oc-core/tests/recorder.rs` : 23 tests (21, puis le début qui recule, la lecture continuant où elle est) (lecture fidèle, `APPEND`, gates `REC` / `PLAY`, `RESET`, `ONCE`,
  OU des gates sur une trame, interpolation, arena pleine, `VOICES`, rapport, `SPEED CLOCK`, `SAMPLE CLOCK`, `Busy`,
  bail de l'hôte, aperçu par morceaux égal au min / max direct, `TRANSPORT` au panneau, plage).
* Scénario `recorder` : une seconde enregistrée (1 240 trames, l'horloge simulée comptant ses lectures), rejouée.
* `cargo test --all-features` : 1 091 tests, puis 1 093 après la révision, tous passent.

## Constat en cours de route

Le pas de lecture en 16.16 tronqué dérivait : à 100 Hz, 6 553 au lieu de 6 553,6 par tick, une trame jouée onze
ticks au lieu de dix. Le reste est maintenant reporté d'un tick au suivant.

## Sur le module

TESTING 9.3q passé le 2026-12-06 (utilisateur) : concluant, sans relevé point par point (pas de `cargo probe stats`
d'une prise de 30 s noté ici).

## Réserves

Reprises du plan de l'étape, retiré.

* Une seule instance enregistre (bail unique) ; l'enregistrement est perdu au remplacement de l'instance, au
  chargement d'un patch et à l'extinction.
* `SAMPLE CLOCK` échantillonne à chaque front, sans diviseur propre.
* Gates à 10 ms près à 100 Hz.
* Rack : l'arena n'est pas gardée dans le JSON du patch.
