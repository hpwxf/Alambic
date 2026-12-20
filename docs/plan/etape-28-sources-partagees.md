# Étape 28 — Sources partagées : horloge globale, cases G1 à G8, modulations pilotées par TRIG ou GATE (D-new-shared-sources)

## Objectif

Aujourd'hui une assignation lit un jack `CV1`–`CV4` (mis en forme par `SCALE`, `SHIFT`, `MIN`, `MAX`, `EFFECT`) ou le
port d'une **autre** app, pris tel quel (`=1:NOTE`, D-048 R1). Une entrée du routage lit un jack, le port d'une autre
app, ou `OFF`. Il n'existe ni horloge commune, ni valeur partagée, ni modulation sans y consacrer un slot (`CONTOUR`),
ni lien d'une app vers elle-même.

But : les besoins exprimés, avec un seul concept nouveau, la **source partagée**, lue partout où on lit déjà une source.
On évite ainsi un popup de modulation par paramètre à la *squares-and-circles*. Les choix et leurs raisons sont dans
D-new-shared-sources ; ce plan dit comment les réaliser et dans quel ordre.

| Besoin | Réponse |
|---|---|
| Valeurs globales (nombre de pas, modulation) | cases `G1`–`G8`, réglées une fois, lues par toute assignation |
| Horloge globale interne ou sur un trig | `CLK` : `INT` + BPM, ou tout trigger |
| Trigs du routage sur l'horloge, avec facteur | `CLOCK <- CLKx4`, de `/64` à `x24` |
| Gates pilotées par des enveloppes | une entrée lit une case `ENV`, haute au-dessus de 1 V : `HOLD` règle la durée |
| Modulations CV pilotées par TRIG ou GATE | cases `ENV` (lancée par un TRIG ou tenue par une GATE), `S&H` (CV figé ou suivi), `VCA` (CV ouvert par une GATE ou une enveloppe) |
| Opérations sur les sorties d'autres apps | un port est mis en forme comme un CV ; LFO et enveloppes passent par une case |
| Régler une source sans repasser par `GLOBAL` | clic droit depuis le sous-menu d'assignation ou le routage, clic gauche pour revenir |
| Routage d'une app vers elle-même | ses propres ports sont proposés, lus au tick précédent |

Choix validés : fonctions dans des cases globales ; gate = durée réglable ; traitements pilotés par TRIG ou GATE dans
une case, pas dans l'assignation ; nombre exact ; tout est enregistré avec le patch.

## Conception

### Ports d'app (révise D-048)
- `Bus::offers` (`apps/bus.rs`) et `AppHost::set_assign` n'excluent plus le slot lecteur. `Links::get` ignore déjà les
  liens d'un slot vers lui-même : ils lisent donc le tick précédent, sans changer l'ordre.
- `Assign::shaped` et `Assign::reading` mettent un port en forme comme un jack ; `assigns()` et l'affichage `ASSIGNED`
  disparaissent de l'éditeur.
- Toute source choisie commence en `SET` (28n) : `=1:NOTE` reste le comportement par défaut. Un port seul le faisait
  jusque-là, un jack commençant en `ADD`.

### Horloge `CLK`
- Nouveau module `oc_core::shared::clock`. Réglages : `SOURCE` (`INT` ou un trigger), `BPM` 30–300, `PPB` (impulsions
  par temps d'une source externe : 1, 2, 4, 8, 24), `RUN`, `RESET` (un trigger ou `OFF`). Un temps = une noire ;
  `CLKx4` = la double croche.
- Position entière sans dérive, commune à tous les rapports, donc en phase. Source externe : période par `Tempo`
  (`tempo.rs`), recalage à chaque front.
- `InputSource` gagne, en fin d'enum, `Clock(Ratio)`, `ClockReset` (pour les entrées `RESET`) et `Global(u8)`. Niveau
  haut pendant la moitié de la période.
- Un compteur d'impulsions par entrée garantit exactement N impulsions par temps, même si un front externe arrive en
  avance.
- Le `TRIG DELAY` (D-053) s'applique une seule fois, à l'entrée de l'app.

### Cases `G1`–`G8`
- Nouveau module `oc_core::shared::cell`. Types :
  - `OFF`
  - `NUM` : −9999 à 9999 (28d : ±999 ne couvrait pas les durées en ms)
  - `VOLT` : ±10 V
  - `LFO` : `SIN`, `TRI`, `SAW`, `SQR`, `RND` ; fréquence libre ou rapport de `CLK` ; `RESET` ; unipolaire 0–5 V ou
    bipolaire ±5 V
  - `ENV` : 0–5 V, pilotée par `IN`. `MODE TRIG` : `ATTACK`, `HOLD`, `DECAY`, lancée par le front. `MODE GATE` :
    `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`, tenue tant que la GATE est haute.
  - `S&H` : `SOURCE`, `IN`. `MODE SAMPLE` : le front fige la valeur jusqu'au suivant. `MODE TRACK` : la valeur passe
    tant que la GATE est haute, puis la dernière reste.
  - `VCA` : `SOURCE` × `IN`. Un trigger ou `CLK` ouvre ou ferme (0 V en dehors) ; le niveau d'un port ou d'une case
    dose, 5 V valant ×1 : une `ENV` y façonne une modulation.
- `IN` lit toute source de trigger : jack `TR1`–`TR4`, `CLK`, `RST`, port d'app, autre case. `SOURCE` lit `CV1`–`CV4`,
  un port d'app ou une autre case, sauf `NUM`.
- Exemple : `G1` = `ENV` sur `TR2`, `G2` = `VCA` de `CV1` par `G1`, puis `CUTOFF +G2`.
- `S&H` applique le `TRIG DELAY` à son `IN`, pour figer un CV converti après le front (D-053, D-055). Les autres types
  réagissent tout de suite : lus comme gate, ils ne sont retardés qu'une fois, à l'entrée de l'app.
- `Source` gagne `Global(u8)`. Écran : `=G1`, `+G1`, `*G1`.
- `NUM` s'applique dans l'unité du réglage : l'hôte le convertit en millivolts avec `App::assign_sweep` et
  `App::number_bounds` (par défaut, les bornes du `ParamSpec`), sans toucher aux applets. Il n'est proposé qu'aux réglages entiers, avec `SCALE` et `EFFECT`
  seulement (`G1 x0.50` : 8 pas quand l'autre séquenceur en a 16).
- Durées en ms, de 0 à 10 s, sur une échelle de valeurs rondes propre aux cases ; l'échelle en octaves de `CONTOUR`
  n'a pas bougé (D-new-shared-sources, R2).

### Ordre dans un tick
Horloge, puis `G1` à `G8`, puis les slots dans l'ordre de `apps::order`. `CLK` et les cases arrivent dans le tick même.
Une case lit le port d'une app au tick précédent ; elle lit au tick même les cases qui la précèdent, au tick précédent
elle-même et les suivantes.

### Ergonomie
- `GLOBAL` gagne une ligne, la première, `CLOCK & PARAMETERS` (28ae), et perd `EXIT` (28j) : six lignes, toujours sans défilement.
- Page `SHARED PARAMETERS` : une ligne par source (`CLK INT 120`, `G1 NUM 16`, `G2 LFO 0.5HZ`). L'encodeur gauche choisit, le
  droit tourne la valeur principale.
- **Accès direct** : le clic droit ouvre le détail de la source lue, partout où `CLK` ou une case apparaît :
  sous-menu d'assignation (quel que soit le champ choisi), ligne du routage, champs `IN` et `SOURCE` d'une autre case,
  page `SHARED PARAMETERS`. Le clic gauche referme et ramène exactement d'où l'on vient, le sous-menu toujours ouvert sur le même
  réglage.
- **Créer sur place** : la liste `INPUT` et celle du routage proposent aussi la première case libre, `G3:NEW` ; le
  clic droit l'ouvre pour choisir son type. Le chemin complet : réglage, clic droit, `G3:NEW`, clic droit, régler,
  clic gauche.
- Réalisation : le sous-menu vit dans l'applet, donc `AssignMenu::follow` dépose la demande dans `AssignPool`, que
  l'`Engine` lit après `update` pour ouvrir la page. Aucune applet à modifier, sauf `RATCHET`, dont le clic gauche
  lance une rafale même sous-menu ouvert : il ne le fera plus dans ce cas. Pendant un freeze, le geste était sans effet,
  comme l'accès aux autres pages (D-049), jusqu'au retrait du freeze (28v).
- Page de routage : après les jacks viennent `CLK`, `RST`, les cases utilisables, puis les ports. Sur une ligne `CLK`,
  le facteur est une place de l'encodeur gauche, juste après la source ; une ligne à lui, `RATIO`, depuis 28x.
- **Un rôle par encodeur, partout** (28i, D-new-encoder-switches) : le droit tourné change la valeur, cliqué entre ou
  fait l'action ; le gauche tourné choisit, cliqué sort, et sur l'écran d'une app ouvre son éditeur. Plus de ligne `EXIT`
  (28j).

### Sauvegarde
- `patch::FORMAT` passe à 2 dès 28b, car une assignation sur un port y change de sens : le format 1 reste lu, ses
  assignations sur un port redeviennent neutres en `SET`, pour sonner comme avant. Le fichier TOML suit la même règle.
  Depuis 28r, le module ne lit plus que le format courant (3) ; le fichier TOML des formats 1 et 2 se lit toujours.
- L'horloge et les cases s'écrivent après les slots (28f) ; un patch qui s'arrête avant prend les valeurs par défaut.
- L'horloge et chaque case sont écrites avec leur longueur : un type de case inconnu est passé (`IN PART`), un champ
  absent prend sa valeur par défaut. Ajouter un type ou un réglage plus tard ne demandera pas de nouveau format.
- `PATCH RESET` remet `INT`, 120 BPM, cases `OFF`.
- Protocole 18 dès 28b, car une assignation sur un port y change de sens ; `cargo probe clock`, `cargo probe global` ;
  tables `[clock]` et `[[global]]` dans le fichier TOML, absentes = valeurs par défaut.

## Lots

Une ligne `shared-sources` dans son worktree, un commit par lot, tests d'acceptation écrits d'abord et vus échouer,
revue en contexte neuf après chaque lot. Identifiants de journal provisoires, puis `cargo xtask adr land` en dernier.

| Lot | Contenu | Fait quand |
|---|---|---|
| 28a | ADR `D-new-shared-sources`, plan d'étape, `PLAN.md`, index, glossaire | `cargo xtask adr check` passe |
| 28b | Ports propres, ports mis en forme, lecture du format 1 ; révisions D-048, D-060 | `an_applet_reads_its_own_port_a_tick_late`, `a_port_is_shaped_as_a_jack_is`, `picking_a_port_sets_by_default` (depuis 28n, `every_input_picked_in_the_submenu_sets`), `a_format_1_patch_sounds_as_before` (jusqu'à 28r) |
| 28c | Horloge, rapports, `RST`, page `SHARED PARAMETERS` (ligne `CLK`), facteur et accès direct à `CLK` sur la page de routage ; révisions D-046, D-054 | `the_internal_clock_never_drifts`, `every_ratio_gives_its_pulses_per_beat_under_jitter`, `ratios_share_their_phase`, `an_external_clock_is_followed_and_stops_with_it`, `a_reset_realigns_every_ratio`, `the_clock_is_delayed_once`, `a_right_click_on_a_clock_row_opens_it_and_the_left_one_comes_back` ; scénarios `routing_clock`, `shared_page` |
| 28d | Cases `NUM`, `VOLT`, `LFO`, `ENV`, page de détail, accès direct depuis le sous-menu et le routage, case créée sur place | `a_number_sets_every_integer_setting_exactly` (toutes les applets), `one_number_sets_two_sequencers`, `an_envelope_holds_a_gate_for_its_hold`, `a_gated_envelope_sustains_until_the_gate_falls`, `an_lfo_synced_to_the_clock_keeps_its_phase`, `cells_are_read_on_the_same_tick`, `the_submenu_opens_the_cell_it_reads_and_comes_back_to_it`, `a_free_cell_is_made_from_the_submenu`, `ratchet_fires_no_burst_from_its_submenu`, `a_freeze_opens_no_cell` ; scénarios `shared_cell`, `cell_from_submenu` |
| 28e | Cases `S&H` et `VCA`, `SOURCE` et `IN` sur la page de détail | `a_trigger_freezes_the_source_until_the_next`, `a_gate_tracks_then_holds`, `a_sample_takes_the_cv_converted_after_its_edge`, `a_closed_gate_gives_zero_volts`, `an_envelope_scales_a_cv_through_a_cell`, `a_cell_reads_itself_a_tick_late` ; scénario `shared_vca` |
| 28f | Horloge et cases dans le patch et le fichier TOML, sonde, page web | `an_unknown_cell_kind_is_passed_over` ; aller-retour dans `oc-core/tests/patch.rs`, `oc-probe/tests/patch.rs`, `oc-protocol/tests/apps.rs` |
| 28g | Guides, `README.md`, `code-map.md`, `TESTING.md` 9.3v, mesures, essai sur le module, clôture | critères ci-dessous |
| 28h | Retouche demandée à l'usage : la ligne des sources partagées en tête de `GLOBAL`, sous le nom `CLOCK & SHARED PARAMETERS`, sa page `SHARED PARAMETERS` | `every_name_fits_the_screen`, `the_left_encoder_goes_round_the_page`, `the_pages_of_the_global_page_draw_their_titles_proportional` ; scénario `global_page` |
| 28i | Retouche demandée à l'usage : un rôle par encodeur, dans toutes les pages et toutes les apps : clic droit pour entrer ou faire, clic gauche pour sortir ; ADR `D-new-encoder-switches`, révisions de D-021, D-026, D-027, D-035, D-046, D-048, D-054 et D-060 | `oc-core/tests/encoder_switches.rs`, dont `every_applet_enters_by_the_right_switch_and_leaves_by_the_left_one` (toutes les apps), `the_click_that_leaves_reaches_no_applet`, `the_wizard_asks_before_it_drops_what_was_measured` ; les scénarios aux nouveaux gestes, écrans inchangés ; sur le module, `TESTING.md` 9.3o, 9.3v, 9.5 (étape 6) et 9.5b |
| 28j | Retouche demandée à l'usage : plus de ligne `EXIT` dans `GLOBAL`, `SHARED PARAMETERS`, `PATCHES` et `SETUP`, le clic gauche en sortant ; révisions de `D-new-encoder-switches` et de D-069 | `no_page_ends_on_a_line_that_only_leaves`, `every_line_of_a_list_is_on_screen_when_picked_and_left_by_the_left_switch` ; scénarios `global_page`, `patch_page`, `setup_menu`, `shared_page` ; sur le module, `TESTING.md` 9.3o (étape 1) |
| 28k | Retouche demandée à l'usage : le nom d'une sortie d'app a quatre lettres au plus ; `RANDOM` devient `RAND`, `BURST` `BRST`, `L/MONO` et `R/MONO` `L` et `R`, sans alias ; révisions de D-048, D-032, D-037 et D-061 | `every_output_has_a_name_of_four_letters_at_most`, l'exemple `compile_fail` de `Port::NAME_LETTERS`, `a_format_1_patch_sounds_as_before` ; scénarios `routing`, `routing_clock` |
| 28l | Retouche demandée à l'usage : `CENTER` retiré du sous-menu, de la sonde et de la page web ; protocole 19 ; révisions de D-035, D-036 et D-045 | `the_submenu_is_entered_by_the_right_switch_and_left_by_the_left_one` (le dernier champ est `EFFECT`), `the_right_switch_opens_the_cell_read_from_every_field` (depuis 28o, `the_right_switch_opens_the_cell_read_from_its_line_alone`) ; scénarios `ratchet_inputs`, `supersaw_inputs`, `tone_inputs`, `internal_routing`, `cell_from_submenu` |
| 28m | Retouche demandée à l'usage : plus d'entrée assignée d'office (`NOTE` sur `CV1` dans `SUPERSAW` et `ACIDITY`) ; révisions de D-037, D-051 et D-056 | `no_applet_starts_with_an_input`, `an_input_nobody_assigned_moves_nothing` ; scénarios `supersaw`, `freeze` |
| 28n | Retouche demandée à l'usage : toute source choisie commence en `SET` ; protocole 20 ; révisions de D-035, D-048 et `D-new-shared-sources` | `every_source_sets_when_it_is_picked`, `an_input_taken_away_leaves_nothing_in_the_pool` |
| 28o | Retouche demandée à l'usage : la page de modulation prend tout l'écran : source, mode (`SET`, `ADD`, `MULT`), puis jusqu'à quatre opérations (`ADD`, `MULT`, `MIN`, `MAX`) appliquées dans l'ordre, une ligne `--` toujours libre avant la quatrième ; jauge `CV` / `VAL` à côté de la source ; format de patch 3, protocole 21, fichier TOML ; révisions de D-035, D-036, D-045, D-050, D-060 et `D-new-shared-sources` | `the_operations_apply_in_their_order`, `a_free_line_is_offered_until_the_fourth`, `the_right_switch_goes_to_the_value_and_the_left_one_back`, `an_old_patch_shapes_as_before` (formats 1 et 2, jusqu'à 28r), `every_assignable_setting_is_a_number` (aucun ON/OFF : le mode s'affiche toujours) ; scénarios des sous-menus ; sur le module, `TESTING.md` 9.3c |
| 28p | Retouche demandée à l'usage : sur la page de modulation, `SRC`, `MODE` et `MODIFIERS:` nommés, les valeurs alignées à droite sur une même verticale, les opérations dans une liste de trois lignes qui défile, sa barre toujours à gauche ; à droite, à la place de la jauge, le signal des quatre dernières secondes avant (`IN`) et après (`OUT`) les opérations, avec son minimum et son maximum, et la course du réglage dessous ; trace dans le cache de rendu ; révisions de D-035, D-036, D-071 et `D-new-shared-sources` | `oc-core/tests/input_page.rs`, dont `the_page_traces_the_signal_before_and_after_its_operations`, `a_pulse_shorter_than_a_frame_is_traced_then_forgotten`, `every_applet_traces_the_input_of_its_page`, `the_modifiers_scroll_three_at_a_time_beside_their_bar` ; scénario `input_page` et ceux des sous-menus ; sur le module, `TESTING.md` 9.3c |
| 28q | Demandé à la lecture de 28p : la page de modulation est dessinée par l'hôte à la place de l'écran de l'app, qui n'est alors ni préparé ni dessiné ; une app ne donne que son sous-menu et ce que la page montre de son réglage (`App::assign_menu`, `App::input_param`) ; rien ne change à l'écran ; révision de D-036 | `the_host_draws_the_page_and_asks_nothing_of_the_applet_under_it`, `every_applet_traces_the_input_of_its_page` ; aucun écran de référence ne change |
| 28r | Demandé à l'usage : le module ne lit plus les patches des formats 1 et 2 (`????`, gardés en flash) ; le fichier TOML de ces formats se lit toujours, par la sonde seule ; l'ancien état de `WEAVE`, d'avant les accents, n'est plus lu, et la démo qui le contenait est convertie ; le format reste 3 ; révisions de D-050, D-058 et D-060 | `a_patch_of_an_older_format_is_kept_but_not_read`, `an_old_file_shapes_as_before`, `every_demo_builds` ; sur le module, `TESTING.md` 9.3v étape 10 |
| 28s | Retouche demandée à l'usage : l'échelle verticale des deux traces de la page de modulation s'ajuste à ce qu'elles contiennent, où que tombe 0 V, au lieu de ±5 V ou ±10 V ; une seule échelle pour les deux ; révision de D-035 | `a_signal_fills_the_height_whatever_its_range`, `both_signals_share_one_scale`, `a_steady_level_is_a_still_line_in_the_middle`, `a_signal_slower_than_the_page_does_not_shake_the_scale` ; sur le module, `TESTING.md` 9.3c |
| 28t | Retouche demandée à l'usage : `IN` et `OUT` ont chacun leur échelle, au lieu d'une pour les deux ; révision de D-035 | `each_signal_has_its_own_scale`, à la place de `both_signals_share_one_scale` ; sur le module, `TESTING.md` 9.3c |
| 28u | Retouche demandée à l'usage : sur la page de modulation, la ligne choisie est allumée en entier, comme dans les listes des apps ; une flèche devant la valeur annonce que le clic droit mène plus loin (la valeur d'une opération, la page d'une case) ; sur la valeur, elle seule est allumée, précédée d'un symbole haut-bas ; les gestes ne changent pas ; révision de D-035 | `the_cursor_is_the_whole_line_then_the_value_alone`, `an_arrow_shows_where_the_right_click_goes_on` ; sur le module, `TESTING.md` 9.3c |
| 28v | Demandé à l'usage, à juger sur la mémoire rendue, puis gardé : le freeze est retiré ; l'appui long de l'encodeur droit ne fait plus rien sur l'écran d'une app hors des éditeurs de pas, où il retire toujours le pas au hasard (`DIAGNOSTIC` à part, qui agit à l'appui) ; le clic droit reste au relâchement ; D-049 abandonnée, révisions de D-021, D-043, D-047, D-054, D-056, D-058 et D-062 | `a_long_press_outside_an_editor_changes_nothing`, `a_long_press_in_a_step_editor_draws_the_step_anew`, `a_short_right_click_acts_on_its_release_and_a_long_one_does_not` ; sur le module, `TESTING.md` 9.3k |
| 28w | Demandé à l'usage : une démo des capacités d'Alambic dans le simulateur web, `duet` : l'enveloppe d'une voix, inversée, baisse le niveau de l'autre ; des enveloppes pour l'expression ; des notes qui évoluent lentement ; un rythme à plusieurs voix, stable et inégal ; l'horloge interne à 120 BPM, découpée en croches et doubles croches ; révision de D-064 | `the_duet_lowers_one_voice_under_the_other`, `the_duet_changes_a_few_notes_at_a_time`, `the_duet_holds_two_uneven_rhythms_at_120_bpm`, `the_links_of_the_duet_move_what_they_feed`, `a_demo_that_never_repeats_builds_as_its_file_has_it` ; dans la page, `TESTING.md` (`sim/?demo=duet`) |
| 28x | Demandé à l'usage : le facteur d'une entrée sur `CLK`, page de routage, ne se voyait pas, et l'encodeur gauche semblait sauter dessus ; une ligne `RATIO` sous l'entrée, comme sur la page d'une case ; révisions de D-046, D-new-encoder-switches et D-new-shared-sources | `the_ratio_of_a_clock_row_is_the_line_under_it`, `every_line_of_the_routing_page_comes_on_screen_ratios_included`, `a_ratio_comes_on_screen_with_the_row_turned_onto_the_clock`, `the_right_switch_opens_the_clock_from_a_row_and_from_its_ratio`, `the_columns_stay_put_as_an_input_is_turned_onto_the_clock` ; scénario `routing_clock` |
| 28y | Défaut trouvé en préparant des sorties fixes pour `WEAVE` et `CATALYST` : une gate longue sur des pas courts restait ouverte d'un pas à l'autre, sans front, dans `WEAVE` et `MELODY` | `a_gate_rises_on_every_step_however_long_the_one_before` (`WEAVE`, quatre voix), `the_gate_rises_on_every_step_however_long_the_one_before` (`MELODY`) |
| 28z | Défaut trouvé en préparant les mêmes sorties fixes : la sonde ne disait que quatre entrées par app, et `cargo probe save` écrivait `IN2 = CV1` pour `RECORDER`, qui en a six ; protocole 22 ; révision de D-046 | `every_input_of_an_applet_is_saved_and_loaded`, `no_applet_has_more_input_ports_than_lanes` |
| 28aa | Demandé à l'usage : rien ne montrait que `RATIO` dépend de la ligne au-dessus, surtout sur la page d'une case ; un coude la rattache ; révisions de D-046 et D-new-shared-sources | `a_ratio_is_tied_to_the_line_over_it` ; scénarios `routing_clock`, `shared_cell` |
| 28ab | Demandé à l'usage : des sorties fixes pour `WEAVE` et `CATALYST`, sans réglage `OUT1`–`OUT4`. D'abord la limite : une app a jusqu'à douze sorties, lues par les autres qu'un jack leur reste ou non ; un niveau qu'aucun jack ne reçoit n'arrive plus à l'audio ; aucun réglage ne change ; protocole 23 ; révisions de D-046 et D-048 | `the_ports_of_every_applet_fit`, `a_port_past_the_lanes_is_heard_on_its_jack`, `a_level_no_jack_gets_prepares_no_sound`, `a_port_past_the_jacks_is_read_and_one_past_the_places_is_not`, `every_port_of_every_slot_has_a_code_of_its_own` (page web) ; `cargo xtask size` avant et après ; sur le module, `cargo probe stats` (`TESTING.md` 9.3v, pas 11) |
| 28ac | Demandé à l'usage : chaque signal de `WEAVE` et de `CATALYST` a sa sortie, sous son nom ; les réglages `OUT1`–`OUT4` disparaissent ; `WEAVE` : déclenchement, gate et accent de chaque voix (douze), quatre pages au lieu de cinq ; `CATALYST` : quatre voies, leurs accents et `LOOP` (neuf), deux pages au lieu de trois ; les quatre premières sorties sont celles de départ d'avant ; le format des patchs ne change pas, les démos sont converties ; révisions de D-058, D-066, D-068 et D-073 | `every_signal_of_every_voice_has_a_port_of_its_own`, `each_voice_is_heard_on_its_ports` (`WEAVE`), `every_signal_has_a_port_of_its_own`, `each_port_follows_its_signal`, `loop_resets_notes_on_prime_s_first_step` (`CATALYST`), `every_line_of_the_routing_page_comes_on_screen_ratios_included` avec douze sorties ; les démos jouent à l'identique ; sur le module, `TESTING.md` 9.3n, pas 1 et 8, et 9.3s, pas 4 et 5 |
| 28ad | Demandé à l'usage : les sorties de `CATALYST` groupées par voie, comme celles de `WEAVE` le sont par voix : `TRG1`, `ACC1`, `TRG2`, `ACC2`…, `LOOP` ; au départ, la première voie seule sur les jacks, `TRG1` sur A et `ACC1` sur B : une sortie peut commencer à `OFF` ; révisions de D-046 et D-068 | `every_signal_has_a_port_of_its_own`, `each_port_follows_its_signal` (`CATALYST`), `catalyst_starts_with_one_lane_on_the_jacks`, `a_port_that_starts_nowhere_leaves_its_jack_to_the_next` ; sur le module, `TESTING.md` 9.3s, pas 1 et 4 |
| 28ae | Demandé à l'usage : dans `GLOBAL`, la ligne `CLOCK & SHARED PARAMETERS` devient `CLOCK & PARAMETERS`, mieux proportionnée aux autres lignes ; la page qu'elle ouvre garde son titre ; les noms recommencent au même pixel que sur les autres pages ; révision de D-054 | scénario `global_page`, `every_name_fits_the_screen` ; sur le module, `TESTING.md` 9.3o, pas 1 |
| 28af | Demandé à l'usage : les démos du simulateur web `duet` et `acid-jam` retirées ; `ambient`, deux nappes et un souffle de bruit qui montent et retombent sans battue, et `electro`, le patch de l'utilisateur, gardées ; `groove` ajoutée, une batterie de trois `MORTAR` sur les quatre voix de `WEAVE`, chaque accent entendu à sa façon ; les démos, affaire d'inspiration du moment, ne sont testées que sur leur validité, plus sur ce qu'elles jouent ; les tests de `cargo xtask patches export` ne lisent plus de démo ; le journal ne nomme plus de démo (D-064, révisions provisoires de D-058 et D-073) | `every_demo_builds`, `a_demo_that_never_repeats_builds_as_its_file_has_it` sur un patch de `NOTES` fait dans le test, plus sur une démo, `an_exported_patch_builds_its_image_again` et `each_slot_gives_its_own_patch` sur des patchs faits dans le test ; dans la page, `TESTING.md` (`sim/?demo=ambient`, `sim/?demo=electro`, `sim/?demo=groove`) |

## Fichiers principaux

- Cœur : `crates/oc-core/src/modulation/{mod,pool,editor}.rs`, `apps/{mod,bus,wires,snapshot}.rs`, `routing.rs`,
  `global.rs`, `engine.rs`, `patch/mod.rs`, nouveau `shared/{mod,clock,cell,page}.rs`
- Hôte : `crates/oc-protocol/src/{lib,server}.rs`, `crates/oc-probe/src/{apps,patch}.rs`,
  `crates/oc-web/src/applets.rs`, `web/app.js`
- Applets : `RATCHET` ne lance plus de rafale depuis son sous-menu (guide mis à jour)

## Risques

- **Pile** : 4 112 o libres avant 28b. `Bus` est copié dans chaque `InputSnapshot` : relever
  `cargo xtask size` à chaque lot ; si la marge baisse trop, passer les sources partagées par
  référence.
- **ITCM** : 34 720 o libres avant 28b. Rester au-dessus du seuil d'alerte de 16 Kio.
- **Pool d'assignations** : 24 entrées, plus de sources donc plus d'usage. Gardé à 24, à revoir si `FULL` apparaît en
  jeu.
- **Autres lignes ouvertes** (#132 `CATALYST`, #109 `RECORDER`) : pas de recouvrement dans le code du routage.

## Hors périmètre

Slew, tirage ou suite à chaque TRIG, probabilité, swing, `CLK` ou une case sur un jack : rien n'y est fermé, voir la
feuille de route (« suites des sources partagées »).

## Vérification

1. `cargo xtask ci` à chaque lot.
2. `cargo run -p oc-sim` : `MELODY` et `WEAVE` sur `CLKx4`, `LENGTH` des deux sur `G1 = 16` ; tourner `G1` change les
   deux ensemble.
3. Simulateur : `ACIDITY` `GATE <- G2` (`ENV` sur `CLKx4`), `HOLD` change la longueur des notes ; `CONTOUR` `GATE <-
   1:EOC` boucle sur lui-même.
4. Simulateur : `CV1` figé par `TR2` dans `G3` (`S&H`) ne bouge `NOTE` qu'au front ; `CV1` ouvert par une `ENV`
   (`VCA`) ne bouge `CUTOFF` que pendant l'enveloppe.
5. Simulateur : depuis `CUTOFF` d'`ACIDITY`, créer une case `LFO`, la régler et revenir au sous-menu sans passer par
   `GLOBAL`.
6. Un patch enregistré avant ce travail se recharge et joue à l'identique.
7. Sur le module (`TESTING.md` 9.3v) : `CLK` suit une horloge sur `TR1` sans pas perdu ni doublé pendant 10 minutes ;
   `cargo probe stats` avec quatre apps et huit cases actives, tick sous 1 ms.
