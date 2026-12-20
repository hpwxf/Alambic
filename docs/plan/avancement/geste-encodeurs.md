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
