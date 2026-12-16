# Étape 26 — applet `CATALYST` : quatre voies de triggers tirées d'un motif, avec accents (D-068)

## Objectif

Ajouter le générateur de rythme dans le style du Multi Repetitor que D-058 renvoyait à un lot ultérieur : un motif
de base (`PRIME`) choisi dans une banque, quatre voies qui en dérivent chacune par son `FACTOR`, des accents tirés
de la coïncidence entre voies voisines. Déterministe, à côté de `RHYTHM` qui tire au hasard. Il prend la place de la
« seconde applet de déclenchement » que la feuille de route gardait depuis l'étape 6.

## Comportement

Le détail est dans le guide, `crates/oc-core/src/apps/catalyst/README.md` ; les choix dans
D-068.

* **Entrées** : `CLOCK` (`TR1`), `RESET` (`TR2`).
* **Banques** (`BANK`) : `NUMERIC` (les 72 motifs de 16 pas qui remplissent les critères publiés du Numeric
  Repetitor, un par rotation), `MOTHER` (30 motifs traditionnels de 4 à 16 pas), `EUCLID` (les 33 `E(k, n)`,
  `0 < k < n`, `n` = 16, 12 ou 8). `PRIME` borné à la taille de la banque.
* **Voies** : `FACTOR 1` à `FACTOR 4` (0 à 15), selon `MODIFY` : `SHIFT` (retard en pas), `MULT` (produit binaire
  par `FACTOR + 1`), `MASK` (les masques du Numeric Repetitor sur les voies 3 et 4, puis le produit), `SWAP` (le motif
  `FACTOR` places plus loin dans la banque). `FACTOR 0` donne `PRIME`, sauf sur ces deux voies en `MASK`. Chaque voie boucle sur la longueur de son motif.
* **Accents** (`ACCENT` : `OFF`, `NEXT`, `PREV`) : un coup accentué quand la voie voisine frappe au même pas, sauf
  si le coup précédent de la voie l'était.
* **Ports** : `OUT1` à `OUT4`, chacun choisi parmi `TRIG1`–`TRIG4`, `ACC1`–`ACC4` (les coups accentués seuls) et
  `LOOP` ; `TRIG1` à `TRIG4` au départ. Haut du front montant de `CLOCK` qui atteint le pas jusqu'à ce que l'horloge retombe.
* **Réglages** : trois pages de quatre : `BANK`, `PRIME`, `MODIFY`, `ACCENT` ; `FACTOR 1`–`4` ; `OUT1`–`4`.
  `PRIME` et les `FACTOR` prennent une entrée CV.
* **Écran** : barre de titre (`CATALYST`, pas de `PRIME`, tempo), quatre lignes de réglages, les quatre voies en
  bas, une case par pas, les accents tels que joués.

## Architecture

* `AppId::Catalyst` (index 14), catégorie `TRIGGERS` après `RATCHET` (`apps/mod.rs`, `fresh.rs`).
* `crates/oc-core/src/apps/catalyst/` : `bank.rs` (les motifs et les trois banques, tables constantes), `lanes.rs`
  (les voies, les accents, le compteur de pas), `mod.rs` (l'applet), `README.md` (le guide).
* Sorties publiées par `Params::levels` : rien dans l'interruption audio. Pas d'état propre dans un patch, rien à
  tenir au freeze.

## Lots

| Lot | Contenu | Fait quand |
|---|---|---|
| 26a | ADR D-068, ce plan, `PLAN.md`, index `journal/README.md`, feuille de route | `journal/D-068-catalyst-applet.md` indexé ; `cargo xtask adr check` passe |
| 26b | Banques et voies (`bank.rs`, `lanes.rs`) | tests unitaires qui passent : `the_numeric_bank_is_every_pattern_meeting_its_criteria` (la table régénérée depuis les critères, 72 motifs), `the_numeric_bank_starts_with_four_on_the_floor`, `the_euclid_bank_is_every_euclidean_rhythm` (33 motifs, `k` coups répartis à un pas près, le premier pas frappé), `every_pattern_fits_its_length`, `factor_zero_gives_the_prime_in_every_mode`, `shift_delays_round_the_loop`, `mult_by_a_power_of_two_delays_and_an_odd_factor_keeps_step_one`, `swap_takes_a_pattern_further_round_the_bank`, `an_accent_needs_the_neighbour_and_never_comes_twice_in_a_row`, `lanes_of_different_lengths_loop_on_their_own`, `the_accents_as_played_follow_the_last_pass` |
| 26c | `CatalystApp` (`mod.rs`, `README.md`), `AppId::Catalyst`, menu, scénario `oc-sim`, `README.md` racine, `docs/agents/code-map.md`, `TESTING.md` 9.3s | tests `Standalone` dans `catalyst::tests` : `every_parameter_is_its_setting`, `every_value_fits_its_column`, `prime_is_narrowed_to_its_bank`, `a_hit_is_high_while_the_clock_is_high`, `reset_arms_step_one`, `each_out_carries_its_pick` ; tests d'intégration `crates/oc-core/tests/catalyst.rs` : `an_out_clocks_notes_through_an_internal_port`, `loop_resets_notes_on_prime_s_first_step` ; `every_applet_comes_back_with_every_setting_moved` (`tests/patch.rs`) avec `CATALYST` ; scénario `catalyst` (`catalyst_plays_four_lanes_from_mother`) et les 21 scénarios qui traversent `TRIGGERS` dans le menu, un appui de `down` de plus ; tests du menu (`menu.rs`, `oc-sim/src/tui.rs`) à deux applets dans `TRIGGERS` ; `xtask/tests/applet_guides.rs` ; `cargo xtask ci` passe |
| 26d | Revue en contexte neuf (`docs/agents/review.md`) et corrections | revue consignée dans `docs/plan/avancement/etape-26.md`, chaque constat corrigé ou en réserve ; `cargo xtask ci` passe |
| 26e | Après la revue, à la demande de l'utilisateur (D-068 R1) : mode `PRODUCT` (les masques du Numeric Repetitor sur les voies 3 et 4), `MOTHER` à 30 motifs de 4 à 16 pas (les rythmes euclidiens traditionnels de Toussaint, 2005), compteur bouclant sur 720 720 pas | tests qui passent : `product_masks_lanes_three_and_four_then_multiplies`, `the_counter_meets_every_length_again`, `factor_zero_gives_the_prime_in_every_mode` (sauf `PRODUCT` voies 3 et 4), `every_pattern_fits_its_length` (4 à 16 pas) ; `cargo xtask ci` passe |
| 26f | À la demande de l'utilisateur (D-068 R2) : le nom du motif, quand il en a un, entre `PRIME` et sa valeur | tests qui passent : `every_name_fits_between_prime_and_its_value`, `numeric_names_are_rotations_of_mother_s`, `euclid_names_its_rhythms_by_k_and_n` ; écran `catalyst` régénéré ; `cargo xtask ci` passe |
| 26g | À la demande de l'utilisateur : le catalogue `PATTERNS.md` (formules des banques, des voies et des accents ; chaque motif dessiné en caractères, ses coups et ses intervalles), ses tableaux écrits par un test ; servi par la version web comme page compagne du guide (D-064 R4) | tests qui passent : `the_catalogue_shows_every_pattern_as_the_code_has_it` (`tests/catalyst_patterns.rs`), `a_companion_beside_the_guide_gets_a_page` et `the_guides_are_built_with_their_map` (`xtask/src/guides.rs`) ; `cargo xtask ci` passe |
| 26h | À la demande de l'utilisateur (D-068 R3) : le nom du motif à la place du libellé `PRIME` | test qui passe : `every_name_fits_left_of_prime_s_value` (`every_name_fits_between_prime_and_its_value` de 26f, renommé) ; écran `catalyst` régénéré ; `cargo xtask ci` passe |
| 26i | À la demande de l'utilisateur : le bouton *Back* du panneau des guides de la version web (D-064 R4), les liens ouverts dans le panneau sans pas dans l'historique de la page | essai dans Chrome (`TESTING.md`, version web) : `history.length` inchangé en parcourant le panneau, *Back* jusqu'à la liste des guides, puis désactivé ; `cargo xtask ci` et `cargo xtask web` passent |
| 26j | À la demande de l'utilisateur (D-068 R4) : les noms en entier là où ils tiennent ; `MOTHER` 30 joué comme la cloche Ngbaka-Maibo (E(9,16) depuis son avant-dernier coup) | tests qui passent : `every_name_fits_left_of_prime_s_value`, `the_added_mother_patterns_are_toussaint_s_in_their_rotation` (départ au 8ᵉ coup pour E(9,16)) ; catalogue et écran `catalyst` régénérés ; `cargo xtask ci` passe |
| 26k | À la demande de l'utilisateur (D-068 R5) : `PRODUCT` renommé `MASK`, `MODIFY` dans l'ordre `SHIFT`, `MULT`, `MASK`, `SWAP` | test qui passe : `mask_keeps_part_of_lanes_three_and_four_then_multiplies` (renommé) ; scénario `catalyst` (`MODIFY` +3 pour `SWAP`) ; catalogue régénéré ; `cargo xtask ci` passe |
| 26l | À la demande de l'utilisateur (D-068 R-new-gate), pull request à part : `GATE1`–`GATE4` parmi les choix des ports (un coup tenu `GATE` % des pas jusqu'au coup suivant de sa voie), réglage `GATE` en page 4, segments à l'écran | tests qui passent : `the_gap_after_a_hit_reaches_the_next_round_the_loop`, `until_the_tempo_is_known_a_gate_follows_the_clock`, `a_gate_lasts_its_share_of_the_steps_to_the_next_hit`, `a_full_gate_falls_for_a_tick_before_the_next_hit`, `a_hit_on_the_tick_its_last_gate_ends_still_rises`, `a_gate_is_drawn_on_its_lane_only_when_a_port_carries_it` ; écran `catalyst` régénéré (4 pages) ; `cargo xtask ci` passe |
| 26m | Essai sur le module (`TESTING.md` 9.3s) et clôture | 9.3s vérifié sur le module (`cargo probe stats` : boucle < 1 ms ; les trois banques, un motif `MOTHER` de longueur impaire ; `MULT`, `MASK`, `SWAP` ; un accent sur un jack ; les gates (9.3s, étape 7) ; `OUT1` qui cadence `NOTES`), bilan dans `etape-26.md`, ce plan retiré, `PLAN.md` à ✅ |

## Réserves

* Non essayé sur le module (TESTING 9.3s).
* Une horloge de triggers de 1 ms donne des sorties de 1 ms : à vérifier sur les modules de percussion en aval
  (D-068 § 5).
