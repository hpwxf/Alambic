# D-051 — Applet Acid : une voix façon TB-303 (oscillateur, diode ladder, enveloppes, accent, slide)

| | |
|---|---|
| **Identifiant** | D-051 |
| **Date** | 2026-12-03 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | `816f168` (ADR, plan `docs/plan/etape-18-acid.md`) ; DSP `a753c79` ; applet `5b54937` ; docs et scénario `b41a61e` ; mesures sur le module `48bcd94`, `6db6aaa` ; clôture de l'étape : le commit suivant (branche `acid`, sur `master`) |
| **Relations** | troisième générateur de D-044, composé dans `apps/sound.rs` ; DSP dans `oc-dsp` en `f32` (D-038, D-039), préparé par `Generator::setup` (D-040) ; applet au registre de D-043 ; ports routés par D-046 et D-048 ; entrées CV par `oc_core::modulation` (D-036, D-045) ; `MELODY` (D-047) comme séquenceur interne |

## 1. Contexte

L'utilisateur demande (2026-12-03) s'il est possible d'ajouter une « ACID VOICE », avec des caractéristiques qu'on
lui a suggérées :

* oscillateur scie / carré, éventuellement avec PWM ;
* enveloppe dédiée au cutoff ;
* résonance et saturation, si le traitement est réalisable ;
* accent pilotable par CV ou trigger ;
* gestion du slide et du tie.

C'est le premier applet qui joue des notes, et non un son tenu : le son dépend de fronts (gate, accent) qui arrivent
au rythme du contrôle (1 kHz), alors que les enveloppes, le glissé et le filtre évoluent à l'échantillon
(47 619 Hz). C'est aussi le premier filtre résonant, avec une coupure qui varie à chaque échantillon.

## 2. Options envisagées

* **Filtre** : ladder à transistors à 4 pôles (Moog), TPT, moins cher, 24 dB/oct, résonance grasse ; diode ladder
  (TB-303), étages couplés qui se chargent l'un l'autre, résonance plus fine et décalée en fréquence, environ deux
  fois plus cher ; filtre à variables d'état (SVF) à 2 pôles, le moins cher, loin du caractère.
* **Non-linéarité du filtre** : aucune (linéaire, `DRIVE` en sortie seulement) ; `tanh` à chaque étage (résolution
  itérative, coûteuse) ; un seul `tanh` sur l'entrée de la boucle, appliqué après une résolution linéaire du retour
  (« cheap ZDF » de Zavalishin).
* **Fronts** : la gate en niveau dans les paramètres (`Params`), le générateur détectant ses fronts ; un compteur de
  notes (`strike`) qui avance à chaque note déclenchée, et que le générateur compare au sien.
* **Slide** : à la détection d'un changement de note pendant une gate tenue (fragile avec une CV bruitée) ; un RC
  sur la hauteur, engagé par une entrée `SLIDE` ; le même RC, engagé aussi quand la gate est tenue sans nouveau front
  (legato, sémantique du TB-303).
* **Accent** : une entrée trigger lue au front de gate ; une entrée CV continue (quantité d'accent) ; un port
  d'accent ajouté à `MELODY` (ses quatre ports sont pris : il faudrait plus de voies que de sorties, ou un mode).
* **Sorties** : le son seul ; le son et l'enveloppe du filtre (rendue à l'échantillon, pour un filtre ou un VCA
  externe).

## 3. Ce que l'assistant a proposé

Réalisable sans toucher au mécanisme : un générateur de plus (D-044), le DSP dans `oc-dsp` en `f32`, une applet
`ACID` dans `SOUND`. L'oscillateur est la scie PolyBLEP du supersaw, en fondu vers une pulse de largeur réglable
(PWM). Le filtre est un diode ladder ZDF, avec un `tanh` sur l'entrée de la boucle et un `DRIVE` en sortie. Une
enveloppe du filtre est déclenchée à chaque note, avec un accent qui l'amplifie et le circuit d'*accent sweep* du
303. Les fronts passent par un compteur `strike`. Le slide est un RC sur la hauteur, engagé par `SLIDE` ou par le
legato ; le tie est une gate tenue sur la même note, qui ne redéclenche rien. Les trois questions de périmètre ont été
posées à l'utilisateur : accent dans `MELODY`, filtre, sortie d'enveloppe.

## 4. Ce que nous avons décidé, et pourquoi

Réponses de l'utilisateur (2026-12-03) : entrée `ACC` seule (`MELODY` inchangé), diode ladder ZDF, sorties `OUT` et
`ENV`. Le reste suit la proposition :

* **Générateur** `Acid` (`apps/acid/generator.rs`), troisième variante de `Sound`. Paramètres en entiers (`Eq`,
  `Hash`) : fréquence (mHz), forme, largeur, coupure, résonance, `ENV MOD`, `DECAY`, accent, temps de glissé,
  `DRIVE`, niveau ; gate, glissé engagé, accent de la note et compteur `strike`. `setup` calcule tous les
  coefficients (D-040). `apply` copie, et redéclenche les enveloppes quand `strike` diffère de celui de l'état : une
  comparaison, aucune division.
* **DSP** (`oc-dsp::acid`), à l'échantillon, en `f32` :
  * hauteur en octaves suivie par un RC (coefficient 1 sans glissé), pas de phase par `exp2` ;
  * scie PolyBLEP, mise en commun avec le supersaw (`oc_dsp::blep`), et passe-haut à 20 Hz contre le continu de la
    pulse ;
  * diode ladder linéaire de Zavalishin (quatre étages couplés, le dernier à double gain : auto-oscillation à
    `k = 17`, pic à `√2·ωc`), intégré par trapèzes (TPT) : système tridiagonal résolu par Thomas, le retour par une
    division, puis le `tanh` d'entrée ; compensation partielle de la perte de grave due à la résonance ;
  * enveloppe du filtre (attaque de 3 ms, décroissance exponentielle `DECAY` ; la plus courte sur une note accentuée,
    comme sur le 303) ; enveloppe du VCA (attaque de 1 ms, relâchement de 8 ms à la chute de la gate) ; *accent
    sweep* (RC sur l'enveloppe accentuée, plus lent quand la résonance monte) ;
  * `DRIVE` par `tanh` normalisé, sauté à 0 %.
  
  Approximations sans `libm` (`oc_dsp::approx`) : `exp2` (polynôme de degré 5, erreur relative 1e-7), `tan`
  (Padé [5/4], 8e-6 jusqu'à 0,42·fs), `tanh` rationnel borné (C¹).
* **Coupure** : `CUTOFF` est la fréquence du pic de résonance, de 50 Hz à 10 kHz. `ENV MOD` l'élève de 0 à
  5 octaves ; l'accent, jusqu'à 3 octaves de plus. Elle est bornée à 0,42·fs.
* **Fronts** : le front montant de `GATE` avance `strike` et lit `ACC` (haut, ou capté dans le même tick). La gate
  basse relâche le VCA ; l'enveloppe du filtre décroît, gate ou non, comme sur le 303.
* **Slide et tie** : le glissé (RC, `SLIDE` de 10 à 200 ms, 60 ms au départ) est engagé quand l'entrée `SLIDE` est
  haute, ou quand `LEGATO ON` et la gate est haute sans front à ce tick. Une note liée glisse, une note redéclenchée
  saute : c'est le 303, et `MELODY` (`LEGATO`) le joue sans câble. Le tie est une gate tenue sur la même note : rien
  ne redéclenche. Aucun changement de note n'est détecté, donc le bruit de `CV1` ne déclenche rien.
* **Applet** `ACID`, catégorie `SOUND`, `AppId` 8 (après `MELODY`, index persisté) :
  * réglages en trois pages de quatre : `NOTE`, `WAVE`, `WIDTH`, `LEVEL` / `CUTOFF`, `RESO`, `ENV MOD`, `DECAY` /
    `ACCENT`, `SLIDE`, `DRIVE`, `LEGATO` ;
  * tous assignables sauf `LEGATO` ; `NOTE` prend `CV1` au démarrage, comme `SUPERSAW` ;
  * ports d'entrée `GATE`, `ACC`, `SLIDE` (`TR1` à `TR3`) ; ports de sortie `OUT` et `ENV` (0 à 5 V), tous deux
    `Audio` : un port `Cv` doit publier un niveau tenu que le routage interne lit, ce que ni l'un ni l'autre n'est.

Pourquoi : chaque caractéristique demandée est tenue, au plus près du 303 là où le modulaire le permet. Le budget le
permet :

* période de 21 µs ; `audio` à 6,4 µs avec quatre `SUPERSAW` ;
* environ 9 divisions par échantillon pour une voix (14 cycles chacune), cible de 2,5 µs par voix, à mesurer ;
* ITCM : 40,8 Kio libres pour environ 12 Kio estimés.

Le compteur `strike` fait passer un front par des paramètres publiés une fois par tick, sans file d'événements. Le
glissé engagé par la gate tenue évite toute détection de note.

## 5. Ce qui nous ferait changer d'avis

* `voice` au-delà de 2,5 µs par ACID sur le module, ou `audio` au-delà de la moitié de la période avec quatre
  instances : coefficients du filtre recalculés tous les N échantillons, ou ladder à transistors.
* Un repliement audible à forte résonance ou sous `DRIVE` (mesuré comme pour le supersaw, exemple `aliasing`) :
  suréchantillonnage ×2 du filtre seul.
* Un séquenceur courant qui sort ses slides sans tenir la gate (le glissé serait alors redéclenché) : l'entrée `SLIDE`
  supprimerait aussi le redéclenchement.
* Un besoin d'accents venus de `MELODY` : un mode de ports (`CH2` → `ACC`), en révision de D-047.

## Révision du 2026-12-04 : `ACIDIY`, `SHAPE` et `WIDTH` communs avec `SUPERSAW`

L'utilisateur demande de renommer l'applet `ACIDIY` et relève que son réglage de forme s'appelle `WAVE` quand celui
de `SUPERSAW` s'appelle `SHAPE`, sans le petit dessin de la forme d'onde ; le dessin doit être commun aux deux apps.

* Le nom affiché (menu, titre, sonde) devient `ACIDIY` ; les identifiants du code (`AppId::Acid`, `apps::acid`,
  `oc_dsp::acid`) ne changent pas.
* `WAVE` devient `SHAPE` (et `Acid::wave` devient `Acid::shape`) : les deux oscillateurs fondent la même scie de
  `oc_dsp::blep` vers la même pulse, le réglage est le même.
* `oc_core::apps::common::shape` (pas une applet, rangé par D-052) tient ce que les deux partagent : `SHAPE_SPEC` et `WIDTH_SPEC`, leurs `Rate`
  (20 % par volt, toute la course de `WIDTH` sur 0 à 5 V) et le dessin de deux périodes entre le libellé de `SHAPE` et
  sa valeur, autrefois propre à `SUPERSAW`. Côté DSP, `oc_dsp::blep` tient `SQUARE_WIDTH`, `NARROWEST_WIDTH` et
  l'avance de la seconde dent de scie (`pulse_lead`), qui étaient copiés dans les deux modules.
* Seul écart de comportement : `MUL` sur `WIDTH` dans `SUPERSAW` multiplie maintenant la largeur entière, comme
  `ACIDIY` et tout `Rate` (un carré sous 2,5 V donne 25 %), et non plus son écart au plus étroit (27,5 %). Les deux bornes, le plus
  étroit à 0 V et la valeur du panneau à 5 V, sont inchangées.

## Révision du 2026-12-04 (suite) : `ACIDITY`, jusque dans le code

L'utilisateur choisit finalement `ACIDITY`, et de l'assumer jusqu'au bout : le nom affiché (menu, titre, sonde,
rapport de `cargo xtask size`) et le code le portent. Les modules deviennent `oc_core::apps::acidity` et
`oc_dsp::acidity`, les types `AcidityApp`, `Acidity` (les paramètres du son), `AcidityVoice`, `AcidityGenerator`,
`AciditySetup`, `AppId::Acidity` ; les tests, le scénario du simulateur (`acidity.scn`), les bancs et le script de
profil (`scripts/profile-acidity.sh`, `probe select acidity`) suivent. `AppId` garde son rang (8) : les réglages
sauvegardés le lisent par rang. Un patch TOML (D-050) qui nomme l'app `ACID` ou `ACIDIY` ne se charge plus.
L'historique (ce fichier jusqu'ici, `docs/plan/etape-18-acid.md`, `docs/plan/avancement/etape-18.md`, le bilan de
l'étape 18 dans `PLAN.md`) garde le nom d'alors. Le `MENU_NAMES` de `xtask` ajouté par la révision précédente
disparaît : le module porte le nom du menu.


## Révision du 2026-12-04 (écran) : l'enveloppe tracée, un visage, plus de fréquence au titre

L'utilisateur trouve les voyants `GATE`, `ACC`, `SLIDE` utiles mais secs, et la fréquence au titre inutile. Après
des maquettes au pixel près, il retient : sous les réglages, la trace de l'enveloppe du filtre sur la largeur
restante, un visage à droite, les voyants serrés à gauche sur la dernière ligne, le titre sans la fréquence.
Il écarte une frise des notes jouées : c'est au générateur de notes (`MELODY`) de les montrer, pas à la voix.

* **La trace est la sortie `ENV`** (0 à 5 V : 4 V au sommet de l'enveloppe, 1 V de plus sous un accent plein), une
  colonne toutes les 16 ms, environ 1,6 s à l'écran. Une première version traçait la coupure jouée sur sa course de
  7,6 octaves : à 14 px de haut, une note à `ENV MOD` 50 % n'y montait que de 2 à 4 px. La sortie `ENV` se lit sans
  réglage, et c'est ce que porte le jack B quand il est routé.
* **L'applet fait tourner l'enveloppe de la voix, pas une copie** : `oc_dsp::acidity::FilterEnvelope` (l'enveloppe
  du filtre et l'*accent sweep*, sa frappe comprise) sort de `AcidityVoice`, qui s'en sert telle quelle (échantillons
  identiques, tests de `oc-dsp` inchangés) ; l'applet en garde une à 1 kHz, préparée par `Coefficients::new` à ce
  rythme quand la résonance, `DECAY`, `ACCENT` ou la note changent. Les applets ne voient toujours pas la voix d'un
  backend (D-044) ; lire `cv_out` aurait rendu la trace muette dès que `ENV` n'est routé nulle part.
* **Le visage** (23 px, en vidéo inverse comme le smiley jaune : traits sombres sur un disque allumé) répète ce
  que montrent les voyants, pour le plaisir : bouche ouverte sous la gate, yeux écarquillés sous un accent, regard de
  côté et sifflement pendant un glissé, dents serrées à `RESO` ou `DRIVE` de 80 % et plus, clignement au repos,
  endormi après 4 s sans gate. Une humeur plus vive s'affiche aussitôt, une plus calme après 250 ms : il ne tressaute
  pas entre deux doubles-croches.
* **Le voyant `SLIDE` et le visage montrent un glissé en cours**, et non `Note::glide` : avec `LEGATO ON` (le
  réglage de départ), toute gate tenue plus de 2 ms met `glide` à vrai, et le voyant clignotait à chaque note, sans
  `TR3` ni changement de hauteur. Il s'allume quand la hauteur a bougé (de plus de `PITCH_MOVE_PERMILLE`, pas le
  bruit d'une CV) pendant que la note glissait, au plus le temps de `SLIDE` ; une note frappée sur une nouvelle
  hauteur saute, même si `LEGATO` la tient ensuite. La sonde garde `GLIDE`, l'état de la note.
* **Coût** (relevé dans `docs/plan/avancement/etape-18.md`) : `.text` +3,3 Kio, 968 o de pile en moins (3 528 o
  libres), l'état d'`ACIDITY` que construit `Instance::new` ayant grandi de la trace.

## Révision du 2026-12-04 (entrées) : `GATE` et `STRIKE` séparés, `VCA DECAY`

`TR1` tenait deux rôles : son front frappait la note, son niveau ouvrait le VCA. Ils deviennent deux ports d'entrée
(révision du même jour de D-046) :

* **`GATE`** (le niveau : le VCA, la liaison, le legato), sur `TR1`, normalisé haut : routé sur `OFF` (`OPEN` à
  l'écran), le VCA reste ouvert, comme un oscillateur sans VCA.
* **`STRIKE`** (le front : l'enveloppe du filtre repart, le VCA aussi, l'accent est pris), sur `OFF` au départ et
  normalisé sur la source de `GATE` (`=GATE` à l'écran) : rien ne change pour un patch existant, et une gate routée
  ailleurs frappe aussi. Routé sur une prise, il frappe seul : avec `GATE` à `OPEN`, chaque front pince un son
  continu par le filtre ; sans frappe, c'est un bourdon. Le voyant `STRIKE` reste allumé 50 ms après une frappe,
  pour qu'un trigger d'une milliseconde se voie. L'accent se prend dans les 2 ms qui suivent la frappe, et le legato
  glisse une fois la gate tenue 2 ms après elle.

La voix change sur deux points :

* **Une gate qui monte ouvre le VCA**, frappe ou non ; seule la frappe le rouvrait.
* **`VCA DECAY`**, le 13ᵉ réglage, seul sur une 4ᵉ page (ajouté en dernier, pour garder le rang des autres) : le temps
  que met le VCA, gate tenue, à tomber au dixième, de 0,1 à 3 s, puis `HOLD`, qui le tient. Sur le TB-303, cette
  retombée est fixe, vers 3 s : une note tenue s'éteint d'elle-même, et une gate forcée haute ne fait pas un bourdon ;
  le Devil Fish la rend réglable, jusqu'au maintien infini. Départ à 3 s, celui du 303 ; elle remplace une constante de
  temps fixe de 2 s (le dixième vers 4,6 s). Elle prend une entrée, sa course sur 0 à 5 V, `HOLD` en haut.

À l'écran, les voyants passent en police 4×6 pour faire place à `STRIKE` (`GATE`, `STRIKE`, `ACC`, `SLIDE`), et le
visage gagne un pixel à droite : il touche le bas et le bord droit de l'écran. Le visage chante tant que `GATE` est
haut, et ne s'endort donc plus à `OPEN`.

## Révision du 2026-12-05 : l'état d'`ACIDITY` allégé

`cargo xtask size` donne maintenant la taille de l'état de chaque applet : celui d'`ACIDITY` (768 o) était le plus
gros et fixait la taille d'`Instance`, que `AppHost::select_at` construit sur la pile. La trace y gardait des copies
entières dont elle n'utilisait qu'une petite part :

* **`EnvelopeCoefficients`** : ce dont l'enveloppe du filtre et l'*accent sweep* dépendent (attaque, deux retombées,
  balayage, crête, accent ; 24 o) sort de `Coefficients` (104 o), qui le contient. `FilterEnvelope` le prend avec la
  note, la voix comme l'applet : une seule définition, échantillons identiques. La trace ne garde que lui, préparé par
  `EnvelopeCoefficients::new`, au lieu de `Coefficients::new`.
* **La clé** qui dit quand le préparer à nouveau ne garde que la résonance, `DECAY`, `ACCENT` et la note (10 o), au
  lieu d'un `Acidity` entier (32 o).
* **Les colonnes** : la hauteur (moins de 16 px) sur quatre bits, deux par octet, et l'accent sur un bit ; 62 o au
  lieu de 98. Le rendu est identique au pixel près.

L'état passe de 768 à 628 o, `Instance` de 768 à 632 o (`MELODY` suit à 500 o) ; la pile au plus profond de 13 072 à
12 264 o, `.text` de 0,9 Kio (relevés dans `docs/plan/avancement/etape-18.md`). Le reste de l'état est surtout
`Modulations<12>` (420 o), commun à toutes les applets.
