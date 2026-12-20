# Avancement — étape 16 : freeze du panneau (D-049, terminée le 2026-12-06, retiré le 2026-12-20)

Le freeze est retiré à l'étape 28 (lot 28v) pour la mémoire qu'il prenait ; ce fichier garde ce qui a été fait.

Un appui long sur l'encodeur droit fait éditer au panneau une copie de l'app au focus, qui joue sans changement ; le
relâchement du prochain appui long publie tout (réglages, assignations, pas). Branche `freeze` (PR #34), sur
`internal-routing` ; révision sur `melody-timing` (issue #43).

## Bilan

**16** — freeze du panneau (2026-11-27 → 12-06) : ✅ appui long de l'encodeur droit : le panneau édite une copie de l'app au focus, qui joue sans changement (titre inversé) ; le prochain appui long publie réglages, assignations et pas ; l'app figée ne tire plus au hasard (`App::hold_draws`) ; `.text` +3,5 Kio ; essayé sur le module (TESTING 9.3k) (D-049). Réserve : une instance à la fois

## Lots

| Lot | Commits | Contenu |
|---|---|---|
| 16a | `fbb18b4` | ADR D-049 ; `App::takes_long_right`, `App::adopt`, copie d'édition dans `AppHost` (`frozen`, `apply_freeze`), clic droit au relâchement, navigation bloquée, titre inversé ; `adopt` de `TONE`, `SUPERSAW`, `RATCHET`, `MELODY` (`Sequence::adopt_steps`) ; maintien `Y` du simulateur ; tests `freeze.rs`, scénario `freeze` |
| 16b | — | essai sur le module (TESTING 9.3k) : concluant (utilisateur, 2026-12-06) |
| 16c | `146bb06` | révision de D-049 : l'app figée ne tire plus au hasard (`App::hold_draws`, appelé à chaque tick) ; depuis D-058, `NOTES` et `RHYTHM` seulement, `MELODY` revenue à `master` |

Depuis : les changements d'assignation d'un freeze tenus en surcouche du pool de l'hôte (`c0c0817`, D-056).

## Empreinte (`cargo xtask size`)

| | Valeur |
|---|---|
| 16a | `.text` +3,3 Kio (47,6 Kio d'ITCM libres) ; pile estimée +440 o (5 224 o libres) |
| 16c | `.text` +0,15 Kio (40,8 Kio d'ITCM libres) |

## Sur le module

TESTING 9.3k passé le 2026-12-06 (utilisateur) : sous-menu au relâchement du clic court, titre inversé et son
inchangé pendant l'édition, tout entendu au relâchement du second appui long. Pas de relevé point par point.

## Réserves

* Freeze d'une seule instance à la fois ; celui de toutes est dans la feuille de route (suites de `NOTES` et
  `RHYTHM`).
