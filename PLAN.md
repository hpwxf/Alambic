# Plan : `Alambic`, firmware Rust pour Ornament & Crime (Teensy 4.0)

> Plan exécuté étape par étape, un commit par lot ; chaque lot part de ses tests d'acceptation et est relu par un
> contexte neuf avant d'être clos, et l'utilisateur relit entre les étapes (`AGENTS.md`). **Règle pour l'exécutant** :
> ne jamais passer à l'étape suivante tant que tous les critères d'acceptation de l'étape en cours ne tiennent pas :
> leur test passe, ou leur vérification (niveau 9 de `TESTING.md` sur le module) est consignée dans le fichier
> d'avancement.

## Carte des documents

Ce fichier est le point d'entrée, volontairement court : une ligne par étape et les lots en attente. Le reste vit à
côté, pour qu'une session ne recharge que ce dont elle a besoin (journal/D-001).

| Document | Contenu |
|---|---|
| `journal/` | ADR, une par décision d'architecture ; `README.md` : format, et **l'index des décisions en vigueur**, seule liste des décisions actées |
| `docs/plan/roadmap.md` | étapes à venir, questions ouvertes |
| `docs/plan/avancement/etape-N.md` | une étape : bilan, lots faits (versés dès qu'ils sont faits), mesures, réserves ; `rapport-etape-7-chemin-audio.md`, le récit détaillé de l'étape 7 |
| `docs/plan/avancement/` (autres fichiers) | hors étape : `nettoyage-audio`, `pile-38`, `budget-memoire`, `entrees-issue-42`, `sonde-patchs`, `caches`, `economiseur`, `geste-encodeurs` |
| `docs/plan/etape-N-*.md` | plan d'une étape en cours, retiré à sa clôture (en cours : 24, `etape-24-simulateur-web.md` ; 26, `etape-26-catalyst.md` ; 27, `etape-27-mortar.md` ; 28, `etape-28-sources-partagees.md` ; le dernier retiré : 25) |
| `.junie/plans/oc-rust-firmware-foundation.md` | plan de l'étape 0 |
| `docs/hardware.md`, `docs/audio/` | le matériel du module et ses mesures ; étude audio (base de D-023) |
| `docs/screensaver/` | les calculs de l'économiseur expliqués, avec schémas, démo et prototype Python (D-070) |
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
| **14** — `MELODY` (2026-11-26 → 12-06) | ✅ mélodies aléatoires contrôlables, rythme qui boucle, éditeur pas à pas | [etape-14](docs/plan/avancement/etape-14.md) |
| **15** — routage interne (2026-11-27 → 12-07) | ✅ sorties CV d'une app en entrée d'une autre, protocole 11, sonde fiabilisée | [etape-15](docs/plan/avancement/etape-15.md) |
| **16** — freeze du panneau (2026-11-27 → 12-06) | ✅ édition d'une copie de l'app, publiée au second appui long ; retiré à l'étape 28 | [etape-16](docs/plan/avancement/etape-16.md) |
| **17** — patch dans un fichier (2026-11-27 → 12-06) | ✅ `cargo probe save` / `load`, TOML lisible par noms | [etape-17](docs/plan/avancement/etape-17.md) |
| **18** — `ACIDITY` (2026-12-03) | ✅ voix façon TB-303, diode ladder ZDF | [etape-18](docs/plan/avancement/etape-18.md) |
| **19** — patchs sur le module (2026-12-05 → 12-06) | ✅ huit patchs en flash, `PATCH RESET`, `CALIBRATE` dans `GLOBAL`, `-` par défaut | [etape-19](docs/plan/avancement/etape-19.md) |
| **20** — `ENTROPIC` (2026-12-06) | ✅ bruits filtrés à la Noise Plethora | [etape-20](docs/plan/avancement/etape-20.md) |
| **21** — `RECORDER` (2026-12-06) | ✅ enregistreur de CV, arena de 256 Kio en OCRAM | [etape-21](docs/plan/avancement/etape-21.md) |
| **22** — journal en anglais, guides des applets (2026-12-06) | ✅ ADR au nouveau format, un guide par applet | [etape-22](docs/plan/avancement/etape-22.md) |
| **23** — `NOTES` et `RHYTHM` (2026-12-05 → 12-06) | ✅ `MELODY` en deux applets liées, les trois gardées | [etape-23](docs/plan/avancement/etape-23.md) |
| **24** — simulateur dans le navigateur, avec le son (2026-12-06 →) | ⏳ `oc-sim` dans un `AudioWorklet`, sorties jouées par Web Audio, page `/sim/`, démos ; **0.8.0** (avec les étapes 14 à 23) | [etape-24](docs/plan/avancement/etape-24.md) |
| **25** — `CONTOUR` (2026-12-12 → 12-13) | ✅ générateur d'enveloppes multi-modèles (9 modèles) et modulateur CV, catégorie `MODULATION`, FlexRAM 10 / 6 | [etape-25](docs/plan/avancement/etape-25.md) |
| **26** — `CATALYST` (2026-12-15 →) | ⏳ quatre voies de triggers tirées d'un motif, accents, dans le style du Multi Repetitor | [etape-26](docs/plan/avancement/etape-26.md) |
| **27** — `MORTAR` (2026-12-16 →) | ⏳ applet de percussion, une voix par instance, la grosse caisse en neuf modèles | [etape-27](docs/plan/avancement/etape-27.md) |
| **28** — sources partagées (2026-12-19 →) | ⏳ horloge globale `CLK`, cases `G1`–`G8` (nombre, LFO, enveloppe, S&H, VCA) lues par toute entrée, ports mis en forme, une app qui se lit elle-même | [etape-28](docs/plan/avancement/etape-28.md) |

## Lots en attente

Seuls les lots pas encore faits ; les autres sont dans le fichier d'avancement de leur étape.

### Étape 24 — simulateur dans le navigateur, avec le son (D-064)

Fusionnée (PR #69), publiée en 0.8.0. Plan : [etape-24-simulateur-web.md](docs/plan/etape-24-simulateur-web.md).

Lots 24a–24e faits, essayés par l'utilisateur dans Chrome et Safari, tout bon
([etape-24.md](docs/plan/avancement/etape-24.md)). Reste :

* essai dans Firefox ;
* fichiers exportés relus par `cargo sim run --settings … --patches …`.

### Étape 26 — `CATALYST` (D-068)

Plan : [etape-26-catalyst.md](docs/plan/etape-26-catalyst.md).

Lots 26a–26k faits, revue en contexte neuf comprise, puis `PRODUCT`, `MOTHER` à 30 motifs, leurs noms à l'écran, leur catalogue et le *Back* du panneau des guides ([etape-26.md](docs/plan/avancement/etape-26.md)). Reste :

* 26l — essai sur le module (`TESTING.md` 9.3s), clôture.

### Étape 27 — `MORTAR` (D-072)

Plan : [etape-27-mortar.md](docs/plan/etape-27-mortar.md).

* 27e — essai sur le module, clôture.

Faits (27a–27d, 27f) : [avancement](docs/plan/avancement/etape-27.md).

Les décisions actées sont listées par [l'index du journal](journal/README.md#index).

### Étape 28 — sources partagées (D-074)

Plan : [etape-28-sources-partagees.md](docs/plan/etape-28-sources-partagees.md).

* 28g — essai sur le module (`TESTING.md` 9.3v, la page de modulation : 9.3c, l'appui long de l'encodeur droit : 9.3k, les gestes : 9.3o, 9.5 étape 6, 9.5b, et les sorties de `WEAVE` et `CATALYST` : 9.3n, 9.3s), clôture.

Faits (28a à 28f, 28h à 28z, 28aa à 28af, 28g pour ce qui se fait sans le module) : [avancement](docs/plan/avancement/etape-28.md).
