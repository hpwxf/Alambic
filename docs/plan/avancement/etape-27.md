# Avancement — étape 27 : applet `MORTAR` (D-072, terminée le 2026-12-21)

Branche `mortar`. Plan, retiré à la clôture : `git show 584739ea:docs/plan/etape-27-mortar.md`.

## Bilan

**27** — `MORTAR` (2026-12-16 → 12-21) : ✅ applet de percussion dans `SOUND`, une voix par instance, l'instrument
choisi par `INSTR` : la grosse caisse (`KICK`) en neuf modèles, `808`, `909`, `FM`, puis `ACOUSTIC`, `HARD`, `BASS`,
`LAYER`, `SIMMONS` et `RESONANT` (D-072 R1). `TRIG` frappe, `ACC` accentue (haut à la frappe ou dans les 2 ms qui
suivent) ; onze réglages sur trois pages, tous assignables sauf `INSTR` et `MODEL`. Voix dans `oc_dsp::mortar`, ses
coefficients préparés à chaque changement : une frappe repart à zéro, l'ancienne sortie s'éteint en une
milliseconde, gain et niveau glissent au lieu de sauter ; la frappe 0 ne frappe rien, si bien qu'un patch chargé ne
fait pas frapper. Le coup dessiné sous les réglages par une copie de la voix, une tête de lecture dessus, chaque
dessin terminé avant le suivant. Trois revues en contexte neuf ; essai sur le module (`TESTING.md` 9.3u) bon.

## Fait

| Lot | Contenu | État |
|---|---|---|
| 27a | ADR `D-072`, index `journal/README.md`, plan `etape-27-mortar.md`, `PLAN.md` | ✅ |
| 27b | `oc_dsp::mortar` : paramètres, coefficients préparés par `Setup::new`, voix `MortarVoice` (modèles `808`, `909`, `FM`) ; 14 tests unitaires | ✅ |
| 27c | `MortarApp` (onze réglages sur trois pages, `TRIG`, `ACC`, dessin du coup et tête de lecture), `MortarGenerator` cinquième variante de `Sound`, `AppId::Mortar` dans `SOUND` ; 12 tests `Standalone`, test `mortar_plays_its_hit` (`sound.rs`), scénario `mortar` ; 11 scénarios recalés d'un appui de `down` (écrans inchangés), tests du menu et de `tui.rs` ; banc `voice/mortar_*` ; `README.md`, `docs/agents/code-map.md`, `TESTING.md` 9.3u, guide | ✅ |
| 27d | Revue en contexte neuf, ci-dessous, et corrections | ✅ |
| 27f | À la demande de l'utilisateur (D-072 R1) : six modèles de plus, `ACOUSTIC` (trois modes de membrane), `HARD` (sinus replié puis saturé hors de son centre), `BASS` (glisse depuis la hauteur qui sonne encore), `LAYER` (attaque au-dessus d'une sub), `SIMMONS` (sinus et bruit sous un passe-bas qui retombe), `RESONANT` (résonateur en cercle magique, une frappe s'ajoute à ce qui sonne) ; 9 tests propres (dont 3 ajoutés par la revue 27f, vus échouer avant leur correction), les 6 premiers vus échouer sur des modèles bouchons qui jouaient comme `808`, les tests communs étendus aux neuf (refrappe à neuf hors `BASS` et `RESONANT`, saut jugé contre la pente du coup et l'extinction de la queue) ; test de place des valeurs mesuré en pixels sur les neuf noms (vu échouer sur un nom trop long) ; banc, guide, `README.md`, `TESTING.md` 9.3u | ✅ |
| 27e | Essai sur le module (`TESTING.md` 9.3u), bon (2026-12-21, par l'utilisateur) ; clôture | ✅ |

Les tests de 27b et 27c ont été écrits avec le code, pas avant : ils n'ont pas été vus échouer d'abord. Ceux ajoutés
par la revue (`the_same_strike_does_not_start_again` réécrit, `a_restrike_starts_the_hit_afresh`,
`a_late_accent_raises_the_hit_without_a_step`, `the_picture_completes_under_an_input_that_never_rests`) ont été vus
échouer, code muté : frappe toujours relancée, phase ou sweep non remis à zéro, gain sans glissement, dessin relancé
à chaque mouvement.

## Empreinte (`cargo xtask size`, 2026-12-16)

| | Valeur |
|---|---|
| `.text` (ITCM, 320 Kio) | 275 688 o, 51 992 o (50,8 Kio) libres ; `master` : 265 480 o, soit +10 208 o (DSP et applet ; la voix est compilée deux fois, dans `oc-realtime` pour l'interruption et dans `oc-dsp` pour le dessin) |
| `MortarApp` | 512 o (`Instance` inchangé, 624 o, fixé par `ENTROPIC`) |
| `SoundSetup`, `SoundState` | 120 o, 196 o (inchangés) |
| `.data`, `.bss`, DTCM | 10 272 o, 25 952 o, 54 624 o (inchangés) |
| Pile estimée | ≈ 12 152 o sur 16 384 (inchangée) |

Banc sur l'hôte (Apple silicon, `--quick`) : un échantillon jusqu'aux codes du DAC 36 ns (`808`), 42 ns (`909`),
44 ns (`FM`) ; `mortar_setup` 41 ns ; `mortar_update_drawing` 3,8 µs après la revue (6,5 µs avant ; `entropic_update`
1,6 µs). Sur le module : 9.3u, lot 27e.

Empreinte 27f (avant les corrections de la revue) : `.text` 281 588 o, 46 092 o (45,0 Kio) libres, soit +5 900 o pour
les six modèles ; pile estimée ≈ 12 168 o (gestionnaires 776 o au lieu de 760, la voix plus grande) ; `.data`
10 304 o (+32 o), `.bss` et DTCM (54 624 o) inchangés ; `MortarVoice` 200 o, `Coefficients` 116 o sur l'hôte. Après les corrections : `.text` 281 724 o, 45 956 o (44,9 Kio)
libres ; pile ≈ 12 112 o (gestionnaires 720 o) ; `.data` 10 320 o ; plus aucun appel à `__aeabi_f2lz` dans l'image.
Après la remontée d'`ACOUSTIC` et `LAYER` (le genou partagé) : `.text` 281 636 o, 46 044 o (45,0 Kio) libres ; pile
≈ 12 168 o (gestionnaires 776 o) ; `.data` 10 304 o.
Rebasée sur `origin/master` (économiseur d'écran et cache de rendu, 2026-12-18), après la revue qui suit : `.text`
293 300 o, 34 380 o (33,6 Kio) libres ; `MORTAR` 11,7 Kio de code estimés, état 584 o, `Instance` 608 o (le plus grand
reste `ENTROPIC`) ; pile ≈ 12 216 o ; `.data` 10 304 o.

Banc 27f (hôte, `--quick`), un échantillon jusqu'aux codes du DAC : `ACOUSTIC` 42 ns, `HARD` 52 ns, `BASS` 43 ns,
`LAYER` 42 ns, `SIMMONS` 66 ns (trois `exp2`), `RESONANT` 46 ns ; `808` 37 ns, `909` 44 ns, `FM` 46 ns.

## Revue 27d (2026-12-16)

Sous-agent Claude Code en contexte neuf, brief `docs/agents/review.md`, sur le diff non commité de la ligne contre
`master` ; partie matérielle appliquée (un générateur que l'interruption audio exécute, le budget mémoire). Constats et
suites :

1. Bloquant : `the_same_strike_does_not_start_again` ne pouvait pas échouer (la queue d'une frappe relancée rend
   exactement le dernier échantillon). Corrigé : la voix comparée à une copie non touchée sur 50 ms.
2. Bloquant : le dessin exécutait la voix dans `oc-core`, compilé pour la taille, 384 échantillons par tick.
   Corrigé : `MortarVoice::extremes` dans `oc-dsp` (`#[inline(never)]`, à l'optimisation 3), 256 échantillons par
   tick ; 3,8 µs sur l'hôte au lieu de 6,5 µs.
3. Le dessin repartait de zéro à chaque mouvement d'un réglage joué : sous un LFO ou le bruit d'un CV, jamais
   terminé, et coûteux à chaque tick. Corrigé : un dessin en cours est terminé avant de prendre les réglages qui ont
   bougé ; test `the_picture_completes_under_an_input_that_never_rests` ; ADR et guide.
4. Rien ne vérifiait qu'une refrappe remet phase et enveloppes à zéro. Corrigé : test
   `a_restrike_starts_the_hit_afresh` (les trois modèles, une voix qui sonne encore contre une voix neuve).
5. `TESTING.md` 9.3u et le lot 27e demandaient cinq instances (`CATALYST` et quatre `MORTAR`) pour quatre
   emplacements. Corrigé : trois `MORTAR`, les sorties de `CATALYST` routées `OFF`.
6. L'étape de coût ne mesurait pas le dessin continu. Corrigé : quatre `MORTAR`, un LFO sur `TONE` de chacun.
7. Le modulateur de `FM` à deux fois un pas borné à 0,45 tour dépassait Nyquist. Corrigé : son pas borné à part ;
   commentaire faux corrigé.
8. « No division » par échantillon : faux, `tanh` divise (une fois, deux sous `909`). Corrigé dans l'ADR et le
   module.
9. Un `ACC` lu un tick après sa frappe changeait le gain d'un coup, une marche à 1 ms du début du coup. Corrigé : le
   niveau glisse (τ 0,3 ms) ; test `a_late_accent_raises_the_hit_without_a_step`.
10. Une voix qui a frappé, rendue à un nouveau `MORTAR` (strike 0), peut jouer un coup non voulu au rechargement d'un
    patch ou au choix de l'applet. Non vérifié ; même motif qu'`ENTROPIC` et `ACIDITY` : réserve.
11. Le dessin arrondissait les creux un pixel plus court que les bosses. Corrigé (arrondi sur la valeur absolue) ;
    écran `mortar` régénéré, seuls les creux changent.
12. Doc manquante de `shape_norm`, `drive_norm` ; test `sound.rs` nommé autrement que dans le plan. Corrigés.

## Revue 27f (2026-12-16)

Sous-agent Claude Code en contexte neuf, brief `docs/agents/review.md`, sur le lot 27f seul ; partie matérielle
appliquée (désassemblage de l'image compris). Constats et suites :

1. Sous `RESONANT`, une frappe posait le gain d'un coup sur ce qui sonne encore : une frappe non accentuée après une
   accentuée, `ACCENT` 100 %, faisait une marche de 0,41 de la crête. Corrigé : `RESONANT` frappé sur lui-même laisse
   glisser le gain ; test `resonant_s_plain_restrike_after_an_accent_does_not_step`.
2. `BASS` partait `SWEEP` au-dessus de la hauteur en cours, balayage compris : un roulement montait (de 2 à 4,4
   octaves en seize frappes). Corrigé : depuis la note frappée, `log2` préparé dans `Coefficients` (plus de `log2`
   dans l'interruption) ; test `a_bass_roll_does_not_climb`.
3. Une frappe qui passe un autre modèle à `RESONANT` coupait l'ancien coup d'un échantillon à l'autre. Corrigé : la
   queue s'éteint comme ailleurs, le résonateur part de zéro ; test
   `a_strike_that_turns_to_resonant_fades_the_last_hit`. Un changement de `MODEL` en plein coup, sans frappe, saute
   encore, pour tous les modèles : réserve.
4. Le repli de `HARD` convertissait en `i64` à chaque échantillon : un appel à `__aeabi_f2lz`. Corrigé : un seizième
   de tour en `i32`, décalé de deux bits.
5. L'ADR et le module décrivaient le coût par échantillon des trois premiers modèles. Corrigés.
6. Le guide disait que `BASS` part de la hauteur qui sonne ; il part `SWEEP` au-dessus de la note frappée. Corrigé.
7. `TESTING.md` 9.3u ne mesurait que `808`. Corrigé : `SIMMONS` et `HARD`, les plus coûteux.
8. Le plan parlait encore de trois modèles. Corrigé.
9. `.data` notée inchangée : +32 o. Corrigé ci-dessus.
10. `ACOUSTIC` et `LAYER` baissaient leur queue pour faire place à leurs partiels (−9 dB et −5 dB). Corrigé ensuite à
    la demande de l'utilisateur : le corps à plein niveau, la somme arrondie au-dessus du genou de `RESONANT`
    (linéaire jusqu'à 0,7) ; test `acoustic_and_layer_ring_on_at_full_level`, vu échouer (0,37 de la queue de
    `808`) ; RMS des sons de démonstration 8,8 → 17,3 % (`ACOUSTIC`), 15,2 → 25,3 % (`LAYER`).
11. La racine de la normalisation de `RESONANT` faisait 24 divisions à chaque préparation. Corrigé :
    `exp2(log2(x) / 2)`.
12. La comparaison de `start` à chaque frappe, dans l'interruption : dans les règles de D-039 ; les `log2` retirés
    (point 2).

## Revue après le rebase (2026-12-18)

Revue en contexte neuf (sous-agent, `docs/agents/review.md`, `AGENTS.md`, le plan d'étape) de toute la ligne, rebasée
sur `origin/master` (économiseur d'écran, D-070, et cache de rendu, D-071). Constats et suites :

1. Charger un patch faisait frapper chaque `MORTAR` posé sur une voix qui avait joué : le nouvel applet publie la
   frappe 0, différente du compte de la voix (point 10 de la revue 27d, vérifié). Corrigé : la frappe 0 ne frappe
   rien, la voix y recale son compte, le compte de l'applet la saute ; tests `a_strike_of_zero_starts_nothing`,
   `the_strike_count_skips_zero`, vus échouer ; `TESTING.md` 9.3u, étape 7. `ACIDITY` et `ENTROPIC` ont le même
   motif : réserve dans la feuille de route.
2. `LEVEL` sous une CV changeait par marche à chaque tick, l'ADR le disant glisser. Corrigé : l'amplitude glisse
   comme le gain (τ 0,3 ms), sauf au départ d'un coup dans le silence ; test `a_level_moved_during_a_hit_glides`,
   vu échouer.
3. `MORTAR` absent du test des listes paginées (D-069). Ajouté (`mortar_stops_at_both_ends`), passe.
4. Commentaire d'`AppId::Mortar` resté à « three models ». Corrigé.
5. `RESONANT` frappé sur lui-même coupait la traîne encore en fondu d'un autre modèle. Corrigé ; test
   `resonant_struck_over_itself_keeps_a_tail_still_fading`, vu échouer.
6. Pas d'échantillons de référence. Ajouté : `mortar_plays_the_same_samples` (`tests/voice_samples.rs`), les neuf
   modèles, accent, `LEVEL` déplacé.
7. « strike » du glossaire restait celui d'`ACIDITY`. Élargi.
8. L'économiseur d'écran non mesuré avec quatre `MORTAR` qui dessinent. Ajouté à 9.3u, étape 6.

ADR : R2.

## Réserves

* Une frappe atteint la voix au tick suivant (jusqu'à 1 ms, D-040) : réserve levée par l'essai 27e, dont l'étape 5 de
  `TESTING.md` 9.3u fait frapper trois `MORTAR` par `CATALYST`, en mesure avec l'horloge.
* Un changement de `MODEL` en plein coup, sans frappe, fait sauter la sortie (revue 27f, point 3).
