# Étape 3 — assainissement, sonde live, cadence (avancement, terminée le 2026-11-17)

Ouverte par la revue du 2026-11-16 (retirée, `git show a84bd00:docs/plan/revue-decisions-2026-11-16.md` ; chacun de ses points est dans la section « Open points » de son ADR) ;
interrompue par l'étape 4, reprise ensuite. Plans des lots 3b et 3c
retirés à la clôture des plans (`git show 2a713a2:docs/plan/etape-3b-sonde.md`, `bbc914f:…/etape-3c-cadence.md`) ;
leur relevé détaillé des mesures est en fin de ce fichier.
Décisions : D-029 (sonde live) adoptée puis révisée ; **D-023 adoptée en option C+** (1 kHz sans trous) ; D-013,
D-019, D-007, D-011, D-015, D-016 révisées par 3a ; D-019, D-009, D-010 révisées par 3c.

**Toutes les valeurs ci-dessous viennent d'un seul module (TLM, Teensy 4.0) et d'un seul hôte macOS** : elles
situent des ordres de grandeur pour trancher D-023, elles ne deviennent aucune constante du code. Ce qui en
dépend à l'exécution (marge d'attente sans `poll` USB) est mesuré par le firmware lui-même.

## Bilan

**3** — assainissement, sonde live, cadence (2026-11-16 → 11-17) : ✅ dette de revue (0.2.0) ; sonde live `oc-probe` (D-029) : profil au cycle, flux, sorties forcées, capture, redémarrage ; niveau 9 (CV, triggers, rebouclage, multimètre) ; D-023 adoptée en **C+** : fronts des triggers capturés (0,94 ms : 960 / 960), écran une page par tick (1 000 ticks/s au lieu de ≈ 947). Réserves : `signal_tick` / `ui_tick` reporté à l'option A ; DAC8565 simultané non vérifié ; entrées à ≈ 20 mV près

## Fait

| Lot | Commits | Contenu |
|---|---|---|
| 3a | `f862a9e` → `bc42378` | dette de revue R1–R6, V5 : CI verte avec `--all-features`, triggers sans anti-rebond, règle du brochage testée, docs de vérification corrigées, `flash --dry-run` en CI, plus de présence de câble, plan ISR suivi par git ; version 0.2.0 |
| 3b1 | `1a7d0c6` | `oc_core::profile` : étapes nommées, min / max / moyenne, histogramme de gigue ; `Clock::fine_count` ; `CYCCNT` sur le module ; deux lignes de profil par seconde sur le journal USB |
| cadence | `94133c5`, `28749a1`, `6f475d4` | trois corrections de la boucle trouvées par le profil (voir plus bas) |
| 3b2 | `5528472` | `oc-protocol` : messages, `postcard` + COBS, `FrameReader`, version |
| 3b3 | `18a6cb4` → `22fb58a` | sortie forcée et écran dans le cœur, serveur de la sonde testé sur `mock_engine` ; deux ports CDC (`usb-device`), journal `log` maison, envoi OLED page par page chronométré, redémarrage par 134 bauds (`reboot.rs`) |
| 3b4 | `07422fb` → `d5365bb` | `oc-probe` : `stats`, `stream`, `out`, `screen`, `reboot` ; client testé contre le serveur réel ; capture d'écran dans l'orientation de la façade |
| 3b5 | `aea46b5` → `6f51553` | `OUT*` sur le diagnostic ; `inputs`, `triggers`, `sweep` ; échantillons datés par l'horloge du module (protocole v2) ; condition de passage à un seul port (D-029 § 5) ; niveau 9 (CV, triggers, rebouclage) ; D-029 adoptée |
| 3b5, suite | `7389a65` → `2a713a2` | redémarrage par 134 bauds documenté ; largeur des impulsions dans `cargo probe triggers` ; série de largeurs au Pamela's Pro Workout |
| 3c | `c2c6121` | D-023 adoptée en option C+, plan du lot |
| 3c1 | `c771353` → `16fb45d` | fronts des triggers mémorisés par le détecteur de front des GPIO, lus à chaque tick sans interruption (`EdgeCapture`) ; même règle dans Rack ; vérifié au Pamela |
| 3c2 | `f4299a6` → `c21a765` | `Display::page_count` / `present_page` : dessin dans un tick, une page par tick suivant ; `PagedPanel` ; vérifié sur trois écrans |
| 3c3 | — | `signal_tick` / `ui_tick` **reporté à l'option A** (décision de l'utilisateur, 2026-11-17) : C+ n'en a pas besoin, sa forme dépend de l'état partagé de A |
| 3c4 | ce commit | clôture de l'étape |

## Corrigé en cours d'étape

* **La boucle tournait à ≈ 775 Hz depuis l'étape 1** : l'échéance partait du début du tick, après
  l'échantillonnage (≈ 0,29 ms) ; puis un retard fixe de l'attente s'ajoutait à chaque période (≈ 997,5 Hz).
  Calendrier fixe : échéance précédente + période, recalée sans dette après un dépassement.
* **Marge sans `poll` USB tirée d'une mesure** (20 µs en constante) : remplacée, sur remarque de l'utilisateur, par
  le plus long `poll` observé depuis le démarrage.
* **Aucun port USB** avec deux fonctions CDC : descripteur de configuration de 141 octets pour un tampon de
  contrôle de 128 ; feature `control-buffer-256`.
* **Outil hôte bloqué** pendant un flux (une réponse attendue avalait les échantillons) : trouvé par les tests sur
  l'hôte, avant tout essai sur module.
* **Durées comptées en ticks** : fausses d'≈ 5 % puisque les ticks de rendu durent ≈ 2,1 ms ; datées désormais par
  l'horloge du module.
* **Diagnostic à `0.0`** pendant qu'une sortie était tenue par la sonde ; ligne de profil tronquée ; arguments de la
  ligne de pulsation USB inversés depuis 4e ; capture d'écran pivotée.

## Mesures sur le module TLM (indicatives)

### Coûts de la boucle (`cargo probe stats`, `d5365bb`)

| Étape | Moyenne | Lecture |
|---|---|---|
| `sample` (4 conversions ADC bloquantes, moyennes) | ≈ 288 µs | ≈ 29 % d'une période de 1 ms |
| `outputs` (DAC8565, 4 voies) | ≈ 15 µs | |
| `render` (dessin de l'écran diagnostic) | ≈ 630–640 µs | CPU seul, un tick sur 20 |
| `present` (trame SH1106) | ≈ 1 157 µs | huit pages à ≈ 145 µs |
| `usb` (deux ports, sonde) | ≈ 2 µs (max ≈ 7) | critère de D-029 § 5 tenu |
| `tick` | ≈ 112 µs (max ≈ 1,8 ms) | le max est un tick de rendu |

Gigue hors rendu : sous ≈ 4 à 8 µs. Ticks de rendu (≈ 5 %) : dépassent leur période d'≈ 1,1 ms ; **≈ 947 ticks
par seconde au lieu de 1 000**. Conséquence observée : un trigger est daté à ≈ 2 ms près (intervalles d'un carré
régulier dispersés de 132,7 à 134,8 ms). Conséquence mesurée (Pamela's Pro Workout,
32 Hz) : triggers de 0,94 ms perdus à 39 %, de 1,56 ms à 3,9 %, de 2,5 ms à 0,7 %, de 5 ms et plus à 0 % ; la
prévision de ≈ 5 % pour 1 ms était fausse.

### Après le lot 3c (`c771353`, `f4299a6`)

| | Avant | Après |
|---|---|---|
| ticks par seconde | ≈ 947 | **1 000** (29 999 en 29 999 ms) |
| période min – max | ≈ 997,6 – 2 110 µs | **997,5 – 1 002,4 µs** |
| triggers de 0,94 ms comptés | 588 / 960 | **960 / 960** |
| dispersion des intervalles d'une horloge | ≈ −1,1 / +2,0 ms | **± 1 tick** |
| pire tick de dessin, échantillonnage compris | ≈ 2,1 ms | **≈ 0,96 ms** (Diagnostic ; Scope ≈ 0,46, SETUP ≈ 0,71) |

Compte exact au Pamela jusqu'à 192 Hz ; sous 0,625 ms de largeur réglée, plus aucun front, à toute cadence (source
ou étage d'entrée, non tranché ; voir le relevé détaillé du lot 3c).

### Niveau 9

* **9.2 entrées** : débranchées, moyenne −1 à 0 mV, crête à crête 20 à 24 mV sur 20 s (sous le seuil de 50 mV de
  D-024) ; plage de lecture ≈ −3,33 à +6,67 V, fixée par l'étage analogique (une sinusoïde de ± 4,8 V est écrêtée
  en bas) ; `P`, `~` et ordre des canaux conformes sur les quatre entrées ; pas de diaphonie visible.
* **9.3 triggers** : carré, LFO lent (un front par cycle), repos (zéro front) conformes ; compte exact au Pamela
  (960 sur 960) pour 5, 10 et 15 ms ; pertes sous ≈ 3 ms avant le lot 3c, **aucune après** jusqu'à 0,68 ms.
* **9.3b rebouclage et multimètre** : sortie A juste à ≤ 3 mV de −3 à +6 V ; l'erreur du rebouclage (jusqu'à
  −66 mV à +6 V sur A → CV1) vient de l'entrée : gain unique mesuré sur CV1 entre 1 et 3 V, et marches d'≈ 20 mV
  communes aux quatre voies.

## Reste ouvert

* ~~Marge du tick de dessin (≈ 40 µs sur le Diagnostic)~~ : réglé après la clôture (`53ee310`, D-009) : texte posé
  par colonnes, `render` 645,5 → 87,8 µs sur le module, pire tick ≈ 0,46 ms échantillonnage compris.
* **Option A ou B de D-023** : échantillonnage non bloquant, envoi OLED en DMA, puis `signal_tick` / `ui_tick`
  (3c3 reporté), le jour où un applet en a besoin.
* **Triggers de moins de 0,625 ms** : rien n'est vu ; à départager à l'oscilloscope ou avec une seconde source.
* **Précision des entrées** (≈ 20 mV, ≈ 24 cents) : gain par entrée ou table par morceaux ; à reprendre avec la
  première applet qui suit une hauteur.
* Non vérifié sur module : mise à jour simultanée des quatre voies du DAC8565 ; d'où vient le raccourcissement
  apparent des impulsions (source, étage d'entrée ou écarts entre lectures).
* `cargo xtask flash` ne demande pas lui-même le redémarrage (`cargo probe reboot` avant).

## Relevé détaillé, lot 3b (sonde)

Repris du plan du lot, retiré.

### Premières mesures (2026-11-16, module TLM, firmware `1a7d0c6`, profil des lignes USB)

Un seul exemplaire, un seul hôte : ces chiffres situent des ordres de grandeur, ils ne fixent aucune constante du
code. Ce qui en dépend (marge d'attente sans `poll` USB) est mesuré par le firmware lui-même à l'exécution.

| Étape | Moyenne | Max | Lecture |
|---|---|---|---|
| `sample` (4 conversions ADC bloquantes, 4 moyennes) | 288,1 µs | 288,5 µs | ≈ 72 µs par voie ; le commentaire de `cv_in.rs` disait « quelques µs » |
| `acquire` / `update` / `usb` | 1,0 / 0,5 / 0,9 µs | 1,0 / 0,6 / 3,6 µs | négligeables |
| `outputs` (DAC8565, 4 voies) | 15,4 µs | 16,7 µs | proche de 4 × 24 bits à 8 MHz (12 µs) |
| `render` (dessin de l'écran diagnostic) | 632,4 µs | 634,3 µs | CPU seul, tous les 20 ticks |
| `present` (trame SH1106 entière) | 1 156,9 µs | 1 157,0 µs | ≈ 145 µs par page ; 1 024 octets à 8 MHz = 1 024 µs + commandes |
| `tick` | 112 µs | 1 816 µs | le max est un tick de rendu : `render` + `present` |

Période : **1 290 à 2 109 µs, jamais 1 000** ; 95 % des périodes à 256–512 µs de la cible, 5 % (un tick sur 20,
ceux qui rendent) à plus de 1 ms.

Constats :

1. **Bug de cadence, corrigé** : la boucle se calait sur le début du tick (`report.timestamp_micros`), si bien que
   l'échantillonnage, fait avant, s'ajoutait à chaque période : le module tournait à ≈ 775 Hz depuis l'étape 1.
   Désormais la période part d'avant l'échantillonnage.
2. **Un tick de rendu dépasse la période** (≈ 290 + 1 816 µs) : c'est le trou de D-023 ; une page coûte ≈ 145 µs,
   ce qui confirme l'ordre de grandeur de la proposition « page par page » (≈ 131 µs).
3. **L'ADC coûte 29 % de la période** en conversions bloquantes : à revoir avant toute cadence plus rapide (D-023),
   moins de moyennes, conversion pendant le tick ou ADC2 en parallèle.

Après correction (`94133c5`) : période **1 002,5 à 2 110,7 µs** ; 88 % à 2–4 µs de la cible, 7 % à 4–8 µs, 5 % à
plus de 1 ms (les ticks de rendu). Reste un retard fixe : l'échéance repartait de l'instant où l'attente l'avait
vue passer (pas de 1 µs du GPT, plus un `poll` USB jusqu'à 10,6 µs), et ce retard s'ajoutait à chaque période
(≈ 997,5 Hz). Corrigé à la suite : calendrier fixe (échéance précédente + période, recalé seulement après un
dépassement, donc toujours sans dette), et plus de `poll` USB quand le plus long `poll` observé depuis le démarrage ne tient plus avant l'échéance.

Après le calendrier fixe (`6f475d4`) : `last_us=1000` ; hors ticks de rendu, toutes les périodes à moins de 4 µs de
la cible (≈ 48 % sous 1 µs, 40 % à 1–2 µs, 7 % à 2–4 µs) ; minimum 997,6 µs, la compensation attendue d'une
période sortie tard ; les ticks de rendu (≈ 5 %) restent au-delà de 1 ms, sujet du lot 3c. Valeurs indicatives.

Après le lot 3b3 (`bd0db5e`, deux ports USB, `screen` ouvert sur le premier) : deux ports visibles sous macOS,
journal inchangé ; `page` ≈ 145 µs par page (huit par trame, cohérent avec `present`). Gigue hors rendu toujours
sous 8 µs, mais plus étalée (≈ 14 % sous 1 µs, 47 % à 1–2 µs, 31 % à 2–4 µs, 2 % à 4–8 µs) : à examiner avec la
sonde (service du second port dans l'attente, marge de `poll` en µs entières). Valeurs indicatives. La ligne
`profile` était tronquée (tampon de 160 caractères) : corrigé.

Essai du redémarrage (`22fb58a`) : `stty -f <port> 134` (le `stty` de macOS ; GNU : `-F`) fait passer le module en
mode chargement, et `cargo xtask flash` passe ensuite sans appui sur PROGRAM.

Premier `cargo probe stats` (`d5365bb`, ≈ 94 s après le démarrage) : tick 111,6 µs en moyenne (max 1 822,5),
`render` ≈ 639 µs, `present` ≈ 1 157 µs, `page` ≈ 144,5 µs (8 par trame), `sample` ≈ 287 µs, `usb` ≈ 1,8 µs
(max 7,3) ; période moyenne 1 055,6 µs, tirée par les 4,9 % de ticks de rendu au-delà de 1 ms ; hors rendu,
≈ 93 % des périodes à moins de 4 µs de la cible. Valeurs indicatives.

Essai de `cargo probe out A 1000` : 1 V au multimètre, mais l'écran Diagnostic affichait encore `0.0` (sa propre
sortie, pas celle du jack) ; corrigé : la ligne `OUT` affiche ce qui est écrit, `OUT*` quand la sonde tient une
sortie.

### Niveau 9 avec la sonde (lot 3b5, module TLM, firmware `1c11495`)

**9.2, `cargo probe inputs --seconds 20`** (20 000 échantillons, aucun perdu) : CV2–CV4 non branchées, moyenne
−1 à 0 mV, crête-à-crête 20 à 24 mV (fenêtre de 20 s, contre ≈ 17 mV par seconde au journal), bien sous le seuil
de présence de 50 mV (D-024). CV1 reçoit une sinusoïde (Dixie II+, ≈ ± 4,8 V) : +4 793 mV en haut, −3 280 mV en
bas au code 4 086 — le creux est écrêté par la plage de l'entrée (≈ −3,33 à +6,67 V, calibration d'usine de
Phazerville), pas un défaut. Valeurs indicatives.

**9.3, `cargo probe triggers --seconds 10`** : carré du Dixie II+ sur TR1 → 79 fronts montants en 10 s
(≈ 7,9 Hz), aucun échantillon perdu, 0 sur TR2–TR4 non branchés. La fréquence de la source n'étant pas connue
exactement, la commande donne désormais aussi l'intervalle entre fronts (min, max, moyenne en ticks) : constant à
un tick près pour une horloge régulière, un rebond ou un front manqué s'y voient sans connaître la source.
Relance (`aa5bcf7`) : 79 fronts, intervalle 126 à 128 ticks (moyenne 126,91) : ni rebond ni front manqué. L'écart
de deux ticks vient de ce qu'**un tick ne dure pas toujours 1 ms** : un sur vingt (rendu) dure ≈ 2,1 ms avant que
le calendrier se recale ; « 10 s » comptées en ticks en durent ≈ 10,5. Corrigé dans l'outil : les échantillons
portent l'horloge du module (protocole version 2), durées et intervalles sont en temps réel.

Avec l'horloge du module (`9b5d74f`) : TR1 74 fronts en 10 s, 132,716 à 134,849 ms d'écart (moyenne 134,008 ms,
≈ 7,46 Hz) ; **9 469 ticks en 9 999,9 ms, soit ≈ 947 ticks/s au lieu de 1 000** : les ≈ 50 rendus par seconde
dépassent chacun leur période d'≈ 1,1 ms. Un front est daté au début du tick qui le voit, d'où une dispersion des
intervalles égale à la durée d'un tick de rendu (≈ 2,1 ms). Pour D-023 : le rendu coûte ≈ 5 % de la cadence du
signal et retarde la lecture d'un trigger jusqu'à ≈ 2 ms. Valeurs indicatives.

**9.3, LFO lent** (Dixie ≈ 1,07 Hz, 20 s) : 21 fronts, un par cycle, 929,5 à 931,6 ms d'écart : pas de rebond sur
un front lent. **Repos** (20 s) : 0 front.

**9.3b, rebouclage `cargo probe sweep`** (−3 à +6 V, pas de 1 V, erreur entrée − sortie en mV) :

| | −3 | −2 | −1 | 0 | +1 | +2 | +3 | +4 | +5 | +6 |
|---|---|---|---|---|---|---|---|---|---|---|
| A→1 | +24 | +22 | +2 | 0 | −23 | −22 | −23 | −44 | −46 | −66 |
| B→2 | +13 | +14 | −4 | −2 | −22 | −18 | −16 | −34 | −33 | −51 |
| C→3 | +21 | +21 | −1 | −2 | −23 | −23 | −22 | −42 | −43 | −63 |
| D→4 | 0 | +5 | −7 | −1 | −16 | −6 | +1 | −12 | −6 | −19 |

Chaque sortie arrive sur l'entrée attendue (ordre des canaux cohérent). L'erreur combinée a une pente (≈ −1 % sur
A–C, bien moindre sur D) et des **marches d'≈ 20 mV** : les écarts de code ADC entre paliers alternent ≈ 402 / 409
codes (A) ou 405 / 413 (D) aux mêmes tensions sur les quatre voies, signe d'une non-linéarité commune (ADC unique
ou puce DAC8565). Le rebouclage ne sépare pas sortie et entrée : il faut une référence extérieure (multimètre sur
la sortie). Rappel : l'assistant ne règle que −3 V et +5 V par sortie puis interpole, là où Phazerville règle
chaque octave (point ouvert de l'étape 4). Valeurs indicatives.

**Sortie seule au multimètre** (`cargo probe out A`, câble de rebouclage débranché) : −3,003 / −0,001 / 2,999 /
6,001 V pour −3 / 0 / +3 / +6 V demandés, soit ≤ 3 mV d'écart, de l'ordre de la précision du multimètre, y compris
à +6 V, hors des deux points réglés par l'assistant. **L'erreur du rebouclage vient donc de l'entrée** : la sortie
A est juste, CV1 lit −23 mV à +3 V et −66 mV à +6 V. Deux composantes : (1) un gain unique, mesuré sur CV1 entre
+1 V et +3 V puis appliqué aux quatre entrées (d'où l'erreur plate entre ces deux points et une pente qui croît en
s'en éloignant, et D/CV4 qui s'écarte des autres) ; (2) des marches d'≈ 20 mV aux mêmes tensions sur les quatre
voies, non-linéarité de la conversion d'entrée commune aux voies. 20 mV ≈ 24 cents en 1 V/oct : sans effet sur le
diagnostic et le scope, à reprendre si une applet suit une hauteur (quantificateur). Pistes, non engagées :
gain par entrée, table d'entrée par morceaux comme celle du DAC. Point ouvert pour l'étape 4. Valeurs indicatives,
un module.

**9.2, source connue, ordre des canaux** (`cargo probe out A 2000`, sortie vérifiée au multimètre, branchée tour à
tour sur CV1 à CV4) : à l'écran, la ligne attendue passe à `P`, `~` s'éteint après ≈ 1 s de niveau stable, revient
à `.` au débranchement, `~` s'allume sur le LFO du Dixie ; l'étiquette qui réagit est celle de la prise sérigraphiée,
sur les quatre entrées. Flux : CV1 1 973 à 1 985 mV, CV2 1 980 à 1 983, CV3 1 976 à 1 978, CV4 1 993 à 1 995 (même
erreur d'entrée que le rebouclage, CV4 à part) ; les trois autres entrées restent dans leur bruit de repos (± 7 mV)
pendant ce temps : pas de diaphonie visible. Valeurs indicatives.

**9.3, largeur des triggers** (Pamela's Pro Workout, 120 BPM ×16, période 31,25 ms, 960 fronts attendus en 30 s
de l'horloge du module, `cargo probe triggers --seconds 30`, largeur mesurée depuis `c505847`) :

| Width | Largeur envoyée | Fronts | Perdus | Intervalle max | Largeur vue (moyenne, à un tick) |
|---|---|---|---|---|---|
| 50 % | 15,6 ms | 960 | 0 | 33,2 ms | — |
| 16 % | 5 ms | 960 | 0 | 33,2 ms | — |
| 32 % | 10 ms | 960 | 0 | 33,2 ms | 9,75 ms |
| 3 % | 0,94 ms | 588 | 39 % | 219 ms (six d'affilée) | 1,06 ms |
| 5 % | 1,56 ms | 923 | 3,9 % | 63,4 ms | 1,35 ms |
| 8 % | 2,5 ms | 953 | 0,7 % | 63,4 ms | 1,96 ms |

Intervalle moyen 31,248 ms pour 31,25 : les deux horloges à ≈ 60 ppm l'une de l'autre. Aucun front en trop, aucun
rebond. **Tout trigger de moins de ≈ 3 ms peut être manqué** par la boucle actuelle, et sous un tick (1 ms) une
grande part l'est. La prévision faite avant la mesure (≈ 5 % pour 1 ms, en ne comptant que l'écart d'≈ 2,1 ms des
ticks de rendu) était fausse dans les deux sens : sous 1 ms, les écarts ordinaires d'un tick perdent aussi des
impulsions ; à 2,5 ms, il en reste des pertes que ce modèle ne prévoit pas. En inversant le modèle, les séries à 3 et
5 % donnent une impulsion vue raccourcie d'≈ 0,3 ms, celle à 8 % d'≈ 0,55 ms : soit l'impulsion arrive raccourcie
(le Pamela ou l'étage d'entrée, à départager à l'oscilloscope), soit des écarts entre lectures sont plus longs
qu'estimé (la distribution réelle des écarts n'a pas été mesurée). Les deux mécanismes ne changent pas la conclusion
pour le lot 3c : seule une **capture des fronts** rend la lecture indépendante de la largeur ; un échantillonnage
plus rapide ne fait que déplacer la largeur critique. Piste à vérifier dans le manuel du RT1062 : le registre
d'état des GPIO (`ISR`) mémoriserait un front même interruption masquée, lu et effacé à chaque tick. Valeurs
indicatives, un module, une source.

**Non vérifié** : la mise à jour simultanée des quatre voies du DAC8565 (il faudrait un oscilloscope à deux voies).

## Relevé détaillé, lot 3c (cadence)

Repris du plan du lot, retiré.

### Mesures (module TLM, valeurs indicatives)

**3c1** (`c771353`, Pamela's Pro Workout, 120 BPM ×16, 31,25 ms, 30 s, `cargo probe triggers --seconds 30`) :

| Width | Avant (`2a713a2`) | Après | Intervalle min – max | Largeur vue (moyenne) |
|---|---|---|---|---|
| 3 % (0,94 ms) | 588 / 960 | **960 / 960** | 30,1 – 33,2 ms | 1,06 ms (un tick) |
| 50 % (15,6 ms) | 960 / 960 | **960 / 960** | 30,1 – 33,2 ms | 14,96 ms |
| repos, câble branché | 0 | **0** | — | — |

Aucune perte (une perte doublerait l'intervalle), aucun front compté deux fois, aucun parasite au repos. Une
impulsion courte est vue pendant un tick, comme prévu. La datation reste au tick (dispersion ≈ ± 2 ms, toujours
≈ 947 ticks par seconde : c'est le lot 3c2).

**3c1, limite de largeur** (même firmware `c771353`, Pamela à 120 BPM) :

| Réglage | Période | Largeur envoyée | Fronts en 30 s |
|---|---|---|---|
| ×32, 5 % | 15,625 ms | 0,78 ms | **1 920 / 1 920** |
| ×32, 4 % | 15,625 ms | 0,625 ms | **0** |
| ×96, 13 % | 5,208 ms | 0,68 ms | **5 760 / 5 760** |
| ×96, 12 % | 5,208 ms | 0,625 ms | **0** |

Au-dessus du seuil, compte exact jusqu'à 192 Hz ; en dessous, **plus aucun front**, quelle que soit la cadence. Ce
n'est donc pas l'échantillonnage (le détecteur de front ne dépend pas de la largeur) : l'impulsion n'atteint jamais
le seuil logique de la broche, ou n'est pas émise. Les deux limites tombent exactement sur 0,625 ms, ce qui
évoque un pas de la source plutôt qu'un filtre analogique (qui raccourcirait progressivement) ; non tranché sans
oscilloscope ou seconde source. Valeurs indicatives.

**3c2** (`f4299a6`, `cargo probe stats --fresh 10`, Pamela 192x / 26 % sur TR1) :

| Écran | `render` | `tick` max | Pire tick + `sample` | Période min – max | Ticks en 10 s |
|---|---|---|---|---|---|
| Diagnostic | 645,5 µs | 671 µs | ≈ 0,96 ms | 997,5 – 1 002,4 µs | 10 005 |
| Scope | 73,2 µs | 169 µs | ≈ 0,46 ms | 997,5 – 1 002,4 µs | 10 005 |
| SETUP | 417,5 µs | 426 µs | ≈ 0,71 ms | 997,5 – 1 002,3 µs | 10 002 |

Pages : 4 000 en 10 s (8 × 50 images par seconde), 144,6 µs chacune. **Plus aucun tick ne dépasse la période** : la
boucle tient 1 000 ticks par seconde (≈ 947 avant), toutes les périodes à moins de 4 µs de la cible, sur les trois
écrans. Le Diagnostic est le pire cas, ≈ 40 µs de marge : son dessin coûte près de neuf fois celui du Scope, sans
doute le texte ; si la marge manque un jour, regarder d'abord le dessin des caractères. Valeurs indicatives.

Affichage normal sur les trois écrans (pas de déchirure). `cargo probe triggers --seconds 30` à 192x / 26 %
(0,68 ms toutes les 2,604 ms) : **11 521 fronts** pour 11 520 attendus (± 1 de fenêtre), **29 999 ticks en
29 999,0 ms**, intervalles de 1,997 à 3,003 ms (moyenne 2,603) : la dispersion n'est plus que d'un tick, la
quantification attendue d'une période qui n'est pas un multiple de 1 ms (≈ −1,1 / +2,0 ms avant 3c2).

**Après l'étape 3** (`53ee310`, texte posé par colonnes, D-009) : Diagnostic `render` 645,5 → **87,8 µs**, `tick`
max 671 → 169 µs, périodes 997,6 – 1 002,3 µs ; la marge du tick de dessin (≈ 40 µs) n'est plus un risque.
