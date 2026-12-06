# D-052 — Réglages communs des applets dans `oc_core::apps::common`

| | |
|---|---|
| **Identifiant** | D-052 |
| **Date** | 2026-12-04 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | ADR et implémentation : ce commit |
| **Relations** | suit la révision du 2026-12-04 de D-051 (`SHAPE` et `WIDTH` communs à `SUPERSAW` et `ACIDITY`) ; modèle de paramètres de D-043 ; entrées CV par `oc_core::modulation` (D-036, D-045), dont `Rate` ; applets `TONE` (D-033), `SUPERSAW` (D-037), `ACIDITY` (D-051) ; rapport par applet de `cargo xtask size` (D-038) |

## 1. Contexte

En renommant `WAVE` en `SHAPE` dans `ACIDITY` (révision de D-051), le premier module partagé `apps/shape.rs` est
apparu à côté des applets. L'inventaire des recoupements montre que ce n'est pas le seul : `NOTE` (C1 à C8, un volt
par octave, `SET` depuis C4) est déclaré à l'identique dans `TONE`, `SUPERSAW` et `ACIDITY` ; `LEVEL` (0 à 3 V, pas de
100 mV, 0 à 3 V sur 0 à 5 V, `MUL` en VCA) aussi ; les quantités de 0 à 100 % (pas de 1 %, 20 % par volt) sont
recopiées dans `SUPERSAW` et `ACIDITY`, avec leur affichage. Les aides de la note (`frequency`, `note_name`,
`frequency_from`, …) vivent dans l'applet `TONE`, que `SUPERSAW`, `ACIDITY`, `MELODY` et le modèle de paramètres
importent. `SUPERSAW` déplace ses réglages par ses propres fonctions (`amount_from`, `level_from`, `width_from`)
quand `ACIDITY` et `MELODY` passent par `Rate`. Chaque applet borne aussi à la main le pas de son encodeur.

`cargo xtask size` attribue une fonction à l'applet dont elle porte le module ; un module partagé doit être ajouté à
la main à sa liste `NOT_APPLETS`, faute de quoi il apparaît comme une applet (c'est arrivé à `shape`).

L'utilisateur demande (2026-12-04) de factoriser `LEVEL`, `NOTE` et les quantités, et de ranger les parties communes
dans un sous-répertoire, pour le rangement et pour que `xtask size` les reconnaisse.

## 2. Options envisagées

* **A — un sous-répertoire `apps/common/`**, un module par réglage (`note`, `level`, `amount`, `shape`) : la spec,
  le `Rate`, l'affichage et les aides de chacun ; `xtask size` traite `common` comme partagé une fois pour toutes.
* **B — des modules partagés à plat sous `apps/`**, chacun ajouté à `NOT_APPLETS` : moins de profondeur, mais un
  module partagé se confond avec une applet à la lecture du répertoire, et chaque ajout touche `xtask`.
* **C — tout le cadre des apps dans le sous-répertoire**, `param`, `sound` et `bus` compris : `NOT_APPLETS` se
  réduirait à `common`, mais une cinquantaine de chemins changeraient dans six crates (sonde, protocole,
  simulateur), pour des modules qui sont le modèle des apps plutôt que des réglages qu'elles partagent.

## 3. Ce que l'assistant a proposé

L'option A, `param`, `sound` et `bus` laissés en place (l'option C signalée à l'utilisateur comme possible
ensuite). Dans les applets, tout réglage qui a un `Rate` passe par lui, `SUPERSAW` compris, et le pas de
l'encodeur par une méthode du modèle de paramètres, `ParamSpec::turned`.

## 4. Ce que nous avons décidé, et pourquoi

L'option A.

* `oc_core::apps::common` : `note` (bornes, `NOTE_SPEC`, `NOTE_SWEEP`, `frequency`, `frequency_from`,
  `note_name`, `write_hertz`, `pitch_permille`, sortis de `TONE`), `level` (`LEVEL_SPEC`, `LEVEL_RATE`,
  `level_text`), `amount` (`spec`, `RATE`, `write_percent`), `shape` (`SHAPE_SPEC` bâti sur `amount`, `WIDTH_SPEC`,
  leurs `Rate`, le dessin de la forme d'onde). Une applet ne garde que ce qui lui est propre, ses valeurs de départ
  comprises (A4 et 1 V pour `TONE`, A2 et 1 V pour `SUPERSAW`, C2 et 1,5 V pour `ACIDITY`).
* `SUPERSAW` et `TONE` passent par `Rate` comme `ACIDITY` et `MELODY` : un seul calcul d'une entrée sur un réglage.
  `SUPERSAW` lit et écrit ses valeurs par le modèle de paramètres pour tourner l'encodeur.
* `ParamSpec::turned` : le pas d'une détente, borné, pour tout nombre ; `ACIDITY`, `SUPERSAW` et `TONE` s'en servent.
* `cargo xtask size` : `common` dans `NOT_APPLETS`, et `ACIDITY` nommé comme au menu, non comme son module `acid`.

Écarts de comportement, tous sous le millivolt ou le pour-mille : `Rate` arrondit au plus proche là où
`SUPERSAW` et `TONE` tronquaient ; `MUL` sur `WIDTH` dans `SUPERSAW` multiplie la largeur entière (révision de
D-051). Les écrans de référence sont inchangés. `.text` du firmware : 161 668 → 160 756 octets.

## 5. Ce qui nous ferait changer d'avis

* Un réglage de même nom qui doit différer d'une applet à l'autre (un `LEVEL` jusqu'à 6 V, une `NOTE` sur une autre
  plage) : il reprendrait sa spec dans l'applet plutôt que de paramétrer `common`.
* Des chemins `apps::param` / `apps::sound` gênants à côté de `apps::common` : l'option C, en un commit.

## Révision du 2026-12-06 : une applet, c'est un module qui implémente `App`

L'utilisateur relève que `cargo xtask size` liste `SNAPSHOT` parmi les applets : le module `apps/snapshot.rs` (capture
et restauration du patch, D-060), ajouté à plat sous `apps/`, manquait à `NOT_APPLETS`, l'écueil que ce choix devait
éviter. La liste disparaît : `xtask` tient pour applet un module de `oc_core::apps` dont un type implémente `App`
(`<… as oc_core::apps::App>` dans le nom d'une fonction, méthodes que `dyn App` garde toujours dans l'image) ; tout
autre module, `common`, `param`, `sound`, `bus`, `order`, `snapshot` ou un suivant, compte comme partagé sans une
ligne à écrire. `common` reste le lieu des réglages partagés, pour ce qu'il dit du code, plus pour `xtask`.
