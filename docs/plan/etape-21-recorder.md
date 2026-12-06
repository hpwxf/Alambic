# Étape 21 — applet `RECORDER` : enregistreur de CV, arena en OCRAM (D-062)

## Objectif

Enregistrer jusqu'à quatre CV ou gates et les rejouer, synchronisables sur une horloge. Les échantillons vont dans
l'arena que D-038 (option I) réservait à ce premier usage ; l'enregistrement n'entre pas dans le patch.

## Comportement

**Ports.** Entrées trigger `CLOCK` (TR1), `REC` (TR2), `PLAY` (TR3), `RESET` (TR4) ; entrées CV `IN1`…`IN4`
(CV1–CV4) ; sorties `A`…`D`, une par voie. Le routage d'entrée met `REC` et `PLAY` sur le même jack, les sépare ou
les coupe.

**Voies.** `VOICES` (1 à 4) voies enregistrées ensemble ; chacune `CV` ou `GATE` (`n KIND`), une gate seuillée à
1 V et rejouée en 0 / 5 V. Le type, `VOICES` et `RATE` sont figés au début d'un enregistrement `OVERWRITE`.

**Enregistrement.** Trame de `VOICES` `i16` en millivolts à `RATE` (1 kHz, 500, 250, 100 Hz), au temps écoulé. Une
voie CV garde la dernière valeur de la période, une voie gate le OU de ses ticks. Durées (256 Kio moins 2 Kio
d'aperçu) :

| `VOICES` | 1 kHz | 500 Hz | 250 Hz | 100 Hz |
|---|---|---|---|---|
| 4 | 32,5 s | 65 s | 2 min 10 | 5 min 25 |
| 1 | 2 min 10 | 4 min 20 | 8 min 40 | 21 min 40 |

`OVERWRITE` repart de zéro, `APPEND` continue après la fin ; l'arena pleine arrête (`FULL`). Pendant `REC`, les
sorties suivent les entrées. La période de `CLOCK` est gardée avec l'enregistrement.

**Transport.** `REC` : front montant enregistre, front descendant arrête. `PLAY` haut lit, bas met en pause. `RESET`
ramène au début de la plage. La ligne `TRANSPORT` : l'encodeur droit choisit `REC` ou `PLAY`, son clic lance ou
arrête. Sonde : actions `REC`, `PLAY`, `STOP` ; observables `LENGTH`, `POSITION` (ms).

**Lecture.** Position en 16.16 trames, avancée au temps écoulé, le reste sous le dernier bit reporté (aucune dérive).
`SPEED` : `CLOCK` ou un rapport de `/4` à `X4` ; en `CLOCK`, période enregistrée / période actuelle × `RATIO`.
`SAMPLE FREE` interpole les voies CV, `SAMPLE CLOCK` les tient d'un front de `CLOCK` au suivant. `LOOP` / `ONCE`.

**Écran.** Titre : état (`RECORDER`, `REC`, `PLAY`, `STOP`, `EDIT`, `FULL`, `MEM BUSY`, `NO MEMORY`), temps à la
tête de lecture sur la durée (ou enregistré sur la place, pendant `REC`). Deux lignes de réglages. Dessous, l'aperçu :
une bande par voie, min / max par colonne, pointillé hors de la plage, bornes en pointillé, tête en vidéo inverse.

**Plage utile.** Clic gauche : édition (`START`, `END` à la place des réglages) ; encodeur gauche pour le début,
droit pour la fin, une colonne par cran (une trame au moins) ; clic gauche pour sortir.

## Architecture

* `oc_core::arena` : `ARENA_WORDS` (131 072), `Memory::{Granted, Busy}`.
* `Engine::tick_with(&mut [i16])` prête l'arena au tick ; `Engine::tick` passe une arena vide. Le backend la tient à
  côté de l'`Engine`, comme `PatchStore`.
* `AppHost` : `lease`, le premier emplacement dont `App::uses_memory` est vrai ; rendu par `select_at` ;
  `update_with_memory` / `render_with_memory` ; la copie gelée n'a que le panneau.
* Aperçu dans les 2 Kio de la fin de l'arena ; pendant `REC`, à l'échelle de l'arena, ensuite reconstruit à
  l'échelle de l'enregistrement par morceaux (`take::REBUILD_CHUNK`).
* Firmware : `arena.rs`, `static` en `.uninit.arena`, zéros écrits une fois, rendue en `&'static mut [i16]`.

## Lots

Voir `PLAN.md`, étape 21.

## Réserves

* Une seule instance enregistre (bail unique) ; l'enregistrement est perdu au remplacement de l'instance, au
  chargement d'un patch et à l'extinction.
* `SAMPLE CLOCK` échantillonne à chaque front, sans diviseur propre.
* Gates à 10 ms près à 100 Hz.
* Rack : l'arena n'est pas gardée dans le JSON du patch.
