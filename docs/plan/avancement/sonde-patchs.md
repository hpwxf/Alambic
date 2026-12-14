# Hors étape — les patchs du module et la sauvegarde des réglages pilotés par la sonde (2026-12-14)

À la demande de l'utilisateur : piloter depuis `cargo probe` les emplacements de patchs du module (sauver, charger,
renommer, supprimer, lister) et la sauvegarde des réglages, pour automatiser les vérifications des écritures en flash
sous le cache de données (D-067, PR #123 : `TESTING.md` 9.3o, 9.5b). Protocole 15 ; révision de D-060
(`R-new-probe`). Branche `probe-slots`.

## Fait

| Commit | Contenu |
|---|---|
| (ce lot) | `ListSlots`, `SlotOp`, `SaveSettings` (protocole 15), réponse retenue jusqu'à ce que le backend ait servi la requête ; `Engine::request_patch_from_host`, `request_save_from_host`, `take_host_outcome` ; `Identity::can_store` ; `cargo probe slots`, `slot save|load|rename|delete|check`, `settings-save` |

Aucun backend modifié hors une ligne d'`Identity` (firmware : `can_store: true`) : chaque backend sert déjà les
requêtes de l'engine entre deux ticks.

Tests d'acceptation : `crates/oc-protocol/tests/slots.rs` (11 tests : ordre des réponses, `Busy`, issue du panneau
jamais rendue à l'hôte, session fermée en attente, `can_store` faux, réglages) et `crates/oc-probe/tests/slots.rs`
(6 tests : sous-commandes, `slot check` qui passe sur un magasin sain et échoue sur un magasin qui répond sans avoir
écrit). Écrits avant le code ; leur premier échec était de compilation (l'API n'existait pas), pas un échec
d'assertion.

## Mesures (`cargo xtask size`, firmware release, 2026-12-14)

`master` `204a5ed` contre la ligne, chacun construit dans sa copie avec son propre `target/` :

| | `master` | ligne | écart |
|---|---|---|---|
| `.text` (ITCM) | 246 944 o | 248 688 o | +1 744 o (protocole +584, firmware +654, `oc_core` +508) |
| ITCM libre | 78,7 Kio | 77,1 Kio | |
| pile, chemin le plus profond depuis `main` | 11 424 o | 11 424 o | 0 |
| pile, total avec les trois handlers | ≈ 12 184 o | ≈ 12 184 o | 0 |
| `.bss` | 25 936 o | 25 944 o | +8 o |
| `.rodata` | 48 560 o | 48 576 o | +16 o |

Au-dessus du seuil d'environ 1 Kio posé au plan ; l'utilisateur a choisi de garder la fonctionnalité sans feature.
Après les corrections de la relecture (le refus d'un brouillon de réglages) : `.text` 248 764 o, +1 820 o en tout ;
pile inchangée.

## Relecture

Par un contexte neuf (sous-agent, `docs/agents/review.md`, partie matériel comprise), 2026-12-14. Rien de bloquant.
Corrigé dans le lot :

* `settings-save` pendant que `SETUP` ou l'assistant de calibration est ouvert aurait stocké leur brouillon, une
  calibration à moitié faite que le panneau peut encore abandonner : refusé (`Busy`), test
  `the_host_cannot_store_settings_still_drafted_on_the_panel` (vu échouer d'abord) ;
* `slot check` en échec après avoir vidé le module laissait le module vide et l'emplacement plein : il remet le patch
  joué et vide l'emplacement, test `a_check_that_fails_puts_back_the_patch_playing_and_empties_its_slot` (vu échouer
  d'abord) ;
* la boucle des démos (`xtask/src/demos.rs`) déclarait `can_store` sans servir la réponse après un pas du simulateur :
  elle la sert désormais ; chemin non utilisé par les démos, sans test propre ;
* le serveur vérifie (en debug) que l'issue rendue est celle de l'écriture attendue.

Gardé tel quel : un clic de la page qui tombe dans la milliseconde où une requête de l'hôte attend est perdu sans
toast (documenté sur `request_patch`) ; `slot` reste un `u8` sur le fil, comme les autres index du protocole.

## Réserves

* Pas encore essayé sur le module (`TESTING.md` 9.3o étape 9) : à faire avec le cache de données actif, une fois
  `caches-mpu` (PR #123) arrivée sur `master`.
* `slot check` laisse le module sans patch chargé au démarrage (le `DELETE` du dernier emplacement sauvé l'efface,
  comme sur la page). Piste : `ListSlots` dirait le dernier emplacement, que `check` rechargerait à la fin.
