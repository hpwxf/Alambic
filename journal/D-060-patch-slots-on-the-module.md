# D-060 — Patchs enregistrés sur le module : huit emplacements en flash, page `PATCHES`, dernier patch au démarrage

| | |
|---|---|
| **Identifiant** | D-060 |
| **Date** | 2026-12-05 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | branche `patch-slots` : cette entrée, puis le code |
| **Relations** | réalise la réserve de D-050 (§5 : le patch sauvé sur le module) ; une ligne de plus sur la page `GLOBAL` (D-054) ; persistance de D-028 (une seconde zone de flash, `Settings` format 5) ; retire `START APP` de `SETUP` (D-026) ; l'état propre des applets de D-050 ; les assignations du pool de D-056 |

## 1. Contexte

Le module oublie son patch (applets, routes, réglages, assignations, état propre) à chaque mise hors tension ; seule
la sonde sait le sauver dans un fichier (D-050). L'utilisateur demande (2026-12-05) de sauver et recharger le patch
sur le module même : dans `GLOBAL`, une entrée `PATCH SAVE/LOAD` ouvre une liste d'emplacements ; l'encodeur gauche
parcourt les emplacements et une ligne `EXIT`, l'encodeur droit choisit l'action (`SAVE`, `LOAD`, `DELETE`,
`RENAME`), son clic l'exécute. `RENAME` ouvre un éditeur de nom : l'encodeur gauche choisit une position du texte puis
`RENAME`, `CANCEL`, `DEL` (dernière lettre), le droit fait défiler les symboles ; un clic droit dans le texte valide la
lettre, ailleurs exécute l'action.

## 2. Options envisagées

* **Nombre d'emplacements** : 4, 8 ou 16, dans les 44 Kio libres de l'EEPROM émulée de Teensyduino, entre les
  réglages (`0x601F_0000`, 16 Kio) et le programme de restauration (`0x601F_F000`).
* **Clés** : par index (réglage, port, applet), compact mais faux dès qu'une applet gagne ou réordonne un réglage ; par
  nom, comme le fichier TOML de D-050, robuste aux mises à jour, au prix de la place ; par hash 32 bits du nom.
* **Forme de l'enregistrement** : une structure `PatchRecord` sérialisée d'un bloc par `serde` ; ou une suite de
  petites valeurs `postcard` écrites et relues une à une.
* **Confirmation** : `DELETE` et `SAVE` sur un emplacement occupé immédiats ; ou un second clic.
* **Démarrage** : l'applet de démarrage de `SETUP` (D-026) ; ou le dernier patch chargé ou sauvé.
* **Backends** : la même `NorFlash` partout (flash du Teensy, fichier du simulateur, image dans le JSON de Rack) ; ou
  un tampon par emplacement côté Rack.

## 3. Ce que l'assistant a proposé

Huit emplacements ; clés par hash du nom (FNV-1a 32 bits) ; second clic (`SURE?`) ; le démarrage sur l'applet de
`SETUP` gardé, un patch de démarrage pour plus tard ; la même `NorFlash` sur les trois backends, l'image de Rack en
base64 dans son JSON. Un `PatchRecord` sérialisé d'un bloc, d'abord ; puis, à la lecture du code, une suite de petites
valeurs : une structure complète (quatre emplacements, leurs réglages, assignations et états) pèse environ 7 Kio, que
`postcard` et `sequential-storage` rendent par valeur, donc sur une pile de 16 Kio dont 4 à 5 sont libres.

## 4. Ce que nous avons décidé, et pourquoi

Réponses de l'utilisateur (2026-12-05) : **huit emplacements**, **hash du nom**, **second clic**, et **au démarrage
le dernier patch chargé ou sauvé**, `START APP` retiré de `SETUP`.

* **Contenu** : celui de D-050, la calibration et `Settings` jamais touchés. Un nom (`PatchName`, 10 caractères de la
  police, `PATCH 1` par défaut), l'emplacement au focus, puis par emplacement d'applet : l'applet, chaque port de
  sortie et sa prise, chaque port d'entrée et sa source, chaque réglage et sa valeur, chaque assignation autre que
  `Assign::NONE`, l'état propre (`App::save_state`, 256 octets au plus).
* **Clés** : `NameKey`, le FNV-1a 32 bits du nom de l'applet, du réglage ou du port ; un test vérifie qu'aucun nom
  n'en heurte un autre de la même applet. Un réglage retiré depuis est passé au chargement, et le toast le dit
  (`PARTIAL`). Une valeur de choix reste son rang, une source interne (`1:NOTE`) son emplacement et son rang de port.
* **Enregistrement** : une suite de valeurs `postcard` (en-tête, puis par emplacement l'applet et quatre listes
  préfixées de leur longueur, puis l'état), écrite directement dans le tampon du store et relue en place, valeur par
  valeur : jamais de structure entière sur la pile. Octet de format en tête.
* **Stockage** : `oc_core::patch::PatchStore`, une carte `sequential-storage` comme `SettingsStore` (D-028) : clés 0
  à 7 pour les emplacements, une clé pour le dernier emplacement chargé ou sauvé ; un patch effacé est un
  enregistrement vide (la suppression propre de la carte demande une flash qui accepte une seconde écriture sur un
  mot). Ses deux tampons (≈ 7 Kio, `PatchBuffers`) sont à part, pour que le firmware les pose en place dans une
  `static` constante plutôt que de les faire passer par la pile du démarrage. Un patch pèse au
  plus ≈ 3,5 Kio et tient dans une page : la zone prend les **11 secteurs** libres (`0x601F_4000`–`0x601F_EFFF`,
  44 Kio) plutôt que 8, pour que huit patchs pleins laissent encore des pages à recycler.
* **Écran** : page `PATCHES` ouverte par la ligne `PATCH SAVE/LOAD` de `GLOBAL` ; huit lignes (`1 NOM`, `2 ----`
  pour un vide) et `EXIT` ; l'action de la ligne choisie à droite, `SAVE` seule sur un vide ; `SURE?` au premier clic
  de `DEL` et d'un `SAVE` qui écrase, tourner annule. `LOAD` réussi ramène à l'applet. Un toast dit l'issue.
* **Requêtes** : l'`Engine` demande (`take_patch_request`), le backend possède le store, et une seule fonction
  d'`oc-core` exécute la requête et rend compte, pour les trois backends : la logique est testée une fois.
* **Démarrage** : le dernier patch chargé ou sauvé est rechargé ; à défaut, l'état d'`AppHost::new`. `startup_app`
  quitte `Settings` (format 5, qui relit les formats 4 et 3).
* **Backends** : flash du Teensy par l'API ROM (le pilote de D-028, base paramétrée, pas de module `unsafe` de plus) ;
  fichier du simulateur (`run --patches`) ; pour Rack, plutôt qu'une image de 44 Kio en base64, une banque compacte
  (`PatchStore::export` / `import` : le dernier emplacement, puis chaque patch précédé de sa longueur) dans le JSON du
  module, rechargée avec le dernier patch quand Rack ouvre son patch.

Pourquoi : le hash garde les patchs à travers les mises à jour du firmware, que l'utilisateur fait souvent, pour 4
octets par clé. Le flux de petites valeurs coûte un peu de code de lecture et garde la pile sûre. Le dernier patch au
démarrage rend au module ce qu'on y a laissé.

## 5. Ce qui nous ferait changer d'avis

* Un patch qui ne tient plus dans une page (état propre plus grand, plus d'emplacements d'applets) : découper
  l'enregistrement par emplacement d'applet.
* Une coupure audio gênante pendant l'écriture (interruptions masquées pendant l'effacement) : écriture découpée sur
  plusieurs ticks.
* Le besoin d'échanger ces patchs avec l'hôte : la sonde lirait et écrirait ce même enregistrement, que l'outil
  traduirait en TOML.

## Révision (2026-12-05) — `PATCH RESET`

À la demande de l'utilisateur, une ligne `PATCH RESET` sous `PATCH SAVE/LOAD` sur la page `GLOBAL` : `SURE?` au premier
clic, comme `DEL`, tourner un encodeur annule ; au second, le module revient à son état de démarrage sans patch
(`AppHost::reset_patch` : chaque emplacement vidé, `DIAGNOSTIC` dans le premier, focus dessus, freeze abandonné), retour
à l'applet, toast `PATCH RESET`. Rien n'est écrit en flash : les patchs enregistrés et le dernier patch chargé ou sauvé
restent, et une coupure d'alimentation recharge celui-ci. Choix de l'assistant, à revoir si l'usage demande que le
reset vaille aussi pour le démarrage (effacer `LAST`).

## Révision (2026-12-05, bis) — comment un patch est retrouvé en flash

Ce que le §4 laissait implicite, relu dans `sequential-storage` 8.0.2 (`map.rs`) :

* **Un journal, sans index ni taille fixe.** Chaque sauvegarde est un élément de taille variable (en-tête avec longueur
  et CRC, clé d'un octet, octets du patch, arrondis au mot de 4 octets) ajouté à la fin de la page en cours ; rien
  n'est réécrit en place. Ressauver un emplacement ajoute un élément de même clé, qui rend le précédent périmé ;
  l'effacer ajoute un élément vide.
* **Recherche séquentielle, sans cache** (`Cache<Uncached, …>`, comme les réglages). `fetch_item` trouve la page en
  cours (la seule partiellement remplie), en parcourt les éléments du début à la fin en relisant chacun pour comparer
  sa clé, garde la dernière occurrence, et remonte aux pages précédentes tant qu'elles sont fermées. Le cache de
  positions du crate (`KeyPointerCache`) est écarté : quelques centaines d'octets de RAM et un état de plus à garder
  juste, pour des lectures rares.
* **La liste des noms est au moteur.** `directory()` fait neuf recherches (les huit emplacements et `LAST`) au
  démarrage du module, ou quand Rack relit son patch ; ensuite la page `PATCHES` affiche ce que le moteur tient à jour
  après chaque requête (`set_patch_directory`), sans relire la flash. Une requête ne fait qu'une recherche (`LOAD`,
  `RENAME`) ou un ajout (`SAVE`, `DEL`).
* **La migration.** Quand la page en cours se remplit, la plus ancienne est effacée pour être réutilisée, après
  recopie de ses éléments encore à jour dans la page qui s'ouvre (`migrate_items`, qui refait une recherche par
  élément). Un `SAVE` peut donc durer une recopie et un effacement de plus qu'une simple écriture ; les sorties restent
  au repos pendant ce temps (`serve_flash`).
* **Coût.** Toutes les lectures passent par la fonction `read` de la ROM, par blocs de 256 octets, interruptions
  masquées le temps de chaque bloc. Un parcours de toute la zone (44 Kio) est estimé à quelques millisecondes ; non
  mesuré sur le module.

Ce qui ferait changer d'avis : une recherche ou un démarrage perceptiblement lents (à relever par l'horodatage du
journal USB), ou une interruption audio retardée au-delà de sa marge pendant une lecture ; alors le cache de positions
du crate, ou un répertoire des noms gardé dans un élément à part.
