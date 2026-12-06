# Plan : `Alambic`, firmware Rust pour Ornament & Crime (Teensy 4.0)

> Plan destiné à être exécuté étape par étape (une session par lot, relecture entre les étapes).
> **Règle pour l'exécutant** : ne jamais passer à l'étape suivante tant que tous les critères d'acceptation de
> l'étape en cours ne sont pas satisfaits ET rapportés avec la sortie des commandes.

## Carte des documents

Ce fichier est le point d'entrée, volontairement court : une ligne par étape et les lots en attente. Le reste vit à
côté, pour qu'une session ne recharge que ce dont elle a besoin (journal/D-001).

| Document | Contenu |
|---|---|
| `journal/` | ADR, une par décision d'architecture ; `README.md` : format, et **l'index des décisions en vigueur**, seule liste des décisions actées |
| `docs/plan/roadmap.md` | étapes passées et à venir, questions ouvertes |
| `docs/plan/avancement/etape-N.md` | une étape : bilan, lots faits (versés dès qu'ils sont faits), mesures, réserves |
| `docs/plan/avancement/` (autres fichiers) | hors étape : `nettoyage-audio`, `pile-38`, `budget-memoire`, `entrees-issue-42` |
| `docs/plan/etape-N-*.md` | plan d'une étape (3b, 3c, 4 à 8, 12 à 15, 18, 20 à 22) ; `rapport-etape-7-chemin-audio.md`, le récit détaillé de l'étape 7 |
| `docs/plan/seance-module-2026-12.md` | essais sur le module en attente |
| `docs/plan/revue-decisions-2026-11-16.md`, `panique-persistante.md`, `etape-3-plan-a-isr-16khz.md` | revue des décisions reconstruites ; préparé, non décidé (D-018) ; plan A de D-023, non adopté |
| `.junie/plans/oc-rust-firmware-foundation.md` | plan de l'étape 0 |
| `docs/hardware.md`, `docs/audio/` | le matériel du module et ses mesures ; étude audio (base de D-023) |
| `AGENTS.md`, `docs/agents/`, `TESTING.md`, `crates/oc-firmware/MEMORY.md`, `README.md` | en anglais : règles des agents et annexes, protocole de test, carte mémoire, usage |

## Contexte

Firmware Rust pour le module Eurorack **Ornament & Crime** (fabrication TLM Audio, Teensy 4.0 / i.MX RT1062,
Cortex-M7 à 600 MHz). L'objectif posé à l'étape 0 n'est pas la richesse musicale mais une **fondation d'ingénierie
vérifiable** : firmware croisé, simulateur natif, module VCV Rack 2 et flash sûr, tous sur un même cœur
comportemental (`oc-core`, D-002). Les applets musicaux sont la suite.

## État d'avancement

Le bilan complet de chaque étape est en tête de son fichier d'avancement.

| Étape | En une ligne | Avancement |
|---|---|---|
| **0** — fondation (2026-08-01) | ✅ workspace, chaîne croisée, `oc-core`, simulateur, firmware, flash sûr, module VCV | [etape-0](docs/plan/avancement/etape-0.md) |
| **1** — mise en route sur le module (2026-08-02) | ✅ écran, encodeurs, boutons, journal USB, écran de démarrage | [etape-1](docs/plan/avancement/etape-1.md) |
| **2** — plusieurs applets (2026-08-19 → 09-05) | ✅ menu par accord haut + bas, `SCOPE`, module Rack `Alambic` | [etape-2](docs/plan/avancement/etape-2.md) |
| **3** — assainissement, sonde, cadence (2026-11-16 → 11-17) | ✅ sonde `oc-probe`, niveau 9, cadence C+ (D-023) | [etape-3](docs/plan/avancement/etape-3.md) |
| **4** — réglages système, calibration (2026-11-16) | ✅ `SETUP`, assistant de calibration, réglages en flash ; **0.3.0** | [etape-4](docs/plan/avancement/etape-4.md) |
| **5** — primitives graphiques (2026-11-17) | ✅ texte par colonnes, `oc_core::gfx`, `GFX DEMO` ; **0.4.0** | [etape-5](docs/plan/avancement/etape-5.md) |
| **6** — `RATCHET` (2026-11-17 → 11-24) | ✅ rafales de triggers, sous-menu d'assignation des CV | [etape-6](docs/plan/avancement/etape-6.md) |
| **7** — chemin audio (2026-11-17 → 11-18) | ✅ DAC par DMA à 47 619 Hz, `TONE` ; **0.5.0** | [etape-7](docs/plan/avancement/etape-7.md) |
| **8** — `SUPERSAW` (2026-11-18) | ✅ sept scies PolyBLEP, repliement mesuré ; **0.6.0** | [etape-8](docs/plan/avancement/etape-8.md) |
| **9** — le supersaw en `f32` (2026-11-19 → 11-21) | ✅ banc `f32` adopté, plus rapide et aussi précis | [etape-9](docs/plan/avancement/etape-9.md) |
| **10** — trait `App`, modèle de paramètres (2026-11-20 → 11-24) | ✅ registre, paramètres, sonde et page *Apps* | [etape-10](docs/plan/avancement/etape-10.md) |
| **11** — générateurs audio (2026-11-21) | ✅ trait `Generator`, chaque backend joue sa voix | [etape-11](docs/plan/avancement/etape-11.md) |
| **12** — assignation des CV par la sonde (2026-11-22 → 11-24) | ✅ assignations au trait `App`, protocole 8, sous-panneau de la page | [etape-12](docs/plan/avancement/etape-12.md) |
| **13** — plusieurs applets à la fois (2026-11-24 → 11-25) | ✅ quatre emplacements, page de routage ; **0.7.0** | [etape-13](docs/plan/avancement/etape-13.md) |
| **14** — `MELODY` (2026-11-26 →) | ⏳ essai sur le module | [etape-14](docs/plan/avancement/etape-14.md) |
| **15** — routage interne (2026-11-27 →) | ⏳ 15k et 15l à essayer | [etape-15](docs/plan/avancement/etape-15.md) |
| **16** — freeze du panneau (2026-11-27 → 12-06) | ✅ édition d'une copie de l'app, publiée au second appui long | [etape-16](docs/plan/avancement/etape-16.md) |
| **17** — patch dans un fichier (2026-11-27 →) | ⏳ essai sur le module | [etape-17](docs/plan/avancement/etape-17.md) |
| **18** — `ACID` (2026-12-03) | ✅ voix façon TB-303, diode ladder ZDF | [etape-18](docs/plan/avancement/etape-18.md) |
| **19** — patchs sur le module (2026-12-05 →) | ⏳ 19g, 19h, 19l à essayer | [etape-19](docs/plan/avancement/etape-19.md) |
| **20** — `ENTROPIC` (2026-12-06) | ✅ bruits filtrés à la Noise Plethora | [etape-20](docs/plan/avancement/etape-20.md) |
| **21** — `RECORDER` (2026-12-06) | ✅ enregistreur de CV, arena de 256 Kio en OCRAM | [etape-21](docs/plan/avancement/etape-21.md) |
| **22** — journal en anglais, guides des applets (2026-12-06) | ✅ ADR au nouveau format, un guide par applet | [etape-22](docs/plan/avancement/etape-22.md) |
| **23** — `NOTES` et `RHYTHM` (2026-12-05 → 12-06) | ✅ `MELODY` en deux applets liées, les trois gardées | [etape-23](docs/plan/avancement/etape-23.md) |

## Lots en attente

Seuls les lots pas encore faits ; les autres sont dans le fichier d'avancement de leur étape. Les essais sur le module
sont regroupés dans [seance-module-2026-12.md](docs/plan/seance-module-2026-12.md).

| Lot | Contenu | État |
|---|---|---|
| 14f | `MELODY` : docs, mesures, essai sur le module (TESTING 9.3i) | ⏳ module |
| 15k | sonde : aucune réponse perdue (D-029 R8) ; capture et liste *Apps* à refaire avec un flux en cours | ⏳ module |
| 15l | pictos du routage dans la page web | ⏳ page |
| 17b | fichier de patch, `cargo probe save` / `load` (TESTING 9.3l) | ⏳ module |
| 19g | `CALIBRATE` dans la page `GLOBAL`, l'assistant ouvert sur les réglages en vigueur | ⏳ module |
| 19h | `PATCH RESET` sur la page `GLOBAL` (TESTING 9.3o, point 7) | ⏳ module |
| 19l | `-` par défaut partout (D-060 R5) : démarrage sans patch, `PATCH RESET`, réinitialisation | ⏳ module |

Les décisions actées sont listées par [l'index du journal](journal/README.md#index).
