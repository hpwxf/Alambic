# L'économiseur d'écran : ses calculs, leurs principes, leur découpage en ticks

*Document d'explication. Décisions : journal/D-070 (l'économiseur) et D-071 (le cache de rendu) ; mesures :
`docs/plan/avancement/economiseur.md` ; code : `crates/oc-core/src/screensaver/`.*

![Quatre images de la boucle, telles que le firmware les dessine (rangs 0, 120, 260 et 400)](10-images-du-firmware.png)

Ce qu'il faut retenir :

- **Ce n'est pas une simulation physique.** Aucune équation d'écoulement, de combustion ni de chaleur n'est résolue. Chaque image est une fonction pure de son rang dans une boucle de 480 images, et rien ne passe d'une image à la suivante.
- **Chaque couche imite un phénomène réel** avec un procédé de dessin simple :
  - le feu : des chemins sur lesquels on tamponne des disques, lus comme des metaballs ;
  - le liquide : deux ondes sinusoïdales tramées ;
  - les bulles : des cycles de vie paramétrés.
- **Le découpage en 49 ticks ne change aucun pixel.** Ce qu'il a coûté en complexité, c'est de quoi reprendre le travail là où le tick précédent l'a laissé.
- **Le champ du feu est calculé par blocs de 2 × 2 pixels**, puis lu pixel par pixel : 15 à 18 % de moins au pire tick, pour une image qui ne se distingue presque pas.
- **Un tick déjà chargé par les applets reporte son étape** au tick suivant : l'économiseur prend du retard, la boucle jamais.

Deux compagnons accompagnent ce document :

- **`demo.html`** : à ouvrir dans un navigateur. On y voit l'animation, avec quatre calques (image, champ du feu, chemins des flammes, zones du verre) et un curseur qui rejoue les 49 étapes d'une image. L'animation est une reconstruction en flottants du même calcul, et non le code du firmware.
- **`proto/`** : le prototype Python d'origine, plus simple, qui dessine l'image entière d'un coup (voir [plus bas](#le-prototype-python)).

## Sommaire

1. [Une image est une fonction du temps](#1-une-image-est-une-fonction-du-temps)
2. [La géométrie : un cercle hors de l'écran](#2-la-géométrie--un-cercle-hors-de-lécran)
3. [Le feu : des chemins, des disques, un seuil](#3-le-feu--des-chemins-des-disques-un-seuil)
4. [Le liquide et les bulles](#4-le-liquide-et-les-bulles)
5. [Une part de physique ?](#5-une-part-de-physique-)
6. [Le même dessin en entiers](#6-le-même-dessin-en-entiers)
7. [49 ticks par image : ce qu'il a fallu ajouter](#7-49-ticks-par-image--ce-quil-a-fallu-ajouter)
8. [Mesures](#8-mesures)
9. [Évolutions : pistes retenues et écartées](#9-évolutions--pistes-retenues-et-écartées)
10. [Le prototype Python](#le-prototype-python)

## 1. Une image est une fonction du temps

![Le rang de l'image est la seule entrée ; chaque couche en tire ses pixels](01-une-image-fonction-du-rang.svg)

Le prototype Python a fixé la règle : toutes les fréquences de la scène sont des nombres entiers de tours sur 24 secondes. À 20 images par seconde, l'image 480 est identique à l'image 0 et la boucle se referme sans raccord. Le firmware garde cette propriété : `draw(rang)` ne dépend que du rang. Trois conséquences :

- **aucun état de simulation** : l'état de l'économiseur tient en 8 octets (rang, étape, temps attendu) ;
- **tests exhaustifs** : on vérifie l'usure de l'OLED et l'empreinte des pixels sur les 480 images, toutes ;
- **découpage libre** : on peut couper le calcul d'une image où l'on veut, l'arrêter, le reprendre au début, sans rien rattraper.

Les animations sont des sinus d'angles `k·f/480` tours, k entier. Voici les valeurs de k :

| Animation | k |
|---|---|
| balancement du verre | 2 et 3 |
| souffle d'une flamme | 28 à 44 |
| vacillement | 55 à 80 |
| ondulation | 150 à 210 |

Les constantes de la scène ne sont stockées nulle part : pied et longueur de chaque langue, sites des bulles, étincelles. Chaque fois qu'on en a besoin, on les tire d'un hachage de leur graine (`lowbias32`), qui remplace le générateur aléatoire du prototype.

## 2. La géométrie : un cercle hors de l'écran

![Le fond de la cucurbite, un cercle de rayon 100 px centré 60 px au-dessus de l'écran](02-geometrie.svg)

Le fond de la cucurbite est un cercle de rayon R = 100 px. Son centre (64, −60) est au-dessus de l'écran et se balance de ±4 px en largeur et de ±3 px en hauteur. Ce balancement déplace tout le décor, ce qui aide à ne laisser aucun pixel allumé en permanence.

Pour chaque pixel, la distance `d` au centre du verre décide de la couche, du centre vers l'extérieur :

- le liquide ;
- un anneau sombre ;
- deux rangées de tirets, la paroi, qui défilent en sens contraires à 7 et 9 px/s : elles suggèrent un reflet et ne laissent aucun pixel de la paroi allumé ;
- un halo sombre ;
- le feu.

![Coupe radiale de la paroi : liquide, anneau sombre, deux rangées de tirets, halo, feu](03-anneaux-de-la-paroi.svg)

Le firmware ne calcule pas cette distance pour chacun des 8 192 pixels. Il calcule, une fois par ligne, les colonnes comprises dans chaque cercle avec une racine carrée entière (`isqrt`). La classification d'un pixel se réduit alors à des comparaisons de colonnes.

## 3. Le feu : des chemins, des disques, un seuil

Le prototype a d'abord essayé le « Doom fire » : un automate cellulaire où chaque pixel hérite de la chaleur du pixel du dessous en refroidissant. En 1 bit, le résultat était illisible. Le feu retenu est fait de 19 **langues**, une tous les 8 pixels, de la gauche hors de l'écran jusqu'à la droite hors de l'écran.

### Le chemin d'une langue

![Une langue monte, touche la marge du verre, glisse sur sa tangente, puis se redresse ; des disques de plus en plus petits sont tamponnés le long du chemin](04-langue-de-feu.svg)

```text
longueur  L = L₀ · (0,72 + 0,2·sin(souffle) + 0,1·sin(vacillement))
pas       s = 0 … L,  u = s / L
écart     1,6 · u · sin(0,4·s − ω·t + φ)          (perpendiculaire au chemin)
rayon     r = r₀ · (1 − u)^0,6 + 0,5
```

Le chemin avance d'un pixel par pas. Sa direction revient vers la verticale à chaque pas, `d ← normaliser(0,85·d + 0,15·↑)`. Si le point suivant tombe dans la marge du verre (R + 3,5), il est ramené sur le cercle de marge. La direction devient alors la tangente orientée vers l'extérieur, avec une pente vers le bas d'au plus 0,1 : la flamme lèche le verre. Quand le verre s'éloigne, elle se redresse.

Chaque langue a ses propres paramètres :

- **L₀** : à peu près la distance entre le sol et le verre au-dessus de son pied ;
- **r₀** : entre 4 et 6,5 px ;
- **le pied** : il dérive de ±3 px ;
- **trois fréquences** : un souffle (1,2 à 1,8 Hz), un vacillement (2,3 à 3,3 Hz) et une ondulation qui remonte la flamme (6 à 9 Hz), nulle au pied et maximale à la pointe.

**Flammèches.** Pendant 45 % de chacun de ses 12 à 24 cycles par boucle, une langue lâche une flammèche : un disque lourd (poids 0,9) qui part de la pointe, monte de 8 px en ondulant et rétrécit de 2,4 à 0,4 px.

**Étincelles.** Douze étincelles d'un pixel montent depuis le feu, s'écartent du centre et clignotent une image sur quatre.

### Metaballs : le contour vient de la somme, pas des disques

![Deux disques proches ajoutent chacun une bosse ; leur somme franchit le seuil sur une seule plage : ils fusionnent](05-metaballs.svg)

Chaque disque ajoute `poids · (1 − d²/r²)²` au champ, une bosse lisse qui tombe à zéro au bord. Le champ est une grille d'un octet par pixel, saturée à 1,0, calculée par blocs de 2 × 2 (voir plus bas). Deux disques proches donnent une forme unique : c'est le principe des metaballs (Blinn, 1982). Comme le champ est une somme, une flammèche reste soudée à la flamme au départ, puis s'en détache d'elle-même.

Le champ se lit en deux règles :

- **surface** : un pixel est dans le feu si le champ dépasse 0,25 ;
- **contour** : un pixel dans le feu dont l'un des quatre voisins ne l'est pas. Il s'allume, sauf pour 3 des 16 valeurs de la trame.

À l'intérieur, la **hauteur** du champ est comparée à un seuil de Bayer 4 × 4 (`0,33 + 0,056·b`, b = 0 … 15) : c'est un tramage ordonné, comme en imprimerie.

![Les seize seuils de la trame du feu ; les quatre derniers dépassent 1,0, le maximum du champ](06-seuils-de-la-trame.svg)

Deux détails tiennent la promesse « aucun pixel allumé en continu » :

- **la trame se déplace à chaque image** : son origine avance de 7 cases sur 16, et 7 est premier avec 16, donc chaque pixel voit passer les 16 seuils en 16 images ;
- **quatre seuils dépassent 1,0** : comme le champ plafonne à 1,0, les valeurs 12 à 15 restent éteintes à l'intérieur.

**Disques larges.** Ils sont tamponnés un pas sur trois (dès 4 px de rayon) ou sur deux (dès 2 px), avec un poids triplé ou doublé. Des disques espacés d'un pixel se recouvrent presque entièrement, et le tamponnage est une bonne part du coût d'une image.

### Le champ par blocs de 2 × 2

![À gauche, le champ calculé pour chaque pixel ; à droite, au centre de chaque bloc de 2 × 2 puis recopié sur ses quatre pixels : le contour avance par marches de deux pixels](11-champ-par-blocs.svg)

Le tamponnage ne calcule la bosse d'un disque qu'au centre de chaque bloc de 2 × 2 pixels, soit quatre fois moins de valeurs. Pendant le tamponnage, la valeur d'un bloc est rangée dans la case de son premier pixel. Juste avant le dessin de la bande, un étalement la recopie sur les quatre pixels du bloc et remet le halo à zéro. Le contour et la trame se lisent ensuite pixel par pixel, comme avant :

- **le grain de l'intérieur garde la pleine résolution** : la valeur est la même sur un bloc, mais le seuil de Bayer change d'un pixel à l'autre ;
- **le contour avance par marches de 2 px** là où il est en biais (flammes couchées le long du verre, flancs des pointes). En mouvement, on ne le remarque presque pas ;
- **un disque compte au moins un pixel de rayon** : plus fin, il passerait le plus souvent entre les centres des blocs, distants de 2 px, et les pointes disparaîtraient. À un pixel, il en couvre un à peu près aussi souvent qu'un disque d'un demi-pixel couvrait un pixel ;
- **une bande tamponne les disques qui atteignent le centre de ses blocs**, un demi-pixel sous sa dernière ligne : sinon, deux bandes voisines ne donneraient pas le même champ sur la ligne qu'elles partagent.

## 4. Le liquide et les bulles

```text
v = 0,5 + 0,5 · sin(0,21·x + 1,6·sin(0,15·y + ω₁t) + ω₂t)
              · sin(0,27·y + 0,9·sin(0,11·x − ω₃t) + ω₄t)
    + 0,15 · (y − y_c − 80) / 20                        plus chaud au fond
allumé si v > 0,72 + 0,28 · (Bayer + 0,5) / 16
```

**La convection.** C'est le produit de deux ondes planes, chacune déformée par un sinus de l'autre direction. Le produit dessine des cellules qui naissent, glissent et se défont, ce qui évoque des rouleaux de convection. Un terme linéaire éclaircit le bas du liquide, près de la paroi chauffée. La trame du liquide reste fixe : c'est le motif qui bouge.

Le firmware lit deux sinus par pixel. Pour ne pas évaluer deux polynômes par pixel, il construit une table de 256 sinus sur la pile pour chaque bande que le liquide atteint.

![Une bulle naît sur un site du verre, gonfle accrochée, se détache, monte en accélérant et en oscillant, suivie de deux petites bulles](07-cycle-d-une-bulle.svg)

**Les bulles.** Treize sites, un tous les 9 px, sont posés sur le fond du verre. Le cycle d'une bulle dure 1 à 3 s selon le site, et sa taille varie de ×0,7 à ×1,3 :

- **0 à 35 % du cycle** : elle gonfle, accrochée au verre, de 0,8 à 4 px de rayon, écartée de la paroi le long de la normale ;
- **ensuite** : elle se détache et monte en accélérant, `hauteur ∝ w · (0,5 + 0,5·w)`. Elle oscille de plus en plus et grossit de 4 à 5,5 px.

Une bulle se dessine comme un anneau de 1,2 px d'épaisseur, vide à l'intérieur, et seulement dans le liquide. Au-delà de 2,5 px de rayon, un pixel de reflet s'ajoute en haut à gauche. Quand elle monte, deux petites bulles en croix la suivent.

## 5. Une part de physique ?

Rien n'est résolu. Chaque mouvement est choisi pour ressembler au phénomène, souvent avec des ordres de grandeur réalistes.

| Couche | Ce qui ressemble au réel | Ce qui est un artifice |
|---|---|---|
| Flammes qui montent | La direction revient vers la verticale, comme un gaz chaud poussé par la flottabilité. | Ni vitesse ni température : une moyenne pondérée de vecteurs. |
| Flammes qui lèchent le verre | Sous une paroi, une flamme s'étale le long de celle-ci, puis repart vers le haut. | Pure géométrie : projection sur un cercle de marge, puis tangente. |
| Battement | Une onde remonte la flamme à 6–9 Hz ; les petites flammes réelles battent vers une dizaine de hertz (ordre de grandeur). | Un sinus ; amplitude, longueur d'onde et effilement choisis à l'œil. |
| Forme et fusion | Les langues voisines fusionnent ; des poches se détachent de la pointe. | Les metaballs : une densité fictive, des seuils, une trame. |
| Convection | Plus chaud près du fond chauffé ; des cellules qui bougent. | Ni Navier–Stokes ni Rayleigh–Bénard : un produit de deux sinus. |
| Bulles | Nucléation sur des sites de la paroi chaude ; croissance accrochée, détachement ; montée qui accélère ; trajectoire qui oscille, comme celle des bulles de quelques millimètres. | Pas de vitesse limite : la montée accélère jusqu'en haut. La croissance pendant la montée est exagérée pour qu'on la voie. |
| Verre | Un reflet qui glisse sur une paroi épaisse. | Deux rangées de tirets à contresens, surtout là pour l'usure de l'OLED. |
| Balancement | — | Un mouvement de scène, et un moyen contre l'usure. |

En résumé, c'est un rendu procédural approché, guidé par l'observation et par une contrainte que la physique ignore : sur un OLED, aucun pixel ne doit rester allumé.

## 6. Le même dessin en entiers

Le prototype calcule en flottants (numpy) ; le firmware fait tout en entiers 32 bits, pour deux raisons :

- **des pixels identiques partout** : module, simulateur, VCV Rack et navigateur donnent les mêmes images, donc les tests d'usure et l'empreinte valent pour tous ;
- **pas de racine en `f32`** : `core` n'en fournit pas, alors que la scène en a besoin partout.

| Quoi | Comment |
|---|---|
| Positions | Q8 : un pixel vaut 256. Sinus et vecteurs unitaires en Q14 (1 = 16 384). |
| Angles | En tours sur 16 bits (`Angle(u16)`) : le débordement fait le modulo 2π gratuitement. `cycle(k, f) = (k·f mod 480) · 65 536 / 480` referme la boucle exactement. |
| Sinus | Polynôme impair de degré 5 sur un quart de tour, dernier coefficient ajusté pour un pic exactement à 1 : erreur de 7·10⁻⁴. Table de 256 sinus pour le liquide. |
| Vecteur unitaire | Deux itérations de Newton sur l'inverse de la racine, en partant de 1 : erreur sous 3 %. Le chemin renormalise à chaque pas, donc l'erreur ne s'accumule pas. |
| Glisser sur le verre | Le point vient de franchir la marge, donc sa distance au centre est à moins d'un pixel de celle-ci : une itération de Newton donne 1/d. Le rapport d²/marge² se calcule en 32 bits, car marge² est un multiple exact de 2¹⁴. Une division 64 bits serait un appel de fonction sur le Cortex-M7. |
| Racines | `isqrt` pour les colonnes de chaque anneau par ligne et pour la hauteur du verre au-dessus d'un pied. `(1 − u)^0,6 ≈ √(1 − u) · (0,8 + 0,2·(1 − u))`, à 0,03 près. |
| Abscisse le long du verre | `R · atan2`, avec `atan z ≈ π/4·z + 0,273·z(1 − \|z\|)`, à 0,004 rad près. |
| Hasard | `lowbias32(graine)` : rien n'est stocké, tout se recalcule. |

## 7. 49 ticks par image : ce qu'il a fallu ajouter

La boucle du firmware a une période de 1 ms. Un tick qui dépasse retarde la lecture des entrées et la mise à jour des applets. Une image entière coûte plus de 200 µs sur un Mac, et une trentaine de fois plus sur le module : il faut la répartir sur les 50 ticks qui séparent deux images.

![Sur les 50 ticks entre deux images : une préparation, puis pour chaque bande de la 15 à la 0 deux ticks de tamponnage et un de dessin, puis un tick libre](08-ticks-d-une-image.svg)

Les bandes font 4 lignes et se dessinent de bas en haut, car les chemins montent. Au tick 49, l'image entière part vers l'écran ; le tick 50 reste libre. Voici ce que ce découpage a ajouté :

| Ajout | Pourquoi |
|---|---|
| **Bandes de 4 lignes** | Le champ du feu ne couvre qu'une bande, plus une ligne au-dessus et une au-dessous pour le contour qui lit les voisins : 6 × 130 octets, au lieu de 8 Kio pour l'écran entier. Les disques sont découpés aux lignes de la bande. 4 lignes font un demi-octet de l'écran (8 lignes par octet) : on écrit avec masque et décalage. |
| **Reprise des chemins** | Sans elle, chaque bande reparcourrait chaque chemin depuis son pied, soit 16 fois le travail. Chaque langue garde son point de reprise (position, direction, rang du pas) : le premier pas dont le disque peut atteindre la bande suivante. Il faut compter le rayon du disque, donc reprendre un peu sous la limite. |
| **Arrêt anticipé** | Un chemin qui passe 8 px au-dessus de la bande est abandonné pour elle. La marge de 8 px vient du glissement le long du verre, qui peut redescendre d'un dixième de pixel par pas. |
| **Tick de préparation** | Une flammèche part de la pointe de sa flamme, mais les bandes du bas n'atteignent pas cette pointe. Avant, la première bande devait parcourir en entier les chemins dont la flammèche était en l'air. Le tick P trouve ces pointes d'avance et remet les reprises au pied. |
| **Tamponnage en deux ticks** | Avant ce partage, le tamponnage faisait environ 90 % du coût d'une bande dense. Les langues paires sont tamponnées au premier tick, les impaires au second. C'est exact, car le champ est une somme saturée d'apports positifs, indépendante de l'ordre. Le champ doit donc survivre entre deux ticks. |
| **Dessin à part** | Le tick D étale le champ des blocs sur leurs pixels, classe chaque pixel par anneau, lit le champ (contour, trame), calcule le liquide, puis pose étincelles et bulles. |
| **Report sur un tick chargé** | Une étape ne se fait que si le tick a utilisé moins de la moitié de sa période quand elle arrive (`Clock::now_micros` depuis le début du tick : la lecture des entrées et la mise à jour des applets). Ce que le module fait autour du tick n'est pas compté : l'échantillonnage avant, les paramètres préparés pour l'interruption audio après. Sinon, le tick suivant la fait, et l'image prend un tick de retard. Le tick libre entre deux images absorbe un report. Au-delà, l'image sort en retard, les suivantes rattrapent sur leur propre tick libre, et l'économiseur saute une image plutôt que d'en devoir plus de deux. |
| **Coupes sans effet visible** | Le découpage a été vérifié image par image contre un dessin d'un seul tenant. Depuis, l'empreinte des 480 images est épinglée par un test, et un autre vérifie que deux bandes voisines donnent le même champ là où elles se recouvrent. |

![Sans reprise, chaque bande reparcourt le chemin depuis le pied ; avec reprise, le chemin est parcouru une fois, morceau par morceau](09-reprise-des-chemins.svg)

**Le cache de rendu.** Reprises et champ en cours doivent survivre d'un tick à l'autre. Ils ne peuvent aller ni dans l'état de l'écran, qui est recalculé, ni dans les applets, dont toutes les instances ont la taille de la plus grande. Ils vont dans un bloc unique de l'engine, le cache de rendu (D-071), de 2 Kio au plus. L'économiseur y prend 1 596 octets, et la préparation de chaque image les reconstruit :

| Contenu | Octets |
|---|---|
| reprises des 19 langues | 760 |
| champ de la bande | 836 |
| libre | 452 |

## 8. Mesures

Patch lourd sur le module : 4 `SUPERSAW` avec du bruit sur CV1 et CV2, l'économiseur lancé par `cargo probe screensaver`. Le pire tick de dessin prend 390 µs, 168 µs en moyenne. La période maximale de la boucle est de 1 011 µs, comme sans l'économiseur. Le code occupe 10,1 Kio d'ITCM, compilé pour la taille. Le pixel le plus sollicité est allumé 76 % du temps, et 1,50 s d'affilée au plus.

`render` maximal sur le module, variante par variante (µs). La période de la boucle est de 1 000 µs.

| Variante | Patch | µs |
|---|---|---|
| 4 bandes de 16 lignes, 1 par tick | léger | 2 231 |
| 8 bandes de 8 lignes | léger | 1 172 |
| + dessin compilé pour la vitesse | léger | 1 126 |
| + reprise des chemins | léger | 1 114 |
| + tick de préparation | léger | 1 210 |
| 16 bandes de 4 lignes | léger | 889 |
| 16 bandes, 1 par tick | lourd | 936 |
| tamponnage puis dessin, 2 ticks | lourd | 828 |
| tamponnage en 2 ticks, puis dessin | lourd | 434 |
| idem, compilé pour la taille | lourd | 454 |
| **+ champ par blocs de 2 × 2 (retenu)** | lourd | **390** |

Les deux leviers principaux sont des bandes plus petites, rentables grâce à la reprise des chemins, et un tamponnage coupé en deux ticks. Compiler pour la vitesse ne gagnait que 4 % au pire tick, pour 2,9 Kio de code en plus. Le champ par blocs a ensuite retiré 15 à 18 % au pire tick, pour environ 400 octets de code.

## 9. Évolutions : pistes retenues et écartées

### Le découpage

| Piste | Verdict | Pourquoi |
|---|---|---|
| Une image entière par tick | écartée | 2,2 ms au pire tick, plus de deux périodes de boucle. |
| Bandes de 16, puis 8 lignes | écartées | 2,2 ms puis 1,1 ms au pire tick. |
| **Bandes de 4 lignes, reprise des chemins, tick de préparation** | retenues | 0,9 ms au pire tick, pour 16 fois moins de marche des chemins. |
| **Tamponnage coupé en deux ticks** | retenu | 0,43 ms au pire tick : la somme saturée ne dépend pas de l'ordre. |
| Bandes de hauteurs inégales, fines là où le feu est dense | écartée | Le découpage en ticks suffisait. |
| Dessin compilé pour la vitesse (`opt-level = 3`, dans `oc-dsp`) | écartée | −4 % au pire tick pour 2,9 Kio d'ITCM en plus. |
| Démarrer chaque image un tick plus tard | écartée | La mise à jour lourde d'une applet tombe à n'importe quelle étape : décaler le départ déplace la coïncidence sans l'éviter. |
| **Reporter l'étape d'un tick déjà chargé** | retenue | Une étape est découpée pour tenir dans une demi-période ; si le tick en a déjà utilisé la moitié, elle attend le tick suivant. |

### Le feu

Quatre façons moins chères de dessiner le feu ont été comparées sur le module, en changeant de variante pendant que l'économiseur tournait. Toutes avec le patch lourd, 40 s chacune, dans la même séance ; `.text` est l'écart de taille si la variante remplaçait le champ par pixel :

| Variante | `render` moyen (µs) | Pire tick (µs) | `.text` (octets) | Ce qu'on voit | Verdict |
|---|---|---|---|---|---|
| Champ par pixel (avant) | 185 | 466 | — | la référence | remplacée |
| Tirage : chaque disque tamponné à pile ou face, deux fois plus lourd | 156 | 386 | +4 | flammes cassées en morceaux qui sautent d'une image à l'autre | écartée |
| Trame en bruit blanc, retirée à chaque image | 185 | 464 | +20 | intérieur granuleux qui grésille | écartée |
| Particules : points semés dans chaque disque, sans somme ni seuil | 152 | 376 | +36 | une poussière, la forme des flammes se perd | écartée |
| **Champ par blocs de 2 × 2** | **167** | **384** | +188 | très proche de la référence, contour en marches de 2 px | **retenue** |
| Témoin : aucun disque tamponné | 125 | 299 | −764 | pas de feu | mesure seulement |

Le témoin montre qu'une fois le découpage fait, le tamponnage n'est plus l'essentiel du pire tick. Même sans rien tamponner, la marche des chemins, la préparation et le dessin des bandes (liquide, bulles) laissent 299 µs. Aucune variante du tamponnage ne peut donc gagner plus d'un gros tiers (de 466 à 299 µs, −36 %).

Le prototype avait déjà écarté le « Doom fire », un automate cellulaire : illisible en 1 bit. Il demanderait en plus un tampon de chaleur gardé d'une image à l'autre, de 4 à 8 Kio, et ne lécherait pas le verre.

## Le prototype Python

`proto/close_up.py` est la référence d'où vient l'image. Il est plus simple à lire que le firmware : flottants, numpy, image entière calculée d'un coup, sans bandes, sans reprise ni ticks. On y voit chaque couche en quelques lignes vectorisées.

```sh
cd docs/screensaver/proto
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python close_up.py                                # previews/close_up.gif et quatre images fixes
.venv/bin/python wear.py close_up previews/wear_map.png    # usure de l'OLED sur la boucle
```

`wear.py` donne, pour le prototype : 74 % au plus, 1,4 s d'affilée au plus, aucun pixel toujours allumé, 28,6 % de l'écran en moyenne. `common.py` porte le framebuffer 1 bit et l'export GIF. Les sorties vont dans `previews/`, ignoré par git. Le code, ses noms et ses commentaires sont en anglais, avec le vocabulaire du code Rust (*gourd*, *tongue*, *ember*, *glint*…).

Ce qui distingue le firmware du prototype :

- **les entiers** à la place des flottants (section 6) ;
- **le hachage `lowbias32`** à la place de `random.Random` : les langues, les sites des bulles et les étincelles suivent les mêmes lois, mais pas les mêmes tirages. Les images se ressemblent sans être identiques ;
- **le tamponnage d'un disque large sur deux ou trois** avec un poids compensé ;
- **le champ du feu calculé par blocs de 2 × 2 pixels**, son contour en marches de 2 px ;
- **le reflet glissant sur la paroi** du prototype, que son liquide recouvrait, a disparu ;
- **le découpage en 49 étapes** et tout ce qu'il a ajouté (section 7), qui ne change aucun pixel.
