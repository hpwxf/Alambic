# Accord des encodeurs, `DELETE` (avancement, 2026-12-20)

Travail hors étape, sur la branche `panel-fixes`. Décisions : D-075 ([R-new-chord](../../../journal/D-075-encoder-switches.md#r-new-chord)),
D-026 ([R-new-chord-line](../../../journal/D-026-system-settings-screen.md#r-new-chord-line)), D-028
([R-new-format-six](../../../journal/D-028-settings-persistence.md#r-new-format-six)), D-060
([R-new-delete](../../../journal/D-060-patch-slots-on-the-module.md#r-new-delete)).

## Fait

| Commit | Contenu |
|---|---|
| `06be9511` | `PATCHES` : l'action qui vide un emplacement s'écrit `DELETE` ; l'éditeur de nom garde `DEL` |
| ce commit | les deux boutons d'encodeur tenus ensemble, sur l'écran d'une app, ouvrent la page que nomme la ligne `ENC CHORD` de `SETUP` (`ROUTING`, `GLOBAL` par défaut, `PARAMS`, `SCR SAVER`, `PATCHES`) ; le clic gauche y ramène à l'app. Une app agit au relâché de chaque clic, et `PATCHES` au relâché du clic droit. Réglages au format 6, le format 5 toujours lu (calibration gardée) |

Le retrait des anciens formats (fichiers de patch de la sonde, format 5 des réglages) suit, sur une branche posée
sur celle-ci, une fois le module passé au format 6.

## Mesures

`cargo xtask size` et `cargo xtask flash --dry-run`, avant (`06be9511`) et après ce commit :

| | avant | après | écart |
|---|---|---|---|
| `.text` (ITCM) | 300 556 o | 301 652 o | +1 096 o (26 028 o libres sur 320 Kio) |
| `.rodata` (OCRAM) | 57 700 o | 57 772 o | +72 o |
| `.bss` (DTCM) | 28 688 o | 28 704 o | +16 o (`ENGINE` 10 080 → 10 096 o) |
| `.data` | 11 328 o | 11 328 o | 0 |
| pile estimée | 11 856 o | 12 208 o | +352 o, au démarrage (`settings_in_static`) ; 4 176 o libres |
| image chargée en flash | 378 472 o | 379 640 o | +1 168 o |

La lecture du format 5 coûte la pile du démarrage : lus comme octets puis décodés, les deux formats ne paient qu'une
lecture (+352 o) ; deux lectures typées en coûtaient +264 o de pile mais +2 304 o de code, et une lecture du format 5
dans une fonction à part +856 o de pile. Le retrait du format 5 rend ces octets.

## Revue

Revue en contexte neuf (un agent Claude, `docs/agents/review.md`, partie matérielle comprise), 2026-12-20 :

* **corrigé** — l'accord refait sur la page qu'il a ouverte agissait : le second bouton, libre, tapait sur l'app
  (sous-menu de `RATCHET`, transport de `RECORDER`), et sur `PATCHES` le clic droit pressé le premier chargeait ou
  sauvait sans `SURE?`. Une page qui prend un bouton prend désormais les deux, et `PATCHES` agit au relâché du clic
  droit (D-060 [R-new-tap](../../../journal/D-060-patch-slots-on-the-module.md#r-new-tap)) ; test
  `the_chord_again_on_its_page_reaches_neither_the_page_nor_the_applet` ;
* **corrigé** — textes restés à « retour à `GLOBAL` » pour `PATCHES` (README, D-060, `PatchPageOutcome::Close`), doc
  d'`opened_from`, `DEL` dans `global.rs`, guides des applets (relâché ; `CONTOUR` : la droite d'abord), carte du code,
  glossaire, relations des ADR ;
* **réserve** — l'enregistrement au format 5 reste en flash : `sequential-storage` recopie la dernière valeur de chaque
  clé en récupérant un secteur. Sans effet aujourd'hui ; après un retour à un firmware du format 5, il relirait cette
  calibration-là. À traiter avec le retrait du format 5 (`remove_item`) ;
* **réserve** — `CONTOUR`, la gauche d'abord : la porte manuelle s'ouvre entre les deux appuis (documenté), sans test.

## Page `VERSION`

Branche `panel-fixes`, 2026-12-21, sous le retrait des anciens formats. Décision : D-new-version-page, D-054
([R-new-version-line](../../../journal/D-054-global-settings-page.md#r-new-version-line)).

`GLOBAL` gagne une ligne `VERSION` : une page encadrée (nom, `vx.y.z`, commit et `-dirty`, protocole USB, format des
réglages stockés et plus vieux format des patchs, chacun face au dernier du firmware ; un format dépassé en vidéo
inverse ; clic droit : réenregistrer des réglages dépassés). Après le splash, si un format stocké est dépassé, une modale
le dit et ouvre `VERSION` au clic droit.

Mesures, `cargo xtask size` et `flash --dry-run`, avant (`1c84f2ed`) et après :

| | avant | après | écart |
|---|---|---|---|
| `.text` (ITCM) | 301 652 o | 303 740 o | +2 088 o (23 940 o libres) |
| `.rodata` (OCRAM) | 57 772 o | 57 872 o | +100 o |
| `.bss` (DTCM) | 28 704 o | 28 732 o | +28 o (`ENGINE` 10 096 → 10 120 o : formats des emplacements, protocole, format des réglages) |
| `.data` | 11 328 o | 11 328 o | 0 |
| pile estimée | 12 208 o | 12 208 o | 0 |
| image chargée en flash | 379 640 o | 381 828 o | +2 188 o |

Les lignes écrites sans fermetures ni `&dyn Fn` (la première version) gagnent 144 o ; écrire les nombres à la main au
lieu de `write!` n'en gagnait que 52 de plus, pas retenu. Le reste est le dessin des deux écrans et leur routage ;
les corrections de la revue (commit court, panneau pris) en coûtent 128.

Revue en contexte neuf (un agent Claude, `docs/agents/review.md`, partie matérielle comprise), 2026-12-21 :

* **corrigé (bloquant)** — `VERSION` et la modale ne prenaient pas le panneau : l'applet derrière recevait tours et
  clics, et le clic qui les quittait (la modale quittée ouvrait l'éditeur de pas de `MELODY`). Les deux écrans sont dans
  `panel_taken` ; test `the_notice_and_the_page_keep_the_panel_from_the_applet`, qui échouait avant ;
* **corrigé** — tests : la modale absente après un geste de démarrage ; un commit long (identifiant imposé par
  l'environnement) coupé à sept chiffres ; un enregistrement commençant par 0 ne compte pas comme un format ;
* **corrigé** — textes : la modale revient tant qu'un emplacement d'ancien format n'est pas réécrit ou vidé (README,
  `TESTING.md` 9.3w) ; « format 1 » au lieu de « version 0.8.0 », numéro que porte encore ce firmware ; dans VCV Rack,
  `MIGRATE` n'apporte rien, le document étant réécrit à chaque sauvegarde ;
* **réserve** — les formats circulent en `Option<u8>` (`StoredFormats`, `PatchDirectory`), comme `settings::FORMAT` et
  `patch::FORMAT` : un type `Format` serait plus conforme à `AGENTS.md`, laissé pour un lot qui les reprendrait tous ;
* **réserve** — pas d'écran de référence (`.screen`) pour la page ni la modale : leur contenu dépend de la version et du
  commit, que les écrans de référence évitent (D-025) ; testés par leurs lignes.

## Anciens formats de patch derrière une feature, `MIGRATE`

Branche `panel-fixes`, 2026-12-21, sur la page `VERSION`. Décisions : D-060
([R-new-older-feature](../../../journal/D-060-patch-slots-on-the-module.md#r-new-older-feature)), D-017
([R-new-core-alone](../../../journal/D-017-ci-and-lint-policy.md#r-new-core-alone)).

La feature `older-patches` (`oc-core`, `oc-firmware`), absente par défaut, convertit en mémoire un enregistrement des
formats 1 et 2 en enregistrement du format 3 (`patch::older::convert`) ; le cœur ne restaure que le format 3 et ne garde
aucune structure des anciens. `PATCHES` liste un tel emplacement par son nom ; `LOAD` convertit puis charge ; `MIGRATE`,
en premier et après `SURE?`, réécrit l'emplacement converti sans toucher au patch qui joue. Sans la feature, rien ne
change (`????`). La CI teste le cœur aussi sans ses features (`cargo test --package oc-core`).

Mesures, `cargo xtask size` et `flash --dry-run`, avant (`f8f39c5f`) et après :

| | avant | après, par défaut | après, `--features older-patches` |
|---|---|---|---|
| `.text` (ITCM) | 303 740 o | 303 704 o (−36) | 306 208 o (+2 468 ; 21 472 o libres) |
| `.rodata` (OCRAM) | 57 872 o | 57 860 o (−12) | 57 860 o |
| `.bss`, `.data` | 28 732 o, 11 328 o | inchangés | inchangés |
| pile estimée | 12 208 o | 12 208 o | 12 208 o |
| image chargée en flash | 381 828 o | 381 780 o (−48) | 384 284 o (+2 456) |

Une première version restaurait les anciens formats directement (leurs listes d'assignations, l'horloge absente du
format 1, les pas de `WEAVE` d'avant les accents) : abandonnée à la demande, le cœur ne devant connaître que le format.
Les pas de `WEAVE` d'avant les accents ne sont donc plus relus ; aucun patch d'emplacement ne les tenait (D-060 R11).

Revue (contexte neuf, agent sans part au lot, `docs/agents/review.md` avec sa partie matérielle) : rien de bloquant ;
trois points corrigés dans le lot, chacun avec son test vu échouer :
- la doc disait `build` puis « flasher » : `xtask flash` reconstruit sans la feature ; elle dit
  `cargo xtask flash --features older-patches` (README, TESTING 9.3w, D-060, `docs/agents/tools.md`) ;
- `RENAME` d'un emplacement ancien le marquait au format courant jusqu'au démarrage suivant (`MIGRATE` disparu,
  `VERSION` à `3/3`) : `PatchDirectory::rename` garde son format (`a_rename_leaves_an_older_patch_to_migrate`) ;
- un enregistrement de format 2 d'avant la queue partagée (horloge, cellules) se convertissait en un enregistrement
  illisible, que `MIGRATE` aurait écrit à sa place : la conversion donne l'horloge par défaut à tout enregistrement
  qui finit avec ses emplacements, et `MIGRATE` n'écrit qu'un enregistrement que `restore` lirait
  (`snapshot::reads_whole`; `a_format_2_patch_ending_with_its_slots_converts_with_the_clock_as_it_starts`,
  `migrate_writes_nothing_that_would_not_load`).

Réserves : le firmware avec `older-patches` n'est compilé par aucune étape de CI (TESTING, « What is not tested
yet ») ; après
`SAVE` sur un emplacement ancien, le curseur d'action reste à sa place (sur `DELETE`, qui demande `SURE?`), comme
déjà pour `????`.

## Page `VERSION` lisible, titre de `SETUP` sans version

Branche `panel-fixes`, 2026-12-21, après un premier regard sur la page. Décisions : D-new-version-page
([R1](../../../journal/D-new-version-page.md#r1)), D-025
([R-new-setup-title](../../../journal/D-025-build-identifier.md#r-new-setup-title)).

Le nom et la version passent dans le bord haut du cadre ; les formats deviennent un tableau, `SAVED` à côté de
`LATEST` (en-tête en 4×6), au lieu de `5/6` ; la ligne du bas dit quoi faire (`PRESS RIGHT ENC TO MIGRATE` pour les
réglages ; pour un patch, `MIGRATE IN PATCH SAVE/LOAD` avec la feature `older-patches`, `SEE PATCH SAVE/LOAD`
sans) au lieu de `MIGRATE` dans le cadre. La modale montre le même tableau. Le titre de `SETUP` ne montre plus la
version ni le commit. Écran de référence `version_page` (la réserve du premier lot).

Mesures, `cargo xtask size` et `flash --dry-run`, avant (`2a744406`) et après, firmware par défaut :

| | avant | après |
|---|---|---|
| `.text` (ITCM) | 303 704 o | 303 720 o (+16) |
| `.rodata` (OCRAM) | 57 860 o | 57 892 o (+32) |
| `.bss`, `.data` | 28 732 o, 11 328 o | inchangés |
| pile estimée | 12 208 o | 12 208 o |
| image chargée en flash | 381 780 o | 381 828 o (+48) |

Revue (contexte neuf, agent sans part au lot, `docs/agents/review.md`) : rien de bloquant. Corrigés dans le lot :
`FLASH WITH OLDER-PATCHES` ne valait pas pour VCV Rack, les simulateurs ni une image publiée, sans la feature :
la ligne dit `SEE PATCH SAVE/LOAD` ; le test du titre de `SETUP` passait sans le changement (aucun identifiant) :
remplacé par `setup_shows_its_title_alone_the_version_being_the_pages`, au niveau du moteur, l'identifiant posé, vu
échouer sur l'ancien code ; la mesure du titre compte le `v` ; README, TESTING 9.3w et l'index du journal reformulés.
Réserves : avec la feature, un enregistrement ancien abîmé (`????`) compte dans le plus ancien format sans offrir
`MIGRATE` ; aucun écran de référence ne montre la page avec un format dépassé (le simulateur ne pose aucun format) ;
`version_page.screen` porte la version, à régénérer à chaque publication ; formats dépassés des deux côtés, la ligne
du bas nomme la migration des réglages seuls, celle des patches venant ensuite.


## Les formats d'une version, une feature chacune

Branche `panel-fixes`, 2026-12-21. Décisions : D-new-format-support (nouvelle), D-060
([R-new-older-feature](../../../journal/D-060-patch-slots-on-the-module.md#r-new-older-feature), mise à jour),
D-028 ([R-new-format-six](../../../journal/D-028-settings-persistence.md#r-new-format-six), mise à jour), D-017
([R-new-core-alone](../../../journal/D-017-ci-and-lint-policy.md#r-new-core-alone)), D-new-version-page (R2).

La feature `older-patches` devient `formats-0.8` : les formats écrits par v0.8.0 et ceux écrits ensuite en
développement (réglages 5, patches 1 et 2), convertis vers les formats courants (`oc_core::formats::v0_8`). Les
features s'additionnent : `oc_core::formats` répartit entre toutes celles actives (une ligne par version). Le firmware
lit par défaut la version courante et la précédente (`formats-0.8` seule aujourd'hui) ; les simulateurs, Rack et le
simulateur web lisent toutes les versions (`all-formats`) ; l'espace de travail prend `oc-core` sans ses features par
défaut. Le stockage des réglages cherche la
clé la plus récente et signale un format qu'il ne lit pas ; `VERSION` dit `TOO OLD: SAVE IN SETUP` ou `TOO OLD: SEE
PATCH SAVE/LOAD` pour un format trop ancien. `cargo xtask build`/`flash`/`size` prennent `--no-default-features`.
README : tableau des formats par version. La branche `drop-old-formats` est supprimée, devenue sans objet.

Mesures, `cargo xtask size` et `flash --dry-run`, avant (`ef541043`, firmware par défaut sans les anciens formats de
patch) et après :

| | avant | après, par défaut (`formats-0.8`) | après, `--no-default-features` |
|---|---|---|---|
| `.text` (ITCM) | 303 720 o | 306 428 o (+2 708 ; 21 252 o libres) | 303 480 o (−240) |
| `.rodata` (OCRAM) | 57 892 o | 57 948 o (+56) | 57 924 o (+32) |
| `.bss`, `.data` | 28 732 o, 11 328 o | inchangés | inchangés |
| pile estimée | 12 208 o | 11 816 o (−392) | 11 808 o (−400) |
| image chargée en flash | 381 828 o | 384 592 o (+2 764) | 381 620 o (−208) |

La pile estimée baisse : le chemin le plus profond est le démarrage, dont la lecture des réglages parcourt
désormais les clés dans une seule boucle (au lieu d'un tableau de deux formats).

Revue (contexte neuf, agent sans part au lot, `docs/agents/review.md` avec sa partie matérielle) : rien de bloquant.
Corrigés dans le lot : le tableau du README donnait le protocole 15 au lieu de 23 ; le README disait encore Rack, les
simulateurs et `patches export` incapables de lire les patches de 0.8.0 ; TESTING 9.3v étape 10 et 9.3w étape 4
attendaient l'ancien comportement, l'étape 7 suppose des formats que les étapes d'avant migrent ; Rack ne signalait
pas des réglages d'un format non lu (`oc_engine_settings_load` le dit désormais avant de décoder, test
`settings_too_old_to_read_are_told_not_applied`, vu échouer avant) ; « la clé la plus récente » devient « le format le
plus élevé ». Après la revue, à la demande : le défaut du firmware (courante + précédente), `all-formats` pour les
autres backends et la répartition par version dans `oc_core::formats`, relus à part (contexte neuf) : rien de
grave ; corrigés : le convertisseur de 0.8 écrivait le format courant au lieu du format 3 qu'il produit (cible
nommée, assertion à la compilation contre un changement de format), MIGRATE sans feature non testé, clippy sans
features par défaut ajouté à la CI, docs qui nommaient `formats-0.8` en dur. Accepté : la feature interne
`converters` seule ne passe pas `-D warnings` (jamais demandée seule) ; un document Rack abîmé du format courant
s'affiche à son format.
Réserves, tranchées depuis (2026-12-21) : `VERSION` ne regarde que le plus ancien format des patches (un mélange
lu / non lu, impossible aujourd'hui, dirait `TOO OLD` alors qu'un emplacement migre), accepté ; le journal de démarrage
nomme désormais le format non lu (`settings: Unread(5)`, lot suivant) ; le firmware sans ses features par défaut n'est
compilé par aucune étape de CI, accepté : ses features par défaut sont celles qu'il livre.


## `adr land` retire les révisions propres d'une fiche neuve

Branche `panel-fixes`, 2026-12-21. Décision : D-001 ([R-new-fold](../../../journal/D-001-repository-conventions.md#r-new-fold)).
À l'atterrissage, une fiche neuve perd ses révisions `R1`, `R2`… écrites sur la ligne, leurs citations (liens et
mentions, dans la fiche, l'index et ailleurs) et son statut `revised` ; une phrase que l'outil ne sait pas réécrire
seul arrête `adr land`, nommée. `adr check` refuse un lien vers une ancre de révision que sa fiche ne définit pas.
Aperçu sur l'arbre (sans lancer `land`) : `D-new-version-page` deviendrait D-076, sans R1 ni R2, aucune infraction
restante. Firmware inchangé (outil hôte seul).

Revue (contexte neuf, agent sans part au lot, `docs/agents/review.md`) : rien de bloquant ; corrigés : `#r` suivi
d'une lettre (`#revisions`) et `#r0` étaient tronqués, des mentions de plusieurs révisions (`(R1, R2)`, `R1 and R2`,
`R1 to R2`) et un `R2` nu dans la fiche passaient sans erreur, la ligne de l'index gardait `revised`, seule la forme
`adopted, revised` était reconnue, un message d'erreur était mal formé, un lien imbriqué faisait paniquer.

## Rationalisation des pages, du magasin et des formats

Branche `panel-fixes`, 2026-12-21, à la suite de l'audit des inhomogénéités (code, ITCM, interface). Décisions :
D-075 ([R-new-left-only](../../../journal/D-075-encoder-switches.md#r-new-left-only)), D-021
([R-new-chord-opens](../../../journal/D-021-app-host-and-menu-chord.md#r-new-chord-opens)), D-026
([R-new-left-leaves](../../../journal/D-026-system-settings-screen.md#r-new-left-leaves)), D-046
([R-new-up-opens](../../../journal/D-046-simultaneous-applets-and-routing.md#r-new-up-opens)), D-048
([R-new-no-chord](../../../journal/D-048-internal-routing.md#r-new-no-chord)), D-050
([R-new-core-shaping](../../../journal/D-050-patch-file.md#r-new-core-shaping)), D-054
([R-new-down-opens](../../../journal/D-054-global-settings-page.md#r-new-down-opens)), D-069
([R-new-names](../../../journal/D-069-left-encoder-ends.md#r-new-names)), D-074
([R-new-page-name](../../../journal/D-074-shared-sources.md#r-new-page-name)).

| Commit | Contenu | `.text` |
|---|---|---|
| `6413c081` | le cadre d'une page encadrée dessiné une fois (`titled_frame`) | −320 o |
| `dcbc56de` | les listes inchangées d'un patch de 0.8.0 copiées en octets à la conversion | −252 o |
| `1de57a63` | chaque page ouverte d'une seule façon (`Engine::open_page`), par l'accord comme par sa ligne | +36 o |
| `9dc59223` | le dernier emplacement chargé lu et écrit en octets, comme les autres clés | −608 o |
| `647ae110` | un emplacement lu d'une seule façon dans le magasin, converti d'une seule façon | −56 o |
| `b0060251` | chaque backend démarre sur ses réglages par le cœur (`settings::start`) | +40 o |
| `aee56223` | « plus ancien et lu » dit une fois (`formats::reads_*`) | −40 o |
| `2dce2a12` | toute page se ferme par le seul clic gauche ; appui long `up`/`down` et accord du menu n'ouvrent que depuis l'écran d'une app | −360 o |
| `d290f9dd` | les listes de variantes de `Screen` du moteur nomment l'exception | 0 |
| `d45c7431` | la sonde prend le `Shaping` du cœur (`formats-0.8`) au lieu de sa copie | 0 |
| `bd525e04` | page `CLOCK & PARAMETERS` ; `ENC CHORD` : `CLOCK&PARAMS`, `SCREENSAVER` | 0 |
| `dee7bb90` | titres de `SETUP` et de l'assistant à x=4 | −92 o |
| `f39eddf8` | les listes de noms de l'encodeur droit s'arrêtent aux bouts (`Walk::stopping`), `ENC CHORD` compris | −48 o |
| `7927fe8a` | une rangée de choix (`choice_row`) pour `REPLACE` et l'éditeur de nom | −520 o |
| `9fb38837` | un dessin de liste (`list_rows`, `first_in_view`, `row_style`) pour cinq pages | +52 o |
| ce commit | corrections de la revue ; le journal de démarrage nomme un format de réglages non lu (`LoadOutcome::Unread`) | +108 o |

Mesures (`cargo xtask size`, `cargo xtask flash --dry-run`), de `b9fd0225` (le firmware de `9fb30797`) à ce commit :

| | avant | après | écart |
|---|---|---|---|
| `.text` (ITCM) | 306 428 o | 304 368 o | −2 060 o (23 312 o libres sur 320 Kio) |
| `.rodata` (OCRAM) | 57 948 o | 57 948 o | 0 |
| `.bss`, `.data` | 28 732 o, 11 328 o | inchangés | 0 |
| pile estimée | 11 816 o | 11 824 o | +8 o ; 4 560 o libres |
| image chargée en flash | 384 592 o | 382 532 o | −2 060 o |

Essayé et retiré : un seul tableau dans `PatchDirectory` (+140 o de `.text` pour rien) ; `row_style` inliné dans
chaque liste coûtait environ 340 o, d'où son `#[inline(never)]` ; les libellés des rangées de choix construits à
chaque image coûtaient 196 o, d'où leurs constantes. Non tentés : les listes de dispatch de `oc_core::formats` (une
seule version) et les automates d'accord des boutons.

Revue (contexte neuf, agent sans part à la série, `docs/agents/review.md` avec sa partie matérielle) : rien de
bloquant ; les octets écrits en flash restent ceux du firmware d'avant (la clé du dernier emplacement, `[1, n]` ou
`[0]`, relue par le test contre `sequential-storage`). Corrigés : TESTING 9.5b fermait `GLOBAL` par un appui long ; le
README disait que l'accord annulait `REPLACE` et que `m` refermait le menu ; D-026 et D-048 disaient encore que
l'accord quittait `SETUP` et `REPLACE` (révisés) ; les commentaires de module de `GLOBAL`, `SETUP`, `REPLACE`, du
routage et de l'assistant décrivaient les anciens gestes ; `REPLACE` et la notice manquaient au test des fermetures ;
l'assertion de `oc_core::formats` ne vérifiait que le format courant, elle couvre désormais tout format au-delà ; la
série manquait ici et la réserve de la feuille de route. Accepté : un document Rack abîmé du format courant s'affiche à
son format (déjà accepté) ; `SystemScreen::original` n'est plus appelé que par un test ; la sonde ne lit les fichiers
de patch anciens qu'avec `formats-0.8`, qui reste dans ses dépendances.
Réserve : rien de cette série n'est encore essayé sur le module (`TESTING.md` 9.5b, 9.5 étape 7, 9.3w étapes 6–7).
