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

## Revue

À compléter.
