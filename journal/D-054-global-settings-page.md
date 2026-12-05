# D-054 — Page des réglages globaux à l'appui long de `down` ; `SETUP` hors du menu ; `NOTHING` devient `-`

| | |
|---|---|
| **Identifiant** | D-054 |
| **Date** | 2026-12-04 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | ADR et implémentation : le commit de cette entrée, branche `trigger-delay` |
| **Relations** | révise D-046 (appui long de `down`, réservé depuis le 2026-11-26 à une page d'options de l'applet), D-026 (`SETUP` entrée du menu) et D-021 (menu en deux colonnes, catégorie `SYSTEM`) ; le délai global des triggers de D-053 (révision du 2026-12-04) est une ligne de `SETUP` ; le futur enregistrement et chargement du patch sur le module (réserve de D-050) |

## 1. Contexte

Le délai des entrées trigger (D-053) devient un réglage global du module, comme le `TRIG-In-Delay` de
squares-and-circles. L'utilisateur demande (2026-12-04) une page de **réglages globaux** ouverte par l'appui long de
`down` : elle portera plus tard l'enregistrement et le chargement d'un patch, et l'accès à `SETUP`, qui quitte donc le
menu de sélection des applets. Le délai, lui, est une ligne de `SETUP`, avec son mécanisme d'enregistrement (`SAVE` /
`EXIT`), à la demande de l'utilisateur. Dans le même mouvement, `NOTHING` sort de la catégorie `SYSTEM`, se place
en tête du menu sous le nom `-`, et son écran n'a plus de titre.

## 2. Options envisagées

* **Le geste** : l'appui long de `down`, réservé depuis D-046 à une page d'options de l'applet au focus (le rythme de
  `MELODY`) ; une entrée de plus dans le menu ; une ligne de plus dans `SETUP`.
* **`SETUP`** : laissé dans le menu ; ou atteint depuis la page globale seulement (le geste de démarrage `up` + `down`
  reste, D-026).
* **Ce qu'on garde des réglages globaux** : écrits dans la flash avec les réglages système (`Settings`) ; ou une partie
  du patch.
* **`NOTHING`** : nom gardé pour la sonde et les fichiers, `-` au menu seulement ; ou `-` partout.
* **Au menu** : `-` comme catégorie de la colonne de gauche, à une seule entrée, dont la colonne de droite reste vide ;
  ou dans une autre catégorie.

## 3. Ce que l'assistant a proposé

Une page à part (`GlobalPage`, écran `Screen::Global`), ouverte et fermée par l'appui long de `down` comme la page de
routage par celui de `up` ; une ligne par réglage, l'encodeur gauche choisit, le droit tourne un réglage, son clic
ouvre `SETUP`. Le délai sur cette page, écrit dans `Settings` et enregistré en flash à la fermeture de la page s'il a
changé. `NOTHING` gardé sous ce nom pour la sonde et les fichiers.

## 4. Ce que nous avons décidé, et pourquoi

* **Appui long de `down`** : ouvre et ferme la page des réglages globaux, sur l'écran d'une applet comme sur sa page de
  routage ; l'accord du menu la ferme aussi ; rien pendant le freeze (D-049). La page d'options d'une applet trouvera un
  autre geste.
* **La page** : titre `GLOBAL`, une ligne par entrée, aujourd'hui la seule `SETUP` ; l'enregistrement et le
  chargement d'un patch viendront s'y ajouter. L'encodeur gauche choisit la ligne, sans boucler au-delà des bouts ; un
  clic droit sur `SETUP` ouvre l'écran des réglages système, dont `SAVE` et `EXIT` ramènent à l'applet. Les appuis
  courts de `up` et `down` y sont sans effet. Les applets jouent derrière.
* **Le délai des triggers dans `SETUP`** (choix de l'utilisateur, plutôt que sur la page globale) : ligne `TRIG DLY`,
  de `0ms` à `31ms`, dans le brouillon de l'écran, appliqué aussitôt, gardé et écrit en flash par `SAVE`, abandonné par
  `EXIT` (D-053, révision du 2026-12-04).
* **`SETUP` quitte le menu** (`MenuEntry::Setup`, `MenuOutcome::OpenSetup` retirés) ; le geste de démarrage `up` +
  `down` (mode secours) l'ouvre toujours.
* **`NOTHING` devient `-` partout** (choix de l'utilisateur, plutôt qu'au menu seulement) : son nom (`AppId::name`), donc
  le menu, la sonde (`cargo probe select -`) et le fichier de patch (`app = "-"`). Un fichier écrit avant, avec
  `app = "NOTHING"`, ne charge plus cet emplacement (l'app est signalée inconnue et passée), ce qui revient au même :
  un emplacement absent du fichier prend `-`. Son écran n'écrit plus de titre.
* **Au menu**, `-` est la première ligne de la colonne de gauche (`Category::Empty`, à la place de `SYSTEM`, qui
  disparaît avec `SETUP`) ; sa colonne de droite reste vide, le clic droit vide l'emplacement.

Pourquoi : un réglage global n'appartient à aucune applet ni au menu qui les choisit ; le geste libre et symétrique de
la page de routage le rend accessible sans quitter l'applet. `-` dit l'emplacement vide sans le nommer comme une app.

## 5. Ce qui nous ferait changer d'avis

* Le besoin d'une page d'options par applet au même geste : un geste de plus (appui long sur un encodeur), ou une ligne
  de la page globale qui ouvre celle de l'applet au focus.
* Une page globale qui dépasse l'écran (enregistrement, chargement, MIDI) : un défilement comme la page de routage.
* Des fichiers de patch anciens à recharger tels quels : accepter `NOTHING` comme alias de `-` à la lecture.

## Révision (2026-12-05) — `PATCH SAVE/LOAD` en tête de la page

L'enregistrement et le chargement d'un patch sur le module arrivent (D-060) : la ligne `PATCH SAVE/LOAD` passe en tête
de la page, `SETUP` dessous ; un clic droit ouvre la page `PATCHES`, dont `EXIT` ramène ici. L'appui long de `down` et
l'accord du menu ferment la page `PATCHES` comme celle-ci. Deux lignes tiennent sans défilement.

## Révision (2026-12-05, bis) — `CALIBRATE` sur la page

À la demande de l'utilisateur, `CALIBRATE` quitte `SETUP` et devient la troisième ligne de la page, sous `SETUP` : un
clic droit ouvre l'assistant sur les réglages en vigueur, que l'abandon rétablit et que `SAVE` enregistre, comme depuis
le geste de démarrage (encodeur gauche tenu). L'assistant n'emporte donc plus un brouillon de `SETUP` non enregistré.
Trois lignes tiennent sans défilement.
