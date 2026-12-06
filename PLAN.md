# Plan : `Alambic`, firmware Rust pour Ornament & Crime (Teensy 4.0)

> Plan destiné à être exécuté étape par étape (une session par lot, relecture entre les étapes).
> **Règle pour l'exécutant** : ne jamais passer à l'étape suivante tant que tous les critères d'acceptation de
> l'étape en cours ne sont pas satisfaits ET rapportés avec la sortie des commandes.

## Carte des documents

`PLAN.md` est le point d'entrée : carte, bilan par étape, étape en cours. Le détail vit à côté, pour qu'une session
ne recharge que ce dont elle a besoin (journal/D-001).

| Document | Contenu |
|---|---|
| **ce fichier** | carte, contexte, bilan d'une ligne par étape passée, étape **en cours** avec sa checklist, décisions actées |
| `journal/` | **ADR** — un fichier par décision d'architecture ; `README.md` donne le périmètre, le format et l'index |
| `docs/plan/roadmap.md` | étapes passées et à venir, questions ouvertes |
| `docs/plan/revue-decisions-2026-11-16.md` | revue des décisions reconstruites : à vérifier / à réviser |
| `docs/plan/etape-4-reglages-systeme.md` | plan de l'étape 4 : réglages système, calibration, persistance (lots 4a–4f) |
| `docs/plan/etape-3b-sonde.md` | plan du lot 3b (sonde live) et relevé détaillé des mesures sur module |
| `docs/plan/etape-6-ratchet.md` | plan de l'étape 6 : applet Ratchet (D-032) |
| `docs/plan/etape-7-chemin-audio.md` | plan de l'étape 7 : chemin audio, DAC à 48 kHz (D-033) |
| `docs/plan/etape-8-supersaw.md` | plan de l'étape 8 : applet Supersaw, premier oscillateur (D-037) |
| `docs/plan/etape-12-assignation-sonde.md` | plan de l'étape 12 : assignation des CV par le trait `App` et la sonde, sous-panneau commun (D-045) |
| `docs/plan/etape-13-applets-simultanees.md` | plan de l'étape 13 : plusieurs applets à la fois, ports routés (D-046) |
| `docs/plan/etape-14-melodie.md` | plan de l'étape 14 : applet `MELODY`, mélodies aléatoires contrôlables (D-047) |
| `docs/plan/etape-15-routage-interne.md` | plan de l'étape 15 : routage interne, les sorties CV d'une app comme entrée d'assignation (D-048) |
| `docs/plan/etape-18-acid.md` | plan de l'étape 18 : applet `ACID`, une voix façon TB-303 (D-051) |
| `docs/plan/etape-20-entropic.md` | plan de l'étape 20 : applet `ENTROPIC`, bruits filtrés à la Noise Plethora (D-061) |
| `docs/plan/etape-21-recorder.md` | plan de l'étape 21 : applet `RECORDER`, enregistreur de CV, et l'arena en OCRAM (D-062) |
| `docs/plan/etape-22-journal.md` | plan de l'étape 22 : journal en anglais au nouveau format, guides des applets ; méthode et découpage de la migration des ADR (D-001 R3, D-063) |
| `docs/hardware.md` | le matériel du module : principes, ce que disent les fiches, ce module et ses mesures ; glossaire |
| `docs/plan/rapport-etape-7-chemin-audio.md` | rapport détaillé de l'étape 7 : essais, échecs, analyses et correctifs, du DAC à 1 kHz au DAC en DMA |
| `docs/plan/panique-persistante.md` | préparé, non décidé : garder le message d'une panique à travers un redémarrage (D-018) |
| `docs/plan/etape-5-gfx.md` | plan de l'étape 5 : primitives graphiques et applet de démo (D-030) |
| `docs/plan/etape-3c-cadence.md` | plan du lot 3c (D-023 option C+) |
| `docs/plan/etape-3-plan-a-isr-16khz.md` | plan A de D-023 (ISR 16 666 Hz), proposé par Junie, non adopté ; bandeau des points caducs |
| `docs/plan/avancement/etape-*.md` | journal d'une étape terminée : fait, mesuré, corrigé |
| `docs/plan/avancement/nettoyage-audio.md` | hors étape : paramètres de l'audio sans copies (`playback`, DSP du supersaw, révisions par emplacement), pile du démarrage, `realtime/` du firmware ; mesures sur le module |
| `docs/plan/avancement/pile-38.md` | hors étape : temporaires de construction sur la pile (issue #38), `Sound::apply` et `Instance::restart` en place ; mesures |
| `docs/plan/avancement/budget-memoire.md` | hors étape : dépasser l'ITCM, partage des bancs repris en main, niveaux d'optimisation mesurés (`s` par défaut, `3` justifié), écran noir en `z` |
| `docs/plan/avancement/entrees-issue-42.md` | hors étape (issue #42) : triggers avant l'ADC, `TRIG DLY` global en temps, chaîne ADC_ETC sans attente, page des réglages globaux, `-` ; mesures de la chaîne, gel de l'écran après `SAVE` |
| `.junie/plans/oc-rust-firmware-foundation.md` | plan détaillé de l'étape 0 (fondation), rédigé par l'assistant Junie, terminé |
| `docs/audio/` | étude : synthèse audio (exemple du supersaw), repliement, PolyBLEP, architecture audio et partage du bus SPI (base de D-023) |
| `AGENTS.md` | règles et pièges du dépôt (anglais), seule source de vérité des agents ; route vers ses annexes |
| `docs/agents/` | annexes d'`AGENTS.md` (anglais) : `firmware.md` (chaîne croisée, contextes, écran, mesure des coûts), `code-map.md` (crates, où vit quoi), `tools.md` (outils hôte) |
| `TESTING.md` | protocole de test par niveau, dont le niveau 9 (validation manuelle sur le module) |
| `crates/oc-firmware/MEMORY.md` | carte mémoire du Teensy 4.0 et absence voulue de `memory.x` / `flip-link` (D-004) |
| `README.md` | doc d'usage (anglais) |

## Contexte

Firmware Rust pour le module Eurorack **Ornament & Crime** (fabrication TLM Audio, Teensy 4.0 / i.MX RT1062,
Cortex-M7 à 600 MHz). L'objectif posé à l'étape 0 n'est pas la richesse musicale mais une **fondation d'ingénierie
vérifiable** : firmware croisé, simulateur natif, module VCV Rack 2 et flash sûr, tous sur un même cœur
comportemental (`oc-core`, D-002). Les applets musicaux sont la suite.

## État d'avancement

| Étape | Bilan | Détail |
|---|---|---|
| **0** — fondation (2026-08-01) | ✅ workspace 6 crates, chaîne croisée, `oc-core` + applet diagnostic, simulateur TUI, firmware Teensy, `xtask flash` validé, module VCV (compilé et lié). Écarts : pas de `memory.x` ni `flip-link` (D-004), `oc-drivers` ajouté (D-003), aucun UART (D-011), smoke test Renode non fait (D-012) | [etape-0.md](docs/plan/avancement/etape-0.md), [plan](.junie/plans/oc-rust-firmware-foundation.md) |
| **1** — mise en route sur le module (2026-08-02) | ✅ OLED SH1106 affiché (D-009), encodeurs et boutons (pull-ups, D-007), journal USB CDC + LED de démarrage (D-011), écran de démarrage (D-020), contrôles de disposition au flash (D-016), façade VCV alignée sur le module. Réserves : calibration, entrées CV et triggers non vérifiés au niveau 9 | [etape-1.md](docs/plan/avancement/etape-1.md) |
| **2** — plusieurs applets (2026-08-19 → 09-05) | ✅ menu par accord haut + bas, applets résidents, `ScopeApp`, haut / bas au relâchement (D-021) ; module Rack renommé `Alambic` (D-015) ; étude supersaw (base de D-023). Réserve : CI rouge avec `--all-features` depuis l'ajout de la feature `octant` (D-013) | [etape-2.md](docs/plan/avancement/etape-2.md) |
| **3** — assainissement, sonde live, cadence (2026-11-16 → 11-17) | ✅ dette de revue (0.2.0) ; sonde live `oc-probe` (D-029) : profil au cycle, flux, sorties forcées, capture, redémarrage ; niveau 9 (CV, triggers, rebouclage, multimètre) ; D-023 adoptée en **C+** : fronts des triggers capturés (0,94 ms : 960 / 960), écran une page par tick (1 000 ticks/s au lieu de ≈ 947). Réserves : `signal_tick` / `ui_tick` reporté à l'option A ; DAC8565 simultané non vérifié ; entrées à ≈ 20 mV près | [etape-3.md](docs/plan/avancement/etape-3.md) |
| **4** — réglages système, calibration, persistance (2026-11-16) | ✅ écran `SETUP` et gestes de démarrage façon Phazerville (D-026) ; conversion dans `oc-core`, valeurs d'usine de Phazerville, assistant de calibration (D-027) ; réglages dans la flash du Teensy par l'API ROM, fichier (sim), patch (Rack) (D-028) ; seuil de présence 50 mV mesuré (D-024). Version **0.3.0**. Réserve : C++ Rack non compilé | [etape-4.md](docs/plan/avancement/etape-4.md) |
| **5** — primitives graphiques et applet de démo (2026-11-17) | ✅ texte par colonnes (Diagnostic 646 → 88 µs), six polices en paramètre ; `oc_core::gfx` (bases en octets, contrôles, courbes, motifs) ; applet `GFX DEMO` ; `embedded-graphics` en dépendance de test (D-030). Version **0.4.0** (avec l'étape 3 ; plugin Rack 2.4.0) | [etape-5.md](docs/plan/avancement/etape-5.md) |
| **6** — premier applet musical : Ratchet (2026-11-17 → 11-24) | ✅ `oc_core::fixed` (`log2`, `exp2` en 16.16), `RATCHET` : A copie TR1, B rafale (nombre ou gate, `SHAPE` signé, `FIRST` / `SPAN`, `PROB`, `PASSTHRU`, `SYNC`) (D-032) ; ascenseur et frise de la rafale en cours ; sous-menu d'assignation des entrées (`SCALE`, `SHIFT`, `MIN` / `MAX`, `SET` / `ADD` / `MUL`, `CENTER`, D-035), sorti dans `oc_core::modulation` (D-036) ; TESTING 9.3c concluant sur le module. Réserves : la seconde applet prévue sortie de l'étape (roadmap), quantification à 1 ms, assignations non sauvegardées | [etape-6.md](docs/plan/avancement/etape-6.md), [plan](docs/plan/etape-6-ratchet.md) |
| **7** — chemin audio (2026-11-17 → 11-18) | ✅ `oc_core::audio` (paramètres de sortie, voix), applet `TONE` ; DAC en PCS0 à 22 MHz ; PIT → DMA → LPSPI4 à **47 619 Hz** (instant fixé par le matériel), interruption du DMA pour l'échantillon et l'écran par tronçons ; `audio` 3,4 µs sur 21 ; juste à l'accordeur jusqu'à B7 (D-033). Réserves : 48 kHz impossible (quartz de GPT2 muet), quatre voies écrites à chaque période, Rack non écouté. Version **0.5.0** (avec l'étape 6 ; plugin Rack 2.5.0) | [etape-7.md](docs/plan/avancement/etape-7.md), [rapport](docs/plan/rapport-etape-7-chemin-audio.md) |
| **8** — premier oscillateur : Supersaw (2026-11-18) | ✅ `oc_core::audio::supersaw` : sept scies PolyBLEP en entier (désaccord et mix de Szabo, passe-haut sur la fondamentale), A / B mono ou stéréo, C sub-octave ; applet `SUPERSAW`, entrées par `oc_core::modulation` ; `audio` 3,9 µs sur 21 ; repliement mesuré par FFT (exemple `aliasing`) : sous 10 kHz ≤ −45 dB, ×4 non nécessaire ; scies descendantes, sans écrêtage jusqu'à 2 V (D-037) ; budget mémoire (D-038). Réserves : bruit de CV1 sur `NOTE`, assignations non sauvegardées, Rack non écouté. Version **0.6.0** (plugin Rack 2.6.0) | [etape-8.md](docs/plan/avancement/etape-8.md) |
| **9** — le Supersaw en `f32` (2026-11-19 → 11-21) | ✅ banc `f32` essayé contre l'entier par `CALC`, puis adopté : phases entières (F2), comparaisons sans flottant ; `voice` 1,07 / 0,78 µs (`SHAPE` 25 % / 0) contre 1,37 / 1,25 en entier, aussi précis (`aliasing`) ; `SHAPE` et `WIDTH`, deux pages ; voix préparée dans la boucle (D-040) ; banc entier retiré (`.text` −4,9 Kio) ; D-039 adoptée ; banc `f32` écouté. Réserve : écoute comparée des deux bancs non faite | [etape-9.md](docs/plan/avancement/etape-9.md) |
| **10** — apps modulaires : trait `App` et modèle de paramètres (2026-11-20 → 11-24) | ✅ trait `App` et registre (`&dyn App`, `find::<T>()`), accesseurs par app retirés ; modèle de paramètres, d'observables et d'actions (`ParamSpec`, `ParamValue`, `Refused`) pour les six apps ; protocole v4 à v6 (`ListApps`, `DescribeApp`, `GetParam`, `SetParam`, `Observe`, `Act`, `SelectApp`, libellé, faces inactives), CLI et panneau *Apps* de la page ; `.text` +9,2 Kio ; `voice` et `audio` inchangés sur le module ; page essayée dans Chrome sur le module (D-043). Réserves : observables hors `Stream`, pas d'`AppKey`, une seule app à la fois (étape 13) | [etape-10.md](docs/plan/avancement/etape-10.md) |
| **11** — générateurs audio (2026-11-21) | ✅ trait `Generator`, `Params` / `Setup` / `Voice` génériques, générateurs `Basic` et `SupersawBank` composés dans `apps/sound.rs` ; le banc dans l'app `SUPERSAW`, `oc_core::audio` ne nomme plus d'applet ; maintien par la sonde en surcouche ; échantillons identiques au bit près ; sur le module `voice` 1,68 → 1,56 µs, `voice_params` 0,47 → 0,50 µs ; `.text` +1,4 Kio (D-044) ; le moteur ne rend plus de voix, chaque backend joue la sienne, un seul `Setup` par changement : `tick` 21,1 → 15,0 µs sous CV, voix de `SUPERSAW` écoutées sur le module (D-040). Réserves : composition à la main, un générateur à la fois, pas de bibliothèque DSP | [etape-11.md](docs/plan/avancement/etape-11.md) |
| **12** — assignation des CV par la sonde (2026-11-22 → 11-24) | ✅ état du sous-menu commun (`modulation::slots::Modulations`), assignation au trait `App` (`assigns` / `assigns_mut` / `assign_sweep`, `assign` / `set_assign` sur `dyn App`) ; protocole 8 (`GetAssign`, `SetAssign`) ; `cargo probe assign`, `CENTER` côté hôte ; un seul sous-panneau CV dans la page, `CENTER` compris ; pile de `DescribeApp` ramenée sous `.stack` (14 628 o), surveillée par `cargo xtask size` ; écrans de référence identiques ; essayé sur le module (CLI et page) (D-045). Réserves : `CENTER` de la page pas essayé sur le module, assignations non sauvegardées | [etape-12.md](docs/plan/avancement/etape-12.md), [plan](docs/plan/etape-12-assignation-sonde.md) |
| **13** — plusieurs applets à la fois, ports routés (2026-11-24 → 11-25) | ✅ pool de `MAX_INSTANCES` = 4 instances (deux fois la même app possible), focus au panneau (`up` / `down` court, en boucle), page de routage (appui long, 1 s) : sorties vers `A`–`D` / `OFF` sans recouvrement, entrées propres à l'app ; `Patch`, `Route`, `Voices`, un `Setup` par emplacement changé ; menu `ADD APP` / `REMOVE APP`, indicateur ; protocole 9 par instance (CLI `@N`, page) ; sur le module, quatre `SUPERSAW` : `audio` 6,4 µs au plus ; `.text` ≈ +14 Kio (21,7 Kio d'ITCM libres), pile 12,7 Kio (D-046). page essayée dans Chrome. Réserves : écoute et gestes finaux sans relevé détaillé, ergonomie de la page, copies de `Params` redondantes, patch non sauvegardé. Version **0.7.0** (plugin Rack 2.7.0, avec les étapes 9 à 12 et les suites hors étape : emplacements fixes, `s` par défaut, `oc-dsp` / `oc-realtime` / `oc-board`) | [etape-13.md](docs/plan/avancement/etape-13.md), [plan](docs/plan/etape-13-applets-simultanees.md) |
| **18** — applet `ACID`, voix façon TB-303 (2026-12-03) | ✅ `oc_dsp::blep` (scie partagée avec le supersaw), `oc_dsp::approx` (`exp2`, `log2`, `tan`, `tanh` sans `libm`) ; voix `oc_dsp::acid` : pulse en PWM, diode ladder ZDF résonant (`tanh` d'entrée, chante à `k = 17`), enveloppe du filtre, VCA, accent et *accent sweep*, slide par `SLIDE` ou legato (gate tenue 2 ms), tie, `DRIVE` ; applet `ACID` (`SOUND`, `AppId` 8), ports `OUT` / `ENV`, `GATE` / `ACC` / `SLIDE`, `MELODY` la joue sans câble ; `.text` +9,9 Kio (34,2 Kio d'ITCM libres), pile 4 664 o libres ; sur le module `voice` 1,25 µs (+0,22 en glissant), 4 × `ACID` `audio` 9,24 µs au plus ; écoutée sur le module (D-051). Réserves : écoute sans relevé détaillé, repliement non mesuré, Rack non écouté | [etape-18.md](docs/plan/avancement/etape-18.md), [plan](docs/plan/etape-18-acid.md) |
| **20** — applet `ENTROPIC`, bruits à la Noise Plethora (2026-12-06) | ✅ brouillon du 2026-11-18 repris sur `master` ; générateur `Entropic` (D-044), DSP `oc_dsp::entropic` en `f32` aux phases entières, coefficients et état en enums ; `ALGO` parmi dix-sept (dix programmes, `GRIT`, `COLOR` à pente continue, `BAND`, `METAL`, `CHAOS`, `VELVET`, `BYTE`), réglages contextuels, filtre TPT et `CRUSH`, `TRIG` / `DECAY`, `LOOP`, `DIST` ; port `RANDOM` lisible par le routage interne (`Params::held_level`) ; illustration : spectre en vingt bandes et histogramme, mesurés sur une copie de la voie ; `xtask size` sans `snapshot` (D-052) ; état 608 o, pile 5 112 o libres ; essayé sur le module (D-061). Réserves : pas de relevé `cargo probe stats`, Rack non écouté | [etape-20.md](docs/plan/avancement/etape-20.md), [plan](docs/plan/etape-20-entropic.md) |
| **22** — journal en anglais, guides des applets (2026-12-06) | ✅ format du journal (texte en vigueur d'abord, révisions datées, index des décisions en vigueur), glossaire `docs/GLOSSARY.md` ; un répertoire et un guide par applet, test de présence sans exception (D-063) ; D-002 à D-062 migrées et vérifiées contre le code, les dérives consignées en révisions datées ; D-001 R4 ; commentaires de code devenus faux corrigés, définition du « fini » d'`AGENTS.md` alignée sur la CI (D-017 R5) | [etape-22.md](docs/plan/avancement/etape-22.md), [plan](docs/plan/etape-22-journal.md) |

## Étape en cours : 14 — applet `MELODY` (D-047)

Séquence cyclique de notes aléatoires mais contrôlables (meloDICER, Mimetic Digitalis, Marbles) : `TR1` horloge,
`TR2` reset, A la note quantifiée sur une gamme, B et C un accord diatonique de deux tons, D une gate, séquence affichée en bas de
l'écran et éditable pas à pas. Plan : [etape-14-melodie.md](docs/plan/etape-14-melodie.md).

| Lot | Contenu | État |
|---|---|---|
| 14a | ADR D-047, plan, `PLAN.md` | ✅ |
| 14b | `tempo` et `arrow_down` partagés ; gammes (`scale.rs`) et leurs tests | ✅ |
| 14c | séquence (`sequence.rs`) : horloge, reset, longueur, remplacement, `SPREAD` / `BIAS`, `JUMP`, `REPEAT`, `REROLL` | ✅ |
| 14d | `MelodyApp`, registre, panneau, sorties, trait `App` ; tests d'intégration | ✅ |
| 14e | rendu ; scénarios du simulateur et écrans de référence | ✅ |
| 14f | docs, `cargo xtask size` (`.text` +8,5 Kio en fin d'étape, 59,9 Kio d'ITCM libres), essai sur le module, avancement ([etape-14.md](docs/plan/avancement/etape-14.md)) | ⏳ module (TESTING 9.3i) |
| 14g | révision : `OUT D` retiré, la gate en port `GATE`, accord de deux tons ; reset sans saut des sorties ; guide `apps/melody/README.md` | ✅ |
| 14h | quatre lignes de réglages par page, réglages regroupés par quatre | ✅ |
| 14i | `TRANSPOSE` sans `CV1` au démarrage : aucune entrée par défaut | ✅ |
| 14j | pointeur en inverse vidéo en haut de la colonne jouée, sans ligne réservée | ✅ |
| 14k | rond à droite des réglages modulables sans entrée, dans les quatre apps qui en ont | ✅ |
| 14l | trois pages : `REPEAT` dans `JUMP` (`OFF` / `NO REP` / 1–7), lignes `KEY` et `CHORD` à deux champs parcourus par l'encodeur gauche, inversion en flèche ↓ / – / ↑, `SPREAD` / `BIAS` masqués pendant une marche | ✅ |
| 14m | mesures de l'étape corrigées ; construction en place essayée puis écartée (forme simple gardée, commentaire) | ✅ |
| 14n | révision de D-047 : boucle qui se déforme sans se perdre (position normalisée par pas, `SPREAD` / `CENTER` / `BIAS` en direct) | ✅ |
| 14o | rythme aléatoire tiré à part (`DENSITY`, `LEGATO`, `R PROB`, `R REROLL`), gate par pas dans l'éditeur ; pile 3 976 o libres | ✅ |
| 14p | applet choisie une fois le moteur en place (révision de D-038) : pile 6 328 o libres | ✅ |
| 14q | page d'options de l'applet, à l'appui long de `down` (l'encodeur droit étant au freeze depuis D-049) : réglages secondaires (le rythme de `MELODY`, sa quatrième page) | ⏳ plus tard |
| 14r | révision de D-047 : gamme `FREE`, la hauteur au cent sans tonique (`ROOT` à `--`), accord du majeur, édition et `JUMP` par demi-ton ; note et écart en cents au titre, comme les voix | ✅ |
| 14s | révision de D-047 : durée des pas redistribuée par groupe (`VARIATION`, `GROUP`, `GRID`, `melody/timing.rs`), poids par pas tiré avec le rythme et sauvé dans le patch (`weights`, fichiers antérieurs au milieu), `GATE` en part de la durée ; cinquième page ; `.text` +2,4 Kio (41,7 Kio d'ITCM libres), pile 4 232 o libres | ↪ essayé sur la branche `melody-timing`, repris par `RHYTHM` (étape 18, D-058) ; `MELODY` gardée telle que sur `master` |
| 14t | `SKEW` : courbe sur les poids de durée (`x^(2^(2·s))`, bornes fixes), surtout des notes courtes ou surtout des longues ; dernière ligne de la cinquième page ; `.text` +0,3 Kio (41,4 Kio d'ITCM libres), pile 4 224 o libres | ↪ essayé sur la branche `melody-timing`, repris par `RHYTHM` (étape 18, D-058) ; `MELODY` gardée telle que sur `master` |
| 14u | colonnes de la séquence (et de l'éditeur) à la largeur de la durée des pas, tour suivant ; pas absorbé en pixel pointillé ; scénario `melody_durations` ; `.text` +0,4 Kio (41,0 Kio d'ITCM libres), pile inchangée | ↪ essayé sur la branche `melody-timing`, repris par `RHYTHM` (étape 18, D-058) ; `MELODY` gardée telle que sur `master` |

## Étape en cours : 15 — routage interne (D-048)

Le champ `INPUT` du sous-menu d'assignation propose, après `CV1`–`CV4`, les ports CV des autres instances (routés ou
non) : `SUPERSAW` joue les notes de `MELODY` sans câble ni ADC. Niveau publié au tick précédent, ports audio non
proposés, l'app elle-même sautée ; un port assigne strictement le réglage (comme `SET`, sans mise en forme), `=1:NOTE`
à l'écran, `1:NOTE` au sous-menu, à la sonde et dans la page (révision de D-048).
Plan : [etape-15-routage-interne.md](docs/plan/etape-15-routage-interne.md). L'étape 14 attend encore son essai sur le
module (14f).

| Lot | Contenu | État |
|---|---|---|
| 15a | ADR D-048, plan, `PLAN.md` | ✅ |
| 15b | `PortSignal`, `Source`, bus des niveaux dans `AppHost` et `InputSnapshot`, `Modulations::read` ; prises inchangées | ✅ |
| 15c | sous-menu (parcours des sources, `1:NOTE`) ; écrans, scénarios | ✅ |
| 15d | protocole 11, CLI `cargo probe assign`, page web | ✅ (page pas essayée dans Chrome) |
| 15e | docs, `cargo xtask size` (avec 15f à 15i : `.text` +6,2 Kio, 50,9 Kio d'ITCM libres ; pile +664 o, 5 664 o libres), avancement ([etape-15.md](docs/plan/avancement/etape-15.md)) | ⏳ module : sonde ✅ (2026-11-27), panneau, écoute et page à faire (TESTING 9.3j) |
| 15f | révision de D-048 : un port assigne strictement (comme `SET`, sans mise en forme ni valeur affichée), `=1:NOTE` à l'écran, `1:NOTE` ailleurs (noms dans `Reply::Instance`) ; la lettre du port abandonnée | ✅ |
| 15g | révision de D-048 : un port d'entrée lit une prise ou un port interne (`InputSource`, `InputRoute`), trigger haut dès 1 V ; page de routage, `SetInput`, sonde (`clock=1:thru`), page web ; scénario `internal_clock` | ✅ |
| 15h | `OFF` pour les ports d'entrée (`InputSource::Off` : CV à 0 V, trigger bas), en tête de liste ; sonde `reset=off`, page | ✅ |
| 15i | `RATCHET` : voyants `1 A B` retirés, état de l'horloge en rond à droite du tempo | ✅ |
| 15j | emplacements numérotés de 1 à 4 dans la page web et la sonde (`@1`–`@4`) | ✅ |

## Étape suivante : 16 — freeze du panneau (D-049)

Un appui long sur l'encodeur droit fait éditer au panneau une copie de l'app au focus, qui joue sans changement ; le
relâchement du prochain appui long publie tout (réglages, assignations, pas de `MELODY`). Branche `freeze`, sur
`internal-routing` (PR #34).

| Lot | Contenu | État |
|---|---|---|
| 16a | ADR D-049 ; `App::takes_long_right`, `App::adopt`, copie d'édition dans `AppHost` (`frozen`, `apply_freeze`), clic droit au relâchement, navigation bloquée, titre inversé ; `adopt` de `TONE`, `SUPERSAW`, `RATCHET`, `MELODY` (`Sequence::adopt_steps`) ; maintien `Y` du simulateur ; tests `freeze.rs`, scénario `freeze` ; docs ; `.text` +3,3 Kio (47,6 Kio d'ITCM libres), pile estimée +440 o (5 224 o libres) | ✅ |
| 16b | essai sur le module | ⏳ |
| 16c | révision de D-049 : l'app figée ne tire plus au hasard (`App::hold_draws`, appelé à chaque tick) ; `MELODY` jouait ses pas tels que tirés ; depuis D-058, `NOTES` et `RHYTHM` seulement, `MELODY` revenue à `master` ; test `freeze.rs` ; `.text` +0,15 Kio (40,8 Kio d'ITCM libres) | ✅ |

## Étape suivante : 17 — patch dans un fichier (D-050)

`cargo probe save fichier.toml` lit par la sonde tout le patch (apps, routes, réglages, assignations, pas de `MELODY`) ;
`cargo probe load fichier.toml` le remet sur le module à la place de tout, sans toucher la calibration.

| Lot | Contenu | État |
|---|---|---|
| 17a | ADR D-050 ; `App::save_state` / `load_state`, `melody::Steps` ; protocole 12 (`GetState`, `SetState` par morceaux de 32 octets, `Reply::State`) ; `oc_probe::patch` (TOML par noms), `save` / `load` ; tests `oc-probe/tests/patch.rs` ; `.text` +3,6 Kio (44,1 Kio d'ITCM libres), pile 5 144 o libres | ✅ |
| 17b | essai sur le module | ⏳ |

## Étape en cours : 18 — `NOTES` et `RHYTHM` (D-058, issue #43)

Les hauteurs et le rythme de `MELODY` séparés en deux applets liées par le routage interne, `MELODY` gardée telle que
sur `master` pour comparer ; l'utilisateur arbitre à l'usage. Branche `melody-timing`, rebasée sur `master` (PR #50).

| Lot | Contenu | État |
|---|---|---|
| 18a | ADR D-058 ; révision de D-048 : emplacements mis à jour dans l'ordre des liens (`apps/order.rs`, ports d'entrée et assignations), une source déjà mise à jour lue au tick en cours, cycle coupé d'abord sur une assignation ; tests `internal_routing.rs`, `trigger_delay.rs` | ✅ |
| 18b | `RHYTHM` : `rhythm/pattern.rs` (rangs de jeu, de liaison, de poids), `rhythm/timing.rs` (déplacé de `melody/`) ; ports `TRIG`, `GATE`, `ACCENT`, `LOOP`, impulsions de 1 ms, pas à moins de 2 ms absorbés ; éditeur (poids, joué / muet, nouveau tirage) ; `apps/common/steps.rs` | ✅ |
| 18c | `NOTES` : hauteurs de `MELODY` (copie de ses tirages, `scale` et `window` repris), entrées `CLOCK`, `RESET` (lu d'abord), `GATE` (suit `CLOCK` à `OFF`) en écho ; tests de la paire par l'hôte (`notes_rhythm.rs`) : aux réglages par défaut, la paire joue `MELODY` au tick près | ✅ |
| 18d | `MELODY` remise comme sur `master` (code, tests, écrans, guide, patch) ; révisions de D-047 et D-049 ; test de freeze sur `NOTES` et `RHYTHM` ; scénarios `rhythm_durations`, `notes` | ✅ |
| 18e | docs : guides `rhythm/README.md`, `notes/README.md`, `README.md`, `TESTING.md` (9.3n), `code-map.md` ; `cargo xtask size` : `.text` +18,4 Kio sur `master` (9,9 Kio d'ITCM libres, sous l'avertissement de 16 Kio), pile 6 416 o libres (+104 o), `Instance` 280 → 328 o (`RHYTHM`) | ✅ |
| 18f | essai sur le module (TESTING 9.3n) ; arbitrage : garder `MELODY`, la paire, ou les deux | ⏳ |
| 18g | à décider à l'usage : freeze de toutes les instances ; forme lisible de l'état de `NOTES` et `RHYTHM` dans le fichier de patch ; d'autres générateurs de rythme (style Multi Repetitor : plusieurs voies, motif euclidien) ; ITCM (bancs FlexRAM, D-038) | ⏳ |
| 18h | révision de D-058 : contraste des durées en octaves (`K = 4` : un pas lourd prend presque tout son groupe), grilles `1/64` et `1/64T`, séparateurs de groupes, répartitions de `SKEW` et de `VARIATION` en barres à gauche de leur valeur, BPM au titre ; scénario `rhythm_skew` | ✅ |
| 18i | révision de D-058 : durée propre d'un pas à l'éditeur (`Ticks`, 48es de période, `u16`), d'une unité de `GRID` (un 48e en `FREE`) au groupe entier, arrêt aux deux bouts, prise avant les parts par poids (`Plan::with_fixed`) ; durée au titre de l'éditeur (`12/64`, `~` pour une part) ; `durations` dans l'état du patch ; le poids ne s'édite plus | ✅ |
| 18j | `PROB` devient `CHANGE` (`NOTES`, `RHYTHM`, et `MELODY` avec `R CHANGE`, nom seul) ; pages de `RHYTHM` : `SKEW` au-dessus de `VARIATION`, `GATE` avec `REROLL` ; barres des répartitions à la hauteur du texte, centrées entre libellé et valeur | ✅ |
| 18k | barres de `SPREAD`, `CENTER` (repère de la tonique), `BIAS` dans `NOTES` et `MELODY` (`Window::marks`, `apps/common/marks.rs`) ; une colonne de barres par page, `SKEW` et `VARIATION` alignés ; scénario `notes_window` | ✅ |
| 18l | hors étape : accélération de l'encodeur droit (D-059) : `Pace` par encodeur dans `Engine::tick`, `Turn` aux applets, gain plafonné à `valeurs / 16` sur les seuls nombres ; ligne `ENC ACCEL` de `SETUP` (`OFF`, 1–4, 2 par défaut) ; `Settings` format 4, le 3 relu ; scénarios réespacés ; essai sur le module (TESTING 9.5b, point 6) | ⏳ module |

## Étape en cours : 19 — patchs enregistrés sur le module (D-060)

`PATCH SAVE/LOAD` sur la page `GLOBAL` : huit emplacements en flash, `SAVE` / `LOAD` / `DEL` / `RENAME`, le dernier patch
chargé ou sauvé rechargé au démarrage, `START APP` retiré de `SETUP`. Branche `patch-slots`.

| Lot | Contenu | État |
|---|---|---|
| 19a | ADR D-060 ; `oc_core::patch` : `NameKey` (FNV-1a du nom), `PatchName`, `PatchSlot`, flux de valeurs `postcard` (`Writer` / `Reader`) ; `AppHost::capture` / `restore` (`apps/snapshot.rs`, ordre de D-050, nom inconnu passé et compté) ; tests `tests/patch.rs` (toutes les applets, réglages déplacés, routage interne, assignations, états) | ✅ |
| 19b | `PatchStore` (carte `sequential-storage`, 11 secteurs, clés 0–7 et `LAST`, suppression par enregistrement vide), tampons à part (`PatchBuffers`) ; `serve` et `start` pour les trois backends ; banque exportée pour Rack (`export` / `import`) ; tests sur `PatchMemoryFlash` (coupure, huit patchs pleins resauvés, suppression, `LAST`) | ✅ |
| 19c | page `PATCHES` (`patches.rs`) : liste, actions à droite, `SURE?` ; ligne `PATCH SAVE/LOAD` en tête de `GLOBAL` ; requêtes de l'`Engine` (`take_patch_request`, `report_patch`), toasts (`Notice`) ; scénarios `patch_page`, `global_page`, `setup_menu`, `calibration_wizard` | ✅ |
| 19d | `Settings` format 5 sans `startup_app` (formats 4 et 3 relus, puis retirés en 19i), `START APP` retiré ; firmware (`RomFlash` par région, `board::PATCH_FLASH_OFFSET`, `serve_flash` sorties au repos), simulateur (`run --patches`), Rack (`oc_engine_patches_*`, `"patches"` dans le JSON) ; révision de D-038 : bancs 8 / 8 (`.text` 199,6 Kio, 56,4 Kio d'ITCM libres ; pile 5 648 o libres) | ✅ |
| 19e | éditeur `RENAME` (`NameEditor`) : lettres, `RENAME`, `CANCEL`, `DEL` ; scénario `patch_rename` ; en fin d'étape sur `master` : `.text` +14,7 Kio (201,4 Kio, 54,6 Kio d'ITCM libres), pile 10 096 o au plus profond (+88 o, 5 568 o libres) | ✅ |
| 19f | essai sur le module (TESTING 9.3o) concluant (utilisateur, 2026-12-05) ; C++ Rack non compilé ici | ✅ |
| 19g | `CALIBRATE` quitte `SETUP` pour la page `GLOBAL` (troisième ligne), l'assistant ouvert sur les réglages en vigueur ; révisions de D-054 et D-026 ; scénario `calibration_wizard` | ⏳ module |
| 19h | `PATCH RESET` sur la page `GLOBAL` (sous `PATCH SAVE/LOAD`, `SURE?`) : `DIAGNOSTIC` seul, rien d'écrit en flash ; partage du chargement (`start` / `LOAD`), journal sans `Debug` (`.text` −576 o) ; révision de D-060 | ⏳ module |
| 19i | formats 4 et 3 des réglages retirés (`SettingsV4`, `SettingsV3`), le module ayant été réenregistré en format 5 ; révision de D-028 | ✅ |
| 19j | clic de l'encodeur gauche là où il choisit une ligne sans valeur à régler, le droit n'y agissant plus : lignes de `GLOBAL`, `SAVE` / `EXIT` de `SETUP`, `EXIT` de `PATCHES`, actions de l'éditeur de nom ; `EXIT` en bas de `GLOBAL` ; `LOAD` proposé d'abord sur un emplacement plein ; `TRIG DLY` devient `TRIG DELAY` ; révisions de D-054, D-026, D-060 ; `CENTER` du sous-menu d'assignation gardé au clic droit (les applets tiennent le gauche) ; scénarios `global_page`, `patch_page`, `patch_rename`, `setup_menu`, `calibration_wizard` | ✅ essayé sur le module (utilisateur, 2026-12-06) |
| 19k | libellés de listes en espacement proportionnel (`TextStyle::proportional`, révision de D-009) : chaque glyphe à la largeur de son encre plus l'écart de la police, plus de trou avant un `I` ou un `T` centré en 5×8 (`BIAS`, `TRIG DELAY`), `Y`, `m`, `w` ne touchent plus la lettre suivante ; `SETUP`, `GLOBAL`, menu, routage, réglages des applets, noms des patchs après leur numéro ; 24 écrans de référence | ✅ essayé sur le module (utilisateur, 2026-12-06) |

## Étape en cours : 21 — applet `RECORDER` (D-062)

Un enregistreur de CV : jusqu'à deux voies CV ou gate dans l'arena (256 Kio en OCRAM, réalisée ici, D-038), gates
`REC` et `PLAY`, `RESET`, `CLOCK` pour la vitesse et le *sample & hold* ; aperçu de la forme et plage utile éditée à
l'encodeur gauche. Branche `recorder`, rebasée sur `master` après `ENTROPIC` (étape 20).
Plan : [etape-21-recorder.md](docs/plan/etape-21-recorder.md).

| Lot | Contenu | État |
|---|---|---|
| 21a | ADR D-062 ; révision de D-038 (arena réalisée, bail unique) ; plan ; `PLAN.md` | ✅ |
| 21b | `oc_core::arena` (`ARENA_WORDS`, `Memory`) ; `App::uses_memory`, `update_with_memory`, `render_with_memory` ; bail dans `AppHost` (rendu au remplacement) ; `Engine::tick_with` ; firmware `arena.rs` (`.uninit.arena`, module `unsafe`), simulateur et Rack en `Box<[i16]>` | ✅ |
| 21c | `RecorderApp` (`AppId` 12, `SEQUENCE`) : `take.rs` (trames, aperçu en fin d'arena recalculé par morceaux de 2 048 trames, position 16.16 sans dérive) ; ports `CLOCK`, `REC`, `PLAY`, `RESET`, `IN1`–`IN4` ; `TRANSPORT`, `MODE`, `VOICES`, `RATE`, `SPEED`, `RATIO`, `SAMPLE`, `LOOP`, `n KIND` ; édition de la plage ; tests `tests/recorder.rs` (21) | ✅ |
| 21d | scénario `recorder` ; tests du menu (`RECORDER` dernier) ; docs (`README.md`, `AGENTS.md`, `code-map.md`, `MEMORY.md`, TESTING 9.3q) ; `cargo xtask size` : `RECORDER` 7,7 Kio, état 168 o, `.uninit` 256 Kio, 47,4 Kio d'ITCM libres, pile 4 880 o libres ([etape-21.md](docs/plan/avancement/etape-21.md)) | ✅ |
| 21e | deux voix au plus, quatre lignes de réglages par page, le clic droit lit ou arrête en édition, le titre `RECORDER` suivi d'un symbole d'état (révision de D-062) ; `RECORDER` 7,8 Kio, état 152 o | ✅ |
| 21f | rebasée sur `master` après `ENTROPIC` : `AppId::Recorder` à l'index 12, TESTING 9.3q ; essai sur le module (TESTING 9.3q) | ⏳ module |

## Décisions actées

Valeurs seules ; le raisonnement est dans `journal/`.

| Sujet | Valeur | ADR |
|---|---|---|
| conventions | `PLAN.md` index, `docs/plan/`, journal d'ADR (texte en vigueur d'abord, révisions à la suite, en anglais, glossaire), docs de travail en français, code, commits et journal en anglais | D-001 |
| cœur | `oc-core` `no_std`, `forbid(unsafe_code)`, six traits de plateforme, codes bruts à la frontière, `Engine::tick` seul point d'appel du contrôle ; la voix jouée par chaque backend (D-040) ; DSP des applets dans `oc-dsp` | D-002 |
| crates | `oc-core`, `oc-dsp` (DSP, en `3`, D-038), `oc-drivers`, `oc-firmware`, `oc-board` (brochage), `oc-realtime` (chemin temps réel, en `3`) (ces trois hors `default-members`), `oc-sim`, `oc-vcv-ffi`, `oc-buildinfo` (dépendance de build), `xtask` ; `oc-protocol`, `oc-probe` (sonde) ; `oc-image`, `oc-halfkay`, `oc-web` (outils web) ; `unsafe` confiné à cinq modules | D-003, D-025, D-029, D-031 |
| chaîne croisée | `thumbv7em-none-eabihf`, toolchain épinglée (1.100.0, D-017), `t4link.x` généré par `imxrt-rt` depuis le `build.rs` d'`oc-firmware`, pas de `memory.x` ni `flip-link`, outils LLVM du sysroot, jamais `RUSTFLAGS` | D-004 |
| signal | millivolts `i32` ; `f32` dans le calcul des blocs DSP (accumulateurs entiers, millivolts aux bords) et dans le C++ du module Rack | D-005, D-039 |
| calibration | pente signée (négative : étages inverseurs) ; dans `oc-core`, codes bruts à la frontière ; entrées : zéro par canal (≈ 2730), gain commun ; sorties : table de 11 points par octave ; mesurée par assistant, persistée | D-006, D-027 |
| brochage | table unique et réservation des broches dans `board.rs` (crate `oc-board`) (`split` + groupes par signal, test `xtask/tests/pin_rule.rs`), dérivée de `OC_gpio.cpp` ; pull-up 22 kΩ + hystérésis sur les entrées numériques | D-007 |
| exécution | boucle coopérative 1 kHz pour le contrôle (entrées, applets, dessin, USB) ; à côté, le chemin audio en interruption (B de D-023, D-033) ; rendu tous les 20 ticks (≈ 50 Hz) ; option C+ : fronts des triggers capturés par les GPIO ; A (ISR 16 kHz) en suite | D-008, D-023, D-033 |
| écran | framebuffer 1 024 octets dans l'ordre du contrôleur ; pilote `ssd130x` maison ; SH1106 par défaut, `ssd1306` / `ssd1309` en features ; trame remise à l'interruption audio, envoyée par tronçons (`FrameStream`) | D-009, D-033 |
| bus SPI | DAC8565 + OLED sur LPSPI4, possédé par le chemin temps réel (DAC par DMA, OLED par tronçons entre deux rafales) ; `DAC_CS` en PCS0 matériel, OLED sur PCS3 (sans broche) avec CS en GPIO ; 22 MHz pour les deux, OLED à 8 MHz en feature `oled-spi-8mhz` | D-010, D-033 |
| diagnostic | aucun UART ; USB CDC sondé, deux ports (journal texte, sonde binaire) ; LED de démarrage avant la prise du SPI | D-011, D-029 |
| harnais | simulation native ; Renode non fait | D-012 |
| simulateur | TUI ratatui (crossterm), horloge virtuelle, scénarios `.scn` + écrans `.screen` (`UPDATE_SCREENS=1`) | D-013 |
| tests | tout sur l'hôte, `oc-firmware` sans tests, bus simulés, proptest, criterion compilé en CI, niveau 9 manuel | D-014 |
| VCV Rack | `staticlib` + ABI C défensive (`catch_unwind`, `cbindgen`), coquille C++, tick décimé à 1 kHz, voix jouée à la cadence de Rack (`oc_engine_audio`), aucun état de câble, encodeurs sans fin, slug `Alambic` | D-015 |
| flash | `cargo xtask` seul point d'entrée ; porte de validation (`oc-image`, partagée avec le navigateur), redémarrage du module à 134 bauds, puis `teensy_loader_cli`, sans détection USB | D-016 |
| CI | GitHub Actions ; fmt, clippy pedantic hôte + ARM, tests Linux (macOS à la demande), image firmware, bancs compilés, `flash --dry-run` ; toolchain épinglée **1.100.0** = MSRV | D-017 |
| profil | release LTO fat, `opt-level = "s"` par défaut (`3` pour les crates justifiées, D-038), `overflow-checks = true` ; panique → SOS sur la LED, message mis en file du journal USB mais jamais envoyé | D-018 |
| entrées | anti-rebond 3 échantillons (boutons) ; triggers sans filtre, fronts captés par le détecteur des GPIO (lu à chaque tick) ; activité CV par crête-à-crête (256 éch., 40 mV), aucune présence de câble sur aucun backend | D-019 |
| démarrage | écran 1,5 s, sorties à 0 V, rendu et envoyé entier à chaque tick ; identifiant de build (D-025), gestes de démarrage (D-026) | D-020 |
| applets | `AppHost` : quatre emplacements, `-` dans un vide (D-046, D-054), menu par accord haut + bas, en deux colonnes (`-` en tête, puis les catégories `TOOLS`, `TRIGGERS`, `SOUND`, `SEQUENCE` à gauche, leurs apps à droite ; encodeur gauche : catégorie, droit : app, clic droit : lancer), haut / bas au panneau (court : instance voisine ; long de `up` : routage, 1 s ; long de `down` : réglages globaux, D-054) ; `DIAGNOSTIC`, `SCOPE`, `GFX DEMO`, `RATCHET`, `TONE`, `SUPERSAW`, `-`, `MELODY`, `ACIDITY`, `RHYTHM`, `NOTES`, `ENTROPIC`, `RECORDER` ; trait `App` et registre (`&dyn App`), modèle de paramètres, d'observables et d'actions partagé par le panneau, la sonde (protocole 14, assignations des CV et emplacements compris, D-045, D-046, D-056) et le simulateur ; écran et navigation propres à chaque app | D-021, D-030, D-032, D-033, D-037, D-043, D-047, D-051 |
| licence | `MIT OR Apache-2.0` (workspace) | D-022 |
| présence d'entrée | déduite dans `oc-core` (activité récente + maintien) : CV 50 mV / 300 ms, trigger verrou ou horloge 2 s ; jamais fournie par un backend ; seule `DIAGNOSTIC` s'en sert | D-024 |
| identifiant de build | hash court + `-dirty` sous la version, écran de démarrage des trois backends ; version et hash dans le titre de `SETUP` et dans l'identité de la sonde ; calculé par `oc-buildinfo` (vergen-gix, sans binaire `git`), jamais dans `oc-core` | D-025 |
| réglages système | écran `oc-core` hors applets ; gestes au démarrage (encodeur gauche ⇒ calibration, `up` + `down` ⇒ secours) et `SETUP` par la page des réglages globaux (D-054), les applets jouant derrière (seul l'assistant de calibration tient les sorties) ; interaction de Phazerville | D-026 |
| persistance | `postcard` + `sequential-storage` sur `embedded-storage-async` ; flash Teensy 4.0 par l'API ROM (`unsafe` confiné), réglages et patchs (D-060) en deux régions ; fichier (sim) ; JSON du patch (Rack) ; `Settings` format 5 seul | D-028, D-060 |
| sonde live | profilage dans `oc-core` (DWT sur le module), second port USB CDC binaire `postcard` COBS, crates `oc-protocol` et `oc-probe`, toujours compilée ; un seul port encadré si l'USB MIDI arrive | D-029 |
| graphisme | `oc_core::gfx` : bases en octets entiers, contrôles, courbes, motifs, pictogrammes ; trigonométrie entière ; applet de démo dans le menu ; `embedded-graphics` pour les tests seulement | D-030 |
| outils web | page statique Chromium : sonde par Web Serial, flash par WebHID depuis l'ELF validé ou un HEX (vérification réduite) ; module d'un autre protocole redémarré à 134 bauds ; cœur wasm sans E/S (`oc-image`, `oc-halfkay`, `oc-web`), `cargo xtask web` ; essayé sur le module (sonde et flash) | D-031 |
| applet Ratchet | `THRU` (A) copie l'horloge (`CLOCK`, TR1), `BURST` (B) la rafale ; nombre ou gate, `SHAPE` signé (accélère / ralentit), placement `FIRST` ou `SPAN`, `PROB`, `PASSTHRU`, `SYNC` sur le tempo de l'horloge ; rafale à la main au clic gauche ; triggers 5 V / 5 ms ; entrée par réglage dans un sous-menu : `SCALE`, `SHIFT`, `MIN` / `MAX`, effet `SET` / `ADD` / `MUL` | D-032, D-035 |
| modulation par une entrée CV | `oc_core::modulation` partagé entre applets : `Assign` (entrée : prise ou port, `SCALE`, `SHIFT`, `MIN` / `MAX`, effet), `AssignEditor` + `Param`, `Rate` ; assignations dans la réserve de l'hôte (D-056), l'applet ne garde que son `AssignMenu` ; l'applet fournit la plage `SET` de chaque paramètre et applique l'effet | D-036 |
| publication | à chaque étiquette `v*` : release GitHub avec les images du firmware (ELF et HEX SH1106, HEX SSD1306 / SSD1309, SHA-256) ; page web sur GitHub Pages | D-034 |
| chemin audio | **47 619 Hz** (PERCLK / 21 ; 48 kHz impossible, quartz de GPT2 muet) ; le canal 0 du PIT déclenche le DMA qui écrit les quatre voies du DAC à chaque période (instant fixé par le matériel) ; `DAC_CS` en PCS0 matériel, DAC à 22 MHz (plafond 25 MHz en 3,3 V) ; l'interruption de fin de copie du DMA calcule l'échantillon et cède des tronçons à l'OLED, celle de LPSPI4 relève son CS ; voix séparée du contrôle, préparée dans la boucle (`Setup`), copiée par l'interruption ; générateurs (`Generator`) composés dans `apps/sound.rs`, aiguillage statique, `audio` ne nomme aucune applet ; applet `TONE` | D-033, D-040, D-044 |
| rendu audio | un échantillon par période, calculé dans l'interruption de fin de copie du DMA, deux emplacements d'avance (≈ 60 µs) ; pas de blocs tant que `voice` reste loin de la moitié de la période ; rendu par échantillon seul dans `oc-core` (`Voice::next_sample`, `Voices::next_sample`), joué par chaque backend | D-042 |
| assignation des CV | une entrée par paramètre assignable, nommée par l'index du paramètre (son rang parmi les `assignable`) ; depuis D-056, gardées par l'hôte dans une réserve commune (`AssignPool`, une entrée par assignation différente de `NONE`, refus quand elle est pleine), les applets n'en voyant que leur part (`Assignments`) et ne gardant que leur sous-menu (`AssignMenu`) ; `assign_sweep` au trait, `assign` / `set_assign` sur `AppHost` ; sonde : `GetAssign`, `SetAssign` (protocole 8), CLI `cargo probe assign`, `CENTER` côté hôte (CLI et page, même `Assign::center`) ; un seul sous-panneau web | D-045, D-056 |
| applets simultanées | `MAX_INSTANCES` = 4 emplacements toujours occupés, `NOTHING` (`-` depuis D-054) dans un vide (révision du 2026-11-25), `AppId` = espèce ; ports de sortie routés vers `A` à `D` sans recouvrement, ou désactivés ; carte d'entrées par instance, partant de la source déclarée par chaque port, `OFF` lu selon sa normalisation (bas, haut, ou la source d'un autre port, révision du 2026-12-04) ; une `Voice` et un `Setup` par instance ; focus au panneau (`up` / `down` court), page de routage (appui long de `up` ; celui de `down` ouvre les réglages globaux, D-054 ; un pictogramme du signal par ligne, révision du 2026-12-06), indicateur ; la sonde par emplacement (protocole 10, aujourd'hui 14) | D-046 |
| applet Supersaw | sept scies PolyBLEP en `f32` (phases entières), désaccord et mix de Szabo, passe-haut sur la fondamentale ; DSP dans `oc_dsp::supersaw`, générateur `SupersawGenerator`, un banc par instance partagé par les ports `L/MONO`, `R/MONO` (mono ou stéréo) et `SUB` (sub-octave) ; entrées assignables par `oc_core::modulation` sauf `STEREO`, CV1 en V/oct sur `NOTE` au démarrage ; ×4 non nécessaire (repliement mesuré) ; de la scie à l'impulsion (`SHAPE`, `WIDTH`) ; scies descendantes, `LEVEL` à 3 V au plus | D-037, D-039, D-044 |
| applet Melody | jusqu'à 32 pas, chacun une place dans une fenêtre projetée à la sortie, en direct et monotone : `SPREAD` (largeur, 0–48 dt), `CENTER` (position autour de la tonique, ±100 %), `BIAS` (courbe à bornes fixes, ±100 %), puis `TRANSPOSE` et quantification dans `KEY` (tonique, gamme ; `FREE` au cent, sans tonique), `OCTAVE` ; `TR1` horloge, `TR2` reset armé (ports routables) ; remplacement au passage avec `CHANGE` (place uniforme, `JUMP NO REP`, ou marche `JUMP` en degrés), `REROLL` ; rythme qui boucle, tiré à part (`DENSITY` en direct, `LEGATO`, `R CHANGE`, `R REROLL`), note tenue sur un silence ; ports `NOTE`, `CH1`, `CH2`, `GATE` (accord de deux tons empilés, `CHORD`, inversion ↓ / – / ↑) ; aucune entrée au démarrage ; niveaux tenus ; quatre pages, `KEY` et `CHORD` à deux champs ; catégorie `SEQUENCE`, `AppId` 7 | D-047 |
| routage interne | une assignation lit une prise ou un port CV d'une autre instance (`Source::Jack` / `Lane`) ; ports `Cv` / `Audio`, seuls les premiers proposés ; niveau publié (avant calibration, sans la sonde), lu au tick en cours si la source est déjà mise à jour : emplacements dans l'ordre des liens, un cycle coupé d'abord sur une assignation, sinon vers l'emplacement le plus bas (révision du 2026-12-05) ; l'app elle-même sautée ; un port assigne strictement (comme `SET`, sans mise en forme, valeur du panneau masquée) `=1:NOTE` à l'écran, `1:NOTE` au sous-menu, à la sonde et dans la page (révision du 2026-11-27) ; ports d'entrée (horloge, CV) branchés aussi sur un port interne, un trigger haut dès 1 V, ou sur `OFF` (CV à 0 V, trigger à son repos déclaré, `Rest`, D-046) ; protocole 11 | D-048 |
| freeze du panneau | appui long de l'encodeur droit : le panneau édite une copie de l'app au focus, qui joue sans changement (titre inversé) ; relâchement du prochain appui long : valeurs (par `set`), assignations changées (surcouche de la réserve, D-056) et `App::adopt` (sélection, sous-menu, pas de `MELODY`) ; clic droit au relâchement d'un appui court ; focus, menu et routage bloqués ; pas dans l'éditeur de pas ; l'app figée ne tire plus au hasard (`App::hold_draws` : `NOTES`, `RHYTHM`) | D-049 |
| patch dans un fichier | TOML par noms (`format = 1`, `[[slot]]` avec `outputs`, `inputs`, `params`, `assigns`, `state`), valeurs écrites comme la sonde ; `cargo probe save` / `load` ; chargement : tout remplacé, sorties coupées puis routées, réglages deux fois, entrées et assignations après, état propre, focus ; jamais la calibration ; état propre d'une app par `postcard` (256 octets au plus), protocole 12 | D-050 |
| applet Acidity | `ACIDITY` (module `acidity`, ex-`ACID`) ; voix façon TB-303, générateur `Acidity` (D-044) : scie PolyBLEP en fondu vers la pulse (`SHAPE`, `WIDTH`, ceux de `SUPERSAW`, D-052), diode ladder de Zavalishin en TPT (Thomas, `tanh` d'entrée, `k` jusqu'à 17), `CUTOFF` au pic de 50 Hz à 10 kHz, enveloppe du filtre (`ENV MOD`, `DECAY`, la plus courte sous accent), VCA, *accent sweep*, `DRIVE` ; fronts par le compteur `strike` ; glissé RC par `SLIDE` ou gate tenue (`LEGATO`), tie par la gate tenue ; ports d'entrée `GATE` (`OPEN` à `OFF`), `STRIKE` (suit `GATE` à `OFF`), `ACC`, `SLIDE`, de sortie `OUT`, `ENV` (audio) ; `VCA DECAY` de 0,1 à 3 s ou `HOLD` ; trois pages de quatre et une quatrième, sous elles la trace de `ENV` (l'enveloppe de la voix à 1 kHz, `FilterEnvelope`), un visage et les voyants ; catégorie `SOUND`, `AppId` 8 | D-051 |
| réglages communs | `oc_core::apps::common` : `NOTE`, `LEVEL`, les quantités de 0 à 100 %, `SHAPE` et `WIDTH` définis une fois (spec, `Rate`, affichage, dessin de la forme d'onde) pour `TONE`, `SUPERSAW`, `ACIDITY`, `ENTROPIC` ; marques de fenêtre (`marks`) et pas de séquence (`steps`) pour `MELODY`, `NOTES`, `RHYTHM`, `RECORDER` ; toute entrée passe par `Rate` ; `ParamSpec::turned` pour l'encodeur, accéléré (D-059) ; est partagé, pour `cargo xtask size`, tout module sans type qui implémente `App` | D-052 |
| CV lue sur un trigger | triggers lus avant les CV dans la boucle du firmware, les CV converties en continu (D-055) ; un délai global de 0 à 31 ms (`TRIG DLY` de `SETUP`, par pas d'un tick, `Settings::trigger_delay_micros`, en temps depuis D-055 ; 0 dans le cœur, 1 ms sur le module), sur tout port d'entrée trigger, prise ou interne, registre d'un `u64` par voie et par instance (63 ticks au plus) | D-053 |
| réglages globaux | appui long de `down` : page `GLOBAL` (`PATCH SAVE/LOAD`, `PATCH RESET`, `SETUP`, `CALIBRATE`, `EXIT`) ; clic de l'encodeur gauche là où il choisit une ligne sans valeur à régler (révision du 2026-12-06) ; `SETUP` hors du menu ; `NOTHING` devient `-` partout, en tête du menu (`Category::Empty`), sans titre | D-054 |
| entrées CV sans attente | PIT (canal 1, lancé avant la remise du PIT à `oc-realtime`) → XBAR → ADC_ETC : chaîne de quatre conversions relancée par le matériel, durée mesurée au démarrage (période = durée + ¼), résultats lus par la boucle dans les registres, repli sur une chaîne logicielle si le matériel ne suit pas ; aucune attente, l'appariement front / CV tenu par `TRIG DLY`, gardé en µs et affiché en ms (pas d'un tick, valeur appliquée affichée), 0 dans le cœur, 1 ms sur le module, signe à 0 ; `adc_age` dans `cargo probe stats`, protocole 13 ; `unsafe` dans `adc_chain.rs` ; horloge d'ADC plus rapide à mesurer | D-055 |
| budget mémoire | disposition de `teensy4-bsp`, reprise dans le `build.rs` d'`oc-firmware` (sans la feature `rt`) : code en ITCM, bancs 8 / 8 (256 + 256 Kio) depuis les patchs (révision du 2026-12-05, 6 / 10 avant) ; coût d'une applet par différence de `xtask size`, estimé à chaque `size` par ses symboles (`xtask::applet_size`) ; budgets lus dans l'ELF (`__flexram_config`), alerte sous 16 Kio d'ITCM libres ; profil `release` en `opt-level = "s"` par défaut, `3` pour `oc-dsp` (DSP), `oc-realtime` (interruption, chemin par échantillon) et `oc-vcv-ffi`, le firmware en `s`, justifié dans `Cargo.toml` ; ITCM à court : bancs repartagés, puis code en flash ; arena dans `oc-core`, réalisée pour `RECORDER` : 256 Kio en `.uninit` (OCRAM), prêtée au tick (`Engine::tick_with`), bail unique tenu par `AppHost` (D-062) ; tampons du DMA en DTCM ; profondeur de la pile estimée par `cargo xtask size`, appels `dyn App` compris (`stack-depth` : `FAIL` au-delà de `.stack`, `warn` sous 2 Kio) ; moteur construit sans applet, démarré une fois dans sa `static` | D-038 |
| applet neuve | sa constante (`blank`, une constante de l'`Instance` entière, étiquette comprise) écrite en place puis démarrée (`App::start`, obligatoire) par `apps::fresh` seul, qui tient le jeton `Blank` ; une constante n'en sort que comme `Unstarted` (par valeur) ou sous un garde `UnstartedIn` qui la démarre à sa destruction (sur place), `mem::forget` interdit ; `new()` rend une applet prête ; `Generator::START` constant | D-057 |
| accélération des encodeurs | mesurée dans le cœur (`acceleration::Pace`, intervalle entre crans lissé sur deux) : gain 1 au-delà de 50 ms par cran, au premier cran depuis le repos ou à rebours, sinon `1 + force × (50 ms − t) / t` ; appliquée par l'applet aux seuls nombres (`Turn::over`, plafond `valeurs / 16`), jamais aux listes de noms ; encodeur droit seulement, `SETUP` sans gain ; `ENC ACCEL` `OFF` / 1–4, 2 par défaut ; `Settings` format 4, puis 5 seul (D-060) | D-059 |
| enregistreur de CV | `RECORDER` : une ou deux voies CV ou gate (`n KIND`, seuil 1 V) dans l'arena, `RATE` 1 kHz à 100 Hz (≈ 65 s en deux voies à 1 kHz), quatre lignes de réglages par page ; gates `REC` / `PLAY`, `RESET`, `TRANSPORT` au panneau ; `APPEND` / `OVERWRITE` ; `SPEED` libre ou `CLOCK` (période enregistrée / actuelle × `RATIO`), `SAMPLE CLOCK`, `LOOP` / `ONCE` ; aperçu min / max par colonne en fin d'arena ; plage utile à l'encodeur gauche ; hors du patch | D-062 |
| patchs sur le module | huit emplacements dans les 11 secteurs au-dessus des réglages (`0x601F_4000`), carte `sequential-storage` ; applets, réglages et ports repérés par le FNV-1a de leur nom ; flux de valeurs `postcard`, jamais une structure entière sur la pile ; page `PATCHES` (`SAVE`, `LOAD`, `DEL`, `RENAME`, `SURE?` avant d'écraser ou d'effacer), éditeur de nom de dix symboles ; le dernier chargé ou sauvé rechargé au démarrage, `START APP` retiré (`Settings` format 5 seul) ; fichier (sim), banque dans le JSON (Rack) | D-060 |
| applet `ENTROPIC` | générateur `Entropic` (D-044), DSP `oc_dsp::entropic` en `f32` aux phases entières ; port audio `OUT` et port `Cv` `RANDOM` (0–5 V à `RND RATE` ou à chaque `TRIG`, lisible par le routage interne) ; `ALGO` parmi dix-sept (dix programmes, `GRIT`, `COLOR` à pente continue et échantillonnage, `BAND`, `METAL`, `CHAOS`, `VELVET`, `BYTE`), réglages contextuels sous lui ; filtre TPT (`OFF` au départ, `LP` / `BP` / `HP`) et `CRUSH` ; enveloppe `TRIG` / `DECAY`, `LEVEL`, `LOOP` ; trois pages de quatre lignes au plus ; nombres assignables, aucune entrée assignée au départ ; illustration : copie de la voie à 48 kHz, 32 échantillons par tick, spectre en vingt bandes et histogramme, 24 px ; catégorie `SOUND`, `AppId` 11 | D-061 |
| `NOTES` et `RHYTHM` | les hauteurs de `MELODY` (`NOTES`, ports `NOTE`, `CH1`, `CH2`, `GATE` en écho de l'entrée `GATE`, qui suit `CLOCK` à `OFF`) et son rythme redistribué par groupe (`RHYTHM`, ports `TRIG`, `GATE`, `ACCENT`, `LOOP` ; impulsions de 1 ms, pas à moins de 2 ms absorbés) séparés et liés par le routage interne ; `MELODY` gardée telle que sur `master` pour comparer ; catégorie `SEQUENCE`, `AppId` 9 et 10 | D-058 |
| applets | un répertoire par applet (`apps/<nom>/`, `mod.rs`, guide `README.md`), `-` compris ; guide mis à jour avec le comportement, test de présence ; glossaire partagé `docs/GLOSSARY.md` | D-063 |
