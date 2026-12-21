# Avancement — étape 28 : sources partagées (D-074, terminée le 2026-12-21)

Branche `shared-sources`. Plan, retiré à la clôture : `git show c8a9d406:docs/plan/etape-28-sources-partagees.md`.

## Bilan

**28** — sources partagées (2026-12-19 → 12-21) : ✅ un seul concept nouveau, la source partagée (D-074), lue partout
où l'on lit déjà une source. L'horloge globale `CLK`, interne (30 à 300 BPM) ou sur un trigger (`PPB`), lue par toute
entrée trigger de `/64` à `x24`, sans dérive et tous rapports en phase, avec son `RST` ; les cases `G1` à `G8`
(`NUM`, `VOLT`, `LFO`, `ENV`, `S&H`, `VCA`), lues par toute assignation et toute entrée, réglées sur la page
`SHARED PARAMETERS` (ligne `CLOCK & PARAMETERS` en tête de `GLOBAL`) ou ouvertes d'un clic droit depuis ce qui les
lit, et créées sur place. Une app lit ses propres ports, au tick précédent ; un port est mis en forme comme un jack ;
toute source choisie commence en `SET`, aucune entrée n'est assignée d'office. La page de modulation prend l'écran,
dessinée par l'hôte : source, `MODE`, jusqu'à quatre opérations dans l'ordre voulu, le signal des quatre dernières
secondes avant et après, chacun à son échelle. Chemin faisant, à l'usage : un rôle par encodeur partout (D-075), plus
de ligne `EXIT`, `CENTER` retiré, le freeze retiré (D-049 abandonnée) ; jusqu'à douze sorties par app, `WEAVE` et
`CATALYST` donnant chaque signal sous son nom. Patch au format 3 ; les formats 1 et 2, d'abord laissés en flash et lus par la sonde seule (28r), sont relus par le
module depuis D-077 et D-060 R14 (`formats-0.8`, par défaut), `MIGRATE` les réécrivant, horloge et cases dans le patch, le fichier TOML, la sonde
(`cargo probe clock`, `global`, protocole 23) et la page web ; démos `ambient`, `electro` et `groove`. Une revue en
contexte neuf par lot ; essai sur le module par la sonde (2026-12-20), puis au panneau (`TESTING.md` 9.3v, 9.3c,
9.3k, 9.3o, 9.5 étape 6, 9.5b, 9.3n, 9.3s), bon.

## Fait

| Lot | Contenu | État |
|---|---|---|
| 28a | ADR `D-074`, index et glossaire, plan d'étape, `PLAN.md`, feuille de route | ✅ |
| 28b | une app lit ses propres ports, au tick précédent ; un port est mis en forme comme un jack (`SCALE`, `SHIFT`, `MIN` / `MAX`, `EFFECT`), `SET` au départ (`Assign::plugged`), nommé en deux caractères à côté d'une valeur (`+1:NO`) ; patch et fichier au format 2, le format 1 toujours lu ; révisions de D-048, D-060, D-050 et D-035 | ✅ |
| 28c | horloge `CLK` (`oc_core::shared::clock`) et son `RST`, lus par toute entrée trigger, de `/64` à `x24` ; page `SHARED`, ouverte depuis `GLOBAL` (`CLOCK`) et d'un clic gauche depuis le routage ; `clkx4`, `rst` dans la sonde, la page web et le fichier ; liens de l'horloge sur `REPLACE` ; révisions de D-046, D-054 et D-074 | ✅ |
| 28d | cases `G1` à `G8` (`oc_core::shared::cell`) : `NUM`, `VOLT`, `LFO`, `ENV`, lues par toute assignation et toute entrée ; page d'une case, ouverte d'un clic gauche depuis le sous-menu d'assignation, le routage, une autre source ou `SHARED`, et retour au même endroit ; case créée sur place (`G3:NEW`) ; un nombre appliqué dans l'unité du réglage (`NumberRate`, `App::number_bounds`) ; `g1` à `g8` dans la sonde et la page web ; révisions de D-074, D-035, D-046, D-048, D-054 et D-056 | ✅ |
| 28e | cases `S&H` (`SAMPLE`, `TRACK`) et `VCA` ; `SOURCE`, lue comme une entrée CV, et `IN` sur la page d'une case ; le `TRIG DELAY` appliqué à l'`IN` de `S&H` ; révisions de D-074 et D-053 | ✅ |
| 28f | horloge et cases dans le patch, après les slots, chacune avec sa longueur, et dans le fichier (`[clock]`, `[[global]]`) ; requêtes `ListShared`, `SetClock`, `SetCell` (protocole 18) ; `cargo probe clock` et `global` ; panneau *Clock and cells* de la page web ; un réglage dit à l'hôte s'il accepte un nombre ; révisions de D-060, D-050 et D-074 | ✅ |
| 28g | guides d'`ACIDITY`, `MELODY`, `NOTES`, `WEAVE` et `CATALYST`, règle d'`AGENTS.md`, étape 11 de `TESTING.md` 9.3v ; les essais du plan au simulateur faits en tests (`oc-core/tests/shared_patches.rs`) ; banc `engine/four_apps` ; réserves dans la feuille de route ; essai sur le module par la sonde (2026-12-20), puis au panneau (`TESTING.md` 9.3v, la page de modulation : 9.3c, l'appui long de l'encodeur droit : 9.3k, les gestes : 9.3o, 9.5 étape 6, 9.5b, et les sorties de `WEAVE` et `CATALYST` : 9.3n, 9.3s), bon (2026-12-21, par l'utilisateur) ; clôture | ✅ |
| 28h | retouche demandée à l'usage : la ligne des sources partagées passe en tête de `GLOBAL` et s'appelle `CLOCK & SHARED PARAMETERS`, sa page `SHARED PARAMETERS` (`SHARED` jusque-là) ; un pixel gagné à gauche de la page, sans quoi le dernier `S` était coupé (`every_name_fits_the_screen`) ; révision de D-054 | ✅ |
| 28i | retouche demandée à l'usage : un rôle par encodeur, partout ; clic droit pour entrer (sous-menu d'assignation, page, case lue) ou faire l'action, clic gauche pour sortir, jusqu'à la page d'où l'on vient ; `D-075` et neuf révisions | ✅ |
| 28j | retouche demandée à l'usage : les lignes `EXIT` disparaissent de `GLOBAL`, `SHARED PARAMETERS`, `PATCHES` et `SETUP`, le clic gauche en sortant ; révision de `D-075` | ✅ |
| 28k | retouche demandée à l'usage : le nom d'une sortie tient en quatre lettres, vérifié à la compilation ; `RAND`, `BRST`, `L` et `R` ; révisions de D-048, D-032, D-037 et D-061 | ✅ |
| 28l | retouche demandée à l'usage : `CENTER` retiré du sous-menu, de la sonde (`--center`) et de la page web ; protocole 19 ; révisions de D-035, D-036 et D-045 | ✅ |
| 28m | retouche demandée à l'usage : plus aucune entrée assignée d'office ; `NOTE` de `SUPERSAW` et d'`ACIDITY` part sans `CV1` ; révisions de D-037, D-051 et D-056 | ✅ |
| 28n | retouche demandée à l'usage : toute source choisie commence en `SET` ; protocole 20 ; révisions de D-035, D-048 et `D-074` | ✅ |
| 28o | retouche demandée à l'usage : la page de modulation prend tout l'écran : source, `MODE`, puis jusqu'à quatre opérations dans l'ordre voulu (`ADD`, `MULT`, `MIN`, `MAX`), une jauge à côté de la source ; patch et fichier au format 3, protocole 21 ; révisions de D-035, D-036, D-045, D-050, D-060, `D-074` et `D-075` | ✅ |
| 28p | retouche demandée à l'usage : sur la page de modulation, `SRC`, `MODE` et `MODIFIERS:` nommés, les valeurs alignées à droite, les opérations dans une liste de trois lignes avec sa barre ; à droite, le signal des quatre dernières secondes avant (`IN`) et après (`OUT`) les opérations, avec son minimum et son maximum ; révisions de D-035, D-036, D-071 et `D-074` | ✅ |
| 28q | demandé à la lecture de 28p : la page de modulation est dessinée par l'hôte, plus par chaque app ; rien ne change à l'écran ; révision de D-036 | ✅ |
| 28r | demandé à l'usage : le module ne lit plus les patches des formats 1 et 2, la sonde lit toujours leurs fichiers ; révisions de D-050, D-058 et D-060 | ✅ |
| 28s | retouche demandée à l'usage : l'échelle des traces de la page de modulation s'ajuste au signal ; révision de D-035 | ✅ |
| 28t | retouche demandée à l'usage : `IN` et `OUT` ont chacun leur échelle ; révision de D-035 | ✅ |
| 28u | retouche demandée à l'usage : sur la page de modulation, la ligne choisie allumée en entier, et une flèche là où le clic droit mène plus loin ; révision de D-035 | ✅ |
| 28v | demandé à l'usage : le freeze retiré, pour la mémoire qu'il prenait ; D-049 abandonnée | ✅ |
| 28w | demandé à l'usage : `duet`, une démo des sources partagées dans le simulateur web ; révision de D-064 | ✅ |
| 28x | retour d'usage : le facteur de l'horloge a sa ligne sur la page de routage ; révisions de D-046, D-075 et D-074 | ✅ |
| 28y | défaut : une gate longue sur des pas courts perdait ses fronts dans `WEAVE` et `MELODY` | ✅ |
| 28z | défaut : la sonde ne disait que quatre entrées par app ; protocole 22 ; révision de D-046 | ✅ |
| 28aa | demandé à l'usage : `RATIO` rattachée par un coude à la ligne qu'elle règle ; révisions de D-046 et D-074 | ✅ |
| 28ab | demandé à l'usage : jusqu'à douze sorties par app ; protocole 23 ; révisions de D-046, D-047 et D-048 | ✅ |
| 28ac | demandé à l'usage : chaque signal de `WEAVE` et de `CATALYST` a sa sortie, plus de réglages `OUT1`–`OUT4` ; révisions de D-058, D-066, D-068 et D-073 | ✅ |
| 28ad | demandé à l'usage : les sorties de `CATALYST` groupées par voie, une seule sur les jacks au départ ; révisions de D-046 et D-068 | ✅ |
| 28ae | demandé à l'usage : `CLOCK & SHARED PARAMETERS` devient `CLOCK & PARAMETERS` dans `GLOBAL` ; révision de D-054 | ✅ |
| 28af | demandé à l'usage : démos `ambient` et `electro` gardées, `groove` ajoutée, `duet` et `acid-jam` retirées ; une démo n'est plus testée que sur sa validité | ✅ |

## Empreinte (`cargo xtask size`)

| Lot | `.text` (ITCM, 320 Kio) | Libre | Pile estimée | Libre | DTCM |
|---|---|---|---|---|---|
| avant 28b (`8e5a2c2`) | 292 960 o | 34 720 o | ≈ 12 272 o | 4 112 o | 56 240 o |
| 28b | 294 324 o | 33 356 o | ≈ 12 224 o | 4 160 o | 56 240 o |
| 28c | 296 220 o | 31 460 o | ≈ 12 008 o | 4 376 o | 56 480 o |
| 28d | 305 872 o | 21 808 o | ≈ 12 336 o | 4 048 o | 57 224 o |
| 28e | 307 584 o | 20 096 o | ≈ 12 328 o | 4 056 o | 57 416 o |
| 28f | 311 084 o | 16 596 o | ≈ 12 376 o | 4 008 o | 57 416 o |
| 28i | 311 448 o | 16 232 o | ≈ 12 368 o | 4 016 o | 57 432 o |
| 28j | 311 064 o | 16 616 o | ≈ 12 368 o | 4 016 o | 57 432 o |
| 28k | 311 052 o | 16 628 o | ≈ 12 368 o | 4 016 o | 57 432 o |
| revues de 28j et 28k | 311 088 o | 16 592 o | ≈ 12 376 o | 4 008 o | 57 432 o |
| 28l | 309 492 o | 18 188 o | ≈ 12 376 o | 4 008 o | 57 432 o |
| 28m | 309 400 o | 18 280 o | ≈ 12 376 o | 4 008 o | 57 432 o |
| 28n | 308 832 o | 18 848 o | ≈ 12 376 o | 4 008 o | 57 432 o |
| 28o | 310 552 o | 17 128 o | ≈ 12 752 o | 3 632 o | 57 816 o |
| revue de 28o | 310 608 o | 17 072 o | ≈ 12 752 o | 3 632 o | 57 816 o |
| 28p | 311 576 o | 16 104 o | ≈ 12 688 o | 3 696 o | 57 816 o |
| 28q | 311 432 o | 16 248 o | ≈ 12 712 o | 3 672 o | 57 816 o |
| 28r | 309 412 o | 18 268 o | ≈ 12 712 o | 3 672 o | 57 816 o |
| 28p, sa revue | 309 848 o | 17 832 o | ≈ 12 736 o | 3 648 o | 57 816 o |
| 28s | 310 068 o | 17 612 o | ≈ 12 736 o | 3 648 o | 57 816 o |
| 28s, sa revue | 310 320 o | 17 360 o | ≈ 12 736 o | 3 648 o | 57 816 o |
| 28t | 310 320 o | 17 360 o | ≈ 12 736 o | 3 648 o | 57 816 o |
| 28u | 310 560 o | 17 120 o | ≈ 12 736 o | 3 648 o | 57 816 o |
| revue de 28u | 310 660 o | 17 020 o | ≈ 12 736 o | 3 648 o | 57 816 o |
| 28v | 299 168 o | 28 512 o | ≈ 11 856 o | 4 528 o | 57 200 o |
| 28aa | 300 796 o | 26 884 o | ≈ 11 856 o | 4 528 o | 57 200 o |
| 28ab | 300 828 o | 26 852 o | ≈ 11 856 o | 4 528 o | 57 360 o |
| 28ac | 300 448 o | 27 232 o | ≈ 11 856 o | 4 528 o | 57 360 o |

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

## Lot 28c — horloge globale

Les tests d'acceptation ont été écrits avec le module `clock`, nouveau : rien d'ancien à voir échouer. Ils ont donc été
éprouvés par dix mutations du code, une à une, toutes prises par le test visé :

| Mutation | Test qui échoue |
|---|---|
| temps compté par millisecondes entières (dérive) | `the_internal_clock_never_drifts` |
| impulsions dues sautées | `every_ratio_gives_its_pulses_per_beat_under_jitter` |
| phase propre à chaque lecteur | `ratios_share_their_phase` |
| position non retenue avant le front suivant | `an_external_clock_is_followed_and_stops_with_it` et deux autres |
| silence ignoré | `an_external_clock_is_followed_and_stops_with_it` et un autre |
| reset non transmis aux lecteurs | `a_reset_realigns_every_ratio` et deux autres |
| niveau haut trop long | `a_reset_realigns_every_ratio`, `every_ratio_gives_its_pulses_per_beat_under_jitter` |
| `TRIG DELAY` appliqué aussi à la source | `the_clock_is_delayed_once` |
| clic gauche sans effet | `a_right_click_on_a_clock_row_opens_it_and_the_left_one_comes_back` |
| routage rouvert à neuf au retour | `a_right_click_on_a_clock_row_opens_it_and_the_left_one_comes_back` |

Réserve, levée par 28f : un patch garde le rapport que lit une entrée, pas encore les réglages de l'horloge ; rechargé,
il joue à 120 BPM sur `INT`.

L'horloge pesait d'abord 7,9 Kio de plus : les liens d'un slot (`AppHost::wires`), une chaîne d'itérateurs parcourue
quatre fois par la page `REPLACE`, y étaient recopiés à chaque usage, et `run` grossissait d'autant. `Wires`, un
itérateur écrit à la main et non recopié, ramène le lot à 1,0 Kio, et rend de la pile.

### Revue

Revue par un agent en contexte neuf, sur un checkout figé du commit, selon `docs/agents/review.md` : deux points
bloquants, deux à corriger, quatre remarques, tous traités dans le lot. Les tests ajoutés ont été vus échouer d'abord.

1. Bloquant : une horloge externe plus de quatre fois plus lente que la période connue, ou que celle devinée d'après
   `BPM`, n'était jamais remesurée ; `CLKx4` donnait ses quatre impulsions d'un coup. Corrigé : le front qui suit un
   départ donne la période, même tardif ; test `a_source_many_times_slower_than_expected_is_measured_again`.
2. Bloquant : une horloge gardant le port d'une app remplacée (`KEEP`) refusait en silence tout autre réglage, et
   `UNPLUG` échouait de même. Corrigé : seul un lien nouveau est vérifié ; test
   `a_clock_whose_port_is_gone_can_still_be_set_and_unplugged`.
3. Une entrée à qui l'on demande plus d'une impulsion tous les deux ticks (`PPB` laissé à 1) accumulait une dette sans
   limite. Corrigé : elle abandonne des temps entiers ; test `a_reader_too_slow_for_its_ratio_never_owes_two_beats`.
4. « à un tick d'écart » : c'est un tick sur deux. Corrigé dans le code et l'ADR.
5. Le rapport se perdait en passant sur `CLK`. Corrigé : `passing_over_the_clock_keeps_its_ratio`.
6. Le tempo affiché oscillait entre 119 et 120 à 24 impulsions par temps. Corrigé : mesuré sur un temps entier ;
   test `a_tempo_at_24_pulses_a_beat_reads_steady`.
7. Comportements sans test : ajoutés (`EXIT`, `down` long et l'accord sur `SHARED`, source déjà haute, `RUN` sur une
   horloge externe). Les aller-retour d'un rapport dans le patch et le fichier sont ceux de 28f.
8. Écarts de textes (4 ou 7 Kio, `CLK x4`, liste des versions du protocole). Corrigés.

Vérifié aussi par la revue : `Wires` donne les mêmes liens, dans le même ordre, que les itérateurs qu'il remplace (4 000
configurations au hasard). Non vérifié : le module, Rack, la page web en marche, le coût par tick sur le module.

## Lot 28d — cases `G1` à `G8`

Module nouveau, rien d'ancien à voir échouer : les tests (`tests/shared_cells.rs`) ont été éprouvés par quatorze
mutations, une à une, toutes prises par le test visé :

| Mutation | Test qui échoue |
|---|---|
| un nombre pris pour des volts | `a_number_sets_every_integer_setting_exactly`, `one_number_sets_two_sequencers` |
| `PROB` de `RATCHET` sans bornes à lui | `a_number_sets_every_integer_setting_exactly` |
| `HOLD` trop long d'un tick | `an_envelope_holds_a_gate_for_its_hold` et un autre |
| une GATE lâchée avant sa fin ; relâchement depuis le sommet | `a_gated_envelope_sustains_until_the_gate_falls` |
| enveloppe relancée depuis zéro | `an_envelope_started_again_rises_from_where_it_is` |
| LFO synchronisé qui compte seul | `an_lfo_synced_to_the_clock_keeps_its_phase` |
| cases lues un tick plus tard | `cells_are_read_on_the_same_tick` |
| clic gauche sans effet ; retour à `GLOBAL` | `the_submenu_opens_the_cell_it_reads_and_comes_back_to_it` et d'autres |
| demande gardée pendant un freeze | `a_freeze_opens_no_cell` |
| pas de case libre proposée ; effet qui ne suit pas le type | `a_free_cell_is_made_from_the_submenu` et d'autres |
| rafale depuis le sous-menu de `RATCHET` | `ratchet_fires_no_burst_from_its_submenu` |

Ce que la réalisation a changé au plan (D-074, R2) : durées en ms sur une échelle propre aux cases,
celle de `CONTOUR` laissée où elle est ; nombres de −9999 à 9999 ; `App::number_bounds` pour les deux applets dont les
bornes sous une entrée ne sont pas celles du panneau ; la case libre en fin de liste.

`a_number_sets_every_integer_setting_exactly` compare l'écran : le sous-menu d'un réglage lisant le nombre affiche
exactement ce qu'il affiche quand le panneau donne cette valeur, pour chaque réglage entier de chaque applet.

Réserve, levée par 28f : `cargo probe assign … input=g1` met `ADD` sur une case `NUM`, la sonde ne connaissant pas encore
le type des cases ; `effect=set` le corrige.

Réserve, levée par 28f : un patch garde les assignations qui lisent une case, pas encore les cases ; rechargé, un réglage
en `SET` sur une case redevenue `OFF` lit 0 V.

D'où viennent les 9,4 Kio de code (symboles comparés, 28c puis 28d) : la page des cases et ses textes 2,3 Kio, le
sous-menu et la conversion d'un nombre 1,5 Kio, l'hôte (`set_cell`, ce qu'une source peut lire) 1,4 Kio, les cases
elles-mêmes 1,9 Kio avec ce que `run` en reprend, les liens 0,8 Kio, les bornes d'un nombre par applet 0,6 Kio, le reste
épars. La pile estimée prend 330 o environ : le bus porte huit lectures de plus, 64 o, et se copie dans chaque
`InputSnapshot`.
Rien n'est à reprendre avant 28e et 28f, à surveiller contre le seuil de 16 Kio.

### Revue

Revue par un agent en contexte neuf, sur un checkout figé du commit, selon `docs/agents/review.md` : un point bloquant,
quatre à corriger, huit remarques, tous traités dans le lot. Les tests ajoutés ont été vus échouer d'abord, et les
corrections éprouvées par neuf mutations, toutes prises.

1. Bloquant : seul le sous-menu ouvert suivait le type d'une case. Un second séquenceur déjà sur `G1` restait en `ADD`
   quand elle devenait `NUM`, et jouait 24 pas au lieu de 16 ; de même pour un type tourné depuis `SHARED` ou le
   routage. Corrigé : l'hôte fait suivre tous les lecteurs (`AssignPool::recount`), la copie d'un freeze comprise ; test
   `every_setting_that_reads_a_cell_follows_what_it_becomes`.
2. Un réglage à décimales passait en `SET`, donc à 0, sur une case devenue `NUM`, et son sous-menu dessinait des champs
   que l'encodeur ne parcourait pas. Corrigé : `a_setting_with_decimals_is_left_as_it_was_by_a_number`.
3. Une `ENV` relancée avant de retomber sous 1 V ne donnait plus aucun front : avec les réglages de départ, sur
   `CLKx4`, une entrée n'entendait que le premier. Corrigé : elle se lit basse un tick à chaque relance, pour une
   entrée trigger seulement ; test `an_envelope_started_again_is_heard_again`.
4. Les bornes de `PRIME` (`CATALYST`) n'étaient vérifiées que dans la première banque. Test ajouté :
   `a_number_sets_a_pattern_of_every_bank`.
5. Le coût mémoire n'était pas expliqué. Ajouté ci-dessus.
6. Un réglage entier sautait au passage de `KIND` par `NUM`, sur le chemin de `LFO`. Corrigé : `NUM` est de l'autre côté
   de `OFF`.
7. Un effet choisi à la main se perd en passant par l'autre sorte de case, s'il est le défaut de celle-ci. Comportement
   voulu, celui des ports (D-048) ; l'ADR et le commentaire du test le disent maintenant.
8. Un patch perd ses cases jusqu'à 28f : réserve ajoutée ci-dessus.
9. Commentaires et textes inexacts (ligne orpheline, « un dixième au plus », `0.05HZ`, une case qui se lit elle-même).
   Corrigés. « Exactement ce nombre » vaut au millivolt près : une note s'écarte d'un demi-cent au plus.

Vérifié aussi par la revue : chaque réglage entier de chaque app sur environ 400 valeurs, les LFO et l'horloge sans
dérive sur 400 s, 900 suites de gestes et de réglages au hasard sans panique. Non vérifié : le module, Rack, la page web
en marche, le coût par tick sur le module.

## Lot 28e — cases `S&H` et `VCA`

Types nouveaux, rien d'ancien à voir échouer : les tests (`tests/shared_cells.rs`) ont été éprouvés par treize mutations,
une à une, toutes prises, puis par treize autres après la revue :

| Mutation | Test qui échoue |
|---|---|
| CV pris sur le front même, sans `TRIG DELAY` ; trigger déjà haut pris pour un front | `a_sample_takes_the_cv_converted_after_its_edge` |
| suivi qui ne tient jamais ; suivi sur le front seul | `a_gate_tracks_then_holds` |
| pris tant que le trigger est haut ; `SOURCE` changée qui repart de zéro | `a_trigger_freezes_the_source_until_the_next` et d'autres |
| niveau négatif qui ouvre ; plus de 10 V ; un niveau qui ouvre en entier | `an_envelope_scales_a_cv_through_a_cell` |
| `IN` sur `OFF` qui laisse passer | `a_closed_gate_gives_zero_volts` |
| `SOURCE` gardée quand son app est remplacée | `a_cell_that_reads_a_slot_is_listed_and_unplugged_with_it` |
| `SOURCE` à qui l'on propose les triggers | `a_cells_source_is_picked_among_the_levels` |
| `SOURCE` qui accepte l'horloge | `a_cell_refuses_what_it_cannot_read_or_hold` |

Précisé en réalisant (D-074, R3) : 10 V à l'`IN` d'un `VCA` double, 0 V et moins ferment, la sortie reste
dans ±10 V ; une `S&H` dont la `SOURCE` change garde ce qu'elle tient jusqu'au front suivant.

### Revue

Revue par un agent en contexte neuf, sur un checkout figé du commit, selon `docs/agents/review.md` : un point bloquant,
six à corriger, trois remarques, tous traités dans le lot. Les tests ajoutés ont été vus échouer d'abord.

1. Bloquant : une `S&H` dont l'`IN` est le port d'une app, ou une case qui la suit, échantillonnait un tick après les
   apps : lue au tick précédent, puis retardée en entier. Un séquenceur sur ce même port transposait chaque pas par le CV
   du pas d'avant. Corrigé : le retard y est plus court d'un tick (`Cells::advance`) ; à `TRIG DELAY` 0, le tick reste, et
   l'ADR le dit. Test `a_sample_is_taken_as_the_applets_hear_a_port_or_a_cell`.
2. `TRACK` retardait aussi la fin de sa gate et tenait un CV déjà parti. Corrigé : il suit et tient tout de suite ;
   `a_gate_tracks_then_holds` passe à tous les retards.
3. Cinq comportements sans test : `MODE` de `S&H` sur sa page, la valeur principale de `S&H` et `VCA`, `SOURCE` gardée
   par `KEEP`, `VCA` sans retard, le redémarrage par `MODE`. Tests étendus ; le dernier n'a plus lieu d'être (point 5).
4. Le port d'une app pris sur le trigger qui la fait avancer donne le pas d'avant. Conséquence de l'ordre du tick : le
   README le dit et donne le remède, la gate de l'app ; test `a_ports_level_is_taken_on_its_own_gate`.
5. Une `S&H` retombait à 0 V quand son `IN`, son `RATIO` ou son `MODE` changeait. Corrigé : elle garde ce qu'elle tient ;
   test `a_held_level_outlasts_what_takes_it`.
6. L'étape 9 de `TESTING.md` 9.3v ne marchait pas à la suite des précédentes (`GATE`, `ACC` et `RESET` mal placés, LFO
   synchronisé). Réécrite.
7. `SOURCE` propose aussi la case libre : le README ne le disait pas. Corrigé.
8. Une enveloppe relancée avant de retomber ne s'entend plus à travers un `VCA`, et une `S&H` lue comme trigger est
   retardée deux fois : dit dans l'ADR.
9. Quatre commentaires en retard sur le lot. Corrigés.

Vérifié aussi par la revue : 38 400 ticks contre un modèle à chaque retard, 7 927 fronts de `CLK` à `x24` et 300 BPM, 400
suites au hasard sans panique. Non vérifié : le module, Rack, la page web en marche, le coût par tick sur le module.

## Lot 28f — patch, fichier, sonde, page web

Les allers-retours (`oc-core/tests/patch.rs`, `oc-probe/tests/patch.rs`, `oc-protocol/tests/apps.rs`) ont été étendus avant
le code et vus échouer : les cases et l'horloge revenaient comme au démarrage, le fichier refusait `[clock]`. Tests
nouveaux : `an_unknown_cell_kind_is_passed_over`, `a_cells_settings_may_grow_without_a_new_format`,
`a_shared_source_keeps_a_link_to_a_port_that_is_gone`, `a_clock_the_module_could_not_have_is_not_taken`,
`the_clock_and_the_cells_are_listed_and_set_from_afar`, `a_cell_a_file_gets_wrong_is_said_and_left_free`,
`an_input_on_a_number_sets_and_one_on_a_level_adds`, et ceux de `oc-probe/src/shared.rs` et `oc-web/src/shared.rs`.

Quinze mutations. Trois ont d'abord survécu : les bornes de l'horloge et une horloge alimentée par elle-même (test ajouté),
et une branche de lecture du format 1 qui ne servait à rien (retirée). Les autres :

| Mutation | Test qui échoue |
|---|---|
| horloge et cases non remises à zéro avant ; case libre écrite aussi | `a_patch_comes_back_whole_in_a_module_that_played_another` et d'autres |
| type inconnu lu comme une case libre | `an_unknown_cell_kind_is_passed_over` |
| champ absent refusé | `a_cells_settings_may_grow_without_a_new_format` |
| lien vers un port disparu lâché ; bornes d'une case ignorées ; effets refaits comme si le type avait tourné | `a_shared_source_keeps_a_link_to_a_port_that_is_gone` |
| tout réglage dit accepter un nombre | `an_input_is_read_and_set_from_afar_by_its_parameters_index` |
| valeur d'un nombre envoyée comme un niveau | `the_clock_and_the_cells_are_listed_and_set_from_afar` |
| la sonde met `SET` sur un réglage à décimales | `an_input_on_a_number_sets_and_one_on_a_level_adds` |

Le lot ajoutait d'abord 7,3 Kio de code et laissait 13,0 Kio d'ITCM, sous le seuil d'alerte de 16. Symboles comparés :
chaque structure était écrite par deux sérialiseurs (patch, protocole) et relue par deux lecteurs. Une seule forme pour
les deux, le *record* (`patch::record`), des types de case numérotés dans le code et quelques boucles resserrées
ramènent le lot à 4,0 Kio, et la marge à 16,1 Kio. Elle est mince : la prochaine applet devra donner des bancs à l'ITCM
(D-038, `FLEXRAM_BANKS` ; la DTCM n'a besoin que de 2 de ses 6 bancs).

Mesuré : le patch le plus plein qu'un test sache faire prend 1 624 o, hors états propres (256 o par slot au plus), sur les
3 584 d'un enregistrement ; une case, 32 o au plus.

Levées par ce lot : les réserves de 28c et 28d sur l'horloge et les cases absentes des patchs, et celle de 28d sur l'effet
que la sonde donnait à une assignation sur une case `NUM`.

Réserve : la page web a tourné dans Chrome contre le vrai serveur du protocole et un moteur simulé (voir la revue), pas
reliée au module (`TESTING.md` 9.3v, étape 10).

### Revue

Revue par un agent en contexte neuf, sur un checkout figé du commit, selon `docs/agents/review.md` : rien de bloquant,
neuf points à corriger, sept remarques, tous traités dans le lot. Tests écrits d'abord.

1. La page web renvoyait la case entière telle que lue au dernier *Read* : changer `HOLD` défaisait ce que le panneau avait
   changé depuis. Elle relit maintenant le module avant chaque envoi, un changement après l'autre, et oublie tout à la
   déconnexion.
2. `every_setting_of_a_cell_reads_back_whole` ne comparait que l'attaque d'une `ENV`. Il compare tous les réglages montrés.
3. Le tableau de la page était refait à chaque réponse : le champ atteint par Tab perdait le focus et sa saisie. Une ligne
   n'est refaite que si ses réglages changent.
4. `RATE` et `SYNC` contradictoires passaient, le dernier lu gagnant. C'est une erreur, dans les deux ordres.
5. Un lien vers un port disparu faisait perdre toute l'horloge ou toute la case au chargement d'un fichier. Seul ce réglage
   est perdu, et nommé (`a_link_to_a_port_that_is_gone_costs_itself_alone`).
6. *Read* ne disait pas à la page qu'une case était devenue un nombre : une entrée y partait en `ADD`. Corrigé.
7. `mode=gate` sur un `NUM` conseillait `SAMPLE, TRACK`. Le réglage est refusé pour ce qu'il est.
8. `[clok]` se chargeait sans un mot. Dit avec le reste (`a_table_this_tool_does_not_know_is_said`).
9. La liste `INPUT` montrait `G1` sans son contenu à l'ouverture. Corrigé.
10. Remarques : l'aide de `cargo probe clock` donnait un port qui n'existe pas ; erreurs de `SOURCE` et `RESET` nommées ;
    `X4` et `clkx4` acceptés pour `RATE` ; une case ou un réglage nommé deux fois refusé, casse et espaces ignorés ; états
    « stopped » et « waiting » testés ; ordre de chargement et version du protocole redits dans D-050 et l'ADR.

La page n'a pas de test dans le dépôt. Pour ces points, elle a été pilotée une fois dans Chrome sans fenêtre, par un faux
port série relié au serveur du protocole : 18 vérifications passent, dont onze échouent sur la page d'avant.

Vérifié aussi par la revue : tous les débuts d'un patch de 1 272 o et 60 000 altérations au hasard sans panique ni
changement quand il est refusé ; l'empreinte. Non vérifié : le module, les écritures en flash.

## Lot 28g — guides, vérifications, mesures

Les essais que le plan faisait au simulateur sont des tests, rejoués à chaque CI :

| Essai du plan | Test |
|---|---|
| 2. `LENGTH` de `MELODY` et de `WEAVE` sur une case `NUM` | `one_number_sets_two_sequencers` |
| 3. `HOLD` change la longueur des notes d'`ACIDITY` ; `CONTOUR` sur son propre `EOC` | `a_hold_is_the_length_of_every_note` ; `tests/contour.rs` |
| 4. `NOTE` sur une `S&H` ; `CUTOFF` sur un `VCA` ouvert par une `ENV` | `a_held_cv_moves_the_note_on_its_trigger_only` ; `a_cv_opened_by_an_envelope_moves_the_cutoff_while_it_lasts` |
| 5. une case `LFO` créée depuis un réglage, et retour au sous-menu | scénario `cell_from_submenu` (sur `DETUNE` de `SUPERSAW`) |
| 6. un patch d'avant l'étape | `a_format_1_patch_sounds_as_before` |

Coût d'un tick sur l'hôte (`engine/four_apps`, `cargo bench -p oc-core`, machine peu chargée) : `MELODY`, `WEAVE`, `ACIDITY`
et `CONTOUR`, un pas toutes les 125 ms, 22 assignations, dont la source de neuf environ bouge à un tick donné, d'un côté comme de
l'autre.

| Entrées et assignations sur | Tick, médiane |
|---|---|
| les jacks | 4,21 µs |
| `CLKx4` et les huit cases | 4,29 µs |

Soit 2 % de plus, 4 % lors de la revue ; sur une machine chargée l'écart se perd dans le bruit. Cela ne dit rien du module, dont la mesure reste
à faire (étape 11).

L'essai 7, sur le module (`TESTING.md` 9.3v, onze étapes) : en fin de fichier.

### Revue

Revue par un agent en contexte neuf du lot et des corrections faites après les revues de 28e et 28f, sur un checkout figé,
selon `docs/agents/review.md` : rien de bloquant, huit points à corriger, sept remarques, tous traités dans ce lot.

1. Page web : une ligne refaite pendant qu'on y tapait envoyait le texte à moitié écrit. Chaque champ reste maintenant en
   place tant que la ligne garde ce réglage, et un champ retiré n'envoie rien.
2. Fichier : une contradiction (`RATE` et `SYNC`, un réglage donné deux fois) était tue si un autre réglage de la case était
   faux. Dite dans tous les cas (`settings_that_contradict_each_other_are_said`).
3. `[slot.parms]` se chargeait sans un mot, comme `[clok]` avant lui. Dit aussi.
4. Page web : un port était nommé d'après la dernière liste des slots. Ils sont relus avant chaque changement ; un port qui
   n'existe plus est refusé.
5. `TESTING.md` 9.3v : l'étape 7 regardait le port `ENV` d'`ACIDITY`, qui ne suit pas la gate ; l'étape 11 demandait une
   marque de pile que rien ne mesure et ne disait pas à quoi comparer. Réécrites.
6. `AGENTS.md` disait `CLK` lu par toute assignation ; les entrées trigger seules le lisent. Corrigé, comme le nombre
   d'assignations qui bougent dans le banc.
7. Remarques : une erreur au milieu de plusieurs changements restait cachée par le suivant ; `NOTE` vérifiée au tick près ;
   une `S&H` mise sur un trigger déjà haut testée ; `TRACK` lu sur un port tient le CV d'après la chute, dit dans l'ADR ;
   les deux `RESET` de `WEAVE` et `NOTES` dans le guide.

Vérifié aussi par la revue : l'instant d'une `S&H` à cinq retards et pour toutes les sources de trigger, 13 mutations,
la page en marche contre le serveur du protocole. Non vérifié : le module, Rack, la page sur un vrai port série.
Après ces corrections, la page pilotée comme en 28f, avec onze vérifications de plus : 29 passent, dont sept échouent sur
la page d'avant.

## Lot 28h — les sources partagées en tête de `GLOBAL`

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : rien de bloquant, cinq textes à corriger, six
remarques. Tous traités dans ce lot, sauf le dernier `S`, à voir sur le module. Les en-têtes de deux scénarios gardaient
l'ancien ordre ; D-054 ne disait la raison du nouvel ordre que dans sa révision, et comparait la page à toutes les listes au lieu des autres pages du moteur ;
`PLAN.md` et le plan oubliaient le lot ; la page web nommait la ligne au lieu de la page. Vérifié aussi : le nom tient
pixel par pixel, son dernier `S` sur la dernière colonne de l'écran, sans marge : `TESTING.md` 9.3o, étape 1.

## Lot 28i — un rôle par encodeur

Demande de l'usage, en deux temps le même jour : d'abord le gauche pour entrer et le droit pour sortir, puis l'inverse,
plus proche de l'existant, avant tout code. Tests d'abord : `oc-core/tests/encoder_switches.rs`, quinze au départ, dont
quatorze échouaient sur les anciens gestes ; le quinzième garde `CENTER`.

Ce que la règle change, par rapport aux gestes d'avant :

| Endroit | Clic droit | Clic gauche |
|---|---|---|
| sous-menu d'assignation | `CENTER`, ou la page de la case lue (refermait) | referme (ouvrait la case) |
| `GLOBAL`, `SHARED PARAMETERS`, `PATCHES`, éditeur de nom | fait la ligne, `EXIT` compris (rien, ou refermait) | sort, depuis toute ligne (faisait la ligne) |
| `SETUP` | `SAVE`, `EXIT` (rien) | sort sans garder (faisait `SAVE` ou `EXIT`) |
| assistant de calibration | inchangé | sort ; redemande si quelque chose a été mesuré (rien) |
| menu, `REPLACE` | inchangé | referme, comme `CANCEL` (rien) |
| routage | ouvre la source lue (allait au facteur) | sort (ouvrait la source) |

* Le facteur d'une ligne `CLK` du routage perdait son clic : c'est une place de l'encodeur gauche, après la source.
* `SETUP` et l'assistant, ouverts depuis `GLOBAL` et quittés sans garder, y reviennent au lieu d'aller à l'app.
* Les éditeurs de `MELODY`, `NOTES`, `WEAVE` et `RECORDER` suivaient déjà la règle : rien n'y change.
* **Défaut trouvé en route** : un bouton dont l'appui ferme une page ne donnait ni clic ni appui long à l'app, mais s'y
  lisait encore tenu ; la gate à la main de `CONTOUR` s'ouvrait donc sous le clic qui sortait de `GLOBAL`. Il ne se lit
  plus tenu avant d'être relâché (`ButtonReader`, D-021).
* Quatorze scénarios rejoués aux nouveaux gestes : aucun écran de référence ne change.
* ITCM : 364 o de plus, sous le seuil d'alerte de 16 Kio de 152 o. Deux écritures plus courtes en ont rendu 192
  (`ButtonEvents::touched` au lieu d'un parcours des boutons, une seule lecture du facteur).
* Onze mutations du nouveau comportement, toutes prises ; deux ne l'étaient pas d'abord (une lecture de gain prise
  seule, `CENTER` sur une case), d'où deux tests de plus.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : rien de bloquant, sept points à corriger, cinq
remarques, tous traités dans un commit à part.

* **Code** : après une réinitialisation par l'hôte (`Initialize` de Rack, le simulateur), `SETUP` ou l'assistant ouvert
  par un geste de démarrage revenait à `GLOBAL` s'il en avait été ouvert avant. Le module redémarre, il n'était pas
  touché. Test étendu, vu échouer.
* **Tests** : un cas de `page_close.rs` ne vérifiait plus rien, le clic gauche fermant désormais le menu lui-même ; retiré.
  `NO` à la fin de l'assistant dit maintenant où il mène.
* **Textes** : un `down` long ne ferme ni `SETUP` ni l'assistant, ce que l'entrée du journal affirmait (test ajouté) ; elle
  nomme aussi les quatre pages où tourner ne suit pas la règle, les clics la suivant partout ; l'assistant demande aussi
  après `START FRESH?` ; trois textes gardaient l'ancien geste.
* **Réserves** : celle de l'étape 25 sur la gate à la main est levée ; les étapes de `TESTING.md` réécrites pour les gestes
  entrent dans ce qui reste à essayer sur le module.

## Lot 28j — plus de ligne `EXIT`

Demande de l'usage, une fois 28i en main : le clic gauche sort de toute page, la ligne `EXIT` ne sert plus. Test
d'abord : `no_page_ends_on_a_line_that_only_leaves`, qui échouait sur `GLOBAL`.

* Lignes retirées de `GLOBAL` (six restent), `SHARED PARAMETERS` (neuf), `PATCHES` (huit) et `SETUP` (huit). La page de
  routage et celle d'une source n'en avaient pas.
* Un cran en arrière de la première ligne donne maintenant la dernière chose que fait la page : `SCREENSAVER`, `G8`, le
  huitième slot, `SAVE`.
* `CANCEL` reste sur `REPLACE` et dans l'éditeur de nom : il y répond à une question, et `REPLACE` s'ouvre dessus.
* Quatre écrans de référence changent : la ligne de `GLOBAL`, et la barre de défilement des trois autres pages.
* ITCM : 384 o rendus, au-dessus du seuil d'alerte de 16 Kio de 232 o.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : aucun comportement faux, trois points à corriger,
quatre remarques, tous traités dans un commit à part.

* **Deux critères n'étaient pas vérifiés** : sortir par le clic gauche depuis n'importe quelle ligne, et voir la ligne
  choisie quand la liste défile. Huit mutations du code passaient tous les tests.
  `every_line_of_a_list_is_on_screen_when_picked_and_left_by_the_left_switch` parcourt chaque ligne de `GLOBAL`,
  `SHARED PARAMETERS`, `PATCHES` et `SETUP`, et les attrape toutes.
* **La règle d'`AGENTS.md`** interdisait aussi `CANCEL` : elle le garde là où il répond à une question.
* Textes : D-069 (révisée), D-054 et D-060 donnaient encore `EXIT` pour présent.
* `SharedId::ALL` : une ligne de la page `SHARED PARAMETERS` désigne sa source sans repli silencieux sur l'horloge.

## Lot 28k — quatre lettres pour une sortie

Demande de l'usage. Test d'abord : `every_output_has_a_name_of_four_letters_at_most`, qui échouait sur `RATCHET:BURST`.

| App | Avant | Après |
|---|---|---|
| `ENTROPIC` | `RANDOM` | `RAND` |
| `RATCHET` | `BURST` | `BRST` |
| `SUPERSAW` | `L/MONO`, `R/MONO` | `L`, `R` |

* La borne est dans `Port::cv` et `Port::audio` : une app dont une sortie dépasse ne compile pas. Les trois coupes du nom
  (cinq lettres à l'écran et dans le sous-menu, six sur la page de routage) disparaissent.
* Les entrées (`CLOCK`, `STRIKE`) ne sont pas concernées, ni l'action `BURST` de la sonde, ni sa lecture `RANDOM NOW`.
* **Pas de rétrocompatibilité**, comme demandé. Un patch du module d'avant se charge `IN PART` : les sorties renommées
  repartent sur `OFF`, à router de nouveau ; les liens qui les lisent tiennent, gardés par rang. Un fichier TOML cite les
  noms : ses lignes sont passées et signalées, et ce qu'elles réglaient reste comme dans une app neuve. Le patch témoin au
  format 1 reste celui de l'ancien code : deux sorties de `SUPERSAW` y sont passées, déjà sur `OFF`.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : deux points bloquants, cinq à corriger, trois
remarques, tous traités dans un commit à part.

* **Anciens noms en minuscules**, que le recensement n'avait pas cherchés : `scripts/profile-supersaw.sh` s'arrêtait à sa
  première commande (`l/mono=a`), deux étapes de `TESTING.md`, l'aide de la sonde et le `README.md` donnaient des commandes
  refusées (`burst=c`).
* **La borne se contournait** : les champs de `Port` étaient publics, et même privés ils restaient à la portée des apps,
  sous-modules d'`apps`. `Port` a son module, ses champs privés ; `RATCHET` écrit avec un littéral ne compile plus.
* **Ce que devient un patch d'avant n'était pas testé** : `a_patch_saved_before_an_output_was_renamed_loses_its_route_alone`.
* Textes : le patch témoin ne perdait rien (ses deux sorties étaient sur `OFF`) ; D-048 montrait encore `RANDOM` ; le
  `README.md` nommait `A` et `B` les sorties de `SUPERSAW`, et ne disait pas ce que devient une sortie renommée. À
  dire aussi dans le `CHANGELOG.md` de la prochaine version : `IN PART`, les sorties renommées sur `OFF`.

## Lot 28l — `CENTER` retiré

Demande de l'usage, première étape de la page de modulation révisée. Tests d'abord :
`the_submenu_is_entered_by_the_right_switch_and_left_by_the_left_one` et
`the_right_switch_opens_the_cell_read_from_every_field`, qui échouaient sur le champ `CENTER`.

* Retiré partout : le champ du sous-menu, `cargo probe assign --center`, le bouton de la page web et la collecte des mesures
  qui le servait. La réponse `Assign` de la sonde ne porte plus le signal qui balaie le réglage : protocole 19.
* Le clic droit n'a plus qu'un sens dans le sous-menu : ouvrir la page de la case lue.
* **Gain** : 1 596 o de code, aucune RAM (la plage vue reste, pour la jauge) ; environ 630 lignes de source.
* Cinq écrans de référence changent, du seul bouton.
* À dire dans le `CHANGELOG.md` de la prochaine version : `CENTER`, `--center` et le bouton de la page web disparaissent.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : rien de bloquant, quatre points à corriger, trois
remarques, tous traités dans un commit à part.

* **Un défaut introduit par le lot** : le signal de balayage retiré servait aussi à fermer le sous-menu d'un réglage sans
  entrée. Dans `CONTOUR`, `MODEL` changé par la sonde cache le réglage choisi, et la sélection passe à `MODEL` : le sous-menu
  restait ouvert, au nom de `MODEL`, et assignait le réglage caché. `CONTOUR` le ferme
  (`a_model_set_from_afar_closes_the_submenu_of_a_setting_it_hides`). C'est la seule app qui déplace sa sélection sans
  l'encodeur.
* Textes : le guide de `CATALYST` et deux commentaires parlaient encore d'une entrée ajustée ; l'en-tête de D-036 ; l'option
  rejetée dans D-035 ; le renvoi de `D-074`.

## Lot 28m — aucune entrée d'office

Demande de l'usage. Tests d'abord : `no_applet_starts_with_an_input`, qui échouait sur `SUPERSAW`.

* `NOTE` de `SUPERSAW` et d'`ACIDITY` prenait `CV1` en `ADD` au départ : il part sans entrée, comme tous les autres réglages.
  `App::default_assigns` disparaît. Un jack sans câble ne fait donc plus bouger la hauteur (±14 cents mesurés en D-037).
* Un patch ou un fichier enregistré garde ses assignations, `+CV1` compris.
* Deux écrans de référence changent, `supersaw` et `freeze` : l'anneau à la place de `+CV1`.

### Revue

Relue en contexte neuf : rien de bloquant, cinq points et trois remarques, tous traités.

* `scripts/profile-acidity.sh` comptait sur `CV1` donné d'office à `NOTE` pour mesurer le glissé : le script l'assigne
  désormais, comme celui de `SUPERSAW`. Sans cela, `LEGATO` `ON` et `OFF` mesuraient la même chose.
* Deux tests avaient perdu ce qu'ils vérifiaient, faute d'entrée au départ : celui de l'édition pendant un freeze (la copie
  lit les entrées de l'instance, elle n'en reprend pas) et le scénario `freeze` (l'écran gelé montre l'entrée de
  l'instance, `=CV1`). Chacun donne maintenant une entrée à `NOTE` d'abord ; l'affichage de la seule surcouche, essayé,
  fait échouer le scénario.
* Textes : D-056 parlait encore d'assignations de départ ; le `README.md` et `TESTING.md` donnaient `CV1` et `CV2` d'office
  à `ENTROPIC`, faux depuis D-061 R6.
* Code devenu inutile retiré : le second vidage du pool à la relecture d'un patch, deux remises à zéro dans les tests.

## Lot 28n — `SET` par défaut

Demande de l'usage, deuxième étape de la page de modulation révisée. Tests d'abord :
`every_source_sets_when_it_is_picked`, qui échouait sur un jack (`ADD`), et `the_effect_stays_whatever_the_cell_read_becomes`,
qui échouait sur une case devenue un nombre.

* Un jack ou une case qui donne un niveau partait en `ADD`, un port ou un nombre en `SET` ; tout part en `SET`. Un effet
  choisi à la main reste, quelle que soit la source ensuite.
* **Ce qui devinait l'effet disparaît** : le suivi d'une case qui change de genre, dans le module comme dans la sonde et la
  page web, qui lisait les cases pour cela. La réponse `Assign` ne dit plus si un réglage prend un nombre : protocole 20.
* Un patch ou un fichier garde ses effets : les deux les écrivent tous.
* Un écran de référence change, `cell_from_submenu` : `SET`, et la valeur que la case donne au lieu de celle du réglage.
* `cargo probe load` ne vide plus, réglage par réglage, les entrées qu'un fichier ne nomme pas : il vide les quatre slots
  d'abord, et depuis 28m aucune app ne part avec une entrée.
* À dire dans le `CHANGELOG.md` de la prochaine version : un jack choisi commence en `SET`, et non plus en `ADD`.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : rien de bloquant, six points à corriger, sept
remarques, traités dans un commit à part, après 28o.

* **Ce que le nouveau départ changeait sans que rien le dise** : une assignation faite pour osciller autour de la valeur du
  panneau part désormais du bas de sa course. Les guides d'`ACIDITY`, `MORTAR`, `ENTROPIC` et `CONTOUR` disent la valeur à
  0 V sous `SET`, et deux étapes de `TESTING.md` demandent `ADD`.
* **Code mort** : `CellSettings::is_number` et, sur la page web, une relecture de l'app quand une case change de genre.
* **Trou de test** : un lien débranché sous `ADD` devait libérer sa place, rien ne le vérifiait
  (`unplugging_a_slot_takes_the_input_of_every_entry_that_reads_it_alone`). Deux tests de la sonde partaient de `SET`, où
  ils ne prouvaient rien.
* Textes : l'option rejetée dans D-048, la raison de D-035, la conception du plan d'étape, la place qu'un réglage prend dans
  la réserve (`README.md`).

## Lot 28o — la page de modulation

Demande de l'usage, troisième étape. Les tests d'acceptation ne compilaient pas sur l'ancien code, qui n'avait pas
d'opérations : ils n'ont donc pas été vus échouer dessus. À la
place, six fautes introduites dans le nouveau code ont chacune fait échouer au moins un test : opérations appliquées à
l'envers, cinquième ligne, clic droit sans effet, clic gauche qui ferme depuis une valeur, lignes vides gardées, format 2 lu
comme le 1.

* **La page** : un cadre sur tout l'écran, six lignes au plus, toutes visibles. Source et jauge, `MODE`, opérations, et
  une ligne `--` après la dernière tant qu'il y en a moins de quatre. Une ligne vidée entre deux autres se referme quand
  l'encodeur gauche la quitte.
* **Les gestes** : clic droit sur une opération pour passer à sa valeur, clic gauche pour revenir, puis pour sortir. Le clic
  droit n'ouvre donc plus la page de la case que depuis la ligne de la source.
* **Les opérations** : `ADD` ±10 V par 0,05 ; `MULT` ±2 par 0,05 ; `MIN` (plancher) et `MAX` (plafond) ±10 V par 0,10. Sur
  une case `NUM`, dans l'unité du réglage, ±9 999 comme la case : ±300 ne suffisait pas à `VCA DECAY` d'`ACIDITY` (3 100 ms). Choisie, une
  opération ne change rien tant que sa valeur n'a pas tourné ; en changer le genre la remet à ce départ.
* **La jauge** : au-dessus de l'axe, le signal une fois passé par les opérations, sur ±10 V ; dessous, le réglage sur sa
  plage ; un curseur chacun. L'axe n'est tracé que sur la plage vue. Sous `ADD` et `MULT`, un trait marque la valeur du
  panneau. Pour un nombre, sa valeur est écrite à la place (`=8`).
* **`MODE` toujours affiché** : la demande le réservait aux réglages numériques, et aucun réglage ON/OFF ne prend d'entrée
  (`every_assignable_setting_is_a_number`).
* **Anciens patches** : les formats 1 et 2 et leurs fichiers sont relus ; la formule devient `MULT`, `ADD`, `MIN`, `MAX`,
  seulement ce qui changeait quelque chose (`an_old_patch_shapes_as_before`, `an_old_file_shapes_as_before`).
* **Réserve** : dans un patch de format 2, une assignation sur une case `NUM` pouvait garder un décalage et des bornes sans
  effet ; ils agissent désormais, dans l'unité du réglage. Et une opération garde sa valeur quand sa case passe d'un niveau
  à un nombre ou l'inverse : `MAX +10.00V`, qui ne changeait rien, devient `MAX +10`, qui borne.
* **Coût** : 1 720 o de code et 384 o de DTCM (une assignation grandit, 24 dans la réserve), 376 o de pile. Il reste
  17 128 o d'ITCM, à 744 o du seuil d'alerte (16 Kio).
* Cinq écrans de référence changent : `ratchet_inputs`, `supersaw_inputs`, `tone_inputs`, `internal_routing`,
  `cell_from_submenu`.
* À dire dans le `CHANGELOG.md` de la prochaine version : la page ; `mode=` et les opérations dans `cargo probe assign`, où
  `effect=`, `scale=`, `shift=` disparaissent ; le format 3, qu'une version précédente montre `????`.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : trois points bloquants, cinq à corriger, trois
remarques, tous traités dans un commit à part, tests vus échouer d'abord.

* **Un panic atteignable depuis le panneau** : quatre `MULT x2.00` sur une case à 9 999, en `MODE MULT` sur `COUNT` de
  `RATCHET`, débordaient un `i32` ; le patch rechargé au démarrage aurait arrêté le module à chaque fois. Un nombre sort
  désormais des opérations dans ±9 999, comme d'une case, et `COUNT` compte en `i64` (`no_number_is_too_large_for_a_setting`,
  sur chaque réglage entier de chaque app ; `a_count_takes_any_signal`).
* **La jauge montrait le signal brut**, les textes et D-035 le signal mis en forme : elle suit D-035, plage vue comprise, et
  un signal retourné l'est aussi à l'écran. L'écran de référence `ratchet_inputs` change, de cela seul.
* **`TESTING.md` attendait un refus qui n'a plus lieu** : `MIN -12` est accepté sur un jack, une opération gardant sa valeur
  quand la source passe d'un nombre à des volts ; le résultat reste dans ±10 V. L'étape essaie `MULT 3`.
* `MAX` choisi sur un nombre au-delà de 4 000 le bornait : les valeurs entières vont jusqu'à 9 999. Une mise en forme
  aberrante dans un ancien patch arrêtait la lecture : elle est refusée. Une valeur entre deux crans sautait le suivant.
* Textes : l'ancienne formule dans les guides, la page web et `TESTING.md` ; l'essai de la page est en 9.3c, pas en 9.2.

## Lot 28p — le signal avant et après, sur la page de modulation

Demande de l'usage : nommer la source et les opérations, et se servir de la moitié droite de la page, laissée vide. Trois
dessins ont été maquettés (deux traces dans le temps, la courbe de transfert, deux barres reliées) ; les traces ont été
retenues. Les huit premiers tests de `oc-core/tests/input_page.rs` ont été vus échouer sur l'ancienne page.

* **À gauche** : `SRC`, `MODE`, puis `MODIFIERS:` et la liste des opérations, trois lignes à la fois, sa barre de défilement
  toujours dessinée. Toutes les valeurs finissent sur la même colonne, contre les traces.
* **À droite** : `IN`, le signal tel qu'il arrive, et `OUT`, une fois passé par les opérations, sur quatre secondes, chacun
  avec son minimum et son maximum. Une même échelle pour les deux, ±5 V, ou ±10 V dès que l'un dépasse 5,25 V. Une colonne
  garde le plus bas et le plus haut de 77 ms : une impulsion d'une milliseconde se voit. Dessous, la course du réglage, son
  curseur et, sous `ADD` et `MULT`, un trait à la valeur du panneau.
* **Pour un nombre** (case `NUM`), les deux valeurs à la place des traces : `IN 16`, `OUT 8`.
* **La trace est dans le cache de rendu** (D-071) et ne coûte donc rien par instance. La page occupant tout l'écran, une app
  ne dessine plus rien dessous : les pas de `WEAVE`, qui se servent du même cache, effaceraient la trace à chaque image.
* **Vérifications** : douze fautes introduites une à une, chacune vue par au moins un test. L'une passait d'abord, les
  colonnes non jointes sur un front : `a_step_is_joined_wherever_it_falls_in_a_column` la couvre.
* **Coût** : 968 o de code, 64 o de pile en moins, la DTCM inchangée. **L'ITCM passe sous le seuil d'alerte de 16 Kio**, à
  16 104 o libres : `cargo xtask size` avertit, sans échouer.
* **Réserves** : un freeze fait repartir la trace de rien, puis l'arrête : sa copie ne reçoit pas de temps (D-049), et la
  dernière colonne prend toutes les lectures ; le freeze sera repris à part. Au retour de la page d'une case, la trace
  reprend, vieillie du temps passé, avec un trou. Sa lisibilité est à juger sur l'écran du module (`TESTING.md` 9.3c), et le
  temps de dessin n'y est pas mesuré.
* Cinq écrans de référence changent (`ratchet_inputs`, `supersaw_inputs`, `tone_inputs`, `internal_routing`,
  `cell_from_submenu`), un s'ajoute, `input_page`.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : un point bloquant, six à corriger, quatre remarques,
tous traités dans un commit à part.

* **Une source tout juste choisie commençait sa trace par un 0 V qu'elle n'avait jamais donné** (`+0.0 +4.0` pour un 4 V
  fixe), pendant quatre secondes : la page la lisait dans le tick du changement, avant l'hôte. Et une source changée depuis
  la sonde, page ouverte, prolongeait la trace de la précédente. Les lectures retiennent désormais leur source, et repartent
  au tick d'après quand elle change (`a_source_just_picked_is_traced_alone`, vu échouer d'abord). En le corrigeant, un cas
  voisin est apparu : une source changée derrière un autre écran gardait d'anciennes colonnes ; la trace retient donc aussi
  sa source (`a_source_changed_behind_another_screen_is_traced_alone`, vu échouer d'abord). Deux écrans de référence
  changent d'un point ou deux, ceux de ce faux départ.
* **Des fautes que rien ne voyait** : deux pages mêlées (`two_pages_open_at_once_keep_their_signals_apart` fait lire
  le même jack aux deux), l'échelle choisie sur `IN` seul et sa marge de 0,25 V
  (`both_signals_take_the_range_of_the_one_that_goes_further`), les valeurs en unités entières de la liste.
* **Des textes inexacts** : ce que devient la trace après un autre écran et pendant un freeze (D-035, D-071, les réserves
  ci-dessus), la plage vue du glossaire, les commentaires de `render` de trois apps, la raison de `SRC`, une impulsion à
  cheval sur deux colonnes.
* **Le banc `render_submenu`** dessinait une trace presque vide : il en dessine une pleine. Les deux bancs de `RATCHET`
  s'arrêtaient d'ailleurs sur une erreur depuis le lot 28i, le clic droit ne refermant plus la page ; la CI ne fait que les
  compiler. Sur l'ordinateur, la page se dessine en 4,9 µs, contre 4,4 µs pour l'écran d'`applet/render`.

## Lot 28q — la page dessinée par l'hôte

En 28p, onze apps avaient chacune reçu les mêmes lignes pour dessiner la page à la place de leur écran, et `WEAVE` une fois
de plus pour ne rien préparer dessous. L'hôte s'en charge désormais : `App::assign_menu` lui donne le sous-menu de l'app,
`App::input_param` ce que la page montre de son réglage. Une app ne dessine plus que son propre écran.

* **Le choix est écrit une fois**, dans `draw` et `make_ready` de `dyn App`, par où passent aussi les tests d'une app seule
  (`testing::Standalone`).
* **Rien ne change à l'écran** : aucun écran de référence ne bouge.
* **Vérifications** : `the_host_draws_the_page_and_asks_nothing_of_the_applet_under_it`, avec une app factice qui compte ses
  dessins. Il ne compilait pas sur l'ancien code ; à la place, quatre fautes introduites ont chacune fait échouer au moins un
  test : l'hôte qui ne dessine pas la page, qui prépare l'app dessous, qui tient un sous-menu fermé pour ouvert, une app qui
  ne donne pas le sien.
* **Coût** : 144 o de code en moins, 24 o de pile en plus. L'ITCM reste 136 o sous le seuil d'alerte.
* Reste dans chaque app : ouvrir le sous-menu, le suivre et lire son entrée dans `update`.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : rien de bloquant, deux points à corriger, trois
remarques. Il a comparé environ 28 700 écrans avant et après le lot, en jeu et pendant un freeze : aucune différence.
Traités dans un commit à part, sauf le dernier point.

* **Les tests ne regardaient que le premier réglage de chaque app** : une app pouvait montrer la valeur d'un autre, ou rien.
  `every_setting_has_a_page_that_follows_its_input` ouvre la page des 91 réglages assignables et vérifie le nom, la course
  aux deux bouts, la valeur du panneau et le zéro. Il a trouvé un défaut plus ancien que l'étape : la page de `SLOPE`
  (`ENTROPIC`) marquait son zéro au bord gauche de la course, et non au milieu.
* **Aucun test n'ouvrait la page pendant un freeze** : `a_page_open_during_a_freeze_shows_what_is_edited`. Deux fautes de la
  préparation de la copie ne se voient toujours pas, la copie ne recevant pas de temps : à couvrir quand le freeze sera
  repris.
* **Des textes** : ce que veut dire `None` pour `App::input_param`, et ce que l'hôte passe à `App::render` (D-036).
* **Non suivi** : donner à `App::input_param` l'emplacement voulu plutôt que de compter sur le réglage choisi. Les deux
  coïncident sur les 91 pages, et chaque app devrait refaire la correspondance.

## Lot 28r — un seul format de patch sur le module

Le module relisait les patches des formats 1 (version 0.8.0) et 2 (jamais publié, propre à cette branche). Ce code disparaît
du firmware. `a_patch_of_an_older_format_is_kept_but_not_read` a été vu échouer sur l'ancien code, qui lisait encore le
format 1.

* **Un patch d'un ancien format** reste dans son emplacement, affiché `????` : ni chargé ni renommé, et rien de ce qui joue
  ne change. S'il était le dernier chargé, le module démarre vide. Le firmware qui l'a écrit le relit toujours.
* **Pour le reprendre** : le charger sur le module avant la mise à jour, l'enregistrer avec la `cargo probe save` de cette
  version, remplacer dans le fichier les noms changés depuis (liste dans `README.md`, "Patches"), puis le recharger avec la
  nouvelle. Le fichier TOML se lit toujours aux formats 1, 2 et 3 ; la conversion de
  l'ancienne formule en opérations est passée dans la sonde (`oc-probe/src/shaping.rs`), avec ses tests.
* **Le format reste 3** : renuméroté 2, il aurait lu de travers un patch enregistré par un firmware de cette branche.
* **`WEAVE`** ne relit plus ses pas d'avant les accents. Un patch du module n'y perd rien : l'app s'appelait encore `RHYTHM`
  quand ils sont arrivés, un nom qui n'est plus trouvé. Un fichier de la 0.8.0, où l'on écrit `WEAVE` à la main, y perd ses
  pas, signalés comme passés : `WEAVE` garde les siens. Seule la démo `acid-jam` du simulateur web, renommée à la main, en dépendait
  (`every_demo_builds` échouait). Son état a été converti par l'ancien code avant son retrait : ses 128 octets inchangés,
  suivis des rangs d'accent, sans effet à `ACCENTS 0 %`.
* **Gain** : 2 020 o de code. L'ITCM repasse au-dessus du seuil d'alerte, avec 18 268 o libres.
* À dire dans le `CHANGELOG.md` de la prochaine version : les patches enregistrés par la 0.8.0, sur le module, dans Rack et
  dans les simulateurs, s'affichent `????`, et comment les reprendre, avec les noms à changer dans le fichier.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : le code juste, aucun ancien patch perdu ni écrasé
(120 000 enregistrements abîmés sans arrêt, les douze apps de la 0.8.0 essayées) ; deux points bloquants, trois à corriger,
deux remarques, traités dans un commit à part, sauf l'arrondi d'un ancien décalage au centième de volt, gardé.

* **Le chemin de reprise était incomplet** : quatre apps de la 0.8.0 ont changé de nom ou de sorties depuis, et leur fichier
  se chargeait en partie (`SUPERSAW` muet). Le `README.md` donne les noms à changer ; essayé sur la démo `acid-jam` telle que
  la 0.8.0 la livrait : seuls les pas de `RHYTHM` et son `SKEW` sont passés. Il dit aussi ce que deviennent les patches des
  simulateurs et de Rack, que la 0.8.0 ne sait pas exporter.
* **Quatre fautes que rien ne voyait** : un ancien patch abîmé ou oublié au démarrage
  (`a_patch_of_an_older_format_is_kept_but_not_read` compare l'enregistrement entier et le dernier patch), un format plus
  ancien accepté quand ses octets se lisent (`a_patch_is_read_in_its_own_format_alone`), un état de `WEAVE` ignoré sans le
  dire (`beats_saved_before_the_accents_are_refused`).
* **Le simulateur web annonçait « chargé »** un dernier patch illisible, donc un module vide sans un mot. La page le dit
  désormais (`a_last_patch_that_does_not_read_is_said_on_the_page`, vu échouer d'abord).
* **Des textes restés en arrière** : deux commentaires, D-060, le plan de l'étape, le message d'un format inconnu.

## Lot 28s — l'échelle des traces s'ajuste au signal

Demande de l'usage : les traces de la page de modulation manquaient de détail. L'échelle était de ±5 V, ou de ±10 V dès que
l'un des deux signaux dépassait 5,25 V ; une entrée, qui lit de −3,3 à +6,7 V, passait donc à ±10 V et n'occupait que la
moitié des quinze lignes. Les trois tests du plan et `the_page_traces_the_signal_before_and_after_its_operations` ont été vus
échouer sur l'ancienne échelle.

* **L'échelle entoure ce que les deux traces contiennent**, au demi-volt près, où que tombe 0 V : une entrée sur toute sa
  plage est dessinée de −3,5 à +7 V, et un LFO de 0 à 5 V prend toute la hauteur.
* **Une seule échelle pour `IN` et `OUT`**, comme avant (une chacun depuis 28t) : un `MULT x0.50` se voit toujours d'un
  coup d'œil. Les deux ensemble prennent toute la hauteur : un `ADD` qui les éloigne beaucoup n'en laisse qu'une part à
  chacun.
* **Un volt au moins** : le bruit d'un niveau fixe reste une ligne droite, au milieu à un quart de la hauteur près.
* **0 V n'est plus toujours visible** : sans lui, pas de ligne pointillée ; les niveaux écrits au-dessus situent le signal.
* **Coût** : 220 o de code. Six écrans de référence changent.
* **Réserves**, à juger sur le module (`TESTING.md` 9.3c) : un signal dont un extrême est lu 50 mV au-delà d'un demi-volt
  peut faire changer l'échelle d'un cran, une ligne environ, de temps en temps ; un niveau fixe à mi-chemin de deux
  demi-volts peut faire sauter sa ligne de la moitié de la hauteur ; un signal de plus de 8 s de période déplace encore
  l'échelle, de plus en plus souvent à mesure qu'il ralentit (calculé, pour un triangle sur toute la plage des entrées :
  trois fois en 20 s à 10 s de période, une fois par seconde à 20 s).

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md` : aucun point bloquant, quatre à corriger, quatre
remarques, tous traités dans un commit à part.

* **Un signal plus lent que les quatre secondes dessinées secouait l'échelle** : calculé, 48 changements en 20 s pour un
  triangle de 10 s et de 0 à 5 V, 93 sur toute la plage des entrées. Elle s'élargit toujours aussitôt, mais ne se resserre
  qu'une fois les extrêmes vieux de 8 à 16 s : 3 en moyenne, 6 au plus, pour 252 o de code
  (`a_signal_slower_than_the_page_does_not_shake_the_scale`, vu échouer d'abord).
* **Un niveau fixe entre deux demi-volts était dessiné près du bord**, 3,4 V à une ligne du haut : l'échelle d'un volt se
  centre désormais sur le demi-volt le plus proche (`a_steady_level_between_two_steps_stays_off_the_edges`, vu échouer
  d'abord).
* **Deux fautes que rien ne voyait** : la marge de 50 mV en haut, et un trait hors de ses lignes pour un signal un peu
  au-delà de l'échelle. Deux cas de plus dans `a_signal_fills_the_height_whatever_its_range`, qui vérifie aussi que les
  lignes voisines restent éteintes. Treize fautes introduites ensuite une à une, toutes vues.
* **Des textes inexacts** : le plus ample des deux signaux ne prend pas toute la hauteur si un `ADD` les éloigne ; le volt
  au moins manquait au `README.md` ; trois attentes de `TESTING.md` 9.3c ; une option de plus dans D-035, autant de volts par
  ligne pour les deux mais chacune autour de son signal.

## Lot 28t — une échelle par trace

Demande de l'usage, à la lecture de ce que coûtait l'échelle commune : `IN` et `OUT` ont chacun la leur, aux mêmes règles
(demi-volts, un volt au moins, resserrée tard). `each_signal_has_its_own_scale` et
`the_page_traces_the_signal_before_and_after_its_operations` ont été vus échouer sur l'échelle commune.

* **Chaque trace prend toute sa hauteur**, quoi que les opérations fassent de l'autre : un `ADD` qui les éloigne, un `MULT`
  qui réduit beaucoup `OUT`.
* **En contrepartie**, un `MULT x0.50` ne se voit plus à la hauteur d'`OUT`, mais à ses niveaux et à la place de 0 V. Une
  crête coupée par `MAX` se voit toujours.
* **Coût** : aucun, la taille du code ne change pas. Deux écrans de référence changent.
* Le commentaire du scénario `input_page` donnait de fausses plages depuis 28p : `IN` va de 0 à +5 V, `OUT` de +1 à +2,5 V.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md`, du lot et des corrections de 28s : aucun point bloquant
et aucun défaut du code, six points à corriger et quatre remarques, tous traités dans un commit à part. Vingt-sept fautes
introduites, cinq que rien ne voyait.

* **Des tests trop faibles** : rouvrir la page recadre l'échelle, ce que rien ne vérifiait
  (`another_input_starts_from_nothing`) ; `a_signal_slower_than_the_page_does_not_shake_the_scale` tombait juste sur les
  limites de ce que la trace retient, et sans opération. Un test de plus, `turning_an_operation_fits_the_scale_at_once` :
  tourner une opération recadre `OUT` aussitôt, ce que les textes ne disaient pas.
* **Des textes trop affirmatifs** : `OUT` ne prend toute sa hauteur qu'au-dessus d'un volt d'amplitude ; l'échelle ne
  bouge plus jusqu'à 8 s de période, et non 16 ; le nombre de changements à 10 s ; un reste de l'échelle commune dans D-035.
  `TESTING.md` 9.3c prévient qu'un niveau fixe qu'on décale monte puis saute, son échelle avançant par demi-volts.

## Lot 28u — la ligne choisie allumée en entier

Demande de l'usage : la page de modulation ne se lisait pas comme les listes des apps, la sélection n'y couvrant que le champ,
et rien n'indiquait qu'un clic droit mène à la valeur d'une opération. Six dessins ont été maquettés avec les polices du
firmware. Quatre tests de `oc-core/tests/input_page.rs`, dont les deux du plan, ont été vus échouer sur l'ancienne page.

* **La ligne choisie est allumée d'un bout à l'autre**, jusqu'aux traces ; la barre de la liste reste à côté.
* **Une flèche devant la valeur** de la ligne choisie, là où le clic droit mène plus loin : une opération, ou une source qui
  est une case. Pas sur `MODE`, un jack, un port ou la ligne `--`. Un test compare la flèche à ce que fait vraiment le clic.
* **Sur la valeur**, elle seule est allumée, et la flèche devient un symbole haut-bas : l'encodeur droit la tourne. Le clic
  gauche revient à la ligne entière. Les gestes ne changent pas.
* **Écartés** : un cadre autour de la valeur, qui touche les caractères ; le rond des réglages sans entrée, qui se lit comme
  une lettre ; la valeur en creux dans la ligne allumée, comme sur la page de routage, qui en bout de ligne se lit comme ce
  qui n'est pas choisi.
* **Coût** : 240 o de code. Six écrans de référence changent.

### Revue

Revue par un agent en contexte neuf, selon `docs/agents/review.md`, du lot et des corrections de 28t : aucun point bloquant,
quatre à corriger et trois remarques, tous traités dans un commit à part. Trente fautes introduites, huit que rien ne voyait ;
onze réintroduites après les corrections, dont ces huit, toutes vues.

* **La flèche passait sur le nom de l'opération** devant une valeur plus longue que `-10.00V` : un `MIN` ajouté sur une case
  `NUM` part de -9999, et le garde quand la source redevient un `CV`. Dès 100, plus de décimales : `-9999V`
  (`the_cursor_is_the_whole_line_then_the_value_alone`, vu échouer d'abord).
* **La flèche d'une case pendant un freeze**, où le clic droit n'ouvre rien, contredisait D-035 : elle ne s'affiche plus
  (`a_page_open_during_a_freeze_shows_what_is_edited`, vu échouer d'abord).
* **Le curseur dans la liste défilée** n'était vérifié par rien : `the_modifiers_scroll_three_at_a_time_beside_their_bar`
  suit désormais la ligne et la valeur des quatre opérations.
  `an_arrow_shows_where_the_right_click_goes_on` essaie aussi une case `NUM`, une case libre et un port.
* **La durée que l'échelle retient**, huit secondes au moins, n'était vue qu'en partie par le test : une assertion à la
  compilation la garantit.
* **Coût** : 100 o de code.

## Lot 28v — plus de freeze

Demande de l'usage : retirer le freeze, pour juger sur ce que cela rend. Mesuré sur le même arbre, avec et sans, puis gardé.

| | Avec | Sans | Rendu |
|---|---|---|---|
| `.text` (ITCM) | 310 660 o | 299 168 o | 11 492 o |
| pile la plus profonde depuis `main` | 11 960 o | 11 080 o | 880 o |
| DTCM | 57 816 o | 57 200 o | 616 o, la copie de l'app |
| `.rodata` (OCRAM) | 58 504 o | 57 712 o | 792 o |

Le compilateur développe le tick dans la boucle du firmware : 6,3 Kio des 11,2 y sont comptés, et ce chiffre peut bouger avec
la suite. Le temps d'un tick n'est pas mesuré sur le module.

* **Retirés** : la copie d'une app dans l'hôte, sa surcouche dans le pool d'assignations, `App::adopt`, `App::hold_draws` et
  `App::takes_long_right` dans les apps, le titre inversé. Environ 900 lignes de moins.
* **Gardés** : le clic droit au relâchement, sans quoi l'appui long des éditeurs ferait d'abord le clic ; l'appui long des
  éditeurs de `MELODY`, `NOTES` et `WEAVE`, qui retire le pas au hasard. Sur les autres écrans d'une app il ne fait plus
  rien, sauf dans `DIAGNOSTIC`, qui agit à l'appui, long ou court, comme les pages.
* **Le menu et les pages** s'ouvrent à tout moment. Le pool garde ses 24 entrées.
* Les tests du freeze partent, avec le scénario `freeze` ; ce qu'ils vérifiaient des gestes reste dans
  `oc-core/tests/right_encoder.rs`. `a_long_press_outside_an_editor_changes_nothing` a été vu échouer d'abord.
* **Réserves levées** : tout ce que les lots 28p, 28q et 28u notaient du freeze.

### Revue

Agent en contexte neuf, 2026-12-20 : rien de bloquant. 500 scénarios tirés au hasard (écrans, sorties, patch, pool) sont
identiques avant et après le retrait ; 14 fautes injectées, 10 vues. Corrigé dans un commit à part :

* `DIAGNOSTIC` agit à l'appui long comme au court, ce que le guide, l'ADR et le test niaient ; c'est voulu (la revue ne
  l'impute pas au lot), les textes le disent.
* `a_long_press_outside_an_editor_changes_nothing` compare aussi l'écran, sur quatre réglages changés, à une app laissée
  seule ; `a_long_press_in_a_step_editor_draws_the_step_anew` vérifie que seul le pas choisi change. Les trois fautes
  qu'ils laissaient passer (sous-menu d'`ACIDITY` ou de `MELODY` ouvert par l'appui long, pas voisin redessiné dans
  `WEAVE`) sont vues.
* `RECORDER` ne garde plus le cas d'une mémoire ni prêtée ni refusée, qui servait à la copie du freeze.
* `Owner::instance` a de nouveau un test de sa borne ; l'essai 9.3k entre dans la liste du lot 28g et dans la feuille de
  route ; le contexte de D-049 ne donne plus de raison que personne n'a dite.

## Lot 28w — une démo, `duet`

Demande de l'usage : une démo des capacités d'Alambic, dans le simulateur web. Elle joue seule, sans rien brancher.

| Place | App | Rôle |
|---|---|---|
| 1 | `WEAVE` | le rythme, sur `CLKx2` : les croches d'une horloge interne à 120 BPM, des pas en doubles croches, une boucle de deux mesures ; une voix par instrument et une troisième pour une enveloppe |
| 2 | `NOTES` | la ligne, en ré dorien, `CHANGE` à 6 % |
| 3 | `ACIDITY` | la ligne jouée, au centre |
| 4 | `SUPERSAW` | une note d'accord tenue, en stéréo, et sa basse |

* **Deux voix qui se font de la place** : `G1`, l'enveloppe des notes de `SUPERSAW`, ouvre son `LEVEL` ; retournée
  (`MULT -0.80`, `ADD +5.00V`), elle ferme celui d'`ACIDITY`. Mesuré sur deux minutes, quand la ligne joue : `ACIDITY`
  passe de 0,88 à 0,36 V efficaces (−7,7 dB) quand `SUPERSAW` monte du silence à 0,41 V. C'est l'enveloppe des notes,
  pas un suiveur du son : Alambic n'en a pas.
* **Le rythme** : 13 notes pour la ligne et 3 pour l'accord sur 32 doubles croches, les mêmes à chaque boucle, aucune
  régulière. `WEAVE` affiche 240 BPM, le tempo des croches qu'il compte.
* **L'évolution** : tant que `G5` ne bouge pas, 0 ou 1 note sur 13 change le plus souvent d'une boucle à la suivante,
  4 au plus sur 300 paires de boucles ; toutes les quatre mesures, `G5` peut déplacer la ligne dans sa gamme, et la plupart des notes
  changent alors, ce qui s'entend le plus ; `G4` ouvre et referme le filtre en huit mesures.
* **La construction d'une démo** lisait le patch, l'enregistrait et le relisait pendant que les apps jouaient : un pas
  redessiné entre deux la faisait échouer. Trouvé en poussant `CHANGE` à 90 % dans `duet`. Elle se fait désormais
  pendant l'écran de démarrage, les apps à l'arrêt.
* Six fautes mises dans le patch (pas d'inversion, 119 BPM, rythme redessiné, pas réguliers, notes figées, notes toutes
  redessinées) : toutes vues par les tests.
* Essai dans Chrome sans fenêtre : `sim/?demo=duet`, *Power on: Duet* ; `ACIDITY` au premier plan, les sorties réparties
  comme prévu, aucune erreur dans la console.
* Au démarrage, la première note de `SUPERSAW` ne dure que 10 ms : `WEAVE` ne connaît pas encore le tempo. Dès la
  deuxième boucle, toutes sont entières.
* **Réserves** : l'équilibre des voix est réglé sur des mesures, pas à l'oreille ; jamais jouée sur le module.

### Revue

Agent en contexte neuf, 2026-12-20 : rien de bloquant. Corrigé dans un commit à part :

* Les niveaux écrits ne venaient pas du patch livré ; remesurés, ils sont ci-dessus. Le guide, la page et `TESTING.md` ne
  disaient pas que `G5` déplace la ligne.
* Six liens du patch pouvaient être ôtés sans qu'un test le voie : `the_links_of_the_duet_move_what_they_feed` et
  `the_duet_changes_a_few_notes_at_a_time` voient désormais les six.
* `a_demo_that_never_repeats_builds_as_its_file_has_it` change `CHANGE` dans le patch lu, non dans son texte : il ne peut
  plus passer sans rien avoir changé. La construction refuse une démo qui dépasserait l'écran de démarrage.
* La réserve sur `cargo xtask patches export` tombe : le patch y est lu sans qu'aucun tick passe ; la revue l'a
  vérifié avec `CHANGE` à 100 %.

## Lot 28x — le facteur de l'horloge a sa ligne

Retour d'usage : sur la page de routage, `CLKx2` ne disait pas comment régler le facteur, et l'encodeur gauche semblait
sauter sur `x2` au lieu de passer à la ligne suivante.

* Une entrée qui lit l'horloge est suivie d'une ligne `RATIO x2`, comme sur la page d'une case : un cran de l'encodeur
  gauche est toujours une ligne, le droit tourne ce qui est allumé. La ligne vient et part avec `CLK`, sans que la ligne
  choisie ni les colonnes bougent. Le clic droit ouvre la page de l'horloge depuis les deux lignes, et on y revient.
* `WEAVE`, ses deux entrées sur l'horloge, a huit lignes : une de plus que l'écran, la page défile ; d'autres apps en
  ont davantage. Une entrée choisie sur la dernière ligne de l'écran remonte d'un cran, pour que son facteur se voie.
* L'entrée garde son facteur écrit (`CLKx2`), comme la page d'une case : il reste lisible quand sa ligne est hors écran.

### Revue

Agent en contexte neuf, 2026-12-20 : aucun comportement faux ; 6 000 parcours au hasard comparés à un modèle, 399
scénarios comparés au commit d'avant. Corrigé dans un commit à part :

* Une entrée mise sur l'horloge depuis la dernière ligne de l'écran avait son facteur hors écran :
  `a_ratio_comes_on_screen_with_the_row_turned_onto_the_clock`.
* Les colonnes n'ont pas besoin de place pour `RATIO`, qui n'a pas de flèche : celles d'`ENTROPIC` et de `MORTAR`
  reviennent où elles étaient.
* D-075 et son résumé dans l'index décrivaient encore l'ancienne place ; deux commentaires de test,
  D-035 et `TESTING.md` corrigés.
* **Réserve**, d'avant ce lot : si la sonde remplace l'app pendant que la page est ouverte, et que la nouvelle a moins de
  ports, aucune ligne n'est allumée jusqu'au prochain cran de l'encodeur gauche.

## Lot 28y — une gate longue garde ses fronts

Défaut d'avant l'étape. Une gate qui finit dans le tick où la suivante commence n'était jamais vue basse : le creux d'un
tick n'était posé que s'il restait du temps à la gate, ce qui n'est plus vrai une fois ce tick décompté. Sur des pas de
50 ms avec `GATE` à 99 %, ou de 10 ms à 95 %, `WEAVE` et `MELODY` ne donnaient plus aucun front : une enveloppe, ou
`NOTES`, qui lisait la gate restait sur la première note. À 125 ms et 99 %, avec `VARIATION` à 60 % et `GRID` à `1/16`,
la première voix de `WEAVE` en perdait la moitié.

* Le creux suit maintenant l'état du tick d'avant, comme le font déjà les triggers de `WEAVE` (D-073). Une liaison
  (`LEGATO`) garde la gate ouverte, comme avant ; aucun écran des scénarios ne change.
* Vu échouer d'abord : 0 front sur 62 pas dans `WEAVE`, 0 sur 32 dans `MELODY`.

### Revue

Agent en contexte neuf, 2026-12-20 : correctif juste, comparé à l'ancien code sur 7,6 millions de ticks aux réglages
tirés au hasard. Corrigé dans un commit à part :

* Une gate d'un tick au plus qui suit une gate tenue ne s'ouvrait jamais : le creux prenait tout son temps. Défaut
  d'avant ce lot. Elle s'ouvre désormais un tick : `the_shortest_gate_opens_after_a_held_one`, dans les deux apps, vu
  échouer d'abord. Les autres gates finissent quand elles finissaient.
* Le cas à 125 ms et 99 % du test ne perdait aucun front avec l'ancien code, et le chiffre écrit ci-dessus était faux :
  les deux utilisent maintenant des réglages qui en perdent.
* Les deux guides ne parlaient du creux qu'après une gate tenue ; deux commentaires de même.
* **Réserve**, d'avant l'étape, reportée dans [roadmap](../roadmap.md) : le même défaut existe dans `CONTOUR` et
  `RATCHET`.

## Lot 28z — la sonde dit toutes les entrées

Défaut d'avant l'étape. La réponse d'une instance avait quatre places pour ses entrées, `RECORDER` en a six : `cargo
probe save` ne recevait rien pour `IN1` et `IN2`, et écrivait `CV1` pour les deux. Un patch enregistré avec `IN2` sur
`CV2` se relisait avec `IN2` sur `CV1`.

* La réponse a huit places, une par voie d'entrée (quatre triggers, quatre CV) : protocole 22.
* Vu échouer d'abord : `IN2 = CV1` au lieu de `CV2`. Les patchs enregistrés sur le module n'étaient pas touchés.

### Revue

Agent en contexte neuf, 2026-12-20, pour 28z et 28aa : rien de bloquant. Corrigé dans un commit à part :

* Le défaut est aussi dans la version 0.8.0 publiée : ses fichiers donnent toujours `CV1` aux deux entrées de
  `RECORDER`, ce que rien ne permet de voir en les relisant. Le `README` dit maintenant de les écrire à la main.
* `cargo probe save` échoue désormais si la réponse ne dit pas une entrée, au lieu d'écrire `CV1` sans rien dire.

## Lot 28aa — `RATIO` rattachée à sa ligne

Retour d'usage : sur la page de `G3`, entre `IN` et `ATTACK`, `RATIO` se lisait comme un réglage de plus de la case.

* Un coude part de la ligne du dessus et mène au nom, sur la page d'une case comme sur celle de routage. Sur une case, le
  nom est en retrait des autres ; sur le routage, le coude prend la place du pictogramme, et rien ne se décale.
* Vu échouer d'abord : aucune ligne rattachée. Deux écrans de scénarios changent, `routing_clock` et `shared_cell`, de
  cette seule ligne.

### Revue

Même revue que 28z : le coude est sur chaque ligne `RATIO` et sur aucune autre, pour toutes les apps et toutes les
sortes de case. `TESTING.md` ne regardait pas la page d'une case : ajouté.

* **Réserve** : sur la page de routage, une longue liste peut défiler jusqu'à mettre `RATIO` en première ligne ; le coude
  part alors du titre, l'entrée étant hors écran (`ACIDITY`, ses quatre entrées sur l'horloge, la dernière choisie).

## Lot 28ab — douze sorties par app

Préparation des sorties fixes de `WEAVE` et `CATALYST`, sans changer un réglage : une app publie jusqu'à douze niveaux,
lus par les autres apps, l'audio en garde quatre.

* Un niveau qu'aucun jack ne reçoit n'arrive plus à l'audio ; un son, si, pour que sa phase continue. Vu échouer d'abord : `DIAGNOSTIC`, sa sortie `B` routée
  nulle part, faisait quand même repréparer le son à chaque changement de `CV2`.
* Taille selon le nombre de sorties, avant la correction de la pile :

| Sorties | `.text` | Pile | DTCM |
|---|---|---|---|
| 4 | 300 512 o | ≈ 11 856 o | 57 200 o |
| 9 | 301 196 o | ≈ 11 864 o | 57 312 o |
| 12 | 301 084 o | ≈ 12 048 o | 57 360 o |

* **Douze retenu** : trois signaux pour chacune des quatre voix de `WEAVE`, 48 o de DTCM de plus que neuf. La pile ne
  montait que parce que valider une entrée recopiait tous les niveaux ; elle ne le fait plus, et revient à 11 856 o.
* Tick sur l'hôte, quatre apps : 4,24 µs au lieu de 4,16 à 4,20. **Réserve** : pas mesuré sur le module.

### Revue

En contexte neuf, sur `bc36ca1` : rien de bloquant. Pour les seize apps, 6 s d'entrées et de routages tirés au hasard
donnent les mêmes échantillons, niveaux et écrans que le code d'avant ; `SCOPE` mis provisoirement à douze sorties passe
de bout en bout. Corrigé :

* « seul ce qu'un jack reçoit arrive à l'audio » était faux pour un son (`AGENTS.md`, D-046, commentaires) ;
* les niveaux d'une instance sont un vrai type (`PortLevels`), plus un alias de tableau ;
* le test des codes de la page web s'arrêtait à vingt, d'avant les douze sorties : il va jusqu'aux cases, et
  `every_port_of_every_slot_has_a_code_of_its_own` fait l'aller-retour des quarante-huit ;
* deux tests ajoutés : un jack tenu par une sortie au-delà de la quatrième n'est à personne d'autre
  (`a_jack_a_late_port_holds_is_no_one_elses`), un son non routé est gardé
  (`a_tone_no_jack_gets_is_kept_and_a_level_is_not`) ;
* phrases restées à quatre voies par route : D-047, guide et code de `MELODY`, glossaire ; celle de D-066 l'était déjà
  par le lot 28ac.

## Lot 28ac — une sortie par signal dans `WEAVE` et `CATALYST`

Les réglages `OUT1` à `OUT4` choisissaient ce que portait chaque sortie ; `1:OUT3` ne disait rien sans ouvrir l'app.

* `WEAVE` : `TRG1`, `GAT1`, `ACC1`, puis les mêmes pour les voix 2 à 4, soit douze. Quatorze réglages au lieu de
  dix-huit, quatre pages au lieu de cinq.
* `CATALYST` : `TRG1` à `TRG4`, `ACC1` à `ACC4`, `LOOP`, soit neuf. Huit réglages au lieu de douze, deux pages au lieu
  de trois.
* Seule au départ, chaque app envoie sur A à D ce qu'elle envoyait avant.
* Démos `acid-jam` et `duet` converties. Comparées à l'ancien code au simulateur, 60 s, une sortie par tick : identiques.
* Fautes mises pour voir les tests échouer : la gate de la voix 4 prise à la voix 3 (`WEAVE`), aucune sortie au-delà de la
  quatrième (`CATALYST`).
* **Perdu** : le même signal sur deux jacks ; et changer le signal d'un jack demande deux lignes du routage, libérer
  puis donner.
* **Patchs de cette branche** enregistrés avant ce lot : les sorties de `WEAVE` et de `CATALYST` reviennent à `OFF`, et le
  chargement dit `IN PART` ; les entrées qui les lisaient lisent ce que ce rang portait au départ. Aucune version publiée
  n'est touchée : la 0.8.0 n'avait ni l'une ni l'autre sous ce nom.
* **Fichiers** enregistrés par la sonde de `master` : les sorties s'y lisent par leur nom, donc `OUT1` à `OUT4` sont
  passées et listées, dans `[slot.outputs]`, dans `[slot.params]` et dans les liens des autres apps, qui gardent leur
  source de départ. Les récupérer demande d'y écrire le nom du signal que chacune portait.
* Le plus gros envoi de la sonde passe de la description de `WEAVE` à celle de `CONTOUR`, 1 366 octets pour 1 792 réservés.

### Revue

En contexte neuf, sur `c024ac5` : aucun défaut de comportement. Ancien et nouveau code comparés sur 38 passages de
40 000 ticks (tous les signaux, horloges, resets, réglages et CV tirés au hasard, sorties forcées, apps remplacées) :
identiques, à l'octet. Corrigé :

* quatre des douze fautes essayées passaient tous les tests, des sorties des voix 3 et 4 échangées :
  `each_voice_is_heard_on_its_ports` compare chaque sortie à sa voix, `each_port_follows_its_signal` fait monter `ACC3` et
  `ACC4`, chacun seul ;
* `loop_resets_notes_on_prime_s_first_step` passait sans `LOOP` : il compte les trois tours ;
* le sort des fichiers de `master`, qui n'était pas dit (ci-dessus, D-068, D-073) ;
* les lignes `CATALYST` et `WEAVE` du tableau des apps du `README.md`.

## Lot 28ad — les sorties de `CATALYST` par voie

* Ordre : `TRG1`, `ACC1`, `TRG2`, `ACC2`, `TRG3`, `ACC3`, `TRG4`, `ACC4`, `LOOP`, comme `WEAVE` voix par voix.
* Au départ, la première voie seule sur les jacks, `TRG1` sur A et `ACC1` sur B ; C et D restent à une autre app. Les autres
  sorties commencent à `OFF` (`Port::unrouted`), et se lisent de l'intérieur comme avant.
* `ACC1` reste à 0 V avec les réglages de départ : les quatre voies, décalées d'un pas chacune, ne frappent jamais
  ensemble (mesuré, 320 horloges). Dit dans le guide.
* **Patchs de cette branche** enregistrés avant ce lot : une app qui lisait une sortie de `CATALYST` la lit toujours par son
  rang, donc `ACC1` au lieu de `TRG2`. Ses jacks et les fichiers vont par le nom et ne changent pas.

## Lot 28ae — `CLOCK & PARAMETERS` dans `GLOBAL`

L'ancien nom prenait toute la largeur de l'écran, à côté de noms bien plus courts. La page ouverte reste `SHARED PARAMETERS`.
Les noms de `GLOBAL` commençaient un pixel plus à gauche que sur les autres pages, pour que l'ancien tienne : ils s'alignent
de nouveau.

### Revue

Les lots 28ad et 28ae ensemble, en contexte neuf, sur `596832c` : aucun défaut de comportement. Pour les seize apps, avec
chaque combinaison de jacks pris et après chaque remplacement, seule `CATALYST` commence autrement qu'avant ; les quatre
démos suivies jouent à l'identique. Corrigé :

* phrases restées à « toute sortie prend un jack libre au départ » : `README.md`, D-072, code de `CATALYST`, de `MORTAR` et
  de l'hôte ; l'exemple de sonde du guide de `CATALYST`, sans effet depuis le nouveau départ ;
* `a_port_that_starts_nowhere_leaves_its_jack_to_the_next` : aucun test ne voyait une sortie à `OFF` consommer un jack.

## Lot 28af — `ambient` et `electro` gardées, `groove` ajoutée, `duet` et `acid-jam` retirées

Demande de l'usage, après écoute dans la page : garder *Ambient* et *Electro*, retirer *Duet* et *Acid jam*, ajouter un
patch rythmique de `WEAVE` et `MORTAR` à plusieurs voix, qui exploite les voix distinctes et les accents.

* **`ambient`**, composée pour la page : deux `SUPERSAW` en nappes et une bande de bruit d'`ENTROPIC`, sans battue.
  Chaque nappe monte sur une enveloppe de plusieurs secondes (`G1`, `G2`) lancée par un `LFO` carré libre (`G5` toutes
  les 10 s, `G7` toutes les 7,1 s ; ensemble toutes les 50 s), et prend sa note suivante par un `S&H` de `NOTES` (`G3`,
  `G4`) au départ de l'enveloppe, donc pendant qu'elle se tait. Mesuré sur une minute : chaque nappe passe 4 V au moins
  cinq fois, monte de 3 mV par tick au plus, change de note seulement sous `LEVEL` 10 ; les deux s'entendent dans les
  quatre premières secondes et le mix ne descend jamais sous 60 mV efficaces sur 200 ms. Sur le module : tick max
  500 µs.
* **`electro`**, le patch de l'utilisateur, fait dans la page ; son en-tête est vérifié une fois dans le simulateur :
  `CATALYST` 10, 12 (9 sur 12), 15 et 11 frappes par mesure, les mêmes à chaque mesure ; `ACC2` seulement sur les frappes
  communes à `TRG2` et `TRG3`, jamais deux de suite ; la ligne en la mineur ; `ACIDITY` à 263 mV efficaces quand `G1`
  dépasse 2,5 V, 621 mV en dessous. `G2` reste haut à chaque frappe : `MORTAR` ne joue que le kick, comme l'en-tête le
  dit. Sur le module : tick max 459 µs, 594 µs en 300 s sous l'économiseur d'écran.
* **`groove`**, composée pour la page, 124 BPM : `WEAVE` en `MERGE`, `GROUP 8`, `DENSITY 75`, facteurs 13, 5 et 15,
  retenus parmi 4 608 réglages balayés dans le simulateur (24 tirages, `GROUP` 4 et 8, `SHIFT` et `MERGE`, trois
  densités, seize facteurs). La même mesure à chaque fois :

  | Voix | Pas (A accentué) | Joue |
  |---|---|---|
  | 1 | `.AAx x..A .xxx AxAx` | hats, `MORTAR` `FM` C7 |
  | 2 | `..x. .... ..A. A.x.` | ouvre les hats : `G1`, une enveloppe sur leur `DECAY` |
  | 3 | `x... .... x.A. ..x.` | kick, `MORTAR` `909` G1 |
  | 4 | `.... A... .... x...` | snare, `MORTAR` `SIMMONS` E3, sur les temps 2 et 4 |

  Les accents du kick, de la snare et des hats s'entendent chacun à sa façon, par l'entrée `ACC` de leur `MORTAR`, et
  par une assignation pour les deux premiers : `DRIVE` + 30 % sur le kick, `SWEEP` plus haut sur la snare. Ceux de la
  voix 2 ne s'entendent pas. Efficace par double croche, en mV : kick 730, accentué 1 513 ; snare 356, accentuée
  510 ; hat fermé 84, accentué 140, ouvert 460 à 770. Sur le module, l'écran de `WEAVE` affiché, 30 s : tick max 816 µs
  (`update` 484, `render` 372), période 990 à 1 010 µs, aucun tick perdu.
* **Tests** : décision de l'utilisateur, une démo est affaire d'inspiration du moment ; seuls restent les mécanismes qui
  la valident (`every_demo_builds`, `a_demo_that_never_repeats_builds_as_its_file_has_it`, les tests de
  `cargo xtask patches export`). Les tests de 28w sur ce que `duet` jouait partent avec elle. Le test des pas redessinés
  ne dépend plus d'une démo : il fait son patch de `NOTES` ; vu échouer sur l'ancienne construction, hors de l'écran de
  démarrage. Les tests d'export ne lisent plus de démo non plus : leurs patchs sont faits dans le test.
* **Journal** : il ne nomme plus de démo. La révision provisoire de D-064 ne garde que le mécanisme ; les phrases sur
  `acid-jam` et `duet` des révisions provisoires de D-058 et D-073 sont retirées.
* **Réserves** : l'équilibre des démos est jugé à l'oreille, dans la page ; aucune n'a été écoutée sur le module.
  `groove` y laisse 18 % de marge au tick, le plus serré des démos mesurées.

### Revue

Agent en contexte neuf, 2026-12-20, sur `d3685fd` : rien de bloquant ; le test des pas redessinés vu échouer à nouveau
sur l'ancienne construction. Corrigé dans le lot :

* `TESTING.md` promettait des hats dans `electro`, qui n'en joue pas ; le kick frappe chaque croche, pas chaque temps ;
* `README.md` disait que les nappes d'`ambient` ne montent jamais ensemble : elles le font toutes les 50 s ;
* `groove` disait l'accent de chaque voix entendu, celui de la voix 2 ne l'est pas, et les hats n'ont pas d'assignation ;
* l'exemple de `cargo xtask patches export` du `README.md` nommait `acid-jam` ;
* les tests d'export lisaient des démos, qui peuvent partir à leur tour : leurs patchs sont faits dans le test ;
* le champ 1 de D-064 ne disait pas le besoin de sa révision.

Les corrections n'ont pas été revues à nouveau.

## Essai sur le module par la sonde (28g, en partie)

2026-12-20, firmware `31aebbc-dirty` (l'état de 28ae), tout par `cargo probe`, sans le panneau ni oscilloscope : les fronts
et les niveaux lus par la sonde, à chaque tick. Rapporté aux étapes de `TESTING.md` 9.3v :

| Étape | Fait | Mesuré |
|---|---|---|
| 1, 2. horloge interne | `RATCHET` en `THRU` sur `CLK` à `x1`, `x4`, `x3`, `x24` et `/4` ; 97 BPM à `x4` pendant 60 s | aucun front perdu, écart d'un tick au plus ; dérive de 0,64 ms en une minute |
| 3. horloge externe | carré de 516 ms (116 BPM) sur `TR1`, `PPB 1` à `x4`, `x1`, `x3`, `x24` et `/2`, `PPB 4` à `x4` et `x1` | toujours le bon nombre d'impulsions par période, la première sur le front (0 ms) |
| 5. aucun pas perdu | la même horloge sur `TR1`, `CLKx24`, 10 min | 1 171 fronts, 28 117 impulsions, 24 exactement à chaque période |
| 6. un nombre partagé | `G1` `NUM` sur `LENGTH` de deux `MELODY` et d'un `WEAVE`, mis à 16, 12, 5 | les trois bouclent sur la valeur |
| 7. longueur d'une gate | `GATE` d'`ACIDITY` sur une `ENV` sur `CLKx4`, `HOLD` 20, 60, 100 ms ; puis 200 ms | gates de 21–22, 61–62, 101–102 ms ; à 200 ms, chaque pas frappé |
| 8. modulation | `LFO` `SYNC CLK` `/4`, 120 BPM | période de 2 000 ms, de 0 à 4 999 mV |
| 9. `S&H`, `VCA` | `S&H` de l'`LFO` sur `CLKx4` ; `VCA` de l'`LFO` ouvert par une `ENV` de 100 ms sur `CLK` | une valeur nouvelle toutes les 124 à 126 ms ; ouvert 88 à 101 ms, fermé 399 à 412 ms |
| 10. sauvegarde | `cargo probe save`, horloge arrêtée, puis `load` ; `cargo probe slot check --slot 6 --rounds 20` | patch identique ; vingt tours justes, les six slots de l'ancien format toujours listés `?`, le patch joué inchangé |
| 11. coût | `MELODY`, `WEAVE`, `ACIDITY`, `CONTOUR`, huit cases, 22 assignations sur les cases ; les mêmes sur les jacks | tick max 285 µs (`update` 72 µs en moyenne) ; 276 µs (61 µs) |

Autres mesures, même séance : tick max 114 µs avec les réglages de départ ; `CONTOUR` relancé par sa propre `EOC`, des cycles
de 42 ms ; quatre `WEAVE` à `x8` 538 µs, 689 µs sous l'économiseur d'écran ; quatre `CATALYST` 419 µs ; démos `electro`
459 µs (594 µs sur 300 s sous l'économiseur, période de 990 à 1 010 µs), `ambient` 500 µs, `groove` 816 µs (lot 28af).

Restaient, avec le panneau : les pages et les gestes (étapes 1, 2, 6 et 8 au panneau, 9.3c, 9.3k, 9.3o, 9.5 étape 6,
9.5b), la remise à zéro de l'étape 4, le débranchement et la vitesse variable de l'étape 3, le CV d'un séquenceur externe
figé après son front (étape 9), le panneau *Clock and cells* de la page web relié au module (étape 10), Rack.

## Essai sur le module au panneau (28g, fin)

2026-12-21, par l'utilisateur : bon. Ce qui restait après la séance à la sonde, `TESTING.md` 9.3v en entier (pages et
gestes au panneau, remise à zéro, débranchement et vitesse variable de l'horloge externe, CV d'un séquenceur externe
figé après son front, panneau *Clock and cells* de la page web relié au module), la page de modulation (9.3c),
l'appui long de l'encodeur droit sans le freeze (9.3k), les gestes de 28i et 28j (9.3o, 9.5 étape 6, 9.5b) et les
sorties de `WEAVE` et `CATALYST` (9.3n, 9.3s). Lèvent du même coup les réserves de lot qui attendaient le module :
l'échelle des traces de la page de modulation (28s), la page web reliée au module (28f, étape 10), les douze sorties
(28ab, étape 11).

## Réserves

* Fronts perdus entre deux gates qui se touchent dans `CONTOUR` (`MOD`, `IN` sur `OFF`) et `RATCHET` (revue de 28y) ;
  dans la feuille de route.
* ITCM : 27,8 Kio libres (lot 28v), au-dessus du seuil d'alerte ; à donner des bancs avant la prochaine applet ; dans
  la feuille de route.
* Page de routage : une longue liste peut mettre `RATIO` en première ligne, son coude partant alors du titre (28aa) ;
  si la sonde remplace l'app, page ouverte, par une app à moins de ports, aucune ligne n'est allumée jusqu'au prochain
  cran de l'encodeur gauche (28x).
* Démos : leur équilibre est jugé à l'oreille, dans la page ; aucune n'a été écoutée sur le module (28af), et les
  corrections de la revue de 28af n'ont pas été revues à nouveau.
* À dire dans le `CHANGELOG.md` de la prochaine version : les patches de la 0.8.0 sont lus et convertis, `MIGRATE`
  les réécrit au format 3 (28r, puis D-077).
* Rack : non essayé (réserve générale de la feuille de route).
