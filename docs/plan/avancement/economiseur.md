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

Pile du chemin de l'économiseur (désassemblage, `llvm-objdump`) : `__cortex_m_rt_main` 968 o, `run` 3 704 o
(`Engine::tick` y est développé), `draw_band` 6 064 o, `Field::stamp` 72 o : environ 10,8 Kio depuis `main`, sous
le chemin le plus profond (11 440 o).

## Réserves

* Pas essayé sur le module (`TESTING.md` 9.3t) : coût d'une bande par tick, tenue des applets dessous (tick sous
  la période), image sur la dalle, rotation et décalage de colonnes.
* Revue en contexte neuf (2026-12-17, agent sans part au lot, `docs/agents/review.md`) : deux défauts corrigés dans
  le lot. L'accord tel qu'une main le fait (`up` puis `down` quelques ms après) réveillait puis ouvrait le menu :
  un bouton avalé ne compte plus pour l'accord (`a_chord_pressed_as_a_hand_does_opens_nothing_either`). La capture
  d'écran de la sonde lisait le tampon, à moitié redessiné entre deux bandes : elle lit la dernière image présentée
  (`Display::copy_shown`). Remarques traitées : pile du chemin mesurée, pire bande sur la boucle, libellé du
  rattrapage, `MockDisplay::shown` tenu à jour en pages, test de la rotation
  (`turned_for_the_panel_it_shows_whole_frames`). Laissé : un toast encore affiché au départ se dessine sur
  l'économiseur jusqu'à son expiration (bref).
