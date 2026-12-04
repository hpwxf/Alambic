# D-021 — Plusieurs applets résidents, menu par accord haut + bas, haut / bas agissent au relâchement

| | |
|---|---|
| **Identifiant** | D-021 |
| **Date** | 2026-11-16 (rétrospective ; décision prise le 2026-09-03) |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée (rétrospective), révisée |
| **Commits** | `d97db13` (haut + bas = remise à zéro de l'offset), `a839a03` (menu, `AppHost`, `ButtonReader`, `ScopeApp`), `0b0fe3b` (`apps/` en module, `InputSnapshot` et `TickContext` partagés) |

## 1. Contexte

`oc-core` n'avait qu'un applet codé en dur (`DiagnosticApp`, champ de `Engine`), sans identifiant ni registre.
L'O&C est un module multi-applets ; la façade n'a que deux boutons et deux encodeurs à poussoir, déjà tous utilisés
par le diagnostic. Il faut un geste pour changer d'applet, et décider du sort de l'état d'un applet quand on le
quitte.

## 2. Options envisagées

Pour le geste : appui long sur un bouton (temporisation à régler), ou **accord haut + bas**. Problème de l'accord :
haut et bas ont déjà chacun une action ; l'anti-rebond s'établit en 3 échantillons alors qu'un humain qui appuie
« ensemble » espace les deux appuis de 20 à 50 ms — le premier bouton agit bien avant que l'accord soit détectable.

Pour l'état : un `enum` d'applets (un seul vivant, l'état des autres perdu), ou **tous les applets résidents** dans
un `AppHost`, seul le courant étant mis à jour.

Pour le menu : écran plein qui suspend l'applet, ou **surimpression** pendant laquelle l'applet continue de tourner
et ses sorties restent vivantes.

## 3. Ce que l'assistant a proposé

Le message de `a839a03` (co-signé Claude) argumente chaque point : haut / bas **différés au relâchement** et annulés
si l'accord s'est formé pendant l'appui (« There is no timeout to tune, and the behaviour is identical at any tick
rate ») ; encodeurs à poussoir toujours sur l'appui (« they take no part in the chord ») ; applets résidents (« an
offset dialled into the diagnostic screen would vanish on a glance elsewhere and back ») ; menu en surimpression
(`InputSnapshot::silence_controls`) pour qu'ouvrir le menu n'interrompe jamais un patch. `ScopeApp`, volontairement
minimal, recopie CV1 sur les quatre sorties — signature qu'aucun mode du diagnostic ne produit, pour qu'une seule
assertion prouve la bascule.

## 4. Ce que nous avons décidé, et pourquoi

Les quatre propositions. Le coût de mise à jour reste constant (seul l'applet courant tourne), le firmware et l'ABI
n'ont pas changé, le simulateur gagne la touche `m` et Rack une entrée de menu contextuelle (D-015).
`Engine::app()` devient `diagnostic()` : « keeping a method called `app()` that returns the diagnostic applet while
another one runs would be an API lie ». `0b0fe3b` regroupe ensuite les applets sous `apps/` et y place
`InputSnapshot` / `TickContext`, contrat commun des applets.

## 5. Ce qui nous ferait changer d'avis

* Si le différé au relâchement se révélait désagréable au jeu (latence perçue sur haut / bas), il faudrait une
  fenêtre d'accord courte et bornée plutôt que le relâchement.
* Si le nombre d'applets ou leur état grossissait au point de peser sur la RAM (DTCM 320 Kio), les applets résidents
  devraient pouvoir sérialiser / restaurer leur état au lieu de rester tous vivants.
* Avec D-023, un applet devra déclarer sa partie signal et sa partie UI : le contrat `InputSnapshot` / `update` /
  `render` devra se scinder.

## Révision (2026-09-03, `a839a03`)

La veille, `d97db13` avait attribué l'accord haut + bas à la remise à zéro de l'offset du diagnostic. `a839a03`
réattribue l'accord au menu et supprime cette remise à zéro, déjà offerte par l'appui sur l'encodeur droit.

## Points ouverts (revue du 2026-11-16)

* Le différé au relâchement n'a été éprouvé qu'au simulateur et en tests ; à vérifier sur le module (niveau 9) et
  dans Rack, où l'accord passe par un menu contextuel.

## Révision du 2026-11-24 — plusieurs instances, appui long (D-046, lots 13c et 13d)

* **La résidence tombe** (lot 13c) : `AppHost` n'a plus une instance de chaque app mais un pool de `MAX_INSTANCES`
  emplacements qui tournent tous ; choisir une autre app dans le menu la démarre neuve. L'état d'une app gardé
  pendant un coup d'œil ailleurs reviendra par la sauvegarde du patch.
* **`up` et `down` appartiennent au panneau** (lot 13d) : un appui court passe à l'instance de gauche ou de droite,
  un appui long (`LONG_PRESS_TICKS`, 1 s pour commencer) ouvrira la page de routage. Les apps ne s'en servent plus :
  `RATCHET` déclenche à la main par le clic gauche, `DIAGNOSTIC` change de mode par un tap du clic gauche et remet
  ses compteurs à zéro par son appui long, `GFX DEMO` passe au bouton suivant par le clic gauche, le sous-menu CV se
  ferme au clic droit seul.
* **La règle « sans minuterie » tombe** : distinguer court et long demande une durée, comptée en ticks par
  `ButtonReader`, donc la même sur les trois backends. `up` et `down` agissent toujours au relâchement, mais
  seulement si l'appui était court ; jamais dans l'accord. Les clics d'encodeur agissent toujours à l'appui ; une app
  qui leur donne aussi un appui long lit leur *tap* (relâché avant le seuil).
* **Le clic qui ferme le menu est avalé** : il lançait l'app, il ne lui parvient pas aussi, et son relâchement n'est
  pas un tap (`ButtonReader::swallow`). Le défaut existait avant (le clic gauche remettait à zéro les compteurs de
  `DIAGNOSTIC` lancée par lui), sans effet visible jusqu'ici.


## Révision du 2026-11-26 — menu par catégories

À sept apps et `SETUP`, la liste unique dépasse l'écran (sept lignes sous le titre) et grandira avec chaque applet.
Le menu passe en **deux colonnes**, chacune avec son ascenseur : les catégories sur la moitié gauche de l'écran, les
entrées de la catégorie surlignée sur la droite.

* **Catégories** : `TOOLS` (`DIAGNOSTIC`, `SCOPE`, `GFX DEMO`), `TRIGGERS` (`RATCHET`), `SOUND` (`TONE`,
  `SUPERSAW`), `SYSTEM` (`NOTHING`, `SETUP`). La catégorie est une propriété de l'app (`AppId::category`), déclarée
  avec elle ; `SETUP`, qui n'est pas une app, est rangée par le menu dans `SYSTEM`. Choix de l'utilisateur.
* **Ordre** : catégorie après catégorie, chacune dans l'ordre d'`AppId::ALL`. `TOOLS` vient en premier pour que
  l'ordre aplati reste celui de la liste unique (`DIAGNOSTIC` en tête, `SETUP` en dernier) : les scénarios du
  simulateur et les gestes appris (`down` deux fois pour `GFX DEMO`) ne changent pas. L'ordre des catégories demandé
  au départ (`SOUND`, `TRIGGERS`, `TOOLS`, `SYSTEM`) aurait tout décalé sans rien apporter à l'écran.
* **Gestes** : l'encodeur gauche change de catégorie (en boucle) et surligne sa première entrée ; l'encodeur droit
  parcourt la catégorie (en boucle, sans en sortir) ; `up` / `down` passent à l'entrée précédente ou suivante à
  travers les catégories, comme dans la liste unique. **Seul le clic droit lance** : le clic gauche, qui lançait
  aussi, ne fait plus rien, chaque encodeur restant à sa colonne. Choix de l'utilisateur.
* **Les marques des emplacements restent** en haut à gauche, comme sur l'écran d'une app et sa page de routage
  (D-046), le titre décalé à droite d'elles : le menu montre quel emplacement l'app choisie remplacera, même une fois
  le surlignage parti de l'app courante. Demande de l'utilisateur.
* **Options écartées** : une colonne active à la fois (clic gauche pour entrer dans la catégorie, clic droit pour
  lancer) ; elle double les gestes pour atteindre une app, alors que le panneau a deux encodeurs pour deux colonnes.
  `NOTHING` et `SETUP` hors catégorie, en lignes fixes sous les catégories : une colonne droite vide à expliquer.
* **Ce qui ferait changer d'avis** : une catégorie qui dépasse sept entrées (l'ascenseur suffit, mais l'encodeur
  droit en boucle devient long), ou un clic gauche réclamé par l'usage pour lancer.

## Révision du 2026-12-04 : `-` en tête, `SETUP` hors du menu

`SETUP` quitte le menu pour la page des réglages globaux (appui long de `down`, D-054), et `NOTHING`, renommé `-`, sort
de `SYSTEM`, qui disparaît : `-` est la première ligne de la colonne de gauche (`Category::Empty`), seul, et la
colonne de droite reste vide quand elle est choisie ; le clic droit vide l'emplacement. L'option écartée plus haut
(« une colonne droite vide à expliquer ») est admise pour ce seul cas, choisi par l'utilisateur : `-` se nomme
lui-même.
