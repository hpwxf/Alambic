# Étape 18 — applet `ACID` : une voix façon TB-303

> Plan de l'étape 18, suivi par git (journal/D-051). Branche `acid`, distincte, pas encore fusionnée.

## Contexte

L'utilisateur demande une « ACID VOICE », avec des caractéristiques suggérées : oscillateur scie / carré avec PWM,
enveloppe du cutoff, résonance et saturation, accent par CV ou trigger, slide et tie. Toutes sont retenues. Choix
tranchés avec l'utilisateur : une entrée `ACC` seule (`MELODY` inchangé), un filtre diode ladder ZDF, et deux ports de
sortie, `OUT` et `ENV`.

Le mécanisme ne change pas : c'est un générateur de plus (D-044), composé dans `apps/sound.rs`, avec son DSP dans
`oc-dsp` (en `opt-level 3`, D-038) et une applet dans `oc-core`. Ni le firmware, ni le simulateur, ni Rack ne nomment
l'applet.

## Comportement

**Note.** `NOTE` va de C1 à C8 et prend `CV1` au démarrage (`ADD`, 1 V par octave), comme `SUPERSAW`.

**Fronts.** Les ports d'entrée sont `GATE` (`TR1`), `ACC` (`TR2`) et `SLIDE` (`TR3`). Le front montant de `GATE` :

* avance le compteur `strike`, que le générateur compare au sien pour redéclencher ses enveloppes ;
* verrouille l'accent de la note : `ACC` haut dans le même tick.

La gate basse relâche le VCA, en environ 8 ms.

**Slide et tie.** Le glissé est un RC sur la hauteur (`SLIDE`, de 10 à 200 ms), engagé :

* quand l'entrée `SLIDE` est haute ;
* ou quand `LEGATO ON` et la gate est haute sans front à ce tick.

Sinon, la hauteur saute. Le tie est une gate tenue sur la même note : rien ne redéclenche.

**Son.** L'oscillateur est une scie PolyBLEP, fondue en pulse (`WAVE`), de largeur `WIDTH` (5 à 50 %). Le filtre est
un diode ladder dont le pic suit `CUTOFF` (50 Hz à 10 kHz, exponentiel), avec `RESO` jusqu'à l'auto-oscillation.

L'enveloppe du filtre a une attaque de 3 ms et une décroissance `DECAY` (200 ms à 2 s). Une note accentuée prend la
décroissance la plus courte, comme sur le 303. Elle élève la coupure de `ENV MOD`, jusqu'à 5 octaves.

L'accent ajoute jusqu'à 3 octaves à la coupure, à travers le RC d'*accent sweep*, et double au plus le niveau.
`DRIVE` sature la sortie. `LEVEL` va jusqu'à 3 V.

**Sorties.** `OUT` porte le son ; `ENV` porte l'enveloppe du filtre accent compris, de 0 à 5 V. Les deux sont des
ports `Audio`, routables vers `A`–`D` ou `OFF`.

## Lots

| Lot | Contenu |
|---|---|
| 18a | ADR D-051, ce plan, `PLAN.md` |
| 18b | `oc-dsp` : `blep` (scie PolyBLEP extraite du supersaw, échantillons identiques), `approx` (`exp2`, `tan`, `tanh`) et leurs tests |
| 18c | `oc-dsp::acid` : `Coefficients`, `Voice303` (glissé, oscillateur, diode ladder, enveloppes, accent, `DRIVE`) ; tests de stabilité, d'auto-oscillation, de décroissance, de glissé et d'accent |
| 18d | générateur `Acid` et `apps/sound.rs` ; tests de voix (`strike`, gate, changement de type) |
| 18e | `AcidApp` : réglages, ports, assignations, fronts, slide ; registre, menu ; tests d'intégration (`mock_engine`, `MELODY` → `ACID`) |
| 18f | rendu, scénarios et écrans du simulateur, `README.md`, `docs/agents/code-map.md`, `cargo xtask size`, mesures sur le module, avancement |

## Vérification

* Commandes de la CI (définition de « fait », D-001, D-017).
* `cargo xtask size` : il doit rester plus de 16 Kio d'ITCM libres, sans `FAIL` de `stack-depth`.
* Sur le module, `cargo probe stats` : `voice` et `audio` avec une, puis quatre `ACID`. La cible est 2,5 µs par voix.
* Écoute, dans Rack puis sur le module : slide en legato depuis `MELODY`, accent, `RESO` au maximum.
