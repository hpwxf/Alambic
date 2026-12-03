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
c'est lui qu'on attaque ensuite.
