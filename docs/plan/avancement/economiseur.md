# Économiseur d'écran (hors étape, branche `screensaver`)

Décision : D-new-screensaver ; ligne `SCREENSAVER` de la page `GLOBAL` (D-054, R-new-saver).

## Bilan

Le prototype Python « gros plan » (hors dépôt, `alambic-screensaver/`) porté dans `oc_core::screensaver` en
entiers : verre en arc, feu en langues procédurales, liquide tramé et bulles. Déclenché à la main par
`SCREENSAVER` dans `GLOBAL`, arrêté par l'enfoncement de n'importe quel bouton, sans autre effet. Les applets
jouent dessous. Une image toutes les 50 ms, dessinée en quatre bandes de 16 lignes, une par tick, envoyée entière
après la dernière. État : 8 octets dans `Screen` ; champ du feu d'une bande (2,3 Kio) sur la pile pendant son dessin.
Le simulateur et Rack montrent la dernière image présentée (`MockDisplay::shown`).

## Mesures (2026-12-17)

**Usure** (`crates/oc-core/tests/screensaver.rs`, boucle de 480 images) :

| | prototype Python | portage Rust |
|---|---|---|
| pixels allumés 100 % du temps | 0 | 0 |
| taux d'allumage maximal | 74 % | 75 % |
| plus long allumage continu | 1,4 s | 1,50 s |
| allumage moyen de l'écran | 29 % | 29 % |

Le test exige : aucun pixel toujours allumé, au plus 80 %, au plus 2 s d'affilée.

**Coût sur l'hôte** (`cargo bench -p oc-core --bench graphics -- screensaver`, Mac, garde-fou et non mesure du
module) : page `GLOBAL` 2,0 µs ; image entière 212 µs (240 µs avant de tamponner un disque sur deux dans les
flammes larges) ; bandes 12, 43, 66 et 66 µs (image 120) ; moyenne sur la boucle 194 µs l'image. Répartition
mesurée avant l'optimisation : environ 55 % pour tamponner les disques du feu, 25 % pour suivre les chemins des
flammes (refaits pour chaque bande), 20 % pour le reste (verre, liquide, bulles).

**Firmware** (`cargo xtask size`, `master` `95b99ae` puis la branche) :

| | `master` | branche | écart |
|---|---|---|---|
| `.text` (ITCM) | 265 480 o | 273 260 o | **+7 780 o (7,6 Kio)** |
| ITCM libre | 62 200 o (60,7 Kio) | 54 420 o (53,1 Kio) | |
| `.rodata` (OCRAM) | 51 812 o | 51 864 o | +52 o |
| `ENGINE` (`.bss`, DTCM) | 7 344 o | 7 352 o | +8 o (l'état dans `Screen`) |
| pile au plus profond | 12 152 o | 12 200 o | +48 o (chemin du démarrage, `engine_in_static`) |

## Réserves

* Pas essayé sur le module (`TESTING.md` 9.3t) : coût d'une bande par tick, tenue des applets dessous (tick sous
  la période), image sur la dalle, rotation et décalage de colonnes.
* Revue en contexte neuf : à faire avant la fusion.
