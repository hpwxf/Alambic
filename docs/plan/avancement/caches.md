# Caches et MPU (avancement, 2026-12-14)

Travail hors étape, sur la branche `caches-mpu`, partie de `flexram-dtcm` (à rebaser sur `master` quand celle-ci
aura atterri). Décision : D-new-caches ; révisions de D-003 (un sixième module `unsafe`) et de D-038 (l'OCRAM en
cache). Valeurs mesurées sur un module : indicatives.

## Le constat

En cartographiant la DTCM (D-038, ligne `flexram-dtcm`), une ligne de journal temporaire a lu l'état des caches au
démarrage : `icache false dcache false`. Rien ne les allume, ni la ROM de démarrage, ni `imxrt-rt`, ni `teensy4-bsp`,
ni le firmware. Le code et la pile sont en TCM, que les caches ne couvrent jamais ; le coût tombait sur ce qui est en
OCRAM : `.rodata` (polices, tables, constantes des applets), l'arena, les tampons des patchs.

## Les essais sur le module

Même patch (`RECORDER`, `ACIDITY`, `NOTES`, `CONTOUR`), `cargo probe stats --fresh 30`, deux fenêtres par variante ;
moyenne / max en µs.

| | caches éteints (`9a5aaee`) | caches, carte par défaut | MPU de Teensyduino, puis caches |
|---|---|---|---|
| `tick` | 66,9 / 285 | 53,8 / 229 | 53,8 / 230 |
| `update` | 44,1 / 53,4 | 35,1 / 39,4 | 35,2 / 39,5 |
| `render` | 221,5 / 223,7 | 178,0 / 181,8 | 179,0 / 182,4 |
| `publish` | 15,3 / 18,7 | 9,7 / 14,7 | 9,7 / 14,7 |
| `acquire` | 4,9 / 8,8 | 3,2 / 7,9 | 3,3 / 7,9 |
| `audio` | 4,01 / 5,58 | 4,00 / 5,61 | 4,03 / 5,67 |
| `voice` | 1,12 / 1,17 | 1,12 / 1,17 | 1,14 / 1,18 |
| réglages et patch chargés au démarrage | 18 548 | 13 447 | 13 358 |

Gigue de la boucle comparable (1,4 % puis 1,6 % des passes entre 8 et 16 µs). Pour les deux variantes en cache :
démarrage et journal USB normaux, cinq allers-retours `cargo probe save` / `load` / `save` aux fichiers identiques,
capture d'écran, redémarrage vers le chargeur. MPU : 300 s d'endurance sans faute (300 002 ticks, 14 285 810
interruptions audio, 47 619 par seconde).

## Ce qui est fait

* `oc_drivers::mpu::REGIONS` : la table de Teensyduino (`configure_cache`), sans son piège NULL (notre `.text`
  commence à 0), son piège de pile (notre pile est en bas de la DTCM), `FlexSPI2` et SEMC (absents ou inutilisés),
  l'OCRAM à ses 512 Kio ; testée sur l'hôte (`crates/oc-drivers/tests/mpu.rs` : les mots de Teensyduino,
  l'alignement, les attributs à chaque adresse utilisée, le fond ailleurs).
* `caches.rs`, cinquième module `unsafe` d'`oc-firmware` (sixième en tout) : la table, le MPU, puis les deux caches, au début de `boot` ;
  ligne de journal `caches: MPU 7 regions (ctrl 0x1), icache true, dcache true`.
* `flash_store.rs` : après chaque effacement de secteur et chaque page programmée, les lignes du cache de données sur
  la plage modifiée sont abandonnées, comme Teensyduino (`eeprom.c`).

Relu par un contexte neuf (`docs/agents/review.md`, partie matériel comprise) : rien de bloquant. Suites : la flash
rendue non exécutable (rien n'y tourne après `boot`, et cela empêche le cœur d'y lire des instructions par
anticipation pendant une écriture de la ROM, D-028) ; les régions du MPU au-delà de la table désactivées ; la citation
d'AN12042 §5 mot pour mot ; les options comparées au champ 2 de D-new-caches ; la liste « What is not tested yet » de
`TESTING.md`.

Mesures faites sur la variante d'essai (`9a5aaee-dirty` : même table, flash encore exécutable, invalidation
équivalente). L'image finale est essayée plus bas.

## L'image finale sur le module, écritures en flash comprises (2026-12-14)

`67eea29` (la ligne rebasée sur `master`, avec la sonde des emplacements de D-060 R7), flashée par
`cargo xtask flash --yes`. Journal de démarrage : `caches: MPU 7 regions (ctrl 0x1), icache true, dcache true`, audio
à 47 600 interruptions par seconde, pas d'erreur DMA.

Même patch que plus haut (`RECORDER`, `ACIDITY`, `NOTES`, `CONTOUR`) :

| Essai | Résultat |
|---|---|
| `RECORDER` dans l'arena (OCRAM) | `REC` 3 s, `STOP` : `LENGTH` 3 370 ms ; `PLAY` boucle (`POSITION` 1 356, 1 260, 1 149 ms, un relevé toutes les ≈ 3,27 s) |
| `cargo probe save` / `load` / `save` | cinq allers-retours, fichiers identiques |
| `cargo probe slot check --slot 8 --rounds 20` | 20 tours sur 20, 3,7 s |
| `cargo probe slot check --slot 8 --rounds 200` | 200 tours sur 200, 12,2 s ; écrit bien plus que les 44 Kio de la région, donc les pages ont été effacées et recyclées sous le cache |
| emplacement 7 à la main | `save`, `slots` (`7 PROBE`), `rename` (`7 OTHER`), module changé, `load` : patch identique en TOML ; `delete` : `7 -` |
| `cargo probe settings-save` | `Settings(Stored)` |
| `cargo probe stats --fresh 30`, après tout cela | `tick` 43,3 / 134, `update` 31,1 / 39,8, `render` 76,6 / 82,2, `audio` 4,08 / 5,66 (moyenne / max en µs) ; gigue : 0,4 % des passes entre 8 et 16 µs |

Après une coupure : `settings: Loaded` ; `patch: none to load` (le dernier emplacement effacé par `slot check`, donc
l'effacement est bien en flash) ; emplacements 1 à 4 intacts et rechargés (le 4 en partie, comme avant le flash).

Puis un patch sauvé sous le cache dans l'emplacement 6, et une seconde coupure : `patch 6 loaded`, patch identique en
TOML à celui sauvé. Chargement au démarrage 14 920 µs, 26 956 µs puis 19 840 µs aux deux démarrages d'avant, avec
d'autres patchs (le 4, puis aucun) : non comparés.

Non vu : combien de secteurs les 200 tours ont effacés, la file du journal USB ayant gardé les seules 119 dernières
lignes (`patch saved` / `loaded` / `renamed` / `deleted`, aucun `WARN`).

## Réserves

* `TESTING.md` 9.3o pas 8 essayé depuis la sonde (pas 10) seulement, pas par la page du panneau : même chemin dans
  l'engine et le firmware, mais pas l'écoute pendant les écritures (pas 9).
* La panique persistante (issue #64) devra nettoyer son enregistrement du cache avant le redémarrage.

## Sources

Lues en entier : la note NXP AN12042 (*Using the i.MXRT L1 Cache*, rév. 1, 12/2017 : géométrie §2.1, attributs et
carte par défaut §2.3, MPU §2.4, lectures anticipées §2.5 et §5, cohérence avec le DMA §4, flash après effacement ou
programmation §6) ; les sources de Teensyduino telles que Phazerville les compile (`startup.c`, `eeprom.c`), de
Phazerville et de Squares-and-Circles. Les pages d'Arm (manuel de référence du Cortex-M7, ARMv7-M, article sur les
lectures hors région) n'ont pas pu être lues : citées par ces sources, pas vérifiées. Le détail est dans D-new-caches.
