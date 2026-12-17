# Factorisation des rendus (avancement, 2026-12-17)

Travail hors étape, sur la branche `render-factor`, partie de `rhythm-trig` (`4276e95`). But : moins d'ITCM, sans
changer ce que les applets affichent ou jouent, chaque crate gardant son niveau d'optimisation. Décision : révision
`R-new-rows` de D-052. Valeurs mesurées sur un module : indicatives.

## Place

`.text` mesuré par `cargo xtask build` puis `cargo xtask size`, commit après commit.

| Commit | Changement | `.text` (o) | Écart |
|---|---|---|---|
| `4276e95` | base | 272 296 | |
| `6536d56` | aperçu de `CONTOUR` : tête de lecture et poids des étapes hors ligne | 271 272 | −1 024 |
| `4b5c14d` | aperçu de `CONTOUR` : modèles en tables d'étapes (abandonné, `203d274`) | 271 188 | −84 |
| `cce1dc7` | ligne de réglage partagée, `apps::common::row` | 270 204 | −984 |
| `ac19100` | barre de titre partagée, `apps::common::title` | 269 864 | −340 |
| `c8f1cea` | `ENTROPIC` : un `exp2` hors ligne pour ses coefficients | 267 732 | −2 132 |
| `5143598` | `approx::exp2_outlined`, partagé par ce qui ne tourne pas à chaque échantillon | 265 428 | −2 304 |
| `d2acc6c` | chaque applet lit ses bords dans son `Look` | 265 420 | −8 |
| `343eef0` | aperçu : modèles à étapes aiguillés avec les modèles répétés | 265 396 | −24 |
| `203d274` | aperçu : retour au code propre à chaque modèle | 265 576 | +180 |

Au total −6 720 o (272 296 → 265 576). Essais écartés, chiffres dans les messages de commit : extras de ligne en
fermetures (−472 o au lieu de −984), tables construites d'un bloc (−232 o, refusé par `too_many_lines`), en
`#[inline(always)]` (+268 o), `Stage::new` hors ligne (+92 o), `stage_weight` inliné (+236 o), `segment`, `circle`
et `fill_circle` hors ligne (0 o).

## Temps, sur le module

Une applet seule dans l'emplacement 1, à l'écran ; `cargo probe stats --fresh 15` après 5 s. `CONTOUR` : `GATE` sur
TR1, horloge d'environ 5 Hz (gate de 99 ms). `ENTROPIC` (`CLUSTER`, filtre `LP`, `FREQ` sur CV1, `CUTOFF` sur CV2) et
`ACIDITY` (`NOTE` sur CV1, `CUTOFF` sur CV2) : entrées en l'air, leur bruit (environ 100 mV crête à crête) change
les paramètres à presque chaque tick. Moyennes en µs.

Rendu d'une image de `CONTOUR` :

| Modèle | `4276e95` | `6536d56` | `4b5c14d` | `c8f1cea` | `323b213` | `203d274` |
|---|---|---|---|---|---|---|
| `ADSR` | 176,4 | 176,3 | 190,8 | 191,4 | 200,1 | 185,3 |
| `VACTROL` | 163,1 | 163,0 | 190,8 | 190,7 | 196,6 | 169,5 |
| `CYCLE` | 200,0 | 199,9 | 199,9 | 200,3 | 210,5 | 210,4 |

* Les tables d'étapes (`4b5c14d`) coûtaient 14 à 28 µs par image pour 84 o : abandonnées (`203d274`).
* `exp2_outlined` dans `CONTOUR` (`5143598`) coûte 6 à 10 µs par image, une image tous les 20 ticks, soit
  0,5 µs par tick en moyenne, pour 1,5 Kio : gardé.
* `update` de `CONTOUR` : 20,8 → 20,1 µs. Pire tick : 233 → 245 µs, sur un budget de 1 000 µs.

`ENTROPIC` et `ACIDITY`, base puis `323b213` (leur code est le même dans `203d274`) :

| | `ENTROPIC` | `ACIDITY` |
|---|---|---|
| `update` | 87,8 → 86,5 | 19,5 → 18,9 |
| `publish` | 8,75 → 8,95 | 8,74 → 8,56 |
| `render` | 65,2 → 65,7 | 147,7 → 148,1 |
| `voice` | 0,39 → 0,40 | 1,10 → 1,11 |

Écarts dans le bruit de la mesure ; l'interruption audio (`audio`, `voice`) est inchangée partout.

Deux séries prises juste après le flash de `203d274` ont donné des rendus incohérents (le modèle demandé n'était
pas celui affiché) : écartées ; le script de mesure relit depuis le modèle avant chaque cas.

## Revue

Revue indépendante (nouveau contexte, `docs/agents/review.md`) sur `rhythm-trig...render-factor` jusqu'à
`5143598` : rien de bloquant ; constantes de mise en page en double (`d2acc6c`), `code-map.md` et D-052 à suivre
(`f6a850a`), `exp2_outlined` à nommer (`d50d952`), aiguillage piégeux (`343eef0`, sans objet depuis `203d274`),
aperçu sans test commité (`f12c9c9`), coût sur le module (ci-dessus). Restent : la hauteur des étapes en tuple
(sans objet depuis `203d274`), `.rodata` +124 o.
