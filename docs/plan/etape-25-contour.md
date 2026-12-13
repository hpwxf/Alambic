# Étape 25 — applet `CONTOUR` : générateur d'enveloppes multi-modèles et modulateur CV (D-new-contour-envelope-applet)

## Objectif

Ajouter une applet dédiée à la génération d'enveloppes multi-modèles doublée d'un modulateur CV deux quadrants, dans
une nouvelle catégorie `MODULATION` du menu des applets. Grâce au routage interne (D-048), son enveloppe principale
pilote sans câble le paramètre `LEVEL` (ou `CUTOFF`, `SHAPE`, `DETUNE`…) d'une autre applet pour jouer le rôle de VCA
audio interne, tandis que son port `MOD` multiplie directement une entrée CV (unipolaire ou bipolaire) par
l'enveloppe.

## Comportement

**Ports.** Trois entrées et quatre sorties `PortSignal::Cv`, toutes lisibles en routage interne (D-048) :

* entrées : `GATE` (`TR1` par défaut, `Rest::Low`), `CLOCK` (`OFF` par défaut, `Rest::Low` ; source d'horloge pour
  `MODE SYNC`, avec repli automatique sur la cadence de `GATE` quand `CLOCK` est `OFF`), `IN` (`OFF` par défaut, signal
  CV modulé sur `MOD`) ;
* sorties : `ENV` (`A`, `0` à `LEVEL`, `5,0 V` par défaut), `INV` (`B`, `LEVEL - ENV`), `MOD` (`C`, VCA CV deux
  quadrants `IN × env_norm × (LEVEL / 5 V)` ; si `IN` est `OFF`, le gate joué à `+5 V`), `EOC` (`D`, impulsion trigger `+5 V` de `5 ms`
  en fin de cycle).

**Neuf modèles (`MODEL`).** Les réglages sont communs aux modèles (`ATTACK` réglé sur `ADSR` vaut aussi pour `CYCLE`, D-new-contour-envelope-applet) :

* `ADSR` (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`) ;
* `AD` (`ATTACK`, `HOLD`, `DECAY` — maintient au sommet en mode `GATE`, façon ASR) ;
* `DADSR` (`DELAY`, `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE` — annule silencieusement sans `EOC` si `GATE` retombe
  pendant `DELAY`) ;
* `VACTROL` (`STRIKE`, `DECAY`, `RING` — attaque non linéaire et déclin à deux constantes de temps ; maintient
  l'excitation tant que `GATE` est haut) ;
* `DUCK` (`DEPTH`, `ATTACK`, `RELEASE` — repose au sommet et plonge de `DEPTH`) ;
* `BOUNCE` (`DECAY`, `GRAVITY`, `COUNT` — 1 à 16 rebonds décroissants, `GRAVITY` > 50 % accélère) ;
* `CYCLE` (`ATTACK`, `DECAY`, `COUNT` — 1 à 16 cycles ou `INF` tant que `GATE`/`SPAN` est actif) ;
* `STEP` (`ATTACK`, `HOLD`, `DECAY`, `COUNT` — quantifié sur 2 à 16 paliers) ;
* `DOUBLE` (`ATTACK`, `BREAK`, `SURGE`, `DECAY` — double sommet).

**Déclenchement, courbe et réglages transversaux.**

* Trois pages fixes de quatre lignes au plus : page 1 (`MODEL` + 3 premiers réglages), page 2 (réglages restants du
  modèle, `SHAPE` de −100 % logarithmique à +100 % exponentiel, une petite attaque ainsi courbée dessinée à côté, `LEVEL` de `0,0` à `5,0 V`), page 3 (`MODE` `GATE` /
  `SPAN` / `SYNC`, la ligne `SPAN` qui montre `-`, `1 ms`–`10 s` ou un ratio `/16`–`X8` sur `Tempo` selon le mode,
  `TIME` `ABS` / `REL` (durées en fraction de `SPAN` sous `SPAN` et `SYNC`), `RETRIG` `CONT` / `RESET` / `OFF`).
* Les seize paramètres numériques sont assignables par CV (`MAX_SLOTS = 16`), aucun actif au démarrage.
* Maintenir le bouton de l'encodeur gauche déclenche un gate (ou un trigger sous `MODE SPAN` ou `SYNC`) à la main.
* Sonde : paramètres par nom d'écran (`SPAN` actif sous `MODE SPAN`, `DIV` sous `SYNC`, `TIME` sous les deux) et trois observables (`ENV NOW`, `MOD NOW`, `PHASE`).

**Écran.** Barre de titre (`CONTOUR`, + tempo en BPM sous `MODE SYNC` une fois accroché), quatre lignes de réglages
(`y = 8..40`), puis bande graphique `128 × 24 px` (`y = 40..64`) : silhouette complète du modèle (compression
temporelle en racine carrée), segment du réglage sélectionné épaissi et souligné, curseur vivant (`playhead`) et
témoins compacts `GATE` / bargraphe `ENV` / `EOC` à droite.

## Architecture

* Nouvelle catégorie `Category::Modulation` (`"MODULATION"`) et `AppId::Contour` (index 13) dans
  `crates/oc-core/src/apps/mod.rs` et `fresh.rs`.
* Moteur 1 kHz (`engine.rs`), échantillonnage de l'aperçu (`preview.rs`) et vue (`view.rs`) dans
  `crates/oc-core/src/apps/contour/` (`oc-core`, compilé à `opt-level = "s"` pour ménager l'ITCM, D-038), en `f32`
  via `oc_dsp::approx::{exp2, log2}` aux bords entiers (millivolts / microsecondes, D-039).
* Sorties publiées via `BasicParams::levels` (aucun nouveau variant dans `Sound`, coût nul dans l'interruption audio).
* Partage FlexRAM porté de 8 / 8 à 10 / 6 (320 Kio ITCM / 192 Kio DTCM) dans `crates/oc-firmware/build.rs` (D-038 R-new-contour)
  après dépassement de l'ITCM 8 / 8 au rebase sur `master`.

## Lots

| Lot | Contenu | Fait quand |
|---|---|---|
| 25a | ADR D-new-contour-envelope-applet, ce plan, `PLAN.md`, index `journal/README.md` | `journal/D-new-contour-envelope-applet.md` indexé dans `journal/README.md`, plan `etape-25-contour.md` et `PLAN.md` à jour |
| 25b | Moteur d'enveloppe (`engine.rs`, 9 modèles, `SHAPE`, `MODE`, `RETRIG`, `MOD`, `INV`, `EOC`) et aperçu (`preview.rs`) | 15 tests unitaires dans `contour::engine` et `contour::preview` (`bend_endpoints_and_monotonicity`, `adsr_gate_lifecycle_and_eoc`, `adsr_trig_mode_holds_for_span`, `retrig_modes_continue_reset_and_lock`, `dadsr_cancels_silently_if_gate_drops_during_delay`, `vactrol_holds_on_gate_and_rings_with_dual_tail`, `duck_rests_high_and_dips_by_depth`, `bounce_produces_multiple_arches_then_eoc`, `cycle_finite_and_infinite_counts`, `step_quantises_to_discrete_levels`, `double_reaches_its_break_then_surges_then_decays`, `two_quadrant_vca_preserves_sign_and_scales_with_level`, `every_model_produces_a_valid_silhouette`, `adsr_highlight_follows_selected_stage`, `level_scales_silhouette_height`) passent |
| 25c | `ContourApp` (`mod.rs`, `view.rs`, `README.md`), `Category::Modulation`, `AppId::Contour`, menu, scénarios `oc-sim`, `README.md`, `docs/agents/code-map.md`, `TESTING.md` 9.3r | 3 tests `Standalone` dans `contour::mod` (`every_assignable_setting_matches_its_slot_rank`, `manual_left_encoder_triggers_envelope`, `synced_span_follows_clock_period_and_falls_back_to_gate`), 5 tests d'intégration dans `crates/oc-core/tests/contour.rs` (`env_inv_mod_and_eoc_outputs_and_two_quadrant_vca`, `internal_routing_drives_supersaw_level_as_internal_vca`, `chaining_two_contours_via_eoc_to_gate_works_without_cables`, `clock_port_overrides_gate_for_synced_span`, `all_nine_models_render_distinct_silhouettes_and_expose_observables`), `xtask/tests/applet_guides.rs` et scénarios `contour` / `contour_bounce` + menu/routage passent |
| 25d | Partage FlexRAM 10 / 6 (320 Kio ITCM / 192 Kio DTCM) dans `crates/oc-firmware/build.rs`, `MEMORY.md`, D-038 R-new-contour | `cargo xtask ci` passe sans avertissement (`flexram-banks`, `text-itcm` ≥ 16 Kio libres, `dtcm-budget`, `stack-depth`) |
| 25e | Revue en contexte neuf (`docs/agents/review.md`, y compris la partie matérielle pour D-038 R-new-contour) et corrections | Revue consignée dans `docs/plan/avancement/etape-25.md` ; tests qui passent : `an_assignment_reads_its_jack_whatever_the_in_port_is_routed_to` (`tests/contour.rs` : une assignation sur `CV1` lit le jack, `IN` à `OFF`), `a_short_gate_lets_the_attack_complete` (`engine.rs` : `AD`, `STEP`, `DUCK`, `DOUBLE` vont au bout de l'attaque sous une gate de 5 ms), `a_contact_bounce_fires_no_manual_gate` (`mod.rs` : un rebond du bouton gauche ne déclenche rien), `a_continued_retrigger_on_bounce_starts_from_the_current_level` (`engine.rs`), `all_nine_models_render_distinct_silhouettes_and_expose_observables` comparant les courbes ; `cargo xtask ci` passe |
| 25f | Essai sur le module (`TESTING.md` 9.3r) et clôture de l'étape 25 | `TESTING.md` 9.3r vérifié sur le module (`cargo probe stats` boucle < 1 ms, `audio` inchangé, les 9 modèles, `VACTROL` sous `GATE`, VCA interne et chaînage `EOC`), bilan et mesures consignés dans `etape-25.md`, ce plan retiré, `PLAN.md` à ✅ |

## Réserves

* Non encore essayé sur le module (TESTING 9.3r).
* Ressenti de `VACTROL` maintenu sous `GATE` à valider sur le module (peut être révisé en percussion pure si l'essai
  le demande, D-new-contour-envelope-applet § 5).
* Enveloppe calculée à 1 kHz : vérifier à l'oreille sur le module l'absence de bruit de pas gênant lors d'attaques ou
  déclins très courts (< 5 ms) routés sur le `LEVEL` d'un oscillateur.
* Pas de *self-patching* au sein d'une même instance (`1:EOC` → `1:GATE` bloqué par D-048) ; le chaînage entre deux
  instances (`1:EOC` → `2:GATE`) fonctionne dès maintenant.
* Rack : non recompilé ni écouté ici.
