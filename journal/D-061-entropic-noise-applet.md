# D-061 — Applet `ENTROPIC` : bruits filtrés « à la » Noise Plethora, un générateur de plus

| | |
|---|---|
| **Identifiant** | D-061 |
| **Date** | 2026-11-18 (première version), 2026-12-06 (reprise sur `master`) |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | brouillon `6d8cc93` (branche `entropic-wip`, numéroté D-036, jamais fusionné) ; reprise : ce commit (ADR, plan `docs/plan/etape-20-entropic.md`, DSP, applet, scénarios, docs) |
| **Relations** | quatrième générateur de D-044, composé dans `apps/sound.rs` ; DSP dans `oc-dsp` en `f32` (D-038, D-039), préparé par `Generator::setup` (D-040) ; applet au registre de D-043, née par `fresh` (D-057) ; ports routés par D-046 ; entrées CV par `oc_core::modulation` et la réserve de l'hôte (D-036, D-045, D-056) ; reprend `approx` de D-051 |

## 1. Contexte

L'utilisateur demande (2026-11-18) une applet de bruit « à la Befaco Noise Plethora », nommée **`ENTROPIC`**. Le
module de Befaco a trois générateurs : A et B choisissent chacun un algorithme dans des banques (amas d'oscillateurs,
modulations en anneau, échantillonneurs-bloqueurs, bruits numériques…), réglé par deux paramètres X et Y, suivi d'un
filtre multimode (coupure, résonance, passe-bas / passe-bande / passe-haut) ; C est un bruit blanc et un bruit
« granuleux » à densité réglable, filtrés.

Une première version a été écrite le jour même sur la branche `entropic` (commit `wip`), numérotée D-036, sur le
chemin audio d'alors : un troisième `Channel` (`Noise`) de la voix de D-033, l'état par sortie dans la voix, le calcul
en entiers (D-005), une reconfiguration **sans division de 64 bits** parce qu'elle tournait dans l'interruption, des
entrées CV fixes (CV1–CV4), un menu à sept lignes. Elle n'a jamais été fusionnée ; le numéro D-036 a été pris depuis
par le module `oc_core::modulation`.

L'utilisateur demande (2026-12-06) de la reprendre au-dessus de `master`, de la finir au standard d'aujourd'hui et
d'actualiser cette décision, avec une illustration dynamique qui représente l'algorithme de bruit, autour de son
spectre ou de sa distribution. Entre-temps, le standard a changé :

* le son passe par des **générateurs** (D-044) : `Params` → `Setup` dans la boucle (D-040) → état dans le contexte
  audio ; plus de `Channel::Noise` ;
* le DSP d'une applet vit dans **`oc-dsp`**, compilé en `opt-level 3`, en **`f32`** aux accumulateurs entiers
  (D-038, D-039) ; `oc_dsp::approx` donne `exp2`, `log2`, `tan` (D-051) ;
* une applet a des **ports** de sortie routés vers les prises ou nulle part (D-046), des **réglages** au modèle de
  paramètres (D-043), des **entrées assignables** dont l'hôte garde les assignations (D-045, D-056), et naît par
  `fresh` (D-057) ;
* le menu a des catégories (D-021, révisions) ; pages de quatre lignes.

Aucun code de Befaco n'est repris (GPL-3, ce dépôt est `MIT OR Apache-2.0`, D-022) : l'organisation est inspirée, les
algorithmes sont écrits ici.

## 2. Options envisagées

* **Mécanisme** : un générateur de plus (`Sound::Entropic`), comme `SUPERSAW` et `ACIDITY` ; ou garder un canal de
  bruit dans `audio::basic` (le mécanisme de D-033 n'existe plus sous cette forme).
* **Calcul** : porter les entiers de la première version ; ou `f32` aux bords entiers, selon D-039.
* **Filtre** : Chamberlin suréchantillonné 2× (première version, choisi pour éviter les divisions dans
  l'interruption) ; variable d'état intégrée par trapèzes (« TPT », Simper), stable partout, une tangente et une
  division par changement ; biquad.
* **Sorties** : quatre ports (deux générateurs, le grit, la couleur) ; ou trois, la couleur en mode du troisième.
* **Entrées** : fixes, comme la première version ; ou assignables, avec la première affectation comme défaut.
* **Illustration** : le spectre calculé analytiquement (réponse du filtre, pente supposée de la source) ; une copie de
  la voie affichée, jouée par l'applet et mesurée (banc de filtres, histogramme) ; une trace temporelle.

## 3. Ce que l'assistant a proposé

* Un **générateur** `EntropicGenerator` (`apps/entropic/generator.rs`), quatrième variante de `Sound`. Paramètres en
  entiers (`Eq`, `Hash`) : par voie un programme, une fréquence et une coupure en centièmes d'octave, une forme et une
  résonance en millièmes, un mode ; un niveau commun ; une voie routée nulle part vaut `None` et n'est ni préparée ni
  rendue.
* Le **DSP** dans `oc_dsp::entropic`, en `f32` aux accumulateurs entiers : phases `u32`, registres à décalage,
  compteurs et xorshift32 (une graine par voie) en entiers ; niveaux, filtres et mélange en `f32`. `Lane::coefficients`
  (pas de phase, coefficients du programme et du filtre) dans `Setup::new` ; par échantillon, ni division ni
  comparaison flottante (signe d'un carré par le bit haut de la phase, bornes par `max` / `min`).
* Les **programmes** de la première version, réécrits en `f32` : dix pour les générateurs (`CLUSTER`, `SAWS`,
  `PRIMES`, `RING`, `XMOD`, `FM`, `S&H`, `WALK`, `LFSR`, `DUST`), le `GRIT`, cinq couleurs (blanc, rose de
  Voss-McCartney, brun par intégrateur à fuite, bleu et violet par différences). `FM` prend un sinus de la phase
  (`approx::sine`, ajouté) ; la décroissance de `DUST` et le coin du brun sont des temps, donc indépendants de la
  cadence.
* Un **filtre TPT** par voie, ses trois réponses mélangées par trois poids (passe-bas, passe-bande au pic unitaire,
  passe-haut, ou l'entrée seule pour la couleur) : aucun branchement par échantillon.
* **Quatre ports** `NOISE1`, `NOISE2`, `GRIT`, `COLOR` sur A–D au départ.
* **Dix-huit réglages** en six pages, une voie par page : source puis filtre de chaque générateur, le grit, la couleur
  et le niveau. Les nombres (fréquences, densité, coupures à 1 V/oct, formes et résonances à 20 %/V, niveau)
  assignables ; les noms (programmes, modes, couleur) non. Au départ, la première affectation : CV1 sur `1 CUTOFF`,
  CV2 sur `1 FREQ`, CV3 sur `2 CUTOFF`, CV4 sur `2 FREQ`.
* L'**illustration** mesurée : l'applet joue une copie de la voie de la page à 48 kHz, 32 échantillons par tick, et
  la passe dans `oc_dsp::entropic::Analysis` : vingt filtres passe-bande d'une demi-octave (25 Hz à 18 kHz, une table
  calculée à la compilation, `approx::tan` devenu `const`) et un histogramme des niveaux. À l'écran, sous les quatre
  lignes de réglages : le spectre en barres à gauche, l'histogramme couché à droite ; la voie de la page au titre
  (`NOISE1`…), les libellés sans le numéro de la voie (`PROG` ; `1 PROG` reste le nom pour la sonde et le patch,
  unique). Une première mise en page montrait le programme au titre et `1 PROG` sur la ligne : le programme deux fois,
  et deux `PROG` qu'on lisait comme ceux d'un même générateur.

## 4. Ce que nous avons décidé, et pourquoi

La proposition, dans son ensemble (demande de l'utilisateur : reprendre la première version au standard actuel).

* **Générateur** : le seul mécanisme du dépôt pour un son ; les trois backends le jouent sans une ligne de plus.
  `Program`, `Mode`, `Lane`, `Entropic` ne nomment ni applet ni plateforme.
* **`f32` et TPT** : la reconfiguration ne tourne plus dans l'interruption mais dans la boucle (D-040). La contrainte
  qui imposait Chamberlin et les entiers est tombée ; le TPT est stable à toute coupure (bornée à 0,42·fs, celle
  d'`approx::tan`) et toute résonance, sans suréchantillonnage. La résonance va de `k = √2` (Butterworth) à
  `k = 0,04` (Q de 25), régulièrement en octaves. Un bruit blanc dans un passe-bas résonant croît comme `√Q` quand un
  son sous la coupure garde son niveau : le passe-bas et le passe-haut sont ramenés **à mi-chemin en décibels**
  (`(k/√2)^¼`), ni le bruit ne gonfle trop, ni le son ne s'éteint ; le passe-bande a son pic à 1.
* **Coefficients d'une voie compacts** (64 octets) : chaque programme lit ses champs, les autres attendent (`steps`
  sert aussi aux quatre pas de `XMOD`, `amount` à l'indice de `FM`, au lissage, à la décroissance, à la fuite).
  L'état temps réel est construit sur la pile au démarrage (`oc_realtime::start`) avec une voix par emplacement : une
  première mesure à 916 octets de voix et 468 de `Setup` laissait 2 160 octets de pile ; compactés, 4 192.
* **Quatre ports** : quatre prises, trois générateurs, comme le module d'inspiration, et la couleur tient sa prise.
* **Entrées assignables** : le standard ; la première affectation reste celle par défaut, jouable sans menu. Les noms
  ne sont pas assignables : un programme qui saute sous une CV bruitée n'aurait rien de musical.
* **Illustration mesurée** plutôt que calculée : c'est l'algorithme lui-même qui est montré, programme compris
  (spectre en raies d'un `CLUSTER`, colline d'un passe-bande, pente du rose, du brun, du violet ; histogramme à deux
  barres d'un carré, en pic à zéro du grit, plat du blanc, en cloche d'un bruit filtré). À cadence fixe et par
  l'applet, l'image est la même sur les trois backends et dans les écrans de référence. Bandes à Q constant : le
  blanc y monte de 3 dB par octave, le rose y est plat, comme sur un analyseur. Les bandes basses se lissent sur huit
  périodes, les hautes sur 512 échantillons au moins.
* **Menu** : catégorie `SOUND`, après `ACIDITY` ; `AppId` 11, en fin d'énumération (rang persisté).
* Programmes déterministes (graine fixe par voie) : tests et écrans de référence ne dépendent que des entrées.

Coûts mesurés à la reprise : `.text` +10,1 Kio estimés pour l'applet (42,3 Kio d'ITCM libres) ; état de l'applet
620 octets, désormais le plus gros, `Instance` 624 octets ; pile 4 192 octets libres. Sur l'hôte, quatre voies
filtrées 58 ns par échantillon, `Setup` 214 ns, `update` 1,7 µs (illustration comprise). Sur le module : à mesurer
(TESTING 9.3p).

## 5. Ce qui nous ferait changer d'avis

* `voice` au-delà de 2 µs par `ENTROPIC` sur le module, ou `audio` au-delà de la moitié de la période avec quatre
  instances : programmes allégés (cinq oscillateurs), filtre partagé entre voies, ou voies non routées déjà sautées
  ne suffisant pas, un banc de programmes plus court.
* `update` trop cher sous quatre instances (l'analyse tourne pour chacune) : l'analyse réservée à l'instance au
  focus, ou moins d'échantillons par tick.
* Une pile qui passe sous l'avertissement de 2 048 octets : construire l'état temps réel en place plutôt que sur la
  pile de `oc_realtime::start`, ou des coefficients d'une voie plus petits encore.
* Un repliement gênant à haute fréquence (`CLUSTER`, `SAWS`, `RING`, `XMOD` ne sont pas limités en bande, comme sur
  l'original) : PolyBLEP de `oc_dsp::blep` sur les carrés et les scies.

## Révision du 2026-12-06 : un seul générateur

L'utilisateur relève que `NOISE1` et `NOISE2` sont le même moteur en double : même banc de dix programmes, mêmes
réglages, seul l'aléa diffère. Il garde un seul générateur. Deux bruits de programme différents restent possibles par
deux instances de l'applet (D-046), chacune avec ses ports.

* **Trois voies et trois ports** : `NOISE` (le générateur), `GRIT`, `COLOR`, sur A, B, C au départ ; D reste libre
  pour une autre applet. `oc_dsp::entropic::LANES` vaut 3, le générateur rend 0 V sur la quatrième sortie.
* **Douze réglages en quatre pages** : `PROG`, `FREQ`, `SHAPE` ; `FILTER`, `CUTOFF`, `RESO` ; `DENSITY`,
  `G FILTER`, `G CUTOFF`, `G RESO` ; `COLOR`, `LEVEL`. Les noms de la sonde et du patch n'ont plus de numéro ; ceux du
  grit gardent leur `G`, que l'écran ôte (`CUTOFF` sous `GRIT`).
* **Entrées par défaut** : CV1 sur `CUTOFF`, CV2 sur `FREQ`, celles du générateur dans la première version ; CV3 et
  CV4 libres. Les quatre observables deviennent quatre : `FREQ NOW`, `CUTOFF NOW`, `DENSITY NOW`, `G CUTOFF NOW`.
* **Coûts** : état de l'applet 596 octets (`Instance` 600), pile 4 608 octets libres (+416), `.text` de l'applet
  10,0 Kio estimés.

## Révision du 2026-12-06 (suite) : une voie, un sélecteur d'algorithme, des pages contextuelles

L'utilisateur n'a pas besoin des trois générateurs à la fois, et relève que `FILTER`, `CUTOFF`, `RESO` ne
s'appliquaient pas à `COLOR`. Il demande une première page avec le sélecteur d'algorithme et, en dessous, ses
paramètres propres (contextuels : un programme, le grit et une couleur n'ont pas les mêmes), une deuxième avec le
filtre, une dernière avec `LEVEL` ; trois lignes de réglages au plus par page, pour une illustration plus grande.

* **Une voie, un port** `OUT` (A au départ). `Entropic` porte une `Lane` (ou `None` routée nulle part), la voix une
  `LaneVoice` ; le générateur rend la voie sur la première sortie, 0 V sur les autres.
* **`ALGO`** choisit parmi seize (`Program::ALL`) : les dix du banc, `GRIT`, les cinq couleurs. Sous lui, page 1 :
  `FREQ` et `SHAPE` pour un programme du banc, `DENSITY` pour le grit, rien pour une couleur. Chaque algorithme garde
  ses réglages (`FREQ` attend pendant que `GRIT` joue sur `DENSITY`). L'encodeur gauche ne parcourt que les réglages
  montrés ; la sonde voit les autres inactifs (`App::param_active`).
* **Page 2, le filtre**, pour tous les algorithmes, avec un quatrième mode **`OFF`** : une couleur garde son spectre
  à `OFF`, et peut aussi être filtrée. Plutôt que masquer la page pour une couleur, ce qui aurait rendu le filtre
  d'une couleur impossible.
* **Page 3, `LEVEL`.** Au plus trois lignes : l'illustration prend 32 pixels de haut au lieu de 24 (histogramme de
  32 niveaux, barres du spectre de 31 pixels à 1,5 dB par pixel).
* **Titre** : `ENTROPIC`, et hors de la première page le nom de l'algorithme que l'image montre (sur la première,
  `ALGO` le dit déjà).
* **Huit réglages**, six assignables ; CV1 sur `CUTOFF`, CV2 sur `FREQ` au départ.
* **Coûts** : état 604 octets (`Instance` 608), pile 5 056 octets libres (5 568 sur `master`), `.text` de l'applet
  9,8 Kio estimés, 43,4 Kio d'ITCM libres.

## Révision du 2026-12-06 (fin) : une couleur à pente continue, échantillonnée au besoin

L'utilisateur relève qu'une couleur n'a aucun réglage. Deux sont retenus parmi ceux proposés (le troisième, un bruit
en boucle, écarté) :

* **`SLOPE`** : les cinq couleurs deviennent un seul algorithme, `COLOR` (`ALGO` parmi douze). Sa pente va de −6 à
  +6 dB/oct par demi-décibel, assignable à 3 dB/oct par volt (brun à violet sur −2 à +2 V). Elle se lit sous le nom de
  la couleur là où elle en a un (`BROWN`, `PINK`, `WHITE`, `BLUE`, `VIOLET`, demande de l'utilisateur), sinon en
  décibels (`-4.5DB`). Le rouge, demandé, est un autre nom du brun : même pente, pas de nom de plus (dit dans le
  guide). Les cinq couleurs sont calculées des mêmes tirages à chaque échantillon et la pente mêle les deux nommées
  qui l'encadrent : une pente approchée entre elles, suffisante pour un bruit, et aucun clic quand elle bouge ; le
  coût, cinq bruits au lieu d'un, reste de quelques additions.
* **`RATE`** : un échantillonneur-bloqueur sur la couleur, de 20 Hz à 20 kHz à 1 V/oct, `OFF` en butée haute. Le bruit
  devient granuleux, son spectre se replie en raies, ses niveaux en marches.
* **Filtre `OFF` au départ** (et en tête de la liste) : une couleur garde sa pente sans y penser ; le filtre se met en
  marche à la page 2.
* **Coûts** : état 620 octets (`Instance` 624), pile 4 968 octets libres, `.text` de l'applet 10,6 Kio estimés.
* **Écran** (demande de l'utilisateur, même jour) : plus de nom d'algorithme au titre, `ENTROPIC` seul ; l'illustration
  descend d'une demi-ligne, 28 pixels de haut (histogramme de 28 niveaux, pair : 0 V entre les deux du milieu ; barres
  de 27 pixels à 1,5 dB, 40,5 dB de course), une demi-ligne d'air sous les réglages.
* **Retour à quatre lignes** (demande de l'utilisateur, même jour), l'histogramme jouant autant à 24 niveaux qu'à 28 :
  deux pages, `ALGO` et ses réglages (la quatrième ligne vide au besoin), puis `FILTER`, `CUTOFF`, `RESO`, `LEVEL` ; le
  filtre n'est jamais remonté en page 1, pour rester où la main le trouve. Illustration de 24 pixels sous les réglages,
  sans air, barres de 23 pixels à 2 dB comme dans la première version.

## Révision du 2026-12-06 (soir) : cinq algorithmes, enveloppe, crush, boucle, distribution, `RANDOM`

L'utilisateur retient toutes les idées proposées :

* **Cinq algorithmes** (`ALGO` parmi dix-sept) : `BAND` (bruit blanc passé dans un passe-bas à un pôle, multiplié par
  un sinus à `FREQ` : une bande accordée, `WIDTH` de 0,5 % à 100 % de la fréquence, niveau ramené par le calcul de la
  variance), `METAL` (bruit blanc dans six résonateurs TPT aux rapports des oscillateurs de cymbale de la TR-808,
  `SHAPE` les écarte d'un amas à ces rapports, `SUSTAIN` le Q de 2 à 128 ; niveau ramené par la bande équivalente de
  bruit de chacun), `CHAOS` (application logistique cadencée, `r` de 3 à 4), `VELVET` (une impulsion ±1 par période
  d'une grille, à une place tirée), `BYTE` (huit formules de *bytebeat* d'un compteur cadencé, `FORMULA`). Les
  résonateurs de `METAL` : 48 octets de coefficients et 48 d'état de plus par voie.
* **`DIST`** pour `GRIT` et `COLOR` : uniforme, gaussienne (quatre tirages sommés, même écart type) au milieu, binaire
  (le signe) en haut, mêlées entre.
* **`CRUSH`** en page 2 : des bits ôtés après le filtre (`OFF`, puis 15 à 1 bits), troncature vers zéro.
* **Entrée `TRIG` et `DECAY`** (« DELAY » dans la demande, lu `DECAY`) : un front relance une enveloppe (attaque
  immédiate, chute à un dixième en `DECAY`, de 2 ms à 2 s ; `OFF` en haut : pas d'enveloppe). Le front traverse les
  paramètres par un compteur `strike`, comme dans `ACIDITY` (D-051).
* **`LOOP`** en page 3 : la source repart de sa graine à une cadence de 10 Hz à 10 kHz (`OFF` en bas) : le même
  morceau de bruit, une hauteur à cadence rapide ; un algorithme d'oscillateurs est resynchronisé.
* **Port `RANDOM`**, de type `Cv` (B au départ) : un niveau tiré de 0 à 5 V à `RND RATE` (0,05 à 51 Hz), ou à chaque
  front de `TRIG` (`TRIG` en bas de course), tenu entre deux. L'utilisateur voulait lire `OUT` par le routage interne
  pour moduler la résonance d'`ACIDITY` : un port audio n'a pas de niveau tenu à publier (ses échantillons sont rendus
  dans l'interruption), `RANDOM` en a un. Le bus ne lisait que les générateurs de niveaux (`Basic`) ;
  `Params::held_level` donne désormais le niveau tenu de toute voie qui en a un, le second de `ENTROPIC` compris.
* **Pages** : `ALGO` et ses réglages (quatre lignes pour `COLOR` et `METAL`) ; `FILTER`, `CUTOFF`, `RESO`, `CRUSH` ;
  `DECAY`, `LEVEL`, `LOOP`, `RND RATE`.
* **Coûts** : `.text` de l'applet 15,1 Kio estimés (35,6 Kio d'ITCM libres), état 776 octets (`Instance` 776), pile
  4 224 octets libres ; sur l'hôte, `METAL` filtré et écrasé 38 ns par échantillon, `Setup` 118 ns.

## Révision du 2026-12-06 (nuit) : les données de chaque algorithme en enum

L'utilisateur relève la taille de l'état d'`ENTROPIC` (776 octets) et demande si l'algorithme n'est pas un enum, à la
taille du pire cas. Il ne l'était qu'en partie : `Program` était un enum, mais les coefficients d'une voie et son état
étaient des structures plates portant les champs de tous les algorithmes (partagés à la main, `steps`, `amount`), la
somme plutôt que le pire cas. Ils deviennent des enums :

* **Coefficients** (`entropic/kind.rs`, `Kind`) : une variante par programme, ses données seules (`Cluster` ses six
  pas, `Metal` ses résonateurs, `Color` sa couleur…), à côté du commun (filtre, crush, boucle). `LaneCoefficients`
  140 → 96 octets (sur l'hôte).
* **État** (`source.rs`, `State`) : une variante par famille (oscillateurs, programmes cadencés, grit, couleur, bande,
  métal), le générateur aléatoire à part. `Source` 136 → 60 octets. Un changement de famille repart d'un état neuf ;
  un changement de réglages garde l'état.
* **Effets** : `EntropicVoice` 316 → 196 octets, `Coefficients` 156 → 112 ; état de l'applet 776 → 656 octets ; pile
  4 224 → 4 896 octets libres. Sortie identique : tests du DSP et écrans de référence inchangés.

L'analyse de l'illustration (336 octets) reste dans chaque instance. La partager par l'hôte (une zone prêtée à
l'instance au focus) allégerait `Instance` d'environ 500 octets, mais l'image repartirait de zéro à chaque changement
de focus : l'utilisateur l'écarte, l'image d'une instance doit être là quand on y revient. Chaque instance continue
donc d'analyser sa voie hors écran.
* **Histogramme en `u16`** (demande de l'utilisateur, même nuit) : les comptes en seizièmes, une perte de 5/256 par
  tick arrondie au-dessus (0,980 gardé, comme les 0,98 en `f32`) ; 48 octets de moins par instance, image au pixel
  près en bout de barre. Le spectre garde ses vingt bandes : sa finesse compte. État de l'applet 608 octets, pile
  5 112 octets libres.


## Révision du 2026-12-06 (sur le module) : aucune entrée assignée au départ

Sur le module, l'utilisateur entend `CLUSTER` « par impulsions » alors que `TRIG`, `LOOP` et `DECAY` sont à `OFF`, et
pas dans VCV Rack. La sonde montre la cause : une rampe descendante externe (≈ 2,9 V → 0,2 V en 0,75 s) arrive sur CV2,
assignée par défaut à `FREQ` ; la hauteur tombe de trois octaves à chaque cycle. Dans Rack, CV2 n'est pas branchée.
Dans un patch réel, CV2 porte souvent autre chose, destiné à un autre applet : une affectation implicite de la hauteur
y surprend plus qu'elle ne sert. L'utilisateur demande de la retirer de l'initialisation, puis CV1 sur `CUTOFF` pour
la même raison : dans le même patch, CV1 porte la note de `MELODY` destinée à `ACIDITY`.

* **Entrées par défaut** : aucune ; chaque réglage s'assigne dans son sous-menu. Une instance déjà en place (ou un
  patch enregistré) garde ce qu'elle avait.
