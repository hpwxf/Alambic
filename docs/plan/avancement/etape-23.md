# Avancement — étape 23 : `NOTES` et `RHYTHM` (D-058, issue #43, terminée le 2026-12-06)

Les hauteurs et le rythme de `MELODY` séparés en deux applets liées par le routage interne, `MELODY` gardée telle que
sur `master` pour comparer. Branche `melody-timing`, rebasée sur `master` (PR #50). Numérotée 18 jusqu'au
2026-12-06 (le 18 est `ACID`) : les lots 18a–18l des messages de commit sont les 23a–23l ci-dessous.

## Bilan

**23** — `NOTES` et `RHYTHM` (2026-12-05 → 12-06) : ✅ hauteurs et rythme de `MELODY` en deux applets liées par le routage interne, la paire jouant `MELODY` au tick près par défaut ; mise à jour dans l'ordre des liens (D-048) ; durées par groupe, `SKEW`, `VARIATION`, durée propre d'un pas ; barres des répartitions et de la fenêtre ; `.text` +18,4 Kio ; essayé sur le module (TESTING 9.3n), **les deux gardés** pour l'instant (D-058, issue #43) ; hors étape, accélération de l'encodeur droit essayée (D-059). Réserve : ergonomie de la paire face à `MELODY` à reprendre

## Lots

| Lot | Contenu |
|---|---|
| 23a | ADR D-058 ; révision de D-048 : emplacements mis à jour dans l'ordre des liens (`apps/order.rs`), une source déjà mise à jour lue au tick en cours, cycle coupé d'abord sur une assignation |
| 23b | `RHYTHM` : `rhythm/pattern.rs`, `rhythm/timing.rs` (déplacé de `melody/`) ; ports `TRIG`, `GATE`, `ACCENT`, `LOOP` ; éditeur ; `apps/common/steps.rs` |
| 23c | `NOTES` : hauteurs de `MELODY`, entrées `CLOCK`, `RESET`, `GATE` ; aux réglages par défaut, la paire joue `MELODY` au tick près (`notes_rhythm.rs`) |
| 23d | `MELODY` remise comme sur `master` ; révisions de D-047 et D-049 ; scénarios `rhythm_durations`, `notes` |
| 23e | guides, `README.md`, TESTING 9.3n, `code-map.md` |
| 23f | essai sur le module (TESTING 9.3n) : concluant (utilisateur, 2026-12-06) ; arbitrage : **garder les deux** pour l'instant, l'ergonomie de la paire à reprendre plus tard, surtout son positionnement par rapport à `MELODY` |
| 23g | suites à décider à l'usage : déplacées dans la feuille de route |
| 23h | contraste des durées en octaves, grilles `1/64` et `1/64T`, séparateurs de groupes, barres de `SKEW` et `VARIATION`, BPM au titre |
| 23i | durée propre d'un pas à l'éditeur (`Ticks`, `Plan::with_fixed`), `durations` dans l'état du patch |
| 23j | `PROB` devient `CHANGE` ; pages de `RHYTHM` réordonnées |
| 23k | barres de `SPREAD`, `CENTER`, `BIAS` (`Window::marks`, `apps/common/marks.rs`) |
| 23l | hors étape : accélération de l'encodeur droit (D-059), ligne `ENC ACCEL` de `SETUP` ; essai sur le module (TESTING 9.5b, point 6) concluant (utilisateur, 2026-12-06) |

Les lots 14s–14u (durées par groupe, `SKEW`, colonnes à la largeur des pas), essayés sur `melody-timing`, vivent dans
`RHYTHM` ; validés à l'usage pour l'instant (utilisateur, 2026-12-06).

## Empreinte (`cargo xtask size`, 23e)

| | Valeur |
|---|---|
| `.text` | +18,4 Kio sur `master` (9,9 Kio d'ITCM libres, sous l'avertissement de 16 Kio ; regagnés depuis par la révision des bancs de D-038) |
| pile | 6 416 o libres (+104 o) |
| `Instance` | 280 → 328 o (`RHYTHM`) |

## Réserves

* Pas de relevé point par point de 9.3n.
* Ergonomie de la paire à revoir face à `MELODY` (utilisateur).
