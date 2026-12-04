# Hors étape — une CV lue sur un trigger, l'ADC sans attente (issue #42, 2026-12-04)

À la demande de l'utilisateur, l'issue #42 en entier : triggers lus avant l'ADC, délai des triggers, entrées CV
converties par le matériel ; en chemin, la page des réglages globaux (appui long de `down`), `SETUP` hors du menu et
jouant derrière, `NOTHING` devenu `-`. D-053, D-054, D-055 ; révisions de D-021, D-026, D-028, D-046. Branche
`trigger-delay`.

## Fait

| Commit | Contenu |
|---|---|
| `057fb66` | triggers lus avant l'ADC dans la boucle (étape 1 de l'issue) |
| `5dd01b9` | délai global des triggers (`TRIG DLY` de `SETUP`, prise et port interne), page des réglages globaux, `SETUP` hors du menu, `-` en tête du menu (D-053, D-054) |
| `ed74a9b` | les applets jouent derrière `SETUP` (D-026) |
| `e656ff4` | ADR de l'ADC sans attente (D-055) |
| `a9472a5` | chaîne PIT → XBAR → ADC_ETC, délai en temps, 0 dans le cœur et 1 ms sur le module, signe à 0 ms |
| `7808aae` | phase de l'interruption audio réapprise après `SAVE` (écran figé), diagnostic de la chaîne au démarrage |
| `aeebd16` | `ADC_ETC` sorti de reset avant d'activer son déclencheur |
| `28fb687` | formats de réglages 1 et 2 retirés ; cet avancement |
| `882d8a8`, `f1234ec`, `710a545` | pas de `TRIG DLY` égal au tick, valeur appliquée affichée ; `adc_age` dans `cargo probe stats` (protocole 13), le PIT lu un tick sur seize |

## Mesures (module TLM, 2026-12-04)

Relevées pour ce module ; ce sont des observations, le firmware ne les code pas (D-055 : durée mesurée à chaque
démarrage).

* **Chaîne ADC** (journal USB du démarrage, `aeebd16`) : 286 µs pour les quatre conversions (12 bits, `Avg4`,
  `Medium`), relancée toutes les 358 µs, 27 chaînes vues sur 27 attendues en 10 ms ; âge maximal d'un code lu 644 µs,
  sous le délai par défaut du module (1 ms).
* **Avant** : la même chaîne lancée par logiciel et attendue prenait 286 µs par tick, l'ancienne lecture bloquante
  environ 288 µs.
* **`SAVE` avec écriture en flash** : deux essais sans gel de l'écran après `7808aae` ; avant, gel à chaque `SAVE` qui
  changeait une valeur, l'audio continuant.

* **Comparaison A/B, même module, même séance** (`ed74a9b`, lecture bloquante, flashé pour la mesure, puis
  `28fb687`, chaîne matérielle ; les quatre emplacements vidés, aucune activité audio ; le patch de l'utilisateur
  sauvé avant par `cargo probe save` et rechargé après) :

  | | lecture bloquante (`ed74a9b`) | chaîne matérielle (`28fb687`) |
  |---|---|---|
  | `sample` (`cargo probe stats --fresh 5`, moyenne / max) | 291,6 / 295,1 µs | 1,17 / 1,20 µs |
  | bruit, entrées sans câble CV2–CV4 (`inputs`, 10 s, crête à crête) | 92 à 119 mV | 80 à 114 mV |
  | CV1 (câblée depuis A, A au repos) | 129 à 139 mV | 120 à 132 mV |
  | `sweep --out A --in 1`, codes de −3 V à +6 V | 3962, 3552, 3150, 2741, 2340, 1930, 1521, 1119, 709, 308 | 3961, 3552, 3150, 2741, 2340, 1929, 1521, 1119, 709, 307 |

  La chaîne n'ajoute ni bruit ni erreur : codes égaux à une unité près, erreur de 0 à −66 mV identique (la
  calibration du module, inchangée). Le bruit de repos est plus fort qu'aux étapes 3 et 4 (17 à 24 mV) avec les
  deux firmwares : l'environnement du module (alimentation, rack, câbles) a changé, pas la lecture.

* **Appariement front / CV, le test de l'issue** (`28fb687`, patch de l'utilisateur en place). Intellijel Dixie II
  en LFO (≈ 8,5 Hz) : carrée sur TR1, dent de scie sur CV1. La scie descend d'environ 70 mV par ms et remonte
  d'environ 7,6 V sur le front *descendant* de la carrée (au même tick 383 fois sur 522, au suivant 139 fois) : une
  CV qui change avec l'horloge, comme un séquenceur. `cargo probe stream --every 1` sur 60 000 ticks, sans trou ;
  pour chaque front descendant de TR1, la CV lue au tick où une applet le verrait est-elle d'après le saut ?

  | Délai | Fronts appariés à la CV d'avant le saut |
  |---|---|
  | 0 (tick du front) | 125 / 508 (24,6 %) |
  | 1 ms (défaut du module) | 0 / 508 |
  | 2 ms | 0 / 508 |

  Un essai de 10 s donnait 19 / 85 et 0 / 84. Les fronts descendants suivent le même chemin que les montants dans la
  boucle (triggers lus, puis CV) ; la scie montant au front descendant, ce sont eux qui font le test.

* **`adc_age` et coût de sa mesure** (`cargo probe stats`, `710a545`, 10 s) : âge des codes lus 287 / 466 / 643 µs
  (min / moyenne / max, 626 lectures, une sur seize ticks), sous le délai par défaut de 1 ms. Lire le compteur du
  PIT coûte environ 4 µs par accès (domaine à 1 MHz) : `LDVAL` et `CVAL` à chaque tick portaient `sample` de 1,17 à
  8,41 µs, `CVAL` seul à 4,96 µs ; un tick sur seize, 1,79 µs en moyenne (8,63 µs au plus, les ticks qui le lisent).

* **`adc_age` code par code** (révision du calcul, même séance) : ADC_ETC met à jour chaque résultat à la fin de son
  propre segment ; compté depuis le début de la conversion de chaque code, le plus vieux des quatre a 284 / 378 /
  428 µs (min / moyenne / max), contre 287 / 466 / 643 µs quand la chaîne était comptée comme un bloc. Théorie : au
  plus une période plus une conversion, 358 + 71 ≈ 430 µs. Avant la chaîne, la lecture bloquante donnait au tick un
  CV1 de ≈ 288 µs et un CV4 de ≈ 72 µs.

## Reste

* L'écoute avec un vrai séquenceur (`MELODY`, `TRANSPOSE` sur CV1) et le point 9 de 9.3 (`TRIG DLY` à 20 ms) :
  facultatifs, l'appariement étant mesuré ci-dessus.
* Horloge d'ADC plus rapide (piste 1 de D-023) : à mesurer avant adoption ; elle raccourcirait la chaîne et l'âge des
  codes.
