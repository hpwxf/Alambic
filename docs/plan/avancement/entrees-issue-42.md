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
| ce commit | formats de réglages 1 et 2 retirés ; cet avancement |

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

## Reste

* `cargo probe stats` : l'étape `sample` après la chaîne matérielle (attendu : quelques µs).
* `cargo probe inputs` (bruit) et `cargo probe sweep` contre une calibration antérieure (point 10 de 9.3).
* Le test de l'issue au module (points 8 et 9 de 9.3) : `MELODY`, `TRANSPOSE` sur CV1, aucune fausse note à `1.0ms`.
* Horloge d'ADC plus rapide (piste 1 de D-023) : à mesurer avant adoption ; elle raccourcirait la chaîne et l'âge des
  codes.
