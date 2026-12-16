# Étape 27 — applet `MORTAR` : une voix de percussion, la grosse caisse d'abord (D-new-mortar-applet)

## Objectif

Ajouter une applet de percussion, une voix par instance, l'instrument choisi par un réglage : la grosse caisse
(`KICK`) d'abord, en trois modèles, neuf depuis R1. D'autres instruments viendront sous le même sélecteur ; une seconde voix, sur un
second port, si la première convainc.

## Comportement

Le détail est dans le guide, `crates/oc-core/src/apps/mortar/README.md` ; les choix dans D-new-mortar-applet.

* **Entrées** : `TRIG` (`TR1`, son front montant frappe), `ACC` (`TR2`, haut à la frappe ou dans les 2 ms qui
  suivent : coup accentué). Aucune entrée CV assignée au départ.
* **Sortie** : `OUT` (audio, A au départ).
* **Réglages** : trois pages. `INSTR` (`KICK`), `MODEL` (`808`, `909`, `FM` ; puis, D-new-mortar-applet R1, `ACOUSTIC`, `HARD`, `BASS`, `LAYER`, `SIMMONS`, `RESONANT`), `NOTE` (celui d'`apps/common`, `G1`
  au départ), `LEVEL` ; `DECAY` (chute de 60 dB, 20 ms à 4 s), `SWEEP` (0 à 48 demi-tons au-dessus de `NOTE` à la
  frappe), `BEND` (constante de temps de la descente, 1 à 200 ms), `TONE` ; `CLICK`, `DRIVE`, `ACCENT`. Tous
  assignables sauf `INSTR` et `MODEL`.
* **Modèles** : `808`, un sinus, `TONE` un passe-bas sur toute la sortie, `CLICK` l'impulsion du trigger à travers
  lui ; `909`, le sinus saturé selon `TONE`, `CLICK` une salve de bruit ; `FM`, le sinus modulé en phase par un
  second au double de sa hauteur, indice selon `TONE` et tombant avec la descente, `CLICK` la même salve de bruit.
* **Frappe** : phase remise à zéro, enveloppes relancées ; l'ancienne sortie s'éteint en une milliseconde environ.
* **Écran** : barre de titre (`MORTAR`, la hauteur jouée), quatre lignes de réglages, le coup dessiné en bas par une
  copie de la voix, une tête de lecture sur le coup en cours (pleine s'il est accentué).

## Architecture

* `AppId::Mortar` (index 15), catégorie `SOUND` après `ENTROPIC` (`apps/mod.rs`, `fresh.rs`).
* `crates/oc-dsp/src/mortar/` : `mod.rs` (paramètres `Mortar`, `Hit`, `Model`, coefficients), `voice.rs`
  (`MortarVoice`), `tests.rs`.
* `crates/oc-core/src/apps/mortar/` : `dsp.rs` (réexport), `generator.rs` (`MortarGenerator`), `picture.rs` (le coup
  dessiné), `mod.rs` (l'applet), `tests.rs`, `README.md` (le guide).
* `Sound::Mortar` dans `apps/sound.rs`, `Params::mortar`.

## Lots

| Lot | Contenu | Fait quand |
|---|---|---|
| 27a | ADR D-new-mortar-applet, ce plan, `PLAN.md`, index `journal/README.md` | `journal/D-new-mortar-applet.md` indexé ; `cargo xtask adr check` passe |
| 27b | DSP `oc_dsp::mortar` : les trois modèles | tests unitaires qui passent (`crates/oc-dsp/src/mortar/tests.rs`) : `silent_until_the_first_strike`, `each_model_settles_on_the_note_s_pitch` (période mesurée à 2 % près après la descente), `the_sweep_starts_higher_and_falls`, `decay_falls_sixty_decibels` (niveau à `DECAY` sous −50 dB, à `DECAY / 3` au-dessus de −30 dB), `the_same_strike_does_not_start_again`, `a_strike_starts_on_a_zero_crossing`, `a_restrike_starts_the_hit_afresh`, `a_late_accent_raises_the_hit_without_a_step`, `a_retrigger_does_not_step` (écart entre deux échantillons borné à la frappe, sans `CLICK`), `an_unaccented_hit_is_lower`, `the_peak_stays_within_level` (chaque modèle, réglages au maximum), `click_adds_a_transient`, `tone_brightens_every_model`, `no_nan_at_the_ends` ; `cargo xtask ci` passe |
| 27c | `MortarApp`, générateur, `AppId::Mortar`, menu, guide, scénario `oc-sim`, `README.md` racine, `docs/agents/code-map.md`, `TESTING.md` 9.3u, banc `mortar_voice` | tests `Standalone` dans `mortar::tests` : `every_parameter_is_its_setting`, `every_value_fits_its_column`, `a_trig_strikes_the_voice`, `acc_accents_the_strike`, `the_picture_redraws_when_a_setting_changes`, `the_picture_shows_the_sweep`, `the_picture_completes_under_an_input_that_never_rests` ; `every_applet_comes_back_with_every_setting_moved` (`tests/patch.rs`) avec `MORTAR` ; `sound.rs` : `mortar_plays_its_hit` ; scénario `mortar` (`mortar_draws_a_kick`) et les scénarios qui traversent `SOUND` dans le menu ; `xtask/tests/applet_guides.rs` ; `cargo xtask ci` passe |
| 27d | Revue en contexte neuf (`docs/agents/review.md`) et corrections | revue consignée dans `docs/plan/avancement/etape-27.md`, chaque constat corrigé ou en réserve ; `cargo xtask ci` passe |
| 27f | À la demande de l'utilisateur (D-new-mortar-applet R1) : six modèles de plus, `ACOUSTIC`, `HARD`, `BASS`, `LAYER`, `SIMMONS`, `RESONANT` ; guide, `README.md`, `TESTING.md` 9.3u, banc | tests unitaires qui passent : `acoustic_s_overtones_are_inharmonic_and_fall_first`, `hard_folds_and_leans`, `bass_glides_from_the_pitch_still_sounding`, `layer_s_punch_sits_above_and_fades_first`, `simmons_closes_with_the_bend`, `resonant_s_restrike_adds_to_what_rings`, les tests communs sur les neuf modèles ; `every_value_fits_its_column` sur les neuf noms ; revue en contexte neuf consignée dans l'avancement |
| 27e | Essai sur le module (`TESTING.md` 9.3u) et clôture | 9.3u vérifié sur le module (`cargo probe stats` : `voice` sous 2 µs par `MORTAR`, boucle < 1 ms avec quatre `MORTAR` ; les neuf modèles écoutés, `SIMMONS` et `HARD` mesurés ; un accent sur `TR2` ; `CATALYST` qui frappe trois `MORTAR` ; quatre `MORTAR` dessinant sous un LFO, boucle < 1 ms), bilan dans `etape-27.md`, ce plan retiré, `PLAN.md` à ✅ |

## Réserves

* Non essayé sur le module (TESTING 9.3u).
* Une frappe atteint la voix au tick suivant (jusqu'à 1 ms, D-040) : à écouter avec `CATALYST` sur trois voix.
