# Pile : temporaires de construction (issue #38) (avancement, 2026-12-03)

Travail hors étape, sur la branche `stack-in-place`. Mesures : `cargo xtask size` (estimation statique, D-038), sur
`master` (`bcc3135`, ACID compris) puis après chaque changement.

## 1. `Sound::apply` : l'état neuf écrit en place

`Generator::start()` devient une constante, `Generator::START` ; quand un emplacement change de genre, `Sound::apply`
range la constante dans l'état puis l'applique par une réemprunt (`if let`, sans chemin de panique dans
l'interruption). Plus de `fresh` local par bras, donc plus un état de chaque genre côte à côte dans le cadre.

| | `master` | après | écart |
|---|---|---|---|
| pile estimée (`main` + 3 gestionnaires) | 11 720 o, 4 664 o libres | 11 464 o, 4 920 o libres | −256 o |
| chemin le plus profond depuis `main` | 10 576 o | 10 576 o | 0 |
| interruption la plus profonde | 904 o | 648 o | −256 o |
| cadre de `Sound::apply` | 456 o | 200 o | −256 o |
| `.text` | 0x2775c | 0x27574 | −488 o |
| `.rodata` (OCRAM) | 0xacc0 | 0xaf20 | +608 o (les états de départ) |
| `.data`, `.bss` (DTCM) | 0x23c4, 0x6208 | 0x23c4, 0x6208 | inchangés |

L'interruption repasse sous `master` d'avant ACID (728 o). Échantillons inchangés : tests des voix et des générateurs,
écrans de référence du simulateur.

## 2. `read_target` sans construire : mesuré, non fait

Essai jetable : `read_target` ne construit plus rien pour une applet qui ne tourne pas (elle répond `None`). Le chemin
le plus profond descend de 10 576 à **10 360 o** (−216 o) seulement, car il passe alors par la sélection d'applet :

```
  952  oc_firmware::__cortex_m_rt_main
 2800  oc_firmware::run
 2960  <oc_firmware::usb::Usb>::serve
 1624  <oc_core::apps::AppHost>::select_at
 1640  <oc_core::apps::Instance>::new
   80  <oc_core::apps::melody::MelodyApp>::levels
  144  <oc_core::apps::melody::MelodyApp>::with_inputs
   56  <oc_core::modulation::Rate>::apply
```

Des instances neuves en `static` rapporteraient donc au plus 216 o, au prix d'un `MelodyApp::new` entièrement `const`
(tirage, fenêtre, gamme, accord). Le point chaud commun aux deux chemins est le cadre d'`Instance::new` (1 640 o) :
c'est lui qu'on attaque ensuite (§3). Après §3, le chemin le plus profond ne passe plus par la construction d'une
applet ; des instances neuves en `static` n'ôteraient plus que l'`Option<Instance>` (504 o) du cadre de leurs
appelants (`send_state`, 1 224 o), hors du chemin le plus profond : non fait.

## 3. `Instance::restart` : l'applet écrite en place

Ce que le lot 14m avait essayé puis écarté (`etape-14.md`), repris et poussé jusqu'aux appelants :

* `Instance::restart(&mut self, id)` range dans `*self`, bras par bras, une constante (`const { App::new() }`) ;
  `*self = match id { … }` construisait encore l'`Instance` à côté (cadre 504 o), l'affectation par bras non.
  `MELODY` part de `MelodyApp::BLANK` (réglages par défaut, `Sequence::BLANK`), puis `start` tire la séquence et
  calcule les sorties par une réemprunt. `DiagnosticApp::new` et `CvPresence::new` deviennent `const`.
* `Instance::new` passe par `restart` sur `Instance::NOTHING` ; `AppHost::select_at` appelle `restart` sur
  l'instance de l'emplacement (plus d'`Instance` ni de `Slot` temporaires, `Slot::new` retiré) ; `read_target` écrit
  `Instance::NOTHING` dans `fresh` puis appelle `restart`.

Cadres (prologues lus dans `llvm-objdump`) :

| Cadre | avant | après |
|---|---|---|
| `Instance::new` / `restart` | 1 640 o | 328 o (`restart`, le tirage de `MELODY` inliné) |
| `AppHost::select_at` | 1 624 o | 56 o |

| | après §1 | après §3 | écart |
|---|---|---|---|
| pile estimée | 11 464 o, 4 920 o libres | 9 936 o, **6 448 o libres** | −1 528 o |
| chemin le plus profond depuis `main` | 10 576 o | 9 048 o | −1 528 o |
| `.text` | 0x27574 | 0x2718c (35,6 Kio d'ITCM libres) | −1 000 o |
| `.rodata` (OCRAM) | 0xaf20 | 0xb6cc | +1 964 o (les applets de départ) |
| `.data`, `.bss` (DTCM) | 0x23c4, 0x6208 | 0x23c4, 0x6208 | inchangés |

Le chemin le plus profond passe désormais par la capture d'écran de la sonde, sans construction d'applet :

```
  952  oc_firmware::__cortex_m_rt_main
 2800  oc_firmware::run
 3016  <oc_firmware::usb::Usb>::serve
 1544  <oc_protocol::server::Server>::send_screen
  576  <oc_protocol::server::Server>::send
  ...  sérialisation postcard
```

## Bilan

Depuis `master` : 4 664 → 6 448 o libres (+1 784 o), interruption 904 → 648 o, `.data` et `.bss` inchangés, `.rodata`
+2 572 o (OCRAM, ≈ 45 Kio utilisés sur 512), `.text` −1 488 o. Échantillons et écrans de référence inchangés
(`cargo test --all-features`) ; commandes de CI d'`AGENTS.md` passées localement. Non essayé sur le module : la
sélection d'une applet (`cargo probe select`, menu) et la lecture d'une applet qui ne tourne pas (`cargo probe apps`,
`save`) sont à vérifier en passant.
