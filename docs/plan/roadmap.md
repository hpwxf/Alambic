# Feuille de route

Ce qui vient après les étapes de `PLAN.md` : les étapes pressenties, les réserves encore ouvertes et les questions
ouvertes. Les étapes passées sont
dans `PLAN.md` (une ligne chacune) et dans `avancement/`.

## Étapes suivantes (non planifiées)

| Étape | Contenu pressenti | Dépend de |
|---|---|---|
| ? — seconde carte | Teensy 4.1 / O.R.N.8 (notes locales non suivies) | D-003, D-007 |
| ? — page d'options des applets | ancien lot 14q : les réglages secondaires d'une applet à part ; l'appui long de `down` ouvre désormais `GLOBAL` (D-054) et l'encodeur droit tient le freeze (D-049) : à traiter plus tard, d'une autre manière | D-047, D-049, D-054 |
| ? — suites de `NOTES` et `RHYTHM` | ancien lot 23g (18g avant renumérotation), à décider à l'usage après l'essai 23f : freeze de toutes les instances ; forme lisible de l'état de `NOTES` et `RHYTHM` dans le fichier de patch ; ITCM (bancs FlexRAM) | D-038, D-049, D-050, D-058 |
| ? — `NOTES` à quatre voies | le style Gamut Repetitor (Noise Engineering) dans une seule applet : quatre voies de hauteurs quantifiées, gamme et fenêtre partagées, chacune sur sa propre horloge (les voies de `CATALYST`, par exemple) ; décidé le 2026-12-15 : à part, après `CATALYST` | D-058, D-068 |

## Réserves ouvertes

Ce qui n'est pas vérifié : ne pas le supposer acquis (`AGENTS.md`). Une réserve sort d'ici quand un lot la traite.

* Le module VCV Rack se charge dans Rack mais n'y a pas été vérifié systématiquement, ni écouté.
* Pas de test de fumée sous Renode (D-012).
* `WEAVE` (D-073) : ses voix dérivées ne sont ni mesurées ni écoutées sur le module (quatre plans par groupe à
  une horloge rapide, `TESTING.md` 9.3n étape 8) ; la profondeur de pile laisse 4 112 o libres
  (`cargo xtask size`). Un réglage qui bouge à chaque tick (un LFO sur `VARIATION`, `FLOW`, `GROUP` ou un `FACTOR`,
  ou le bruit d'une entrée à la frontière d'un pourcent) défait chaque préparation de la mise en page : chaque image
  la refait entière (environ 350 µs, D-073 R11), et quatre instances alignées peuvent retrouver le tick de
  1 058 µs ; non mesuré (`TESTING.md` 9.3n étape 12). Piste : mettre en page d'après les réglages lus au début du
  groupe.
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
* `CONTOUR` (D-066, étape 25) : la pression qui ferme une autre page pourrait ouvrir une gate
  manuelle (plausible, non confirmé) ; Rack non écouté (`docs/plan/avancement/etape-25.md`).
* Factorisation des rendus et `exp2_outlined` (branche `render-factor`, −6,9 Kio d'ITCM) : coût non mesuré sur le
  module. L'aperçu de `CONTOUR` appelle `exp2` hors ligne environ 230 fois par image, son enveloppe à chaque tick ;
  les coefficients d'`ENTROPIC` et d'`ACIDITY` aussi, à chaque changement (à chaque tick sous une CV qui bouge).
  À comparer, avant et après, dans `cargo probe stats` : rendu et tick de `CONTOUR`, `publish` d'`ENTROPIC` et
  d'`ACIDITY` sous une CV qui bouge. Rien de tout cela ne tourne dans l'interruption audio (vérifié sur le code
  désassemblé).
* Identifiant de build (D-025, issue #90) : `oc-buildinfo` ne surveille pas `web/` ; une page modifiée mais pas encore
  indexée laisse l'identifiant sans `-dirty` jusqu'au `git add`, comme la documentation. Non corrigé : ajouter `web/`
  aux chemins surveillés tient en une ligne, mais aucun test ne vérifie aujourd'hui les chemins surveillés.
* Guides du simulateur web (D-064 R3, lot 24f) : les liens d'un guide à l'autre, la liste des guides et
  leurs images sont servis sans empreinte `?v=` ; après une publication, un navigateur peut en montrer l'ancienne
  version tant que le cache de GitHub Pages la garde (une dizaine de minutes).

* Économiseur d'écran (D-070) : la rotation, le décalage de colonnes et le refus de
  `cargo probe screensaver` sur `SETUP` restent à voir sur le module (`TESTING.md` 9.3t) ; le report d'une étape
  sur un tick chargé n'est testé que sur l'hôte ; `docs/plan/avancement/economiseur.md`.

* `MORTAR` (D-072, étape 27) : non essayé sur le module (`TESTING.md` 9.3u) ; un changement de `MODEL`
  en plein coup, sans frappe, fait sauter la sortie ; `docs/plan/avancement/etape-27.md`. `ACIDITY` et `ENTROPIC`
  passent leur frappe par un compteur comme lui : un patch chargé sur une voix qui a joué pourrait les faire frapper
  (non vérifié ; `MORTAR` corrigé en faisant de la frappe 0 « aucune »).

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
