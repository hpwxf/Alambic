# D-053 — Une CV lue sur un trigger : triggers avant l'ADC, délai par entrée trigger

| | |
|---|---|
| **Identifiant** | D-053 |
| **Date** | 2026-12-04 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | triggers lus avant l'ADC : `057fb66` ; délai global, ADR et implémentation : le commit de cette entrée (le délai par port, essayé sur la branche le même jour, a été retiré de l'historique avant publication) |
| **Relations** | issue #42 ; étend la carte d'entrées de D-046 et ses ports internes (D-048, révision du 2026-11-27) ; front capturé de D-019 et D-023 ; texte du fichier de patch de D-050 ; l'échantillonnage non bloquant de l'ADC reste aux pistes de D-023 |

## 1. Contexte

Une applet qui verrouille une CV sur un front d'horloge (`MelodyApp::edge` : `TRANSPOSE`, `ROOT`) doit lire la CV
envoyée avec ce front. Or chaque tick du firmware convertissait les quatre CV (≈ 72 µs chacune, ≈ 288 µs en tout,
bloquant) **avant** de lire les fronts capturés. Un front tombé pendant la conversion est rapporté dans ce tick ; une
voie convertie avant lui garde la valeur d'avant : environ un front sur cinq sur `CV1`, jusqu'à ≈ 0 sur `CV4`. Le
résultat est une fausse note pendant tout un pas, pas un flou de timing. S'y ajoute le temps d'établissement de la
source elle-même (séquenceur, quantificateur, S&H en amont).

Les routes internes (D-048) n'en souffrent pas : un trigger et une CV qu'une applet publie dans le même tick arrivent
ensemble, un tick plus tard.

Ailleurs : Phazerville lit les triggers au début de chaque tick et fait attendre `HEMISPHERE_ADC_LAG` (33 ticks,
≈ 2 ms) les applets qui échantillonnent une CV sur une horloge ; squares-and-circles a un `TRIG-In-Delay` global de
0 à 49,5 ms par pas de 0,5 ms. Tous deux retardent le trigger au lieu de viser l'exactitude au front.

## 2. Options envisagées

* **L'ordre dans le tick** : lire les triggers puis convertir (gratuit, firmware seul) ; ou garder l'ordre et ne
  compter que sur un délai.
* **Où vit le délai** : dans chaque applet qui verrouille une CV (la `Phazerville`) ; global au module
  (squares-and-circles) ; ou par port d'entrée trigger, dans la carte d'entrées de l'instance (D-046), que les
  applets ignorent.
* **Ce qu'il retarde** : les seuls fronts (une file d'instants) ; ou le niveau, un bit par tick dans un registre à
  décalage.
* **Sa plage** : 0 à 31 ticks (un `u32`) ; plus long, au prix d'un tableau.
* **Les sources couvertes** : les seules prises ; ou aussi un port interne (D-048), ce qui compense une chaîne
  d'applets.
* **L'édition à la page de routage** : une ligne de plus par entrée trigger ; ou deux champs sur la ligne de l'entrée,
  comme `KEY` et `CHORD` de `MELODY`.
* **À la sonde** : une requête de plus ; ou un champ de plus dans `SetInput`, l'entrée décrite en entier d'un coup.
* **L'échantillonnage non bloquant de l'ADC** (troisième volet de l'issue) : horloge plus rapide, conversions
  lancées puis lues au tick suivant, ou chaîne timer → ADC_ETC → DMA.

## 3. Ce que l'assistant a proposé

Lire les triggers avant l'ADC : chaque front rapporté précède alors les quatre conversions, et la source a 0 à
≈ 288 µs pour s'établir. Puis un délai par port d'entrée trigger, de 0 à 31 ms par pas d'un tick, 0 par défaut,
dans la carte d'entrées : un registre `u32` par voie trigger de chaque instance, un bit par tick, lu au bit du
délai, ce qui garde exact un délai plus long que la période (tout front en attente est gardé), pour quelques octets
par instance. Pour les deux genres de source. À l'écran, deux champs sur la ligne de l'entrée (`CLOCK <- TR1 +2ms`),
l'encodeur gauche passant de l'un à l'autre ; à la sonde, `SetInput` porte le délai (protocole 13) et le texte
`tr1+2` ; dans le fichier de patch, le même texte, sans changer `format = 1`. L'ADC non bloquant après mesure.

## 4. Ce que nous avons décidé, et pourquoi

Les propositions, l'utilisateur ayant demandé les trois volets de l'issue et l'option ADC « pas maintenant »
(2026-12-04) :

* **Triggers lus avant l'ADC**, dans la boucle du firmware (`main.rs`). Le simulateur et Rack lisent tout d'un coup
  et n'ont pas ce décalage.
* **Délai par port d'entrée trigger, dans `InputRoute`** : `delays`, de 0 à [`MAX_TRIGGER_DELAY`] = 31 ticks
  (31 ms), 0 par défaut ; refusé sur un port CV et au-delà de 31. Le registre (`history`) est un état du `Slot`,
  pas de la carte : il avance à chaque tick quel que soit le délai, si bien qu'un délai changé en cours de jeu
  reprend aussitôt le passé ; un emplacement neuf (autre applet) repart d'une carte d'identité et d'un passé bas.
  Le niveau est retardé, pas seulement les fronts : une impulsion plus courte qu'un tick, capturée (D-019), reste
  haute un tick, et ressort telle quelle.
* **Pour toutes les sources** : prise, port interne, `OFF` (sans effet).
* **Page de routage** : une entrée trigger a deux champs, sa source et son délai (`+0ms` à `+31ms`) ; l'encodeur
  gauche parcourt les champs, l'encodeur droit tourne celui choisi, sans boucler.
* **Protocole 13** : `SetInput` porte `delay`, `Instance` porte `delays` ; le texte d'une entrée est `TR1`, ou
  `TR1 +2ms` (lu aussi `tr1+2`, `tr1+2ms`) ; un texte sans délai le remet à 0. Le fichier de patch écrit ce texte,
  et un ancien fichier se lit tel quel.
* **ADC non bloquant** : pas maintenant ; à trancher entre les pistes de D-023 sur `cargo probe stats` (étape
  `sample`), le bruit et `sweep`, avec la contrainte qu'un front rapporté reste apparié à une conversion prise après
  lui. Un tick à 2 kHz attend ce choix.

Pourquoi : le premier point corrige le cas courant pour rien. Le délai couvre le reste (une source lente, une chaîne
d'applets) là où le choix a un sens, l'entrée de l'instance, sans qu'une applet ait à le connaître ; tout reste dans
`oc-core` (D-002), testé une fois, déterministe pour le freeze, la sonde et les scénarios. Un délai retarde tout ce
que l'applet joue, mais un tempo mesuré ne change pas, tous les fronts bougeant ensemble ; l'horloge et le reset
d'une même applet prennent le même délai (le reset armé de `MELODY` tolère un écart).

## 5. Ce qui nous ferait changer d'avis

* Une fausse note encore entendue au point 8 de 9.3 de `TESTING.md` avec les triggers lus en premier et un délai de
  quelques ms : la source n'est pas en cause, chercher dans l'applet.
* Le besoin de plus de 31 ms (un module lent en amont) : un registre plus long, ou une file d'instants.
* Le besoin d'un délai sur une entrée CV ou d'une avance (un trigger en retard sur sa CV) : ce n'est plus le même
  outil.
* Un tick plus rapide : le délai compte en ticks, son pas et sa plage changent avec lui.

## Révision du 2026-12-04 : un seul délai, global, dans `SETUP`

**Contexte.** Comparé au `TRIG-In-Delay` de squares-and-circles, un réglage global, l'utilisateur ne garde que lui :
« juste un réglage global ». Il le veut dans les réglages système (`SETUP`), avec leur mécanisme d'enregistrement, et
non dans la carte d'entrées. Sur la portée : « idéalement, la différence entre un routage interne ou externe devrait
être inaudible ».

**Options.** Délai global seul, ou ajouté au délai par port ; écrit dans les réglages système (flash) ou dans le patch ;
appliqué aux seules prises `TR1`–`TR4` (une fois, avant le routage), ou à tout port d'entrée trigger, prise ou port
interne.

**Décidé.**

* **Un seul délai, global**, de 0 à [`MAX_TRIGGER_DELAY`] = 31 ticks : le délai par port est retiré, avec le second
  champ de la page de routage, les champs `delay` / `delays` d'un protocole 13 jamais publié (le protocole reste à 12) et le
  texte `TR1 +2ms` de la sonde et du fichier de patch (les révisions du jour de D-046, D-048 et D-050 sont retirées).
* **Dans `Settings`** (`trigger_delay`), ligne `TRIG DLY` de `SETUP` (D-054) : brouillon en vigueur pendant l'écran,
  `SAVE` l'écrit en flash, `EXIT` le défait. Jamais dans un fichier de patch (D-050 ne touche pas les réglages
  système). Le format des réglages passe à 2 ; le format 1 est encore lu, délai à 0, pour qu'un module mis à jour garde
  sa calibration (D-028, révision du 2026-12-04).
* **Sur tout port d'entrée trigger**, prise ou port interne : chaque emplacement garde son registre par voie et lit le
  bit du délai commun (`AppHost::set_trigger_delay`, que le moteur tient du réglage à chaque tick). Une horloge sortie
  sur `D` et câblée dans `TR1` ou routée en interne (`1:THRU`) arrive avec le même délai : le câble et la route
  sonnent pareil. Seul le tick du saut interne les distingue encore, comme le tick de la conversion pour le câble.
* La sonde et la page web n'ont pas encore accès au délai ; il se règle au panneau.

**Ce qui ferait changer d'avis.** Le besoin d'un délai différent pour deux sources (une seule lente) : un délai par
port, en plus du global. Une chaîne d'applets internes à compenser, sans retarder les prises : un réglage de portée.

## Révision du 2026-12-04 : le délai compte en temps

Le délai est gardé en microsecondes (`Settings::trigger_delay_micros`, pas de 0,5 ms) et converti en ticks selon la
période du tick, pour garder son sens si la cadence de la boucle change ; il sert aussi à apparier un front et une CV
convertie après lui, les CV étant désormais converties en continu. Défaut : 0 dans le cœur (simulateur, Rack), 1 ms
sur le module. Le détail : D-055, révision du 2026-12-04.
