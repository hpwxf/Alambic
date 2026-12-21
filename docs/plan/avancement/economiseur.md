# Économiseur d'écran (hors étape, branche `screensaver`)

Décisions : D-070 ; ligne `SCREENSAVER` de la page `GLOBAL` (D-054, R6) ; cache de rendu
(D-071).
Explication des calculs, schémas, démo et prototype Python : `docs/screensaver/`.

## Bilan

Le prototype Python « gros plan » (hors dépôt, `alambic-screensaver/`) porté dans `oc_core::screensaver` en
entiers : verre en arc, feu en langues procédurales, liquide tramé et bulles. Déclenché à la main par
`SCREENSAVER` dans `GLOBAL` ou par `cargo probe screensaver` (protocole 16), arrêté par l'enfoncement de
n'importe quel bouton ou un cran d'un encodeur (2026-12-18), sans autre effet : la fin du tour d'encodeur qui
le réveille est avalée elle aussi, jusqu'à 150 ms d'immobilité. Les applets jouent dessous. Une image toutes les
50 ms, dessinée en 49 étapes, une par tick : la préparation de l'image, puis 16 bandes de 4 lignes de bas en haut, le feu de chacune
tamponné en deux ticks et ses pixels dessinés au troisième ; l'image est envoyée entière après la dernière. État :
8 octets dans `Screen` ; ce que les étapes se passent (chemins des flammes, champ du feu de la bande en cours) dans
le cache de rendu de l'engine, 1 596 o sur 2 048. Dessin dans `oc_core::screensaver::scene`, au profil de taille ;
le champ du feu calculé par blocs de 2 × 2 pixels (2026-12-18). Une étape attend le tick suivant quand les applets
ont déjà pris la moitié de la période.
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

Pile du chemin de l'économiseur (2026-12-17, avant le découpage en étapes ; désassemblage, `llvm-objdump`) :
`__cortex_m_rt_main` 968 o, `run` 3 704 o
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

## Mesures (2026-12-18) : sous la période de la boucle

Toutes les variantes donnent les mêmes 480 images, au pixel près (comparaison à une référence tirée de la version du
2026-12-17), et la même usure (aucun pixel toujours allumé, 75 % au plus, 1,50 s d'affilée au plus).

**Sur le module, patch léger** (`ACIDITY` + `CATALYST` + `NOTES`, 30 s, `render` d'une étape, moyen / max, µs) :

| variante | `render` | `period` max |
|---|---|---|
| 4 bandes de 16 lignes (2026-12-17) | 1 326 / 2 231 | 2 296 |
| 8 bandes de 8 lignes, `oc-core` en `"s"` | 744 / 1 172 | — |
| 8 bandes, dessin dans `oc-dsp` en `opt-level 3` | 704 / 1 126 | — |
| + chemins des flammes gardés dans le cache | 629 / 1 114 | 1 166 |
| + table de sinus gardée dans le cache | 619 / 1 097 | 1 154 |
| + un tick de préparation par image | 624 / 1 210 | 1 262 |
| 16 bandes de 4 lignes | 464 / 889 | 1 009 |

**Sur le module, patch lourd** : 4 `SUPERSAW` (MIX 50, SHAPE 25, STEREO), bruit blanc sur CV1 (NOTE) et CV2
(DETUNE), l'économiseur lancé par `cargo probe screensaver`, 60 s ; sans l'économiseur, 20 s : `tick` 48 / 160,
`render` 110 / 115 (une image de l'applet tous les 20 ticks), `period` max ≈ 1 009.

| variante (µs) | `tick` moyen / max | `render` moyen / max | `period` max | ticks en retard de 16 à 32 µs |
|---|---|---|---|---|
| 16 bandes, une par tick (`2c47ec0`) | 208 / 980 | 487 / 936 | 1 018 | 4 |
| feu tamponné en un tick, dessiné au suivant (`be894ff`) | 209 / 869 | 253 / 828 | 1 011 | 0 |
| feu tamponné en deux ticks, `oc-dsp` en `3` (`f94fc75`) | 210 / 479 | 171 / 434 | 1 011 | 0 |
| idem, dessin dans `oc-core` en `"s"` (`04a9c06`, retenu) | 219 / **497** | 181 / **454** | **1 011** | 0 |

L'audio ne bouge pas : `audio` 5,35 µs, `audio_period` max 23,55 µs dans tous les cas. Le pire tick tient sous la
moitié de la période ; la période ne dépasse pas celle du patch seul.

**Sur l'hôte** (`cargo bench -p oc-core --bench graphics -- screensaver`, image 120) : préparation 6,2 µs ; bande
la plus lourde (14) : tamponnage 11,6 puis 11,0 µs, dessin 2,7 µs. Une étape coûte sur le module environ 30 à 40
fois son temps sur le Mac.

**Firmware** (`cargo xtask size`, branche à `04a9c06`) :

| | `master` | branche | écart |
|---|---|---|---|
| `.text` (ITCM) | 265 480 o | 276 400 o | +10 920 o (10,7 Kio, dont la commande de la sonde) |
| ITCM libre | 62 200 o | 51 280 o (50,1 Kio) | |
| `ENGINE` (`.bss`, DTCM) | 7 344 o | 8 952 o | +1 608 o (cache de rendu 1 596 o, état 8 o) |
| pile au plus profond | 12 152 o | 12 200 o | +48 o |

`SCREENSAVER` pèse 10 104 o en 18 fonctions dans l'estimation par symbole (13 006 o avec le dessin dans `oc-dsp`
en `opt-level 3`).

## Mesures (2026-12-18) : le feu par blocs, l'étape d'un tick chargé reportée

Branche `saver-half`. Quatre façons moins chères de dessiner le feu, essayées sur une branche jetable
(`saver-experiments`, jamais fusionnée), la variante choisie à l'encodeur pendant que l'économiseur tourne, puis
jugées à l'œil sur la dalle. Patch lourd, 40 s chacune, dans la même séance ; `.text` mesuré en compilant chaque
variante seule :

| variante | `render` moyen / max (µs) | `.text` | à l'œil |
|---|---|---|---|
| champ par pixel (avant) | 185 / 466 | — | référence |
| tirage : un disque sur deux à pile ou face, poids doublé | 156 / 386 | +4 o | flammes cassées qui sautent : écartée |
| trame en bruit blanc | 185 / 464 | +20 o | grain qui grésille : écartée |
| particules semées dans les disques | 152 / 376 | +36 o | poussière, plus de forme : écartée |
| **champ par blocs de 2 × 2** | **167 / 384** | +188 o | très proche, contour en marches de 2 px : **retenue** |
| témoin sans tamponnage | 125 / 299 | −764 o | pas de feu |

Le témoin montre que le tamponnage n'est plus l'essentiel du pire tick une fois le découpage fait : la marche des
chemins, la préparation et le dessin des bandes en laissent 299 µs.

**La branche sur le module** (patch lourd, deux passes de 40 s, à `fcd0541`, avant la correction des jointures
ci-dessous, qui tamponne à peine plus) : `render` 168 / 385 et 168 / 390, `tick` 210 / 435,
`period` max 1 010,5, `audio` 5,36 µs ; sans l'économiseur, `tick` 47 / 160. Usure (test sur la boucle) : aucun pixel
toujours allumé, 76 % au plus, 1,50 s d'affilée au plus, 28,3 % de l'écran en moyenne. Les 480 images sont celles de
la variante essayée, à 9 pixels près sur 7 images (les jointures des bandes, corrigées après la revue).

**Firmware** (`cargo xtask size`) : `.text` 276 620 o à `fcd0541` (+208 o sur `master`), 276 820 o après la revue
(+408 o, les jointures exactes et l'étalement unique), ITCM libre 50 860 o (49,7 Kio) ; `SCREENSAVER` 10 230 puis
10 324 o en 19 fonctions ; `ENGINE` 8 952 o et pile au plus profond 12 200 o, inchangés.

**Report d'une étape** : une étape ne se fait que sur un tick qui a utilisé moins de la moitié de sa période
(`a_loaded_tick_puts_its_step_off` à 500 µs, `a_tick_with_room_does_its_step` à 499 µs). Démarrer chaque image un tick
plus tard a été écarté : la mise à jour lourde d'une applet tombe à n'importe quelle étape.

**Revue en contexte neuf** (2026-12-18, agent sans part au lot, `docs/agents/review.md`, les trois commits de la
branche) : un défaut corrigé. Les filtres qui écartent les disques sous une bande ne tenaient pas compte du centre de
ses derniers blocs, un demi-pixel sous sa dernière ligne, ni du rayon porté à un pixel : deux bandes voisines
pouvaient lire un champ différent sur la ligne qu'elles partagent, d'où un point de contour isolé le temps d'une
image (`two_bands_agree_where_their_fields_meet`, qui échouait dès l'image 0). Remarques traitées : l'étalement ne
s'applique qu'une fois (`Field::spread`) ; la limite du report épinglée à 499 et 500 µs ; ce que le report voit
(le tick de l'engine seul, ni l'échantillonnage ni les paramètres préparés après) dit dans D-070 et la doc ; le rayon
minimal décrit honnêtement ; liens de révision et date de D-070 ; la démo ne charge plus de polices en ligne ;
coquilles. Le prototype Python traduit en anglais à la demande (`close_up.py`, `wear.py`), mêmes images et même usure.
Laissé : sous une charge qui ne laisse jamais une demi-période, l'image reste figée (rien de tel aujourd'hui : `tick`
160 µs au plus sans l'économiseur, sous le patch lourd).

## Départ seul après un délai (2026-12-21, branche `screensaver-auto`)

Demandé : l'économiseur démarre seul après un temps sans toucher le panneau, réglé dans `SETUP`. Nouvelle ligne
`SCR SAVER` après `SCR SHIFT` : `OFF` (par défaut), `1 MIN`, `2 MIN`, `5 MIN`, `10 MIN`, `30 MIN`, `60 MIN`
(`settings::ScreensaverDelay`), liste de noms qui s'arrête aux bouts. L'engine compte, dans le temps des ticks, depuis
le dernier contact (`idle_micros`, 4 o) : un bouton enfoncé, tenu compris, ou un cran d'encodeur ; ni les entrées ni
la sonde, ni ce qu'un hôte fait. Le délai passé, il lance `Screen::Screensaver` sur l'écran d'une applet ou sur
l'avis des formats anciens du démarrage seulement (le réveil quitte l'avis comme `LATER`) ; sur une autre page, il
attend qu'on la quitte. Le réveil ne change pas. Réglages au format 7 ; le format 6, jamais publié mais présent sur les
modules construits depuis `master`, est relu derrière `formats-0.8` avec le 5, le délai à `OFF` et la calibration
gardée (D-028, D-077).

Tests : `crates/oc-core/tests/screensaver.rs` (`it_starts_after_the_delay_and_not_before`,
`chosen_in_setup_and_saved_it_starts_by_itself`, `over_the_boot_notice_it_starts_and_wakes_to_the_applet`,
`after_a_reset_the_count_starts_again`,
`any_touch_of_the_panel_starts_the_count_again`, `the_inputs_and_the_probe_are_no_touch`,
`it_never_starts_over_a_page`, `started_by_itself_it_wakes_to_the_applet`, `off_never_starts_it`,
`the_boot_splash_starts_the_count`, `the_delay_is_off_until_set_then_a_few_minutes`) ; `oc_core::settings`
(`settings_of_format_6_load_with_the_delay_off_and_the_calibration_kept`,
`settings_of_format_6_decode_with_the_delay_off_or_not_at_all`,
`a_store_of_format_6_is_told_and_read_with_formats_0_8_alone`, aller-retour avec le délai) ; `oc_core::system`
(`the_screensaver_s_delay_follows_the_screen_s_lines_and_stops_at_either_end`). Écrans de référence régénérés :
`setup_menu` (la ligne de plus) et `version_page` (`LATEST` 7).

Coût (`cargo xtask size`, 2026-12-21, `c8a9d406` puis ce lot) : `.text` 303 460 → 304 424 o (+964 o, 22,7 Kio
d'ITCM libres) ; `.bss` 28 732 → 28 740 o, `ENGINE` 10 120 → 10 128 o (le compteur et le réglage) ; pile estimée
11 816 → 11 824 o (4 560 o libres).

## Réserves

* Pas encore vus sur le module : la rotation et le décalage de colonnes, le refus de `cargo probe screensaver` sur
  `SETUP` (`TESTING.md` 9.3t, pas 4 et 5). L'image sur la dalle a été vue le 2026-12-18. Le report d'une étape
  n'est testé que sur l'hôte : aucun patch sous la main ne charge un tick à ce point.
* Revue en contexte neuf (2026-12-17, agent sans part au lot, `docs/agents/review.md`) : deux défauts corrigés dans
  le lot. L'accord tel qu'une main le fait (`up` puis `down` quelques ms après) réveillait puis ouvrait le menu :
  un bouton avalé ne compte plus pour l'accord (`a_chord_pressed_as_a_hand_does_opens_nothing_either`). La capture
  d'écran de la sonde lisait le tampon, à moitié redessiné entre deux bandes : elle lit la dernière image présentée
  (`Display::copy_shown`). Remarques traitées : pile du chemin mesurée, pire bande sur la boucle, libellé du
  rattrapage, `MockDisplay::shown` tenu à jour en pages, test de la rotation
  (`turned_for_the_panel_it_shows_whole_frames`). Laissé : un toast encore affiché au départ se dessine sur
  l'économiseur jusqu'à son expiration (bref).
* Seconde revue en contexte neuf (2026-12-18, agent sans part au lot, `docs/agents/review.md`, toute la branche,
  surtout depuis `f74fd3c`) : un défaut corrigé, la sonde pouvait lancer l'économiseur pendant l'écran de démarrage,
  qui sautait alors la lecture du geste tenu au démarrage (mode sans échec, calibration) ; elle reçoit `busy`
  (`the_host_waits_for_the_boot_to_end`, côté moteur et côté protocole). Remarques traitées : commentaires
  périmés (bandes et étapes, table de sinus, pas des disques, version 16 du protocole) ; le champ du feu remis à
  zéro par la préparation de chaque image et lu en place plutôt que copié sur la pile ; arrêt et reprise en cours
  d'image testés (`stopped_mid_frame_it_starts_again_from_the_first_frame`) ; les 480 images épinglées par une
  empreinte (`the_pictures_are_pinned`) ; le compteur d'étapes nommé `step` ; règle du cache de rendu dans
  `AGENTS.md` et `code-map.md` ; part du cache dans `ENGINE` dite dans l'entrée du journal. Laissé : la pile de
  `stamp` et `shade` non mesurée une à une (le chemin le plus profond, 11 440 o depuis `main`, est inchangé).
* Départ seul (2026-12-21) : essayé sur l'hôte seulement ; sur le module, `TESTING.md` 9.3t étape 6 et 9.3w étape 8
  restent à faire.
* Revue en contexte neuf du départ seul (2026-12-21, agent sans part au lot, `docs/agents/review.md`) : aucun défaut
  bloquant. Corrigé dans le lot : l'avis des formats anciens, ouvert sans main au démarrage, empêchait le départ
  pour toujours sur un module gardant un patch ancien (il démarre aussi sur l'avis) ; le compteur remis à zéro par
  `Engine::reset` et la ligne réglée par `SETUP` sont testés ; le mode sans échec dit ce qu'il remet par défaut
  (D-026, `README.md`) ; deux commentaires de format corrigés ; D-069 nomme `SCR SAVER` parmi les listes qui
  s'arrêtent ; le nom `SCR SAVER` (et non `SCREENSAVER`, trop long pour la colonne) justifié dans D-026 ; un second
  emplacement rend utile le test du focus ; coût mesuré ci-dessus. Laissé, consigné dans D-070 : une action de
  l'hôte (sonde, menu de Rack) n'est pas un contact.
