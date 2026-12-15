# Étape 24 — simulateur dans le navigateur, avec le son (D-064)

## Objectif

Le simulateur du terminal (D-013) fait tourner le vrai moteur mais ne joue rien : ses sorties sont jouées une fois
par tick, à 1 kHz. Seul le module Rack rend l'audio au taux d'échantillonnage, et il n'a pas été écouté. Cette étape
donne un simulateur équivalent dans le navigateur, qui **joue réellement** les sorties A–D par Web Audio, publié sur
GitHub Pages à côté de la sonde (`/sim/`).

## Choix arrêtés avec l'utilisateur (2026-12-06)

* page sœur dans `dist/web/sim/`, construite par `cargo xtask web`, publiée avec la sonde (D-034) ;
* entrées : curseurs CV et boutons TR comme la TUI, **et** générateurs intégrés (LFO par entrée CV, horloge par
  entrée trigger) ;
* persistance : images de flash en `localStorage`, export / import aux formats de `cargo sim run --settings` et
  `--patches`.

## Architecture

* **`oc-websim`** (`cdylib` + `rlib`) enveloppe le `Simulator` d'`oc-sim` (`WebSim`) : mêmes appuis, accord,
  scénarios et flash que le terminal. `oc-sim` met sa TUI, sa commande et ses écrans de référence derrière la feature
  `tui` (par défaut) ; sans elle il se construit pour `wasm32-unknown-unknown`.
* **Le moteur tourne dans un `AudioWorklet`**, cadencé par l'horloge audio : `WebSim::render` entrelace ticks et
  échantillons par un accumulateur entier (1 000 ticks par seconde exactement, à tout taux), un `Player` joue les
  sorties au taux du contexte.
* **ABI brute, sans import** : `abi.rs` exporte des fonctions sur des entiers et donne l'adresse des tampons ;
  aucun pointeur reçu n'est déréférencé ; seul `#[unsafe(no_mangle)]` est `unsafe`. Le worklet instancie le module à
  partir des octets que la page lui passe.
* **Générateurs** (`inputs.rs`) évalués au tick et appliqués comme événements du simulateur (un enregistrement les
  rejoue). **Moniteur** (`monitor.rs`) : routage par sortie (`OFF`, `L`, `R`, `L+R`), passe-haut à 5 Hz, gain,
  écrêtage doux ; scopes min / max calés sur un front montant.

## Lots

| Lot | Contenu |
|---|---|
| 24a | ADR D-064, ce plan, `PLAN.md`, index du journal |
| 24b | `oc-sim` scindé (`tui`), `Simulator::advance` / `patch` / `set_played`, images gardées par l'hôte (`keep_settings_image`, `keep_patches_image`, `take_unsaved`) ; crate `oc-websim` : `WebSim`, générateurs, moniteur, ABI ; tests hôte |
| 24c | `cargo xtask web` : `oc-websim` construit, sections `.debug_*` retirées, contrôle « aucun import », `web/sim/` copié dans `dist/web/sim/` avec empreintes ; CI (construction wasm32) et Pages (tests) |
| 24d | page `web/sim/` : façade, écran, clavier de la TUI, encodeurs à la souris, curseurs et générateurs, routage et volume, `localStorage`, export / import, enregistrement d'un scénario |
| 24e | docs (`README.md`, `AGENTS.md`, `docs/agents/`, `TESTING.md`), essai dans Chrome, avancement |
| 24f | guide de l'applet affichée (D-064 R-new-guides) : index de l'applet au bloc d'état, guides rendus par `cargo xtask web`, panneau qui suit le focus. Fait quand : `oc-websim` `the_status_names_the_applet_with_the_focus`, `the_status_says_when_the_app_menu_is_open`, `the_scripts_read_the_status_as_laid_out` ; `xtask` `guides::tests` ; niveau 5b de `TESTING.md` (panneau, focus, lien entre guides, clavier) |

## Vérification

* `cargo test -p oc-websim` : ticks par seconde à 22,05 / 44,1 / 48 / 96 kHz, hauteur de `TONE` à 440 Hz, écran
  identique au terminal au même tick, générateurs, moniteur, appuis brefs et longs, images gardées par l'hôte,
  session complète par l'ABI.
* `cargo xtask web`, puis `python3 -m http.server -d dist/web 8000` et `http://localhost:8000/sim/` : allumer,
  console sans erreur, menu, `TONE` puis `SUPERSAW` entendus, horloge TR1 vers `MELODY` → `ACIDITY`, rechargement
  avec réglages et patchs retrouvés, export relu par `cargo sim run --settings … --patches …`.
* Écoute : par l'utilisateur.
