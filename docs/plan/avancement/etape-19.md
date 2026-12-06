# Avancement — étape 19 : patchs enregistrés sur le module (D-060, terminée le 2026-12-06)

`PATCH SAVE/LOAD` sur la page `GLOBAL` : huit emplacements en flash, `SAVE` / `LOAD` / `DEL` / `RENAME`, le dernier patch
chargé ou sauvé rechargé au démarrage, sinon tous les emplacements vides ; `START APP` retiré de `SETUP`. Branche
`patch-slots`.

## Bilan

**19** — patchs sur le module (2026-12-05 → 12-06) : ✅ huit patchs en flash (`PATCH SAVE/LOAD` : `SAVE`, `LOAD`, `DEL`, `RENAME`), le dernier rechargé au démarrage, sinon tous les emplacements vides ; `PATCH RESET` et `CALIBRATE` sur la page `GLOBAL` ; `-` par défaut partout ; libellés en espacement proportionnel ; `.text` +14,7 Kio ; essayé sur le module (TESTING 9.3o) (D-060). Réserve : C++ de Rack non compilé ici

## Lots

| Lot | Contenu | État |
|---|---|---|
| 19a | ADR D-060 ; `oc_core::patch` : `NameKey` (FNV-1a du nom), `PatchName`, `PatchSlot`, flux de valeurs `postcard` (`Writer` / `Reader`) ; `AppHost::capture` / `restore` (`apps/snapshot.rs`, ordre de D-050, nom inconnu passé et compté) ; tests `tests/patch.rs` (toutes les applets, réglages déplacés, routage interne, assignations, états) | ✅ |
| 19b | `PatchStore` (carte `sequential-storage`, 11 secteurs, clés 0–7 et `LAST`, suppression par enregistrement vide), tampons à part (`PatchBuffers`) ; `serve` et `start` pour les trois backends ; banque exportée pour Rack (`export` / `import`) ; tests sur `PatchMemoryFlash` (coupure, huit patchs pleins resauvés, suppression, `LAST`) | ✅ |
| 19c | page `PATCHES` (`patches.rs`) : liste, actions à droite, `SURE?` ; ligne `PATCH SAVE/LOAD` en tête de `GLOBAL` ; requêtes de l'`Engine` (`take_patch_request`, `report_patch`), toasts (`Notice`) ; scénarios `patch_page`, `global_page`, `setup_menu`, `calibration_wizard` | ✅ |
| 19d | `Settings` format 5 sans `startup_app` (formats 4 et 3 relus, puis retirés en 19i), `START APP` retiré ; firmware (`RomFlash` par région, `board::PATCH_FLASH_OFFSET`, `serve_flash` sorties au repos), simulateur (`run --patches`), Rack (`oc_engine_patches_*`, `"patches"` dans le JSON) ; révision de D-038 : bancs 8 / 8 (`.text` 199,6 Kio, 56,4 Kio d'ITCM libres ; pile 5 648 o libres) | ✅ |
| 19e | éditeur `RENAME` (`NameEditor`) : lettres, `RENAME`, `CANCEL`, `DEL` ; scénario `patch_rename` ; en fin d'étape sur `master` : `.text` +14,7 Kio (201,4 Kio, 54,6 Kio d'ITCM libres), pile 10 096 o au plus profond (+88 o, 5 568 o libres) | ✅ |
| 19f | essai sur le module (TESTING 9.3o) concluant (utilisateur, 2026-12-05) ; C++ Rack non compilé ici | ✅ |
| 19g | `CALIBRATE` quitte `SETUP` pour la page `GLOBAL` (troisième ligne), l'assistant ouvert sur les réglages en vigueur ; révisions de D-054 et D-026 ; scénario `calibration_wizard` | ✅ essayé sur le module (utilisateur, 2026-12-06) |
| 19h | `PATCH RESET` sur la page `GLOBAL` (sous `PATCH SAVE/LOAD`, `SURE?`) : `DIAGNOSTIC` seul (emplacements vides depuis 19l), rien d'écrit en flash ; partage du chargement (`start` / `LOAD`), journal sans `Debug` (`.text` −576 o) ; révision de D-060 | ✅ essayé sur le module (utilisateur, 2026-12-06) |
| 19i | formats 4 et 3 des réglages retirés (`SettingsV4`, `SettingsV3`), le module ayant été réenregistré en format 5 ; révision de D-028 | ✅ |
| 19j | clic de l'encodeur gauche là où il choisit une ligne sans valeur à régler, le droit n'y agissant plus : lignes de `GLOBAL`, `SAVE` / `EXIT` de `SETUP`, `EXIT` de `PATCHES`, actions de l'éditeur de nom ; `EXIT` en bas de `GLOBAL` ; `LOAD` proposé d'abord sur un emplacement plein ; `TRIG DLY` devient `TRIG DELAY` ; révisions de D-054, D-026, D-060 ; `CENTER` du sous-menu d'assignation gardé au clic droit (les applets tiennent le gauche) ; scénarios `global_page`, `patch_page`, `patch_rename`, `setup_menu`, `calibration_wizard` | ✅ essayé sur le module (utilisateur, 2026-12-06) |
| 19k | libellés de listes en espacement proportionnel (`TextStyle::proportional`, révision de D-009) : chaque glyphe à la largeur de son encre plus l'écart de la police, plus de trou avant un `I` ou un `T` centré en 5×8 (`BIAS`, `TRIG DELAY`), `Y`, `m`, `w` ne touchent plus la lettre suivante ; `SETUP`, `GLOBAL`, menu, routage, réglages des applets, noms des patchs après leur numéro ; 24 écrans de référence | ✅ essayé sur le module (utilisateur, 2026-12-06) |
| 19l | `-` par défaut partout (révision de D-060, demande de l'utilisateur après l'essai) : sans patch, après `PATCH RESET` et après une réinitialisation (`Engine::reset`, *Initialize* de Rack), tous les emplacements vides ; les tests qui pilotent `DIAGNOSTIC` le choisissent eux-mêmes (`mock_engine`, scénarios, Rack), écrans de référence inchangés | ✅ essayé sur le module (utilisateur, 2026-12-06) |
