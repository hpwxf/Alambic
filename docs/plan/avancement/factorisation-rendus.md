# Factorisation des rendus (avancement, 2026-12-18)

Travail hors étape, sur la branche `render-factor`, partie de `rhythm-trig` (`4276e95`), rebasée ensuite sur
`origin/master` (`e9657a1`, qui porte `weave-lean`, le cache de rendu de D-071, `MORTAR` et les titres
proportionnels). But : moins d'ITCM, sans changer ce que les applets affichent ou jouent, chaque crate gardant son
niveau d'optimisation. Décision : révision `R-new-rows` de D-052. Valeurs mesurées sur un module : indicatives.

## Place

`.text` mesuré par `cargo xtask build` puis `cargo xtask size`, commit après commit, sur `e9657a1`.

| Commit | Changement | `.text` (o) | Écart |
|---|---|---|---|
| `e9657a1` | base, `origin/master` | 302 196 | |
| `de224a6` | aperçu de `CONTOUR` : tête de lecture et poids des étapes hors ligne | 301 172 | −1 024 |
| `2224e19` | aperçu de `CONTOUR` : modèles en tables d'étapes (abandonné, `e881e8d`) | 301 084 | −88 |
| `c7ebd4b` | ligne de réglage partagée, `apps::common::row` | 300 100 | −984 |
| `5a0d4a8` | barre de titre partagée, `apps::common::title` | 299 708 | −392 |
| `60aa90a` | `ENTROPIC` : un `exp2` hors ligne pour ses coefficients | 297 572 | −2 136 |
| `44f686c` | `approx::exp2_outlined`, partagé par ce qui ne tourne pas à chaque échantillon | 295 268 | −2 304 |
| `4006ddd` | chaque applet lit ses bords dans son `Look` | 295 260 | −8 |
| `ab8d891` | aperçu : modèles à étapes aiguillés avec les modèles répétés | 295 236 | −24 |
| `e881e8d` | aperçu : retour au code propre à chaque modèle | 295 412 | +176 |
| `5252e67` | `MORTAR` : ses lignes par `apps::common::row` | 295 336 | −76 |
| `4f4e436` | `MORTAR` : ses coefficients par `exp2_outlined` | 293 044 | −2 292 |

Au total −9 152 o (302 196 → 293 044) : 33,9 Kio libres en ITCM au lieu de 24,9. Par applet : `CONTOUR`
19 892 → 17 346 o, `ENTROPIC` 15 924 → 13 928, `MORTAR` 11 940 → 9 574, `ACIDITY` 7 048 → 6 448, `WEAVE`
17 604 → 17 336. Les commits sans écart (journal, test, feuille de route, type `Heights`) ne changent pas l'image.

Essais écartés, mesurés sur `rhythm-trig`, chiffres dans les messages de commit : extras de ligne en fermetures
(−472 o au lieu de −984), tables construites d'un bloc (−232 o, refusé par `too_many_lines`), en
`#[inline(always)]` (+268 o), `Stage::new` hors ligne (+92 o), `stage_weight` inliné (+236 o), `segment`, `circle`
et `fill_circle` hors ligne (0 o).

## Temps, sur le module, sur `e9657a1`

Base `e9657a1`, puis pointe de la branche (le code de `4f4e436`), le 2026-12-18. Mêmes réglages que plus bas ;
`MORTAR` : `TRIG` sur TR1 ; `WEAVE` au plus lourd : `LENGTH 32`, `GROUP 32`, `FLOW +60`, `DENSITY 70`,
`VARIATION 80`, `CONTRAST`, `1/64T`, `CLOCK` sur TR1. Moyennes en µs sur 15 s.

Chaque applet seule, à sa première page, rendu d'une image :

| Applet | Base | Pointe |
|---|---|---|
| `CONTOUR` | 183,6 | 192,1 |
| `ACIDITY` | 152,7 | 154,2 |
| `TONE` | 122,3 | 122,3 |
| `DIAGNOSTIC` | 117,2 | 117,0 |
| `SUPERSAW` | 109,3 | 111,1 |
| `WEAVE` | 102,7 | 95,4 |
| `MORTAR` | 101,0 | 101,3 |
| `CATALYST` | 93,0 | 94,0 |
| `MELODY` | 91,7 | 92,6 |
| `NOTES` | 85,7 | 86,2 |
| `GFX DEMO` | 80,2 | 80,0 |
| `RECORDER` | 79,7 | 79,9 |
| `RATCHET` | 79,3 | 80,3 |
| `ENTROPIC` | 68,5 | 69,0 |
| `SCOPE` | 24,7 | 24,7 |

| Cas | `render` | `update` | `publish` | `voice` | pire tick |
|---|---|---|---|---|---|
| `CONTOUR` `ADSR` | 183,6 → 192,1 | 20,5 → 20,5 | 5,9 → 5,9 | 0,24 | 219 → 228 |
| `CONTOUR` `VACTROL` | 169,6 → 177,2 | 20,3 → 20,4 | 5,6 → 5,6 | 0,24 | 205 → 211 |
| `CONTOUR` `CYCLE` | 207,0 → 217,4 | 20,4 → 20,5 | 6,9 → 6,9 | 0,24 | 243 → 252 |
| `ENTROPIC` | 73,8 → 73,9 | 87,8 → 87,9 | 8,8 → 9,0 | 0,43 | 176 → 177 |
| `ACIDITY` | 153,0 → 154,6 | 19,7 → 19,0 | 8,6 → 8,5 | 1,08 → 1,07 | 188 → 189 |
| `MORTAR` | 101,0 → 101,3 | 15,2 → 15,0 | 1,12 → 1,15 | 0,66 | 129 → 129 |
| `WEAVE` au plus lourd | 139,1 → 133,8 | 15,9 → 15,8 | 1,12 → 1,16 | 0,24 | 210 → 199 |

* `CONTOUR` : +8 à +10 µs par image, l'`exp2_outlined` de son aperçu, comme sur `rhythm-trig` (ci-dessous) ;
  0,5 µs par tick en moyenne. Le reste dans le bruit de la mesure (±2 µs) ; l'interruption audio est inchangée.
* `MORTAR` : ses coefficients par `exp2_outlined` ne se voient pas (`publish`, `voice_params` 0,97 µs les deux
  fois).
* Le pire tick mesuré, toutes applets seules, reste celui de `CONTOUR` `CYCLE`, 252 µs sur 1 000.
* Entre `a9a26d6` et `e9657a1` (titres proportionnels, entre autres), chaque applet a pris 4 à 6 µs par image,
  base comme pointe.

## Temps, sur le module, sur `rhythm-trig`

Une applet seule dans l'emplacement 1, à l'écran ; `cargo probe stats --fresh 15` après 5 s. `CONTOUR` : `GATE` sur
TR1, horloge d'environ 5 Hz (gate de 99 ms). `ENTROPIC` (`CLUSTER`, filtre `LP`, `FREQ` sur CV1, `CUTOFF` sur CV2) et
`ACIDITY` (`NOTE` sur CV1, `CUTOFF` sur CV2) : entrées en l'air, leur bruit (environ 100 mV crête à crête) change
les paramètres à presque chaque tick. Moyennes en µs.

Rendu d'une image de `CONTOUR` :

| Modèle | `4276e95` | `de224a6` | `2224e19` | `60aa90a` | `fa9625b` | `e881e8d` |
|---|---|---|---|---|---|---|
| `ADSR` | 176,4 | 176,3 | 190,8 | 191,4 | 200,1 | 185,3 |
| `VACTROL` | 163,1 | 163,0 | 190,8 | 190,7 | 196,6 | 169,5 |
| `CYCLE` | 200,0 | 199,9 | 199,9 | 200,3 | 210,5 | 210,4 |

* Les tables d'étapes (`2224e19`) coûtaient 14 à 28 µs par image pour 84 o : abandonnées (`e881e8d`).
* `exp2_outlined` dans `CONTOUR` (`44f686c`) coûte 6 à 10 µs par image, une image tous les 20 ticks, soit
  0,5 µs par tick en moyenne, pour 1,5 Kio : gardé.
* `update` de `CONTOUR` : 20,8 → 20,1 µs. Pire tick : 233 → 245 µs, sur un budget de 1 000 µs.

`ENTROPIC` et `ACIDITY`, base puis `fa9625b` (leur code est le même dans `e881e8d`) :

| | `ENTROPIC` | `ACIDITY` |
|---|---|---|
| `update` | 87,8 → 86,5 | 19,5 → 18,9 |
| `publish` | 8,75 → 8,95 | 8,74 → 8,56 |
| `render` | 65,2 → 65,7 | 147,7 → 148,1 |
| `voice` | 0,39 → 0,40 | 1,10 → 1,11 |

Écarts dans le bruit de la mesure ; l'interruption audio (`audio`, `voice`) est inchangée partout.

Deux séries prises juste après le flash de `e881e8d` ont donné des rendus incohérents (le modèle demandé n'était
pas celui affiché) : écartées ; le script de mesure relit depuis le modèle avant chaque cas.

## Revue

Première revue indépendante (nouveau contexte, `docs/agents/review.md`) sur `rhythm-trig...render-factor` jusqu'à
`44f686c` : rien de bloquant ; constantes de mise en page en double (`4006ddd`), `code-map.md` et D-052 à suivre
(`9f69217`), `exp2_outlined` à nommer (`75bb96d`), aiguillage piégeux (`ab8d891`, sans objet depuis `e881e8d`),
aperçu sans test commité (`a6deb0f`), coût sur le module (ci-dessus). Restent : la hauteur des étapes en tuple
(sans objet depuis `e881e8d`), `.rodata` +124 o.

Seconde revue indépendante, après le rebase sur `e9657a1`, sur `origin/master...render-factor` : rien de
bloquant ; écrans de référence inchangés, titres par `draw_title` comme sur `master`, aperçu de `CONTOUR` identique
à celui de `master` sur ses neuf modèles. Traités : les hachages et la base de cette fiche, `MORTAR` dans la liste
des utilisateurs de `row`, le test de `MORTAR` lisant `LOOK.label_left`, un `LOOK` nommé dans `ENTROPIC` et
`RATCHET`.
