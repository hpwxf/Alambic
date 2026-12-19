# Avancement — étape 28 : sources partagées (D-new-shared-sources, en cours)

Branche `shared-sources`. Plan : [etape-28-sources-partagees.md](../etape-28-sources-partagees.md).

## Fait

| Lot | Contenu | État |
|---|---|---|
| 28a | ADR `D-new-shared-sources`, index et glossaire, plan d'étape, `PLAN.md`, feuille de route | ✅ |
| 28b | une app lit ses propres ports, au tick précédent ; un port est mis en forme comme un jack (`SCALE`, `SHIFT`, `MIN` / `MAX`, `EFFECT`), `SET` au départ (`Assign::plugged`), nommé en deux caractères à côté d'une valeur (`+1:NO`) ; patch et fichier au format 2, le format 1 toujours lu ; révisions de D-048, D-060, D-050 et D-035 | ✅ |

## Empreinte (`cargo xtask size`)

| Lot | `.text` (ITCM, 320 Kio) | Libre | Pile estimée | Libre | DTCM |
|---|---|---|---|---|---|
| avant 28b (`8e5a2c2`) | 292 960 o | 34 720 o | ≈ 12 272 o | 4 112 o | 56 240 o |
| 28b | 294 324 o | 33 356 o | ≈ 12 224 o | 4 160 o | 56 240 o |

## Lot 28b — ports propres, ports mis en forme

Tests d'acceptation vus échouer sur l'ancien code, pour la raison visée :

* `an_applet_reads_its_own_port_a_tick_late` (`tests/internal_routing.rs`) : port propre refusé ;
* `a_port_is_shaped_as_a_jack_is`, `the_submenu_shapes_a_port` (`tests/modulation.rs`) : mise en forme sans effet,
  éditeur bloqué sur `INPUT` ;
* `picking_a_port_sets_by_default` (`tests/internal_routing.rs`) : effet resté à `ADD` ;
* `a_format_1_patch_sounds_as_before` (`tests/patch.rs`) : enregistrement capturé avec le code d'avant
  (`tests/patches/format-1.record`), puis relu par le nouveau.

Ce que le lot change pour un patch existant :

* une assignation sur un port, au format 1, revient en `SET` neutre : elle sonne comme avant, mais la mise en forme
  restée inerte à côté du port est perdue ;
* un effet choisi à la main contre le défaut, sur une entrée par ailleurs neutre (`SET` sur un jack, `ADD` sur un
  port), se perd si la liste `INPUT` passe par une source de l'autre sorte (D-048, champ 4).

### Revue

Revue de 28a et 28b par un agent en contexte neuf, sur un checkout figé du commit, selon `docs/agents/review.md` : rien
de bloquant, neuf points, tous traités dans le lot.

1. `cargo probe assign … effect=add input=1:note` perdait l'effet tapé avant l'entrée. Corrigé : l'entrée passe
   d'abord (`parse_input_fields`) ; test `an_effect_typed_before_its_input_is_kept`.
2. Le protocole gardait le numéro 17 alors qu'une assignation sur un port change de sens : un firmware d'avant donnait
   à la sonde des champs inertes, que le fichier au format 2 aurait rendus actifs. Corrigé : protocole 18 dès ce lot.
3. `TESTING.md` 9.3j, étape 6, arrêtait la liste à `1:BURST`. Corrigé.
4. « le port d'une autre instance » restait dans la carte du code, l'index et les champs en vigueur de D-032, D-036,
   D-045, D-046 et D-053. Corrigé.
5. Deux commentaires de tests énonçaient l'ancienne règle. Corrigés.
6. Un `ADD` choisi sur un port neutre se perd aussi en passant par un jack. Comportement voulu ; D-048 (champ 4) et le
   commentaire de `Assign::plugged` le disent maintenant.
7. Le remplacement sans question d'une app liée à elle seule n'était pas testé. Ajouté :
   `an_applet_that_reads_only_itself_is_replaced_at_once`.
8. Aucun test ne vérifiait la hauteur jouée par un port mis en forme. Ajouté :
   `a_port_added_at_half_scale_plays_half_the_intervals_around_the_panels_note`.
9. La ligne 28f du plan portait encore le format et le protocole. Corrigée.

Vérifié aussi par la revue : chaque app bouclée sur chacun de ses ports (`SET`, `ADD`, `MUL`, échelles et décalages
extrêmes, freeze, remplacement) sans panique ni débordement. Non vérifié : le module, Rack, la page web en marche.
