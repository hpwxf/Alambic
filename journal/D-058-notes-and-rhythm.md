# D-058 — Les hauteurs d'un côté, le rythme de l'autre : `NOTES` et `RHYTHM`, à côté de `MELODY`

| | |
|---|---|
| **Identifiant** | D-058 |
| **Date** | 2026-12-05 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | branche `melody-timing` (issue #43) : cette entrée, puis la mise à jour dans l'ordre du routage (révision de D-048), `RHYTHM`, `NOTES`, `MELODY` remise comme sur `master` |
| **Relations** | issue #43 ; reprend le rythme de la branche `melody-timing` (révisions de D-047 du 2026-11-27, suites 1 et 2) ; s'appuie sur le routage interne de D-048 et sa révision du 2026-12-05 (ordre de mise à jour) ; ports de D-046 ; freeze de D-049 ; état propre d'une app de D-050 ; réglages communs de D-052 ; applet neuve de D-057 |

## 1. Contexte

`MELODY` (D-047) fait deux choses dans une applet : des hauteurs (une place par pas dans une fenêtre, quantifiée sur
une gamme) et un rythme (quels pas jouent, lesquels se lient, et depuis la branche `melody-timing` combien de temps
chacun dure, redistribué sur un groupe de périodes). Dans le code, les deux moitiés sont déjà indépendantes : les
hauteurs ne dépendent que du pas atteint, le rythme que des `Beat`.

L'utilisateur demande (2026-12-05) de séparer les rôles : la séquence mélodique d'un côté, la génération de rythme de
l'autre, éventuellement plusieurs générateurs selon le style (meloDICER, Gamut Repetitor, Multi Repetitor). Pour
comparer, `MELODY` reste telle qu'elle est sur `master` ; les nouvelles apps s'ajoutent à côté, et l'utilisateur
arbitrera à l'usage.

## 2. Options envisagées

* **Où vit le rythme de la branche** : dans `MELODY` (le travail de la branche tel quel) ; dans une applet de rythme
  seule, `MELODY` revenant à `master`.
* **Combien d'applets de rythme** : une seule, qui grandira par styles ; une par style, au même contrat de ports, que
  `NOTES` suit sans savoir laquelle l'horloge.
* **Le code commun** : les hauteurs de `NOTES` prises dans `MELODY` (`scale`, `window`, et le tirage des places de
  `sequence`) ; un module partagé où `MELODY` puiserait aussi ; une copie des tirages, `MELODY` restant intouchée.
* **Le lien entre les deux** : un port interne lu au tick précédent (D-048 tel quel), la hauteur arrivant alors 1 ms
  après la gate ; ou les emplacements mis à jour dans l'ordre du routage (révision de D-048 du 2026-12-05).
* **Ce que `NOTES` donne pour gate** : rien (la gate de `RHYTHM` routée directement) ; une gate à elle, avec un tempo ;
  l'écho d'une entrée `GATE` dans le même tick que la hauteur.

## 3. Ce que l'assistant a proposé

La proposition de l'issue #43, adaptée à la demande :

* deux applets neuves, `RHYTHM` et `NOTES`, catégorie `SEQUENCE`, `AppId` 9 et 10 (après `ACIDITY`) ; `MELODY`
  remise comme sur `master`, code, tests, écrans et guide ;
* **`RHYTHM`** : le rythme de la branche (`DENSITY`, `LEGATO`, `PROB` du rythme, `REROLL`, `VARIATION`, `GROUP`,
  `GRID`, `SKEW`, `GATE`, `LENGTH`), `timing.rs` déplacé dans `apps/rhythm/` ; entrées `CLOCK`, `RESET` ; ports
  `TRIG` (une impulsion par pas atteint, joué ou non), `GATE` (un silence : un trigger sans gate ; une liaison : une
  gate tenue sur deux triggers), `ACCENT` (le poids de durée du pas, de 0 à 5 V), `LOOP` (une impulsion avec le premier
  trigger de chaque tour) ;
* **`NOTES`** : les hauteurs de `MELODY` sans le rythme (`LENGTH`, `PROB`, `KEY`, `CHORD`, `OCTAVE`, `TRANSPOSE`,
  `JUMP`, `SPREAD`, `CENTER`, `BIAS`, `REROLL`) ; entrées `CLOCK`, `RESET`, `GATE` ; ports `NOTE`, `CH1`, `CH2`,
  `GATE` ; ni tempo ni plan ;
* `RHYTHM` → `NOTES` lié par la page de routage (`CLOCK <- n:TRIG`, `RESET <- n:LOOP`, `GATE <- n:GATE`) ; avec des
  `LENGTH` égales, la paire joue ce que joue `MELODY` ; d'autres générateurs de rythme pourront venir au même contrat
  de ports ;
* les hauteurs de `NOTES` réutilisent `melody::scale` et `melody::window`, inchangés ; le tirage des places est
  recopié de `melody::sequence` dans `notes::sequence`, pour que `MELODY` ne bouge pas pendant la comparaison.

## 4. Ce que nous avons décidé, et pourquoi

La proposition, l'utilisateur ayant tranché les points ouverts de l'issue par sa demande : `MELODY` gardée telle quelle
à côté, les noms `NOTES` et `RHYTHM` de l'issue, l'arbitrage à l'usage.

* **Le rythme quitte `MELODY`.** Les révisions de D-047 faites sur la branche (rythme redistribué par groupe, `SKEW`,
  colonnes à la largeur des pas) décrivent maintenant `RHYTHM` ; D-047 le dit dans une révision datée. Comparer
  `MELODY` de `master` et la paire n'a de sens que si `MELODY` ne bouge pas.
* **Une applet de rythme pour commencer**, au contrat de ports `TRIG`, `GATE`, `ACCENT`, `LOOP` : tout générateur qui
  le tient peut horloger `NOTES`. Le style Multi Repetitor (plusieurs voies de triggers, accents, motif euclidien) est un
  lot suivant, une applet de plus ou des modes de `RHYTHM`, à décider à l'usage. Le style Gamut Repetitor est du côté
  des hauteurs : une instance de `NOTES` par voie.
* **Le temps d'un trigger interne.** Une impulsion de `TRIG` ou `LOOP` dure 1 ms (`TRIGGER_MICROS`) et au moins un tick,
  pour qu'une entrée qui la lit la voie haute un tick puis basse le suivant. Deux pas à moins de 2 ms l'un de l'autre :
  le second est absorbé, comme un pas sans unité ; il n'envoie rien, `NOTES` ne bouge pas, et `LOOP` → `RESET` réaligne
  les deux boucles à chaque tour.
* **`LOOP` part avec le premier trigger du tour**, pas avec le pas 1 : un pas 1 absorbé déplacerait sinon l'alignement
  de tout le tour. `NOTES` arme sur `RESET` avant de lire `CLOCK` dans le même tick, donc ce premier trigger joue son
  premier pas.
* **La gate de `NOTES` est l'écho de son entrée `GATE`**, dans le tick où la hauteur change : un module en aval qui
  échantillonne la hauteur sur le front de la gate (S&H, quantificateur, voix numérique) lit la bonne note. Routée à
  `OFF`, l'entrée suit `CLOCK` (`Rest::Follows`, D-046) : seule, `NOTES` donne une gate de la largeur de l'horloge,
  sans tempo. Le délai des triggers (D-053) porte sur les deux entrées à la fois : hauteur et gate restent ensemble.
* **L'éditeur de `NOTES`** : l'encodeur droit déplace la note d'un degré, le clic droit tire une nouvelle note pour le pas ; pas de
  gate à basculer. **L'éditeur de `RHYTHM`** : colonnes à la largeur de la durée, barre à la hauteur du poids ;
  l'encodeur droit change le poids, le clic bascule le pas joué / muet, l'appui long tire à nouveau son rythme.
* **Le code.** `RHYTHM` a son `timing.rs` et son `pattern.rs` (rangs de jeu, de liaison, de poids) ; `NOTES` a son
  `sequence.rs` (les places), copie assumée de celui de `MELODY` sur `master` : si l'une des deux voies est abandonnée,
  rien n'est à démêler. `NOTES` puise `scale` et `window` dans `melody` ; ils iront dans un module commun si `MELODY`
  part.
* **Freeze (D-049).** Chaque applet figée tient ses propres tirages (`App::hold_draws`) ; figer `NOTES` laisse
  `RHYTHM` tirer. Tenir toutes les instances, proposé par l'issue, reste à décider à l'usage. `MELODY`, revenue à
  `master`, ne tient pas ses tirages.
* **Patch (D-050).** L'état propre de chaque applet (places de `NOTES`, rangs de `RHYTHM`) passe par
  `save_state` / `load_state` ; le fichier l'écrit en octets, comme pour toute app autre que `MELODY`. Une forme
  lisible viendra si l'usage la demande.

## 5. Ce qui nous ferait changer d'avis

* La paire qui ne remplace pas `MELODY` à l'usage (une hauteur et sa durée qu'on veut voir ensemble, deux
  emplacements de trop) : garder `MELODY` et retirer la paire, ou l'inverse si la paire convainc.
* Des pas absorbés trop fréquents sur une horloge rapide : un trigger plus court sur les ports internes, au tick près.
* Un deuxième générateur de rythme qui ne tient pas le contrat `TRIG` / `GATE` / `ACCENT` / `LOOP` : le revoir avant
  d'en ajouter un troisième.
* Un freeze de `NOTES` qui surprend parce que `RHYTHM` continue de tirer : tenir toutes les instances.

## Révision du 2026-12-05 : un contraste en octaves, `1/64`, les groupes à l'écran

**Contexte.** À l'essai dans le simulateur, l'utilisateur regrette qu'un pas édité ne puisse pas prendre plus de
place : avec le contraste linéaire (`w' = m + v·(w − m)`), le pas le plus lourd ne pèse que le double d'un pas du
milieu, soit 40 % d'un groupe de quatre ; il voudrait qu'à la limite un pas prenne presque tout son groupe. Il demande
aussi une grille plus fine, `1/64` et `1/64T`, le séparateur des groupes dessiné, et un pictogramme de `SKEW`, qu'il
décrit comme allant « du log à l'exp en passant par le linéaire ».

**Options.** Un poids d'édition au-delà des rangs tirés (le hasard inchangé, mais deux échelles) ; baisser les
autres pas du groupe quand on en monte un (intrusif) ; **un contraste en octaves**, `w' = 2^(K·v·(w − m)/m)`, le même
pour les tirages et l'édition.

**Proposé et décidé.**

* **Contraste en octaves**, `K = 4` (`CONTRAST_OCTAVES`) : à `VARIATION 100 %`, le pas le plus lourd pèse seize pas
  du milieu, le plus léger un seizième ; à 50 %, quatre et un quart. Un pas lourd contre trois pas du milieu prend
  13 unités sur 16 à `1/64` ; sa part tend vers le groupe entier quand les autres s'allègent. À 0 %, tous les pas
  restent égaux. Les tirages au hasard en deviennent plus contrastés à 100 % ; `VARIATION` les modère.
* **`1/64`** (quatre unités par période d'une horloge à la double croche) et **`1/64T`** (six), avant `FREE` ;
  l'index des grilles, pas encore publié, change.
* **`SKEW`** reste une puissance, `x^k`, `k` de ¼ à 4 : concave sous 0 (l'allure d'un logarithme), droite à 0,
  convexe au-dessus (l'allure d'une exponentielle) ; un carré de sept pixels la dessine à gauche de la
  valeur ; remplacée le même jour, à la demande de l'utilisateur, par la répartition qu'elle donne : sept barres
  aux places de poids tirés régulièrement, également espacées à 0, tassées à gauche (pas courts) au-dessus, à
  droite (pas longs) au-dessous. L'utilisateur l'imaginait plus centrée ou plus élargie ; c'est `VARIATION` qui
  resserre ou étale autour du milieu, `SKEW` pousse vers un bout. Sur sa demande, `VARIATION` a aussi ses sept
  barres, à la même colonne que celles de `SKEW` : sur l'échelle des octaves, toutes au milieu à 0 %, étalées sur la
  largeur à 100 % ; elles suivent l'entrée CV, même quand `SET` masque la valeur.
* **Les groupes** : une ligne pointillée dans l'espace entre deux colonnes, sous les rangs du pointeur.

**Ce qui ferait changer d'avis.** Des tirages trop extrêmes à `VARIATION 100 %` : un `K` plus petit, ou un réglage de
la portée du contraste. Un pas qu'on veut voir prendre tout son groupe sans toucher `VARIATION` : un poids d'édition à
part.

## Révision du 2026-12-05 (suite) : une durée propre par pas, à l'éditeur

**Contexte.** L'utilisateur demande quelle plage l'éditeur donne à un pas : elle devrait aller de la plus petite unité
(`1/64T`, moins encore en `FREE`) au groupe entier, et le `u8` lui semble limiter. L'éditeur réglait un poids (0 à 254,
par seize crans) : une part relative, qui dépend des autres pas et de `VARIATION`, sans effet à 0 %.

**Options.** Garder le poids, plus fin et plus large (`u16`) : toujours relatif. **Une durée absolue par pas**, prise
d'abord, les autres pas se partageant le reste par poids.

**Proposé et décidé.**

* Chaque pas peut avoir une durée propre (`Beat::fixed`, `Ticks`), en 48es de période (`TICKS_PER_PERIOD`, l'unité de
  `FREE`, dont chaque unité de grille est un multiple entier : 8 pour `1/64T`, 96 pour `1/8`) : un `u16`, un groupe de
  32 périodes en comptant 1 536.
* Le plan (`Plan::with_fixed`) arrondit chaque durée propre aux unités du groupe, une au moins ; s'il reste de la
  place et des pas sans durée propre, ceux-ci se partagent le reste par poids, absorbés s'il ne reste rien ; sinon les
  durées propres se partagent tout le groupe en proportion, qui finit toujours sur l'horloge.
* L'éditeur : l'encodeur droit part de la durée du pas (sa part, s'il n'en a pas de propre) et avance d'une unité de
  `GRID` par cran (deux 48es en `FREE`), d'une unité au groupe entier, et s'arrête aux deux bouts ; en `FREE`, il
  descend jusqu'à un 48e. D'abord, sous une unité, le pas revenait à sa part par poids, souvent plus longue :
  l'utilisateur a demandé (2026-12-05) un arrêt sans cycle ; seul l'appui long rend la part. Le titre écrit la durée en valeur de note (`12/64`, `~` devant une part par poids). L'appui long tire un
  nouveau rythme et rend la part par poids. Un tirage (`PROB`, `REROLL`) laisse la durée propre. Le poids ne s'édite
  plus ; il reste tiré, et `ACCENT` le porte.
* L'état du patch gagne `durations` (0 : part par poids).

**Ce qui ferait changer d'avis.** Le besoin d'éditer l'accent : le poids sur un second geste. Des durées propres
qu'un changement de `GROUP` rend absurdes : les remettre à zéro quand le groupe change.

## Révision du 2026-12-05 (suite 2) : `CHANGE`, l'ordre des pages de `RHYTHM`

**Demandes de l'utilisateur, appliquées telles quelles.**

* `PROB` ne disait pas qu'il s'agit de la probabilité qu'un pas **change** : il devient `CHANGE` dans `NOTES` et
  `RHYTHM`, et dans `MELODY` (`CHANGE`, `R CHANGE`), seul écart de `MELODY` à `master`, un nom, sans effet sur son
  comportement ; la sonde le nomme ainsi (`cargo probe set notes change 25`). `RATCHET` garde `PROB`, la chance
  qu'une répétition parte, qui ne change rien.
* Pages de `RHYTHM` : `LENGTH`, `CHANGE`, `DENSITY`, `LEGATO` ; puis `SKEW` au-dessus de `VARIATION`, `GROUP`, `GRID` ;
  enfin `GATE` et `REROLL`. L'ordre des paramètres (sonde, patch) ne change pas.
* Les barres de `SKEW` et de `VARIATION` descendent d'un pixel, à la hauteur du texte, et se centrent entre la fin du
  libellé et le début de la valeur la plus large (`-100%`, `100%`) : une place fixe par ligne.

## Révision du 2026-12-05 (suite 3) : des barres pour la fenêtre, une colonne par page

**Demandes de l'utilisateur.** Les mêmes barres pour `SPREAD`, `CENTER` et `BIAS` de `NOTES` et `MELODY` ; les barres
d'une page alignées verticalement.

**Décidé.** Le dessin passe dans `apps::common::marks` (position fixe, barres, repère). `Window::marks` donne ce que
chaque réglage fait seul, entrée comprise, sur une échelle de quatre octaves la tonique au milieu : `SPREAD` resserré
ou étalé autour du milieu ; `CENTER` une fenêtre de moitié moins large décalée autour du repère de la tonique (un
pixel au-dessus et au-dessous) ; `BIAS` tassé à droite (aigu) ou à gauche (grave). Une seule colonne par page,
centrée entre le libellé le plus long (`VARIATION`, `SPREAD`) et la valeur la plus large (`-100%`) : les barres sont
l'une au-dessus de l'autre. Pour `MELODY`, un dessin de plus, sans effet sur ce qu'elle joue.

Sur la question de l'utilisateur, les positions passent elles aussi par trois primitives partagées de `marks` :
`spread` (resserré ou étalé autour du milieu : `SPREAD`, `VARIATION`), `shift` (une demi-fenêtre glissée autour du
repère : `CENTER`), `crowd` (tassé par `x^(2^o)` vers un bord : `SKEW` avec `o = 2·s`, `BIAS` avec `o = −2·b`).
`Window::marks` et `RHYTHM` ne font plus que convertir leur réglage en l'argument de l'une d'elles.

