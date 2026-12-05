# D-059 — Accélération des encodeurs : des pas plus grands quand on tourne vite

| | |
|---|---|
| **Identifiant** | D-059 |
| **Date** | 2026-12-05 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée |
| **Commits** | branche `encoder-acceleration` : cette entrée, puis le code |
| **Relations** | réglages et écran `SETUP` de D-026, persistance de D-028 ; réglages communs et `ParamSpec::turned` de D-052 ; délai des triggers dans `Settings` (D-053, D-055) |

## 1. Contexte

Un cran de l'encodeur droit change une valeur d'un pas. Pour un réglage à beaucoup de valeurs (`NOTE` en a 85, le
`SHIFT` d'une assignation 401, ses bornes 201), aller d'un bout à l'autre demande des dizaines de tours.
L'utilisateur demande (2026-12-05) des pas dynamiques : en tournant vite, l'échelle grandit ; à petite vitesse, on
revient au pas-à-pas. La force de l'accélération se règle dans `SETUP`.

## 2. Options envisagées

* **Où se mesure la vitesse** : dans chaque backend (le firmware à l'interruption, Rack et le simulateur à leur
  façon) ; dans `Engine::tick`, sur les crans que tous les backends livrent déjà, avec le temps écoulé du tick.
* **Comment elle devient un gain** : un accumulateur qui monte à chaque cran et décroît avec le temps (façon firmware
  de référence) ; l'intervalle entre deux crans, lissé sur deux, un gain de 1 au-dessus d'un seuil.
* **Où s'applique le gain** : aux crans eux-mêmes, avant toute applet (un seul endroit, mais un choix de cinq noms qui
  boucle saute alors au hasard) ; aux seules valeurs à beaucoup de pas, l'applet disant combien sa valeur en a.
* **Quels encodeurs** : les deux ; le droit seulement, le gauche choisissant des lignes en listes courtes.
* **Le format des réglages** : un format 4 qui ignore le 3 (la calibration du module perdue) ; un format 4 qui relit
  le 3 et y ajoute la valeur par défaut.

## 3. Ce que l'assistant a proposé

La vitesse mesurée dans `Engine::tick`, comme tout comportement (le cœur est la seule source de vérité) : un `Pace`
par encodeur garde l'intervalle entre crans, lissé sur deux. Plus lent que 50 ms par cran, le gain vaut 1 ; un seul
cran lent, un départ depuis le repos (plusieurs crans en un tick après 50 ms sans mouvement, ce que livrent le
simulateur et les scénarios) ou un changement de sens suffisent à y revenir. Plus vite,
`gain = 1 + force × (50 ms − t) / t` (à force 2 : 3 à 40 crans/s, vers 5 à 60). Le gain arrive aux applets avec les
crans dans un `Turn` (`InputSnapshot::turn`), et `Turn::over(valeurs)` le plafonne à `valeurs / 16` : rien ne change
sous 32 valeurs ; `ParamSpec::turned` le fait pour tout nombre déclaré. Une énumération (liste de noms, entrée et effet
d'une assignation) avance toujours d'un nom par cran, quelle que soit sa longueur : l'utilisateur l'a précisé pendant
le travail (« uniquement quand c'est des valeurs numériques, pas pour des énumérations »). Le droit seulement : le
gauche reste au cran. Force `OFF`, 1 à 4 dans `SETUP` (ligne `ENC ACCEL`), 2 par défaut. Format 4, qui relit le 3.

## 4. Ce que nous avons décidé, et pourquoi

La proposition. La mesure dans le cœur rend le même comportement sur le module, dans le simulateur et dans Rack, et se
teste une fois sur l'hôte. L'intervalle plutôt qu'un accumulateur : le retour au pas-à-pas est immédiat au premier
cran lent, ce que la demande exige, sans constante de décroissance à régler. Le plafond par le nombre de valeurs garde
précis ce qui est court et laisse aux valeurs longues un gain qui croît avec elles (`NOTE` jusqu'à 5, `SHIFT`
jusqu'à 25). `RATCHET` accélère `SHAPE` et `PROB` ; son `TIME` avance déjà d'un seizième de lui-même par cran et
reste tel quel, comme la durée d'un pas de `RHYTHM` et la hauteur d'un pas à l'éditeur, comptées en crans. L'écran
`SETUP` lit ses crans sans gain, comme il les lit sans inversion : un mauvais réglage ne doit pas gêner l'écran qui le
répare. Le mode sûr remet la force par défaut, comme le sens des encodeurs.

Le format 3 est relu (`SettingsV3`, converti avec la force par défaut) : la calibration d'un module ne se perd pas
pour un réglage ajouté. Le prochain ajout fera de même.

## 5. Ce qui nous ferait changer d'avis

* Des sauts sur une valeur qu'on veut régler finement en tournant vite d'un cran à l'autre : seuil à baisser, ou
  plafond par valeur.
* Un gain qui retombe à 1 au milieu d'un tour rapide (crans irréguliers de l'encodeur) : lisser sur plus de deux
  intervalles.
* Le besoin d'accélérer aussi le choix des lignes (listes longues à gauche) : `Turn` sur l'encodeur gauche.
