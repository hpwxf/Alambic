# Avancement — étape 26 : applet `CATALYST` (D-new-catalyst-applet, en cours)

Branche `catalyst`. Plan : [etape-26-catalyst.md](../etape-26-catalyst.md).

## Fait

| Lot | Contenu | État |
|---|---|---|
| 26a | ADR D-new-catalyst-applet, index `journal/README.md`, plan `etape-26-catalyst.md`, `PLAN.md`, feuille de route (la « seconde applet de déclenchement » retirée, `NOTES` à quatre voies ajouté) | ✅ |
| 26b | `bank.rs` (banques `NUMERIC` 72, `MOTHER` 15, `EUCLID` 33) et `lanes.rs` (voies `SHIFT` / `MULT` / `SWAP`, accents, compteur sur 48 pas) ; 11 tests unitaires | ✅ |
| 26c | `CatalystApp`, guide, `AppId::Catalyst` dans `TRIGGERS`, 7 tests `Standalone`, 2 tests d'intégration (`tests/catalyst.rs`), scénario `catalyst` ; 21 scénarios recalés d'un appui de `down` (écrans inchangés), tests du menu et de `tui.rs` ; `README.md`, `docs/agents/code-map.md`, `TESTING.md` 9.3s | ✅ |
| 26d | Revue en contexte neuf, ci-dessous, et corrections | ✅ |
| — | Après la revue, à la demande de l'utilisateur : les choix des ports nommés `TRIG1`–`TRIG4` et `ACC1`–`ACC4` (au lieu de `T1`–`T4`, `A1`–`A4`), plus explicites | ✅ |

Les tests de 26b et 26c ont été écrits avec le code, pas avant : ils n'ont pas été vus échouer d'abord.

## Empreinte (`cargo xtask size`, 2026-12-15)

| | Valeur |
|---|---|
| `CATALYST`, code estimé par ses symboles | 4 630 o (4,5 Kio), 24 fonctions |
| `CATALYST`, état | 140 o (`Instance` inchangé) |
| `.text` (ITCM, 320 Kio) | 264 640 o, 63 040 o (61,6 Kio) libres |

## Revue 26d (2026-12-15)

Sous-agent Claude Code en contexte neuf, brief `docs/agents/review.md`, sur le diff non commité de la ligne contre
`master` ; partie matérielle sans objet (ni `oc-board`, ni `unsafe`, ni flash, ni interruption audio). Constats et
suites :

1. Le titre prenait le pas latché mais la longueur du `PRIME` du panneau, sans son entrée (`01/16`…`08/16` sur un
   tresillo choisi par CV ; `12/08` après un changement de banque à l'arrêt). Corrigé : en marche, pas et longueur
   latchés ensemble ; armé, la longueur que donnent `PRIME` et son entrée.
2. L'échelle de l'entrée de `PRIME` couvrait toujours 72 motifs : un LFO ajusté restait sur le dernier motif de
   `MOTHER` 80 % du temps. Corrigé : l'échelle, le balayage et l'accélération de l'encodeur suivent la taille de la
   banque ; test `an_input_on_prime_stays_within_the_bank` (une entrée à 5 V tenue au dernier motif de `MOTHER`,
   balayage de 0 à 1,4 V).
3. « lane », « bank », « timeline » avaient déjà un sens dans le glossaire. Corrigé : lignes `pattern`, `bank (of
   patterns)`, `lane (of CATALYST)`, `hit`, `accent` dans `docs/GLOSSARY.md` ; « timeline » remplacé par « pattern ».
4. Le chemin CV de `PRIME` n'était pas testé : test du point 2.
5. ADR ambiguë sur l'accent (« that lane's last hit ») : « its own last hit ».
6. `Lanes::step` : « below `CYCLE` ».
7. Rien ne vérifiait que chaque longueur de motif divise 48 : assertion ajoutée à `every_pattern_fits_its_length`.
8. `every_value_fits_its_column` ne vérifiait que les valeurs par défaut : tous les noms de choix, `PRIME` 72,
   `FACTOR` 15.
9. L'accélération de `PRIME` sur 72 valeurs dans une banque de 15 : avec le point 2.

## Réserves

* Non essayé sur le module (`TESTING.md` 9.3s).
* Une horloge de triggers de 1 ms donne des sorties de 1 ms : à vérifier sur les modules de percussion en aval.
