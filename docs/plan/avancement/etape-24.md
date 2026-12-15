# Avancement — étape 24 : simulateur dans le navigateur, avec le son (D-064)

Étape en cours ; ce fichier reçoit ses mesures.

## Ce qui est fait

* `oc-sim` : TUI, commande et écrans de référence derrière la feature `tui` (par défaut) ; `Simulator::advance`,
  `patch`, `set_played` ; images de flash gardées par l'hôte (`keep_settings_image`, `keep_patches_image`,
  `take_unsaved`) ; révision R3 de D-013.
* `oc-websim` : `WebSim` (ticks entrelacés aux échantillons, `Player` au taux du contexte, boutons tenus par la main
  mais au moins `PRESS_TICKS`), générateurs (`inputs.rs`), moniteur et scopes (`monitor.rs`), ABI sans import
  (`abi.rs`, 28 fonctions et la mémoire).
* `cargo xtask web` : `oc-websim` construit pour `wasm32-unknown-unknown`, refusé s'il importe quoi que ce soit,
  sections `.debug_*` retirées, page dans `dist/web/sim/` avec empreintes ; CI : clippy d'`oc-websim` en wasm32 ;
  Pages : ses tests.
* Page `web/sim/` : façade, sorties (routage, scope), entrées (main, horloge, LFO), clavier de la TUI, persistance,
  enregistrement d'un scénario ; lien depuis la sonde.

## Mesures (2026-12-06, Chrome, macOS, `localhost`)

| | Valeur |
|---|---|
| module `.wasm` | 6,2 Mio construit (`debug = 2`), 563 Kio publiés (sans `.debug_*`, section `name` gardée) |
| coût du rendu, une seconde à 48 kHz, fil principal | `DIAGNOSTIC` 6,7 ms ; `TONE` 7,7 ms ; `SUPERSAW` 9,1 ms (≈ 1 % du temps réel) |

## Tests

* `cargo test -p oc-websim` : 25 tests (1 000 ticks par seconde à 22,05 / 44,1 / 48 / 96 kHz, `TONE` à 440 Hz
  ± 0,5 Hz, écran égal à celui du terminal au même tick, appui bref, appui tenu, appui long (*long*), accord, générateurs, moniteur,
  scopes, images, session par l'ABI).
* `cargo test -p xtask` : section d'import lue, sections de débogage retirées, URL de la page présentes une fois.

## Essai dans Chrome (2026-12-06)

* Allumage, écran de démarrage avec l'identifiant de build, puis `DIAGNOSTIC` ; console sans erreur.
* `m` ouvre le menu ; `SOUND` → `TONE` : les quatre formes à A4 sur les quatre scopes.
* Horloge à 120 BPM sur TR1 (voyant à chaque temps), LFO sinus 1 Hz ± 1 V sur CV1 (lecture qui balaie).
* `o` relance (écran de démarrage) ; appui long de `down` → `GLOBAL` → `PATCHES`, `SAVE` en 1 : image gardée dans
  `localStorage`, note `patch: Saved` ; page rechargée et rallumée : `PATCH 1` listé.
* Molette sur l'encodeur droit : il tourne, la page ne défile pas.

## Retours après essai (2026-12-07)

* Encodeurs : saisir le capuchon pour tourner déclenchait parfois l'appui. Le capuchon ne fait plus que tourner
  (molette, glisser) ; l'appui est un bouton *push* dessous.
* *push*, `UP` et `DOWN` gagnent une moitié *long* : un appui long, tenu `LONG_PRESS_TICKS` + `SETTLE_TICKS` ticks,
  compté par le simulateur (`WebSim::long_press`, `oc_sim_long_press`) et non par un minuteur de la page. Essai
  dans Chrome : *long* sur `DOWN` ouvre `GLOBAL` ; console sans erreur.
* Horloge à 120 BPM sur TR1 : `RHYTHM` affichait 97 BPM (Rack : 120). Cause dans `oc-sim`, pas dans la page : le
  coût de 120 µs imputé à chacune des deux lectures d'horloge d'un tick repoussait le suivant, soit 1 240 µs par tick
  pour les applets contre 1 000 pour les entrées (97 ≈ 120 / 1,24). L'horloge est désormais posée à `n` ms au début
  de chaque tick (`Simulator::run_tick`), le coût restant la durée affichée du tick. Écrans de référence dépendant du
  temps régénérés ; `ratchet_tempo` à 250 ticks d'écart (240 BPM), `ratchet` capturé 250 ms après le trigger.

## Démo (2026-12-07, D-064 R1)

* Patch en cours sur le module (firmware `342698e`) lu par `cargo probe save` : `ENTROPIC` (S&H sur A, `RANDOM` sur
  D), `ACIDITY` (B, `ENV` sur C, `NOTE` ← `4:NOTE`, `RESO` ← `1:RANDOM`), `RHYTHM`, `NOTES`, tous sur TR1 ; versé dans
  `web/sim/demos/acid-jam.toml`, TR1 remplacé dans la page par son horloge (240 BPM, 80 %, réglés par
  l'utilisateur), B seul dans les deux haut-parleurs ; `ENTROPIC` passé de `S&H` à `COLOR` (`ALGO`) par l'utilisateur.
* Deux démos de plus : `tone` (`TONE` seul en 1, sinus à gauche, triangle à droite) et `empty` (aucun emplacement
  occupé : le module neuf, sans toucher aux patchs gardés par le navigateur). Toutes remettent les TR à la main
  qu'elles n'horlogent pas.
* `cargo xtask web` le charge par le serveur de la sonde sur un `Simulator` (rien d'ignoré), l'enregistre dans le
  premier emplacement, vérifie qu'un simulateur démarré sur l'image ressauve le même patch, écrit
  `demos/acid-jam.patches`.
* Essai dans Chrome : `sim/?demo=acid-jam`, *Power on: Acid jam* : `ACIDITY` au focus, `NOTE =4:NOTE`, A en S&H,
  B joue ses notes (−1,8 à +0,7 V, muet entre deux gates de 50 ms), console sans erreur.

## Essai par l'utilisateur (2026-12-07)

* Chrome et Safari : tout bon. Fusionnée (PR #69), publiée en 0.8.0.

## Lot 24f — guide de l'applet affichée (2026-12-15, D-064 R-new-guides)

* Panneau à côté du module (dessous sur une fenêtre étroite) : le guide de l'applet qui a le focus, qui suit le focus ;
  la liste des guides pendant que le menu des apps est ouvert, et avant *Power on*. Le bloc d'état du module porte
  l'index de l'applet et l'ouverture du menu (`STATUS_APP`, `STATUS_MENU`, 20 `i32` au lieu de 18) ; `cargo xtask web` rend chaque `README.md` d'applet en HTML (`pulldown-cmark`, nouvelle dépendance
  de `xtask` seul) sous `sim/guides/`, avec ses images et `index.json` (index → guide).
* Sous le panneau, l'indication cite les appuis longs : `UP` ouvre la page de routage de l'app affichée, `DOWN` la
  page globale.
* Tests : `oc-websim` (l'état nomme l'applet, dit le menu ouvert ; `worklet.js` et `sim.js` lisent le bloc tel qu'il est disposé) ;
  `xtask` (`guides.rs` : titres, applet sans guide, guide sans applet, tableaux, liens entre guides, liens et images
  refusés, construction complète).
* Essai dans Chrome, `localhost` : liste avant l'allumage, *Guide: DIAGNOSTIC* au démarrage, *Guide: NOTES* avec la
  démo *Acid jam*, lien `NOTES` → `MELODY` servi, historique du navigateur inchangé, console sans erreur.
  Ensuite : *menu* affiche la liste, sa fermeture le guide ; après un clic dans le guide, `m` ouvre le menu.
* Revue par un contexte neuf (agent Claude Code, 2026-12-15) : rien de bloquant. Corrigés dans le lot : le clavier
  perdu après un clic dans le guide (le cadre transmet ses touches) ; les ancres, sans cible faute d'identifiant de
  titre, désormais refusées ; un lien courriel ; le texte de l'ADR (refus complets) ; un commentaire de constante.
  Réserve : les liens d'un guide à l'autre, la liste et les images n'ont pas d'empreinte `?v=` ; un navigateur peut
  en montrer l'ancienne version une dizaine de minutes après une publication (cache de GitHub Pages).

## Reste

* Firefox non essayé.
* Export / import des fichiers relus par `cargo sim run --settings … --patches …` : même format d'image que le
  terminal par construction (`MemoryFlash`), non essayé à la main.
