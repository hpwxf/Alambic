# Séance sur le module : essais en attente (préparée le 2026-12-06)

## Résultat de la séance du 2026-12-06 (utilisateur)

* Concluants : routage interne (15e) et la page web (15d), freeze (16b), `RECORDER` (21f), `NOTES` et `RHYTHM`
  (23f, les deux gardés avec `MELODY`), accélération de l'encodeur droit (23l), sauvegarde des patchs ; 14t et 14u
  validés à l'usage dans `RHYTHM` pour l'instant.
* Défauts trouvés : capture d'écran à bandes vides et liste *Apps* décalée dans la page web, corrigés en 15k ;
  `DIAGNOSTIC` par défaut, remplacé par des emplacements vides en 19l.
* Restent : 14f (`MELODY`, bloc 2), 17b (fichier de patch, bloc 5), 19g (`CALIBRATE` dans `GLOBAL`), 19h et 19l
  (`PATCH RESET` et démarrage sans patch, maintenant à vide), 15k (capture et liste *Apps* à refaire, un flux en
  cours de préférence), 15l (pictos du routage dans la page web).

Une seule séance pour les lots dont il ne manque que l'essai sur le module : **14f, 15e (et la page de 15d), 16b,
17b, 19g, 19h, 21f, 23f, 23l**. Les points détaillés sont dans `TESTING.md` (niveau 9) ; ce fichier fixe l'ordre, ce
qu'il faut brancher, et ce que chaque bloc permet de fermer. Les blocs vont du moins câblé au plus câblé et
réutilisent le patch du bloc précédent quand c'est possible.

Noter pour chaque point : ✅, ❌ (avec ce qui a été vu) ou « non fait ». Les mesures vont ensuite dans
`docs/plan/avancement/etape-N.md`, pas ici.

## 0. Préparation

- [ ] Firmware de `master` flashé (`cargo xtask flash`), hash noté : `________`
- [ ] Journal USB au démarrage : `settings: Loaded`, `patch n loaded` (ou applet diagnostic)
- [ ] `cargo probe stats` au repos, pour référence
- [ ] Matériel à portée : horloge (ou `RATCHET` rebouclé), accordeur, oscilloscope, multimètre, oscillateur V/oct,
      enveloppe, LFO, table de mixage ou ampli casque, *sample & hold* ou quantificateur externe (9.3n point 2)
- [ ] Sauver le patch en place dans un emplacement libre, pour le retrouver à la fin

## 1. Réglages et page `GLOBAL` (sans câble) — lots 19g, 19h, 23l

| ☐ | Point | TESTING | Lot |
|---|---|---|---|
| ☐ | `GLOBAL` liste `PATCH SAVE/LOAD`, `PATCH RESET`, `SETUP`, `CALIBRATE`, `EXIT` ; plus de `CALIBRATE` dans `SETUP` | 9.3o.1 | 19g |
| ☐ | `CALIBRATE` depuis `GLOBAL` : l'assistant s'ouvre sur les réglages en vigueur ; sortir sans enregistrer | 9.4.4 (accès seul) | 19g |
| ☐ | `PATCH RESET` : `SURE?`, un tour annule, second clic → `DIAGNOSTIC` seul ; la page des patchs les liste tous ; un redémarrage recharge le dernier | 9.3o.7 | 19h |
| ☐ | `ENC ACCEL` : `NOTE` de `TONE` traversé en un ou deux tours, pas à pas en lent ; `LEVEL` et les listes de noms jamais accélérés, `SHIFT` si ; `OFF` = un pas par cran, `4` plus vif que `1` | 9.5b.6 | 23l |

## 2. `MELODY` — lot 14f

Horloge sur `TR1`, A vers l'accordeur ou le V/oct d'un oscillateur, B et C vers deux oscillateurs ou le multimètre,
`GATE` vers une enveloppe.

| ☐ | Point | TESTING |
|---|---|---|
| ☐ | `CHROMATIC`, `CHANGE 0%`, `LENGTH 4` : boucle de quatre notes, justes au cent près | 9.3i.1 |
| ☐ | `MAJOR` / `ROOT C` puis `D` : touches blanches, puis la même mélodie en ré | 9.3i.2 |
| ☐ | `CHANGE`, `JUMP`, fenêtre (`SPREAD`, `CENTER`, `BIAS`, LFO sur `SPREAD`), `SCALE FREE` | 9.3i.3 |
| ☐ | Accord sur B et C, inversion ↑ / ↓ | 9.3i.4 |
| ☐ | `GATE 50%` (250 ms pour 500 ms), port `GATE` routé ailleurs | 9.3i.5 |
| ☐ | `TR2` arme la séquence (`--`), l'horloge suivante joue le pas 01 | 9.3i.6 |
| ☐ | `TRANSPOSE` sans entrée au départ, puis sur `CV1` | 9.3i.7 |
| ☐ | Éditeur : note, pas muet, nouveau tirage à l'appui long | 9.3i.8 |
| ☐ | Rythme : `DENSITY`, `LEGATO`, `R CHANGE`, `R REROLL` / `REROLL` | 9.3i.9 |

## 3. Routage interne — lots 15e, 15d

On garde `MELODY` en emplacement 1 et on ajoute `SUPERSAW` en 2 (puis `RATCHET` pour le point 6).

| ☐ | Point | TESTING |
|---|---|---|
| ☐ | Liste des sources après `CV4` (`1:NOTE` … `1:GATE`, rien de plus), sous-menu réduit, `=1:NOTE` | 9.3j.1 |
| ☐ | Deux accordeurs, mêmes notes pas à pas, aucun retard entendu | 9.3j.2 |
| ☐ | `NOTE` de `MELODY` à `OFF` : `SUPERSAW` suit toujours | 9.3j.3 |
| ☐ | `MELODY` remplacée par `-` : `SUPERSAW` tient C4, `=1:--` | 9.3j.4 |
| ☐ | Sonde : `cargo probe assign @2 note input=1:note`, refus de `scale=0.5` et de `input=2:sub` | 9.3j.5 |
| ☐ | **Page web dans Chrome** (lot 15d) : liste des entrées `1:NOTE` à `1:GATE` pour `SUPERSAW` | 9.3j.5, 9.1c |
| ☐ | Horloge interne `1:THRU` / `1:BURST`, `RESET` à `OFF`, `cargo probe route @2 clock=1:burst` | 9.3j.6 |

## 4. Freeze — lot 16b

Même patch.

| ☐ | Point | TESTING |
|---|---|---|
| ☐ | Clic droit court : le sous-menu s'ouvre au relâchement ; tenu, rien | 9.3k.1 |
| ☐ | Appui long : titre inversé, réglages tournés sans effet, navigation bloquée | 9.3k.2 |
| ☐ | Second appui long : tout entendu au relâchement | 9.3k.3 |
| ☐ | `MELODY` figée : pas édités sans effet jusqu'à la publication, la boucle continue | 9.3k.4 |

## 5. Patch dans un fichier — lot 17b

Le patch des blocs 3 et 4 sert de patch de départ.

| ☐ | Point | TESTING |
|---|---|---|
| ☐ | `cargo probe save live.toml` : fichier lisible par noms (`[[slot]]`, `CLOCK = "2:THRU"`, pas en trois tableaux) | 9.3l.1 |
| ☐ | Tout changé, `cargo probe load live.toml` : tout revient ; un second `save` donne le même fichier ; calibration intacte | 9.3l.2 |
| ☐ | Un réglage renommé à la main : `load` le signale et charge le reste | 9.3l.3 |

## 6. `NOTES` et `RHYTHM` — lot 23f

`RHYTHM` en 1 (horloge de doubles croches sur `TR1`), `NOTES` en 2, `MELODY` à côté sur la même horloge pour comparer ;
`SUPERSAW` ou `ACIDITY` pour écouter, enveloppe sur `GATE`.

| ☐ | Point | TESTING |
|---|---|---|
| ☐ | Routage `CLOCK <- 1:TRIG`, `RESET <- 1:LOOP`, `GATE <- 1:GATE` : la mélodie de `MELODY`, note pour note | 9.3n.1 |
| ☐ | *Sample & hold* externe sur `GATE` : aucune fausse note à l'attaque jusqu'à 200 Hz | 9.3n.2 |
| ☐ | `DENSITY 40%`, `LEGATO 100%` (glissé sur `ACIDITY`) | 9.3n.3 |
| ☐ | `VARIATION 100%`, `GRID 1/8` : pas absorbés, retour au pas 1 à chaque `LOOP` | 9.3n.4 |
| ☐ | `ACCENT` à l'oscilloscope, à la hauteur des barres ; édition à l'encodeur droit | 9.3n.5 |
| ☐ | `NOTES` seule, `GATE` à `OFF` : gate de la largeur des impulsions d'horloge | 9.3n.6 |
| ☐ | Freeze de `NOTES` à `CHANGE 100%` : boucle répétée, `RHYTHM` continue de tirer | 9.3n.7 |
| ☐ | **Arbitrage** : garder `MELODY`, la paire, ou les deux — décision : `________` | 23f |

## 7. `RECORDER` — lot 21f

Patch neuf (`PATCH RESET` puis `RECORDER` en 1) : LFO sur `CV1`, gate sur `CV2`, gates sur `TR2` / `TR3`, impulsion sur
`TR4`, horloge sur `TR1` pour les points 5 et 6.

| ☐ | Point | TESTING |
|---|---|---|
| ☐ | `REC` tant que `TR2` est haut, temps compté (≈ 65,3 s à deux voies), sorties qui suivent | 9.3q.1 |
| ☐ | `PLAY` sur `TR3` : boucle fidèle, pause et reprise | 9.3q.2 |
| ☐ | `TR4` : retour au début de la plage | 9.3q.3 |
| ☐ | `EDIT` : `START` / `END`, lecture bornée, clic droit lit ou arrête | 9.3q.4 |
| ☐ | `SPEED CLOCK`, `RATIO /2` | 9.3q.5 |
| ☐ | `SAMPLE CLOCK` : A par paliers | 9.3q.6 |
| ☐ | Second `RECORDER` : `MEM BUSY`, puis libéré par `-` | 9.3q.7 |
| ☐ | Prise de 30 s : `cargo probe stats` sans tick plus long, aperçu compris | 9.3q.8 |

## 8. Fin de séance

- [ ] Recharger le patch sauvé au bloc 0
- [ ] Reporter les résultats : `avancement/etape-14.md`, `etape-15.md`, `etape-21.md` (existants) ; créer `etape-16.md`,
      `etape-17.md`, `etape-19.md`, `etape-23.md`
- [ ] lots passés versés dans le fichier d'avancement de leur étape, retirés des lots en attente de `PLAN.md`
- [ ] `TESTING.md`, « What is not tested yet » : retirer les sections passées
