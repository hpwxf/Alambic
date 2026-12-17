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
flammes larges) ; bandes 12, 43, 66 et 66 µs (image 120) ; moyenne sur la boucle 194 µs l'image, bandes 15, 37, 49
et 63 µs en moyenne, la plus lourde 67,5 µs (image 376, bande 3 ; meilleur de 20 essais par bande, test jetable). Répartition
mesurée avant l'optimisation : environ 55 % pour tamponner les disques du feu, 25 % pour suivre les chemins des
flammes (refaits pour chaque bande), 20 % pour le reste (verre, liquide, bulles).

**Firmware** (`cargo xtask size`, `master` `95b99ae` puis la branche) :

| | `master` | branche | écart |
|---|---|---|---|
| `.text` (ITCM) | 265 480 o | 273 336 o | **+7 856 o (7,7 Kio)** |
| ITCM libre | 62 200 o (60,7 Kio) | 54 344 o (53,1 Kio) | |
| `.rodata` (OCRAM) | 51 812 o | 51 864 o | +52 o |
| `ENGINE` (`.bss`, DTCM) | 7 344 o | 7 352 o | +8 o (l'état dans `Screen`) |
| pile au plus profond | 12 152 o | 12 200 o | +48 o (chemin du démarrage, `engine_in_static`) |

Dans l'estimation par symbole de `cargo xtask size` (classement des applets), `SCREENSAVER` pèse 7 200 o en
6 fonctions ; le reste de l'écart ci-dessus est développé dans `oc_firmware::run` et compté comme partagé.

Pile du chemin de l'économiseur (désassemblage, `llvm-objdump`) : `__cortex_m_rt_main` 968 o, `run` 3 704 o
(`Engine::tick` y est développé), `draw_band` 6 064 o, `Field::stamp` 72 o : environ 10,8 Kio depuis `main`, sous
le chemin le plus profond (11 440 o).

**Sur le module** (2026-12-17, `6f845e0`, `cargo probe stats --fresh 30`, patch `ACIDITY` + `CATALYST` +
`NOTES`, l'économiseur actif ; à côté, le même patch sous l'écran de l'applet, 15 s) :

| µs | écran de l'applet | économiseur |
|---|---|---|
| `render` moyen / max | 18,5 / 19,2 (une image tous les 20 ticks) | **1 326 / 2 231** (une bande, 4 ticks sur 50) |
| `tick` moyen / max | 38,0 / 61,9 | 148,7 / **2 276,6** |
| `period` max | 1 008,5 | **2 296,3** |
| ticks en retard de plus de 128 µs | 0 | **6,1 %** |
| `audio_period` max | 23,55 | 23,55 |
| images envoyées | — | 600 en 30 s (20 par seconde) |

Une bande coûte sur le module 20 à 35 fois ce qu'elle coûte sur le Mac (l'estimation retenue était de 8 à 10) :
elle dépasse la période de la boucle. L'audio, sur interruption, ne bouge pas ; l'image tient ses 20 par seconde ;
mais sur les ticks qui dessinent, `update`, la lecture des entrées et les sorties de contrôle prennent jusqu'à
1,3 ms de retard (les fronts de trigger sont tenus par le matériel, aucun n'est perdu). À réduire avant la
fusion : au moins un facteur 3 par bande.

## Réserves

* Sur le module, une bande dépasse la période de la boucle (mesures ci-dessus) : à réduire. Pas encore vus :
  l'image sur la dalle, la rotation et le décalage de colonnes (`TESTING.md` 9.3t).
* Revue en contexte neuf (2026-12-17, agent sans part au lot, `docs/agents/review.md`) : deux défauts corrigés dans
  le lot. L'accord tel qu'une main le fait (`up` puis `down` quelques ms après) réveillait puis ouvrait le menu :
  un bouton avalé ne compte plus pour l'accord (`a_chord_pressed_as_a_hand_does_opens_nothing_either`). La capture
  d'écran de la sonde lisait le tampon, à moitié redessiné entre deux bandes : elle lit la dernière image présentée
  (`Display::copy_shown`). Remarques traitées : pile du chemin mesurée, pire bande sur la boucle, libellé du
  rattrapage, `MockDisplay::shown` tenu à jour en pages, test de la rotation
  (`turned_for_the_panel_it_shows_whole_frames`). Laissé : un toast encore affiché au départ se dessine sur
  l'économiseur jusqu'à son expiration (bref).
