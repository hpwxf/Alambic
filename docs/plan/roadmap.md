# Feuille de route

Ce qui vient après les étapes de `PLAN.md` : les étapes pressenties, les réserves encore ouvertes et les questions
ouvertes. Les étapes passées sont
dans `PLAN.md` (une ligne chacune) et dans `avancement/`.

## Étapes suivantes (non planifiées)

| Étape | Contenu pressenti | Dépend de |
|---|---|---|
| ? — seconde carte | Teensy 4.1 / O.R.N.8 (notes locales non suivies) | D-003, D-007 |
| ? — page d'options des applets | ancien lot 14q : les réglages secondaires d'une applet à part ; l'appui long de `down` ouvre désormais `GLOBAL` (D-054) ; celui de l'encodeur droit est libre hors des éditeurs de pas depuis le retrait du freeze (D-049) : à traiter plus tard | D-047, D-049, D-054 |
| ? — suiveur d'enveloppe | analyse dynamique d'une entrée (sidechain), son enveloppe en CV, ou l'inverse ; repris de l'ancien `docs/ideas.md` | D-074 |
| ? — suites de `NOTES` et `RHYTHM` | ancien lot 23g (18g avant renumérotation), à décider à l'usage après l'essai 23f : forme lisible de l'état de `NOTES` et `RHYTHM` dans le fichier de patch ; ITCM (bancs FlexRAM) | D-038, D-050, D-058 |
| ? — `NOTES` à quatre voies | le style Gamut Repetitor (Noise Engineering) dans une seule applet : quatre voies de hauteurs quantifiées, gamme et fenêtre partagées, chacune sur sa propre horloge (les voies de `CATALYST`, par exemple) ; décidé le 2026-12-15 : à part, après `CATALYST` | D-058, D-068 |
| ? — suites des sources partagées | rien n'y est fermé par D-074 : un slew, un tirage ou une suite de valeurs à chaque TRIG, une probabilité sur un trig (un type de case de plus chacun) ; un swing (un réglage de `CLK`) ; `CLK` ou une case directement sur un jack, le plus gros (un propriétaire de jack de plus dans `AppHost`, une page pour le choisir) | D-046, D-074 |

## Réserves ouvertes

Ce qui n'est pas vérifié : ne pas le supposer acquis (`AGENTS.md`). Une réserve sort d'ici quand un lot la traite.

* Mise à jour des dépendances (D-065 R3, hors étape, branche `deps-update`) : pas encore essayée
  sur le module. `cortex-m` 0.7.10 met en ligne les sections critiques que l'interruption audio prend à chaque période
  (`msr PRIMASK` + `isb` à chaque sortie) : coût à mesurer avec `cargo probe stats` sur `TONE` (`TESTING.md` 9.3e
  étapes 0 et 2, `audio` moyen et max contre `audio_period`). `cortex_m::asm::delay` attend désormais au moins le
  nombre de cycles demandé, environ le double d'avant : démarrage plus long (attente USB de 0,63 s à 1 s environ,
  impulsions de reset de l'écran, vidange au redémarrage) à vérifier jusqu'à l'écran de démarrage ; `SAVE` (9.3e
  étape 4) et les ports USB journal et sonde.

* Le module VCV Rack se charge dans Rack mais n'y a pas été vérifié systématiquement, ni écouté.
* Pas de test de fumée sous Renode (D-012).
* Accord des encodeurs (D-075, hors étape, [geste-encodeurs](avancement/geste-encodeurs.md)) : pas encore essayé sur le
  module (`TESTING.md` 9.5 étape 7) ; `CONTOUR`, la gauche d'abord, ouvre sa porte manuelle entre les deux appuis, sans test.
* Page `VERSION` et formats d'une version précédente derrière `formats-0.8` (D-077, D-060, hors
  étape, [geste-encodeurs](avancement/geste-encodeurs.md)) : pas encore essayés sur le module (`TESTING.md` 9.3w),
  ni le passage de 0.8.0 à 0.9.0 par un firmware construit avec `formats-0.8`, l'image par défaut ne lisant plus
  ces formats (D-077 R-new-release).
* Pages fermées par le seul clic gauche, noms `CLOCK & CELLS` (D-054 R13, D-074 R12) et `SCREENSAVER`, titres à x=4, rangée de choix
  et listes communes (D-075 R5, D-069 R2, D-074 R11, hors étape,
  [geste-encodeurs](avancement/geste-encodeurs.md)) : pas encore essayés sur le module (`TESTING.md` 9.5b,
  9.5 étape 7) ; l'emplacement chargé en dernier, relu après la mise à jour depuis 0.8.0, non plus.
* Douze cellules (D-074 R13, hors étape, [douze-cellules](avancement/douze-cellules.md)) : pas encore
  essayées sur le module (`TESTING.md` 9.3v étapes 5 et 6) ; le coût d'un tick avec les douze occupées n'y est pas
  mesuré, ni `G12` lu par un sous-menu sur l'écran réel.
* Fronts perdus entre deux gates qui se touchent, trouvés par lecture et mesurés sur l'hôte (étape 28, revue du lot 28y) :
  `CONTOUR`, `MOD` avec `IN` sur `OFF` en `MODE SYNC` ou `SPAN`, relancé avant la fin de sa durée, reste haut sans front
  (`DIV` à `/1` ou `X1.5` sur une horloge de 100 ms : 0 front en 20 coups) ; `RATCHET`, dont une impulsion dure 5 ms, de
  même sous 6 ms d'horloge. Piste : le creux d'un tick de `WEAVE` et `MELODY`.
* `WEAVE` (D-073) : la profondeur de pile laisse 4 112 o libres
  (`cargo xtask size`). Un réglage qui bouge à chaque tick défait chaque préparation de la mise en page : mesuré
  avec le bruit d'une entrée libre sur `FLOW` (D-073, R17), le dessin revient à 356 µs au plus, le tick le
  plus lent à 789 µs, aucun au-delà de la milliseconde en deux fois 90 s ; le tick de 1 058 µs, vu une fois en 90 s
  avant la préparation, n'est pas exclu. Un vrai LFO n'est pas mesuré. Piste : mettre en page d'après les réglages
  lus au début du groupe.
* Sur le module, la mise à jour simultanée du DAC8565 n'est pas vérifiée ; les entrées lisent à 20 mV près seulement
  (un gain commun aux quatre entrées).
* Chemin audio après une attente de repos dépassée (D-033 R13, issue #81) : si l'interruption s'est arrêtée alors que
  le DMA tournait, LPSPI4 se bloque (`CFGR1.NOSTALL = 0`) avec jusqu'à deux salves anciennes dans sa FIFO d'émission,
  qui sortent à la reprise avant les emplacements à 0 V ; et `resume_outputs` ne recale pas `dma_next` sur l'adresse
  source du DMA (`SADDR`) : `count_bursts` le refait depuis `completed`, qui a perdu les salves bloquées, donc
  l'écart (1 à 8 périodes de latence) reste pour la session. Non corrigé : vider les FIFO au milieu d'une trame
  et recaler `completed` touche l'`unsafe` du DMA sans pouvoir l'essayer sur le module ; le cas suppose une
  interruption morte, que le journal signale (`outputs paused without the audio interrupt`, erreur DMA au
  démarrage).
* `CONTOUR` (D-066, étape 25) : Rack non écouté (`docs/plan/avancement/etape-25.md`).
* Identifiant de build (D-025, issue #90) : `oc-buildinfo` ne surveille pas `web/` ; une page modifiée mais pas encore
  indexée laisse l'identifiant sans `-dirty` jusqu'au `git add`, comme la documentation. Non corrigé : ajouter `web/`
  aux chemins surveillés tient en une ligne, mais aucun test ne vérifie aujourd'hui les chemins surveillés.
* Simulateur web (D-064, étape 24) : une image de patchs que la page charge (celle d'une démo, écrite par
  `cargo xtask web`) est relue par `cargo sim run --patches` ; un fichier téléchargé depuis la page (*Download
  patches*, *Download settings*) ne l'a pas été, ni aucune image de réglages par `--settings`
  (`TESTING.md`, « What is not tested yet » ; `docs/plan/avancement/etape-24.md`).
* Guides du simulateur web (D-064 R3, lot 24f) : les liens d'un guide à l'autre, la liste des guides et
  leurs images sont servis sans empreinte `?v=` ; après une publication, un navigateur peut en montrer l'ancienne
  version tant que le cache de GitHub Pages la garde (une dizaine de minutes).

* Économiseur d'écran (D-070) : la rotation, le décalage de colonnes et le refus de
  `cargo probe screensaver` sur `SETUP` restent à voir sur le module (`TESTING.md` 9.3t) ; le report d'une étape
  sur un tick chargé n'est testé que sur l'hôte ; `docs/plan/avancement/economiseur.md`. Son départ seul après le
  délai de `SCR SAVER` (D-070, branche `screensaver-auto`) n'est essayé que sur l'hôte (9.3t étape 6), de même
  que la relecture du format 6 des réglages, calibration comprise, par le format 7 (9.3w étape 8).

* `CATALYST` (D-068, étape 26) : une horloge de triggers de 1 ms donne des sorties de 1 ms, pas encore essayées sur
  des modules de percussion en aval ; `docs/plan/avancement/etape-26.md`.

* `MORTAR` (D-072, étape 27) : un changement de `MODEL` en plein coup, sans frappe, fait sauter la sortie ; `docs/plan/avancement/etape-27.md`. `ACIDITY` et `ENTROPIC`
  passent leur frappe par un compteur comme lui : un patch chargé sur une voix qui a joué pourrait les faire frapper
  (non vérifié ; `MORTAR` corrigé en faisant de la frappe 0 « aucune »).

* ITCM : 27,8 Kio libres à l'étape 28 (lot 28v), 12 128 o au-dessus du seuil d'alerte. Avant la prochaine applet, donner des bancs
  à l'ITCM (`FLEXRAM_BANKS`, D-038 : la DTCM n'a besoin que de 2 de ses 6 bancs) ou reprendre la liste des économies
  ci-dessous.

* Caches et MPU (D-067), tampons des patchs en OCRAM (D-038 R18, issue #121) : écritures en flash sous le cache de
  données essayées sur le module depuis la sonde seulement, pas par la page des patchs (`TESTING.md` 9.3o pas 8),
  ni écoutées pendant les écritures (pas 9) ; `docs/plan/avancement/caches.md`.

## Questions ouvertes

* Économies d'ITCM si la place manque : les ajouts esthétiques des écrans et leur coût mesuré, du plus gros au plus petit
  ([issue #61](https://github.com/hpwxf/Alambic/issues/61) ; `GFX DEMO` 5,2 Kio, visage d'`ACIDITY` 3,3 Kio, forme d'onde de
  `SUPERSAW` 1,7 Kio…)
* Comment Squares-and-Circles partage-t-il le bus SPI sans tic sur ce module ? (D-010, `docs/audio/` § 13)
* `overflow-checks` en release au-delà des applets de diagnostic ? (D-018)
* Panique persistante : garder le message d'un crash à travers un redémarrage, préparé, non décidé (D-018, [issue #64](https://github.com/hpwxf/Alambic/issues/64))
* Distribution du plugin Rack (D-022) ?
* Remplacer les alias faibles (`type MilliVolts = i32`, `MilliHertz`, `TriggerHistory`) par des types à part ?
  `AGENTS.md` les garde pour l'instant.
