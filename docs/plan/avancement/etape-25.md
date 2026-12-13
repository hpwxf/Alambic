# Avancement — étape 25 : applet `CONTOUR` (D-new-contour-envelope-applet, terminée le 2026-12-13)

Branche `contour-applet` (PR #116). Plan, retiré à la clôture : `git show dc6203b:docs/plan/etape-25-contour.md`.

## Bilan

**25** — `CONTOUR` (2026-12-12 → 12-13) : ✅ générateur d'enveloppes multi-modèles et modulateur CV, première applet de
la catégorie `MODULATION`. Neuf modèles (`ADSR`, `AD`, `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`,
`DOUBLE`), `SHAPE` continu dessiné à côté de sa valeur, `MODE` `GATE` / `SPAN` / `SYNC` (horloge sur `CLOCK` ou
`GATE`, mesurée jusqu'à 10 s, `SYNC` joué comme `GATE` tant qu'elle n'est pas calée), temps `ABS` ou `REL` (fractions
de la durée du mode), `RETRIG` `CONT` / `RESET` / `OFF`. Quatre sorties CV lisibles par les autres emplacements :
`ENV`, `INV`, `MOD` (VCA CV deux quadrants, ou le gate joué quand `IN` ne lit rien : un trig → gate) et `EOC`.
L'hôte lit les assignations sur les jacks avant la route de l'instance (D-046) et dit aux applets leurs voies CV
branchées (`Sourced`). FlexRAM passée à 10 / 6 (D-038 R-new-contour). Deux revues en contexte neuf, essai sur le module
bon.

## Fait

| Lot | Contenu | État |
|---|---|---|
| 25a | ADR D-new-contour-envelope-applet (`journal/D-new-contour-envelope-applet.md`), index `journal/README.md`, plan `etape-25-contour.md`, `PLAN.md` | ✅ |
| 25b | `oc_core::apps::contour::{engine, preview}` : 9 modèles (`ADSR`, `AD`, `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`, `CYCLE`, `STEP`, `DOUBLE`), courbe continue `SHAPE`, `MODE` `GATE`/`TRIG` (devenu `GATE`/`SPAN`/`SYNC`), `RETRIG` `CONT`/`RESET`/`OFF`, sorties `ENV`/`INV`/`MOD`/`EOC`, silhouette compressée en racine carrée et mise en évidence du segment ; 15 tests unitaires | ✅ |
| 25c | `ContourApp` (`mod.rs`, `view.rs`, `README.md`), catégorie `Category::Modulation` et `AppId::Contour` (index 13), 3 pages fixes / 16 paramètres CV, `CLOCK` avec repli sur `GATE` via `Tempo`, déclenchement manuel sur clic gauche, observables sonde (`ENV NOW`, `MOD NOW`, `PHASE`) ; 3 tests `Standalone`, 5 tests d'intégration (`tests/contour.rs`), scénarios `contour` et `contour_bounce` (+ mise à jour `app_menu_open`, `internal_clock`, `internal_routing`, `internal_routing_closed`), `README.md`, `docs/agents/code-map.md`, `TESTING.md` 9.3r | ✅ |
| 25d | Partage FlexRAM 10 / 6 (320 Kio ITCM / 192 Kio DTCM) dans `crates/oc-firmware/build.rs`, `crates/oc-firmware/MEMORY.md`, révision R-new-contour de D-038 et `journal/README.md` ; `cargo xtask ci` passe sans avertissement | ✅ |
| 25e | Revue en contexte neuf (sous-agent Claude Code, brief `docs/agents/review.md`, partie matérielle incluse) et corrections, ci-dessous | ✅ |
| 25f | Essai sur le module (`TESTING.md` 9.3r), bon (2026-12-13, par l'utilisateur) ; seconde revue en contexte neuf des changements venus après 25e, et ses suites, ci-dessous ; clôture | ✅ |

## Empreinte (`cargo xtask size`, 2026-12-13, branche `contour-applet`)

Sur `master` après PR #115, l'ajout de `CONTOUR` dépassait l'ITCM 8 / 8 (256 Kio) de 9 556 o alors que la DTCM
n'utilisait que 64,5 Kio. Rebasé sur `master` après D-038 R15 (le formatage des flottants de `core` retiré, environ
13 Kio d'ITCM rendus), `CONTOUR` lie en 8 / 8 mais n'y laisse que 3 500 o libres, sous l'avertissement de 16 Kio de
`text-itcm`. Après passage de `FLEXRAM_BANKS` à 10 ITCM / 6 DTCM (D-038 R-new-contour, renumérotée au rebase,
`__flexram_config 0xfffffaaa`) :

| | Valeur |
|---|---|
| `CONTOUR`, code estimé par ses symboles | 18 962 o (18,5 Kio), 41 fonctions |
| `CONTOUR`, état | 268 o (`Instance` inchangé à 608 o, `ENTROPIC` le plus gros) |
| `.text` (ITCM, 320 Kio) | avant le rebase : 0x42554 (271 700 o, 265,3 Kio), 55 980 o (54,7 Kio) libres ; rebasé sur D-038 R15, revue (25e) incluse : 0x3f29c (258 716 o, 252,7 Kio), 68 964 o (67,3 Kio) libres, `CONTOUR` 18 946 o |
| DTCM (192 Kio) | 66 056 o (64,5 Kio) utilisés ; 127,5 Kio libres |
| pile estimée | ≈ 12 184 o / 16 384 o (4 200 o libres) ; interruption audio inchangée à 520 o |
| taille flash chargeable (`xtask flash --dry-run`) | 363 772 o |

## Après la revue : `SHAPE` et son symbole

`CURVE` devient `SHAPE`, le nom que `RATCHET` donne déjà à sa courbe signée et le nom usuel de la courbe d'une
enveloppe. À côté de sa valeur, une petite attaque courbée comme le moteur la joue (`view::shape_icon`, `bend`),
comme `SUPERSAW` dessine sa forme d'onde à côté de son `SHAPE`. Tests : `it_rises_from_the_bottom_left_to_the_top_right_within_its_row`,
`it_bulges_up_when_exponential_and_sags_when_logarithmic` (`view.rs`), `shape_shows_its_curve_between_its_label_and_its_value`
(`mod.rs`). Aucun écran de référence ne montre la page 2 : rien à régénérer. Sur le module : `TESTING.md` 9.3r, point 1.

## Après la revue : `MODE` à trois états et `TIME ABS` / `REL`

`MODE` passe à `GATE` / `SPAN` / `SYNC` et remplace le couple `MODE` + `SYNC`, dont `SYNC` ne faisait rien sous
`GATE` sans que l'écran le dise. La ligne `SPAN` montre `-` sous `GATE`, une durée sous `SPAN`, un ratio `DIV` sous
`SYNC` ; sous `GATE`, elle et `TIME` gardent leur valeur et la sonde les dit inactives. `TIME REL`, sous `SPAN` et
`SYNC`, lit `ATTACK`, `DECAY`, `RELEASE`, `DELAY`, `HOLD` et `SURGE` en fraction de la durée du mode
(`SPAN × 2^((v − 1000)/100)`, 100 % là où `ABS` lit environ 1 s) : l'enveloppe suit l'horloge. La valeur reste en
octaves, donc la sonde, les entrées CV et les fichiers de patch ne changent pas (D-new-contour-envelope-applet). `PEAK 1` et `TIME 2` sont
devenus `BREAK` et `SURGE`. Tests : `it_starts_in_mode_gate_with_absolute_times_and_a_200_ms_span`,
`mode_has_three_states_and_the_row_below_shows_the_one_in_use`, `relative_times_are_fractions_of_span`,
`under_sync_relative_times_follow_the_clock` (`mod.rs`). Sur le module : `TESTING.md` 9.3r, point 2.

## Après la revue : le gate sur `MOD`

Quand `IN` ne lit rien (routé à `OFF`), `MOD` porte le gate joué à +5 V au lieu d'un `0 V` constant : l'entrée `GATE`
sous `MODE GATE`, la durée ouverte par un trigger sous `SPAN` et `SYNC` (un trig → gate), à partir de l'attaque pour
`DADSR`. Une instance n'a que quatre voies et les quatre servent ; seul `IN × ENV` en même temps que le gate sur des
jacks est perdu, qu'une seconde instance rend. `App::set_sourced` dit désormais aussi les voies CV (`Sourced`). Tests :
`the_gate_output_is_the_gate_played` (`engine.rs`), `mod_carries_the_gate_played_while_in_reads_nothing`
(`tests/contour.rs`). Sur le module : `TESTING.md` 9.3r, point 4.

## Seconde revue (après 25e)

Relue le 2026-12-13 par un contexte neuf (sous-agent Claude Code, brief `docs/agents/review.md`), sur `3225641..26ba4e6`
(`SHAPE`, `BREAK` / `SURGE`, `MODE` à trois états, `TIME ABS` / `REL`, `RETRIG OFF`, le gate sur `MOD`, `Sourced`,
numérotation). Rien de bloquant. Constats et suites :

* **`README.md` racine** : `LOCK` et `MOD` sans le gate ; corrigé ;
* **`SYNC` sans tempo** : `Tempo` oubliait le rythme après 2 s sans front (30 BPM) et `SYNC` jouait alors le `SPAN`
  libre, caché derrière `DIV`. `CONTOUR` mesure désormais jusqu'à 10 s (`Tempo::with_max_period`), sous tout `MODE`
  (passer en `SYNC` horloge lancée le trouve calé), et joue comme `GATE` tant qu'il n'a pas de rythme ; tests
  `sync_plays_as_gate_until_the_clock_is_measured`, `the_tempo_is_measured_under_gate_too_and_up_to_10_s` ;
* **pourcentage `REL` affiché avant la borne 1 ms – 10 s** : l'écran montre la fraction jouée, la valeur réglée
  gardée (borner la plage selon `SPAN`, qui bouge, l'écraserait) ; test
  `a_relative_time_shows_what_plays_within_the_bounds` ;
* **`SPAN` inactif pour la sonde sous `SYNC` alors que son entrée CV agit** : voulu, l'entrée de la ligne agit sur la
  face montrée ; écrit dans le guide et à `param_active` ;
* **premier cas de `relative_times_are_fractions_of_span` sans portée** (à `SPAN` 1 s, `ABS` et `REL` lisent pareil) :
  il part de 256 ms ;
* **test des valeurs par défaut partiel** : il nomme les 21 ;
* **noms d'avant** (test du retrigger, `code-map.md`, doc de `tell_inputs`, nombres de tests) : corrigés ;
* **`DADSR` redéclenché sous `SPAN` / `SYNC`** : chaque front relançait `DELAY`, le gate sur `MOD` retombait et des
  triggers plus serrés que `DELAY` n'ouvraient jamais l'enveloppe. Sous `CONT`, elle n'attend plus son délai une
  seconde fois ; `RESET` l'attend ; test `a_continued_retrigger_on_dadsr_does_not_wait_its_delay_again`.

## Revue (25e)

Relue le 2026-12-12 par un contexte neuf (sous-agent Claude Code, sans part au lot), sur `7f29202`, `86c857a` et
`cd43b37`. Constats et suites :

* **assignation sur `CV1` sans effet** (bloquant) : l'hôte lisait la réserve d'assignations sur l'entrée déjà passée
  par la route de l'instance, où le port `IN` (à `OFF`) remplaçait `CV1`. Le pool lit désormais les jacks avant la
  route, comme D-046 le prévoyait (`AppHost::update_with_memory`) ; test
  `an_assignment_reads_its_jack_whatever_the_in_port_is_routed_to` ;
* **attaque coupée par une gate courte** en `MODE GATE` (`AD`, `STEP`, `DUCK`, `DOUBLE` : 945 mV au lieu de 5 V pour
  50 ms d'attaque et 5 ms de gate) : l'attaque va désormais au bout, la gate ne fait que prolonger le maintien, comme
  `VACTROL` ; test `a_short_gate_lets_the_attack_complete`, guide mis à jour ;
* **gate manuelle lue sur l'état brut du bouton** : lue sur l'état anti-rebond (`buttons.held`) ; test
  `a_contact_bounce_fires_no_manual_gate` ;
* **guide et plan faux** sur les réglages par modèle : ils sont communs aux modèles (D-new-contour-envelope-applet), corrigé ;
* **`RETRIG CONT` sur `BOUNCE`** repartait de 0 V : la première arche part du niveau courant ; test
  `a_continued_retrigger_on_bounce_starts_from_the_current_level` ;
* **test des silhouettes sans portée** (l'écran différait par le texte de `MODEL`) : il compare désormais les courbes
  deux à deux ;
* **D-038 R-new-contour** (R15 avant le rebase) : champ 4 mis à jour, options écartées ajoutées ; mesures versées dans `budget-memoire.md` ;
* **historique** : `7f29202` seul ne liait pas le firmware (l'ITCM 8 / 8 débordait), R-new-contour ne venant qu'après. Ordre
  gardé, choix de l'auteur : ce commit montre pourquoi la part d'ITCM devait grandir. Après le rebase sur D-038 R15,
  il lie, avec l'avertissement `text-itcm` (3 500 o libres) ;
* **suivi** : la branche n'était pas inscrite dans la table « En cours » de `PLAN.md` sur `master` ; sans objet depuis D-001 R8, qui a retiré cette table (les lignes se lisent dans les branches et les PR).

## Tests

* `crates/oc-core/src/apps/contour/` : 33 tests unitaires (16 moteur `engine.rs`, 3 aperçu `preview.rs`, 2 symbole
  `view.rs`, 12 `Standalone` `mod.rs`), dont 3 ajoutés par la revue (25e) et 4 par la seconde.
* `crates/oc-core/tests/contour.rs` : 7 tests d'intégration (assignation sur `CV1` quelle que soit la route de `IN`, sorties `ENV`/`INV`/`MOD`/`EOC` et VCA CV deux quadrants
  signé, VCA audio interne `1:ENV` → `SUPERSAW:LEVEL`, chaînage `1:EOC` → `2:GATE`, `CLOCK` prioritaire sur `GATE` sous
  `MODE SYNC`, courbes distinctes deux à deux et observables des 9 modèles, le gate sur `MOD` quand `IN` ne lit rien).
* `crates/oc-sim/tests/scenarios/` : `contour.scn` et `contour_bounce.scn` (42 scénarios au total), plus adaptation des
  scénarios de navigation arrière dans le menu (`internal_clock`, `internal_routing`, `internal_routing_closed`) et
  `app_menu_open.screen`.
* `cargo xtask ci` : passe intégralement (`fmt`, `deps`, `clippy` hôte / ARM / wasm32, tous les tests dont
  `xtask/tests/applet_guides.rs`, `build`, `size`, `hex`, `flash --dry-run`, `bench --no-run`).

## Réserves

* Les suites de la seconde revue (`SYNC` joué comme `GATE` sans tempo, mesure jusqu'à 10 s, pourcentage affiché après
  la borne, `DADSR` sous `CONT`) sont venues après l'essai sur le module.
* Revue, plausible, non confirmé : la pression qui ferme une autre page (`ButtonReader::swallow` ne retient que les
  taps et appuis longs) peut aussi ouvrir une gate manuelle tant que le bouton reste enfoncé.
* Revue, au choix de l'auteur : `Config` garde des `u32` bruts (`*_us`) et des pour-mille `u16` plutôt que des
  types nommés ; `RETRIG OFF` en `MODE GATE` ignore une gate legato appuyée pendant le release (documenté) ; le champ 3 de
  D-new-contour-envelope-applet porte des détails d'usage (pages, écran) qui relèvent du guide ; `CONTOUR` est l'applet la plus lourde en
  `.text` (18 962 o, devant `ENTROPIC` 16 220 o).
* Rack : non recompilé ni écouté ici.
