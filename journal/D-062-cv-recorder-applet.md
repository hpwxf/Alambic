# D-062 — Applet `RECORDER` : enregistreur de CV, l'arena en OCRAM

| | |
|---|---|
| **Identifiant** | D-062 |
| **Date** | 2026-12-06 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | branche `recorder` : cette entrée, puis le code ; révision : deux voix, quatre lignes de réglages, titre |
| **Relations** | réalise l'arena de D-038 (option I, bail unique ; révision du 2026-12-06) ; applets résidentes de D-021 ; trait `App` de D-043 ; ports d'entrée routés de D-046 ; patch de D-050 et D-060 (l'enregistrement n'y entre pas) ; tempo partagé (`oc_core::tempo`) de D-032 et D-058 ; édition à l'encodeur gauche comme `RHYTHM` (D-058) |

## 1. Contexte

L'utilisateur demande (2026-12-06) une applet qui enregistre des CV, triggers et gates compris, et les rejoue :

* l'enregistrement en OCRAM, d'une durée maximale à estimer, exclu du patch (trop gros) ;
* une entrée de gate pour la fenêtre d'enregistrement, une autre pour la lecture (le routage d'entrée permet de les
  confondre, de les séparer ou de les couper), une entrée `RESET` qui relance la lecture ;
* une entrée `CLOCK` qui donne un tempo, réutilisé pour synchroniser la lecture ;
* au menu, un bouton `REC` / `PLAY` déclenché par l'encodeur droit, une option `APPEND` / `OVERWRITE` ;
* à la restitution, un échantillonnage à la *sample & hold* déclenché par `CLOCK`, ou libre ; une vitesse de lecture
  dont une valeur suit `CLOCK`, avec un diviseur / multiplicateur ;
* `LOOP` / `ONCE` ;
* l'écran montre la forme de l'enregistrement ; l'encodeur gauche passe en édition pour choisir la plage utile.

Les échantillons ne tiennent ni dans l'applet (chaque emplacement d'`Instance` a la taille de la plus grande applet,
quelques centaines d'octets, et la construction d'une applet passe par la pile, D-038) ni dans un patch
(`STATE_MAX` = 256 o, D-050). D-038 (option I) avait réservé à ce premier usage une arena en OCRAM, « bail unique
avec refus explicite ».

## 2. Options envisagées

* **Voies** : quatre CV et deux gates fixes (TR3, TR4) dans chaque trame ; quatre voies réglables chacune en `CV` ou
  `GATE` ; deux CV et deux gates. Et, pour la durée : toujours les quatre, ou un nombre de voies réglable.
* **Type d'une voie `GATE`** : un port trigger (jacks TR seulement) ; un port CV seuillé (jacks CV et ports internes).
* **Budget** : 256 Kio avec une résolution réglable (`RATE`) ; 384 Kio ; 256 Kio à 1 kHz fixe.
* **Partage entre instances** : bail unique (une instance prend toute l'arena, une autre est refusée) ; parts
  fixes par emplacement (quatre fois plus court chacun).
* **Où vit l'arena** : un paramètre générique de l'`Engine` (`M: DerefMut<Target = [i16]>`), qui change la signature
  de chaque fonction générique sur l'`Engine` (sonde, patchs, firmware) ; une référence `'static` (fuite d'un tampon
  par module dans Rack) ; à côté de l'`Engine`, passée à chaque tick, comme `PatchStore` (D-060).
* **Aperçu de la forme** : calculé à chaque rendu sur tout l'enregistrement (jusqu'à 131 072 lectures par image) ;
  gardé dans l'applet (1 Kio de plus à chaque `Instance`) ; gardé dans l'arena, recalculé par morceaux.
* **Vitesse `CLOCK`** : la table de `RATCHET` (`DIVISIONS`, fractions de la période, surtout des divisions jusqu'à
  `/32`) partagée ; une table de rapports propre à la vitesse.

## 3. Ce que l'assistant a proposé

Quatre CV et deux gates fixes, 256 Kio et `RATE`, bail unique, la lecture en boucle sans que `GATE` y serve ;
l'arena comme paramètre générique de l'`Engine`, la table de `RATCHET` déplacée dans `apps/common` ; pas d'aperçu
de la forme (le rendu n'a pas accès à l'arena).

## 4. Ce que nous avons décidé, et pourquoi

L'utilisateur a choisi quatre voies réglables, `VOICES` de 1 à 4, 256 Kio et `RATE`, le bail unique, deux gates
`REC` et `PLAY` et un `RESET`, `LOOP` / `ONCE`, puis demandé l'aperçu et l'édition de la plage. À la lecture du
code, l'assistant a changé deux points : l'arena passée au tick plutôt qu'en générique, une table de rapports propre.

**Ports.** Entrées trigger `CLOCK` (TR1), `REC` (TR2), `PLAY` (TR3), `RESET` (TR4) ; entrées CV `IN1`…`IN4`
(CV1–CV4) ; sorties `A`…`D`, une par voie. Une voie `GATE` est un port CV seuillé à 1 V (comme un trigger lu sur un
port interne, D-048) et rejouée en 0 / 5 V : un port ne change pas de type, et une voie peut ainsi lire un port
d'une autre instance.

**Enregistrement.** `VOICES` voies (1 à 4, toujours les premières) enregistrées ensemble, une trame de `VOICES`
`i16` en millivolts à `RATE` (1 kHz, 500, 250, 100 Hz), mesuré en temps (`elapsed_micros`), non en ticks. Une voie
CV garde sa dernière valeur de la période, une voie `GATE` le OU de ses ticks : aucune impulsion perdue. 256 Kio,
moins l'aperçu : ≈ 32 s en quatre voies à 1 kHz, ≈ 21 min 40 en une voie à 100 Hz. `OVERWRITE` fige `VOICES`,
`RATE`, le type des voies et efface la plage ; `APPEND` continue à la fin avec ceux de l'enregistrement. L'arena
pleine arrête l'enregistrement (`FULL`). Pendant l'enregistrement, les sorties suivent les entrées. La période de
`CLOCK` à la fin de l'enregistrement est gardée avec lui.

**Transport.** Front montant de `REC` : enregistre ; front descendant : arrête. `PLAY` haut : lit ; bas : pause.
`RESET` : la lecture au début de la plage. La ligne `TRANSPORT` du menu choisit `REC` ou `PLAY` au tourner de
l'encodeur droit, son clic lance ou arrête ; la sonde a les actions `REC`, `PLAY`, `STOP`. Le dernier événement
l'emporte.

**Lecture.** Position en trames, en virgule fixe 16.16 ; incrément en entiers depuis le temps écoulé, `RATE` et le
facteur de vitesse. `SPEED` : `CLOCK` ou un rapport libre (`/4` … `X4`) ; en `CLOCK`, facteur = période enregistrée /
période actuelle × `RATIO` (même table), `RATIO` seul quand l'une des deux manque. Une table propre plutôt que celle
de `RATCHET` : la sienne divise une période jusqu'à `/32`, la vitesse veut des rapports symétriques autour de `X1`.
`SAMPLE FREE` interpole linéairement les voies CV ; `SAMPLE CLOCK` les tient d'un front de `CLOCK` au suivant. Une
voie `GATE` n'est ni interpolée ni tenue. `LOOP` boucle dans la plage ; `ONCE` s'arrête à sa fin, la dernière valeur
tenue.

**Plage utile et aperçu.** L'appui de l'encodeur gauche entre et sort de l'édition ; l'encodeur gauche y règle le
début, le droit la fin, une colonne d'écran par cran (une trame au moins), accélérés. La plage est non destructive.
L'aperçu (min / max par voie sur 128 colonnes) vit à la fin de l'arena (2 Kio) : pendant l'enregistrement, mis à
jour à chaque trame à l'échelle de l'arena entière ; ensuite recalculé à l'échelle de l'enregistrement par morceaux
de 2 048 trames par tick, pour ne pas allonger un tick. L'écran montre tout l'enregistrement, la plage marquée.

**L'arena.** `oc_core::arena::ARENA_WORDS` (131 072 `i16`, 256 Kio), la même sur les trois backends. Elle vit à côté
de l'`Engine`, comme `PatchStore` : `Engine::tick_with(&mut [i16])` la prête au tick (mise à jour et rendu),
`Engine::tick` est `tick_with(&mut [])`. Firmware : une `static` en `.uninit` (OCRAM, non chargée), mise à zéro au
démarrage dans un module `unsafe` à part (`arena.rs`) ; simulateur et Rack : un `Box<[i16]>`. Une seule signature
change, aucun générique ne s'ajoute. `AppHost` tient le bail : la première instance dont `App::uses_memory` est vrai
le prend (`Memory::Granted`), une autre reçoit `Memory::Busy` (`MEM BUSY` à l'écran) ; il est rendu quand
l'instance est remplacée, et l'enregistrement avec lui. Le rendu reçoit l'arena en lecture
(`App::render_with_memory`) pour l'instance qui tient le bail. La copie d'une applet gelée (D-049) n'y a pas accès :
elle règle, elle n'enregistre pas.

**Patch.** Les réglages y entrent ; ni l'enregistrement, ni la plage, ni le transport.

**Numéro d'applet.** `AppId::Recorder` prend l'index 11 sur `master`, comme `Entropic` (D-061) sur sa branche : la
branche fusionnée la seconde passe au suivant, l'index étant persisté.

## 5. Ce qui nous ferait changer d'avis

* **Deux enregistreurs utiles à la fois**, ou un autre grand usage (capture, ligne à retard) qui doive coexister :
  parts fixes (D-038, §5).
* **Un enregistrement à garder** au changement d'applet ou à l'extinction : bail gardé hors de l'instance, ou
  sauvegarde en flash (D-028).
* **Le recalcul de l'aperçu visible au profil** (`cargo probe stats`) : morceaux plus petits.
* **Des gates trop imprécises à 100 Hz** : des événements datés plutôt que des trames pour les voies `GATE`.

## Révision (2026-12-06) — deux voix, quatre lignes de réglages, le titre

À l'essai dans le simulateur, l'utilisateur demande de gagner de la place à l'écran : **deux voix au plus**
(`VOICES` 1 ou 2, entrées `IN1` et `IN2`, sorties `A` et `B`, `1 KIND` et `2 KIND`), et **quatre lignes de
réglages par page** au lieu de deux (trois pages). L'aperçu garde deux bandes de onze pixels sous les réglages. Ses
2 Kio en fin d'arena deviennent 1 Kio ; les durées doublent pour deux voix : ≈ 65 s à 1 kHz, ≈ 10 min 50 à 100 Hz ;
une voix reste à ≈ 2 min 10 et ≈ 21 min 45.

Il relève aussi qu'en édition, l'encodeur gauche « pousse » le début vers l'avant mais ne le fait pas reculer : la
valeur `START` reculait bien, mais la tête de lecture ne sautait au début que lorsqu'il la dépassait, et un début
ramené en arrière ne s'entendait qu'au tour suivant. L'assistant a fait ramener la lecture au nouveau début à chaque
changement, dans les deux sens. À l'usage, en `PLAY`, ce saut à chaque cran dérange plus qu'il n'aide :
l'utilisateur demande de **revenir au comportement d'origine**, la lecture continuant où elle est tant que la plage
la contient.

Le titre garde le nom de l'applet, `RECORDER`, au lieu d'un mot d'état (`REC`, `PLAY`, `STOP`, `EDIT`) : l'état est
un symbole après le nom (un disque pendant l'enregistrement, un triangle pendant la lecture, un carré à l'arrêt avec
une prise), et ce qui empêche d'enregistrer (`FULL`, `MEM BUSY`, `NO MEMORY`) prend la place du temps à droite.

En édition, le clic de l'encodeur droit lance ou arrête la lecture, pour entendre la plage sans quitter l'édition ;
tourner l'encodeur droit règle toujours la fin.

`ENTROPIC` (D-061) fusionné le premier, la branche `recorder` est rebasée sur `master` : `AppId::Recorder` prend
l'index 12, comme prévu au §4, et sa section de TESTING devient 9.3q.

