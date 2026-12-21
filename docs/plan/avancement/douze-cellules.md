# Douze cellules (avancement, 2026-12-21)

Travail hors étape, sur la branche `twelve-cells`, posée sur `readme-v0.9`. Décision : D-074
([R-new-twelve](../../../journal/D-074-shared-sources.md#r-new-twelve)).

## Fait

| Commit | Contenu |
|---|---|
| ce commit | le module a douze cellules, `G1` à `G12`, au lieu de huit ; `CLOCK & CELLS` liste treize lignes qui défilent et bouclent ; un patch de huit cellules se charge avec `G9` à `G12` libres, une cellule au-delà de la dernière est sautée et comptée ; formats de patch et de fichier inchangés (3) ; protocole USB 24 ; codes de la page web pour `RST` et les rapports de `CLK` décalés après les douze cellules |

Tests : `the_module_has_twelve_cells_named_g1_to_g12`, `the_twelfth_cell_moves_a_setting_and_reads_the_others`,
`the_page_scrolls_to_the_twelfth_cell_and_turns_it` (`oc-core/tests/shared_cells.rs`) ;
`every_one_of_twelve_cells_comes_back_from_the_store`, `a_patch_of_eight_cells_reads_with_the_others_free` (sur
`tests/patches/format-3-eight-cells.record`, écrit par le firmware de huit cellules avant ce commit),
`a_cell_past_the_last_is_passed_over_and_counted`, `the_fullest_patch_fits_its_record` (douze cellules au plus plein)
(`oc-core/tests/patch.rs`) ; `a_cell_is_named_g1_to_g12_in_any_case`, `an_input_is_a_jack_or_a_port_by_name`
(`oc-probe`), `the_cells_past_the_eighth_go_to_a_file_and_back` (`oc-probe/tests/patch.rs`) ;
`the_clock_and_the_cells_are_listed_and_set_from_afar` (`oc-protocol`, protocole 24) ;
`the_clock_and_the_cells_show_and_set_as_their_pages_do`,
`a_trigger_input_reads_the_clock_and_the_cells_by_their_codes` (`oc-web`) ; scénario `twelfth_cell` (`oc-sim` :
`G12` réglé depuis sa page, lu par le sous-menu de `DETUNE`, `G12:VOLT` à l'écran, la flèche dégagée de `SRC`) ;
`clock_cells_page.screen` régénéré : seul le curseur de défilement raccourcit.

## Mesures

`cargo xtask size` et `cargo xtask flash --dry-run`, avant (`536f82c2`) et après :

| | avant | après | écart |
|---|---|---|---|
| `.text` (ITCM) | 303 460 o | 303 256 o | −204 o (24 424 o libres sur 320 Kio) |
| `.rodata` (OCRAM) | 58 184 o | 58 640 o | +456 o |
| `.bss` (DTCM) | 28 732 o | 29 100 o | +368 o (`ENGINE` 10 120 → 10 488 o : quatre cellules de 92 o) |
| `.data` | 11 328 o | 11 328 o | 0 |
| pile estimée | 11 816 o | 11 888 o | +72 o ; le chemin le plus profond passe de `boot` (11 040 o) à `run` → `Usb::serve` → `Server::send_state` (11 112 o) ; 4 496 o libres |
| image chargée en flash | 381 860 o | 382 112 o | +252 o |

Coût d'un tick sur l'hôte (`cargo bench -p oc-core --bench engine`, `engine/four_apps*`) : les deux binaires, avant et
après, lancés en alternance sur une machine chargée (charge moyenne 60 à 75), le meilleur de trois passes :
`four_apps` (cellules libres) 4,38 → 4,42 µs, `four_apps_shared` (toutes les cellules occupées : huit avant, douze
après, les mêmes 22 assignations) 4,52 → 4,60 µs, soit environ +0,1 µs pour quatre cellules de plus, dans le bruit
de la machine. Avant, au calme : 4,32 et 4,44 µs. Le banc `four_apps_shared` occupe désormais les douze cellules et
garde ses assignations sur les huit premières.

Sur le module : non mesuré (réserve, `docs/plan/roadmap.md`).

La revue a refait la construction : `.text` 303 252 o (−208) et `.rodata` 58 624 o (+440), au lieu de −204 et +456 ;
les autres chiffres à l'identique. L'écart tient sans doute aux octets d'identification de la construction.

`.text` diminue sans gain de structure : la comparaison des symboles des deux binaires met l'écart dans `run`
(−166 o), `serve_flash` (−44 o) et `Usb::serve` (−22 o), où le compilateur inline et alloue autrement ; la boucle
sur les cellules (`Cells::readings`) reste une boucle avant comme après. Le code ne dépend pas du nombre de cellules,
la RAM si (92 o de `ENGINE` par cellule).

## Revue

Revue en contexte neuf (un agent sans part au lot, `docs/agents/review.md`, partie matérielle comprise), sur
`60f92dee` : rien de bloquant, un point à corriger, quatre remarques.

1. Aucune étape du niveau 9 ne vérifiait `G10` à `G12` sur l'écran réel : corrigé, `TESTING.md` 9.3v étape 6 (`G12`
   atteint d'un cran depuis `CLK`, `G12:VOLT` dans un sous-menu et sur la page de routage).
2. `the_fullest_patch_fits_its_record` comptait deux fois les états des applets et n'essayait aucune voie : il passait
   à 28 o près pour une marge réelle de 520 o. Corrigé : les états sont retirés de la mesure puis comptés à leur
   maximum, les sources sont des voies partout où l'hôte les prend ; le pire patch fait 3 064 o sur 3 584.
3. `G12:VOLT` et sa flèche n'étaient vérifiés que par l'écran de référence de `twelfth_cell` : une ligne ajoutée à
   `an_arrow_shows_where_the_right_click_goes_on` (`crates/oc-core/tests/input_page.rs`), vue échouer sur un nom faux.
4. Deux mesures (`.text`, `.rodata`) diffèrent un peu à la reconstruction : notées ci-dessus.
5. Le message de `60f92dee` dit que D-035 ne nomme plus le nombre ; il nomme désormais `G12:VOLT` comme exemple, ce
   qui est voulu.

Vérifié sain par la revue : plus aucun tableau, masque, boucle ou encodage à huit ; le format des patchs reste 3 (un
firmware à huit cellules saute `G9` à `G12` et les assignations qui les lisent sans rien mal lire) ; les codes de la
page web ne sont ni stockés ni envoyés ; les largeurs d'écran ; les tests échouent bien avec `CELLS = 8`.
