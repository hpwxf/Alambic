# D-056 — Les assignations CV dans une réserve commune de l'hôte, hors de l'état des applets

| | |
|---|---|
| **Identifiant** | D-056 |
| **Date** | 2026-12-05 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée |
| **Commits** | ADR seul : le commit qui l'introduit (branche `assign-pool`) ; implémentation : les commits suivants |
| **Relations** | révise D-045 (où vit l'état du sous-menu commun et des assignations) et D-036 (le sous-menu d'assignation) ; s'appuie sur D-046 (emplacements d'instances) et D-048 (assignation d'un port d'une autre instance) ; touche D-049 (le gel copie l'applet) ; budget mémoire de D-038 ; protocole de D-043 |

## 1. Contexte

Depuis D-045, chaque applet qui prend des entrées CV garde un `Modulations<N>` : une case par réglage assignable
(l'`Assign`, 20 o ; la dernière lecture, 4 o ; le nom du port lu, 8 o), plus le sous-menu (36 o). Les cases sont
réservées que le réglage ait une entrée ou non. `cargo xtask size`, qui donne maintenant la taille de l'état de chaque
applet (DWARF du firmware), montre que ce tableau domine : 420 o des 628 d'`ACIDITY` (12 réglages assignables), 260
des 500 de `MELODY`.

Le coût ne reste pas dans l'applet. `Instance`, l'énumération qui tient n'importe quelle applet, est aussi grande que
la plus grande : quatre emplacements, plus la copie que fait le gel (D-049), et surtout une `Instance` construite sur
la pile sous `AppHost::select_at`, le chemin le plus profond de la boucle (D-038). Chaque applet à venir avec beaucoup
de réglages assignables relèverait ce pire cas pour toutes. Or, en jeu, une applet n'a que quelques entrées branchées :
le module a quatre prises CV, et les ports des autres instances (D-048) ne changent pas l'ordre de grandeur.

## 2. Options envisagées

1. **Le tas** : des assignations allouées à la demande. Le firmware n'a pas d'allocateur (`.heap` réservée mais
   inutilisée, `MEMORY.md`) ; il faudrait en ajouter un et `alloc` dans `oc-core`, accepter des allocations dans la
   boucle (le gel copie l'applet) et un échec d'allocation qui panique.
2. **Des cases partagées dans l'applet** : `Modulations` garde au plus K entrées actives, chacune avec le rang de son
   réglage. Changement local, mais chaque applet paie encore K entrées, et la limite est par applet.
3. **Une réserve commune de l'hôte** : `AppHost` garde un tableau fixe d'entrées pour toutes les instances, chaque
   entrée marquée de son instance et de son réglage ; les applets ne gardent que le sous-menu.
4. **Compacter `Assign`** (champs `i16`, sans nom de port) : complément possible des autres, sans changer le principe.

## 3. Ce que l'assistant a proposé

L'option 2, la moins coûteuse à faire, avec K = 4 ou 6, en écartant le tas pour un firmware temps réel.

## 4. Ce que nous avons décidé, et pourquoi

**L'option 3**, plus lourde mais la seule qui ne grandisse pas avec le nombre d'applets (choix de l'utilisateur).

* **La réserve** (`oc_core::modulation::pool::AssignPool`) : `POOL_ENTRIES` entrées (24 au départ : quatre instances
  à quatre entrées, plus huit pour les cases qu'un gel change, une entrée de surcouche chacune). Une entrée tient son propriétaire (l'emplacement
  de l'instance, ou la copie du gel), le rang du réglage parmi les assignables (D-045), l'`Assign`, la dernière
  lecture et le nom du port lu. Elle vit dans `AppHost`, dans la donnée statique du moteur (`ENGINE`) : hors de la
  pile.
* **Une entrée existe si et seulement si l'assignation diffère de `Assign::NONE`.** Un réglage sans entrée lit
  `Assign::NONE` ; remettre une assignation à `NONE` libère son entrée.
* **Réserve pleine : refus.** Au panneau, l'entrée choisie dans le sous-menu n'est pas prise et le sous-menu le dit
  (`FULL`) ; à la sonde, `Refused::Full`, nouvelle variante (protocole 14).
* **Ce que voient les applets** : une vue de la réserve bornée à leur instance, en lecture (`Assignments`) pour
  `render` et `observe`, en écriture (`AssignmentsMut`) pour `update`. Le trait `App` les reçoit en argument ; ses
  méthodes `assigns` et `assigns_mut` disparaissent, et `assign` / `set_assign` passent à `AppHost`, qui sait où sont
  les entrées. Une applet déclare ses assignations de départ (`default_assigns`, `NOTE` sur `CV1` pour les sons) au
  lieu de les passer à son `Modulations`.
* **Le sous-menu reste à l'applet** (`AssignMenu`, l'ancien `Modulations` sans ses cases) : c'est l'état de son
  panneau. Il édite une copie de l'assignation et la rend à la réserve, qui peut la refuser.
* **L'hôte lit les entrées** à chaque tick, instance par instance, sur l'entrée telle que la voit l'instance (sa carte
  d'entrées, D-046), avant son `update` : ce que faisait `Modulations::read`.
* **Une instance remplacée ou retirée** libère ses entrées ; la nouvelle reçoit ses assignations de départ.
* **Le gel** (D-049) : la copie de l'applet ne porte plus d'assignations, et ses entrées ne sont pas copiées. Elle
  lit celles de l'instance, et ce que le panneau y change va dans une surcouche, sous un propriétaire à part : une
  entrée par case changée, retrait compris (`Assign::NONE` y est gardé). La publication applique ces changements
  case par case et libère la surcouche ; l'abandon la libère. Rien ne peut s'y perdre : un changement libère son
  entrée de surcouche avant d'en prendre une. Réserve pleine, un changement pendant le gel est refusé (`FULL`).
* **Réserve pleine, ce qui reste possible.** Hors gel, une assignation existante se modifie sur place et se retire
  (son entrée est libérée) : seule une *nouvelle* est refusée. Pendant le gel, **toute** modification d'assignation,
  même d'un réglage déjà assigné, même un retrait, prend une entrée de surcouche : réserve pleine, aucune assignation
  n'est modifiable au gel. Il faut sortir du gel, retirer une assignation au panneau ou à la sonde, puis geler de
  nouveau. C'est ce qui justifie la marge de huit entrées au-dessus des seize d'usage courant.
* **La sonde, la CLI, la page et les fichiers de patch** gardent leurs messages (`GetAssign`, `SetAssign`, D-050) ;
  seule la variante `Full` s'ajoute.
* **Les tests** : `oc_core::testing::Standalone` tient une applet seule avec sa réserve, pour que les tests d'une
  applet l'appellent comme avant.

Pourquoi : l'état d'une applet ne dépend plus du nombre de ses réglages assignables, `Instance` rétrécit d'autant, et
la mémoire des assignations se règle à un seul endroit, sur l'usage réel. Le prix est une signature du trait `App`
plus large et une limite globale, explicite, au nombre d'entrées branchées.

## 5. Ce qui nous ferait changer d'avis

* Des patchs réels qui butent sur la limite : relever `POOL_ENTRIES`, ou compacter `Assign` (option 4).
* Une applet qui a besoin de ses lectures hors de `update`, `render` et `observe` : lui passer la vue là aussi, plutôt
  que de lui rendre des cases.
* Un allocateur adopté pour une autre raison : la réserve pourrait devenir dynamique sans changer l'interface des
  applets.

## Mise en œuvre (2026-12-05)

* **La vue va aussi à `act`** : l'action `BURST` de `RATCHET` lance une rafale, qui lit ses entrées. `AppHost::act`
  la passe, comme `AppHost::observe` ; la sonde passe par eux.
* **`Assignments::none()`** : une vue vide, pour une applet construite hors d'un hôte (`MELODY` calcule ses sorties
  dès sa construction) et pour la sonde qui décrit une applet qui ne tourne pas (ses assignations de départ, lues dans
  `default_assigns`, sans réserve temporaire sur la pile du chemin de `DescribeApp`).
* **`MELODY`** ne recalcule plus ses sorties quand un paramètre est réglé hors d'un tick : sans ses entrées, elles
  seraient fausses ; le tick suivant les recalcule, comme il le faisait déjà à chaque tick.
* **Un écart corrigé au passage** : dans `SUPERSAW`, la case d'un réglage (`input_slot`) ne suivait plus son rang
  parmi les assignables depuis que `SHAPE` et `WIDTH` ont été déplacés (D-052) : la sonde assignant `LEVEL` modulait
  `WIDTH`. Les cases suivent maintenant `slot_of`, et un test le vérifie pour `SUPERSAW` et `ACIDITY` (`RATCHET` et
  `MELODY` le respectaient).
* **Une réserve triée, des vues indexées** : chercher chaque lecture en parcourant la réserve coûtait, mesuré sur
  le module avec `SUPERSAW` seul, `update` 18,05 → 21,05 µs et `render` 116,3 → 125,2 µs. La réserve est **triée par
  propriétaire puis par case, sans trou** (à la demande de l'utilisateur) : les entrées d'une instance forment une
  plage, trouvée par dichotomie ; prendre ou libérer une entrée décale celles qui suivent, ce qui n'arrive qu'à une
  édition. Une vue construit, en parcourant cette plage (et celle de la surcouche du gel), un index case → entrée
  (`SlotIndex`, au plus `MAX_SLOTS` = 16 cases par applet ; `ACIDITY` en a 12), dans le même parcours que la lecture
  des entrées pour `update` : chaque lecture va droit à son entrée. Sur un patch réaliste (quatre applets, 12
  entrées sur 24), la plage parcourue à chaque lecture coûtait 2,95 µs de `update` contre `master`, dont 2 pour
  `ACIDITY`, qui lit ses entrées une quinzaine de fois par tick. L'index, passé par référence (par valeur, chaque
  lecture recopiait ses 16 octets sur la pile), ramène `update` à 40,99 µs contre 40,0 pour `master` ; `render`
  garde +2,6 µs à code d'applet identique, effet supposé de la disposition du code.
* **Mesures** (`docs/plan/avancement/budget-memoire.md`) : `Instance` de 632 à 280 o (le plus gros état est
  maintenant celui de `MELODY`), la pile au plus profond de 12 264 à 10 376 o, le moteur statique de 6 400 à 5 512 o
  malgré la réserve.
* **Le gel copiait d'abord les entrées** de l'instance, et la publication les remplaçait par celles de la copie :
  la réserve pleine, la copie était partielle ou vide, et un gel suivi de sa publication effaçait des assignations
  (relevé par l'utilisateur au panneau). Il passe à la surcouche décrite plus haut ; un test reproduit le cas.
