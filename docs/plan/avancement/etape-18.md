# Étape 18 — applet `ACID`, une voix façon TB-303 (avancement, terminée le 2026-12-03)

Décision : D-051, adoptée le 2026-12-03 (choix tranchés avec l'utilisateur : entrée `ACC` seule, `MELODY` inchangé ;
diode ladder ZDF ; sorties `OUT` et `ENV`). Plan : `etape-18-acid.md`, retiré (`git show 816f168:docs/plan/etape-18-acid.md`). Branche `acid`, partie de `master`
(PR #39).

## Bilan

**18** — applet `ACID`, voix façon TB-303 (2026-12-03) : ✅ `oc_dsp::blep` (scie partagée avec le supersaw), `oc_dsp::approx` (`exp2`, `log2`, `tan`, `tanh` sans `libm`) ; voix `oc_dsp::acid` : pulse en PWM, diode ladder ZDF résonant (`tanh` d'entrée, chante à `k = 17`), enveloppe du filtre, VCA, accent et *accent sweep*, slide par `SLIDE` ou legato (gate tenue 2 ms), tie, `DRIVE` ; applet `ACID` (`SOUND`, `AppId` 8), ports `OUT` / `ENV`, `GATE` / `ACC` / `SLIDE`, `MELODY` la joue sans câble ; `.text` +9,9 Kio (34,2 Kio d'ITCM libres), pile 4 664 o libres ; sur le module `voice` 1,25 µs (+0,22 en glissant), 4 × `ACID` `audio` 9,24 µs au plus ; écoutée sur le module (D-051). Réserves : écoute sans relevé détaillé, repliement non mesuré, Rack non écouté

## Fait

| Lot | Contenu |
|---|---|
| 18a | D-051, plan de l'étape, `PLAN.md`, index du journal |
| 18b | `oc_dsp::blep` : la scie PolyBLEP du supersaw mise en commun (échantillons du supersaw inchangés) ; `oc_dsp::approx` : `exp2` (polynôme de degré 5), `log2`, `tan` (Padé [5/4]), `tanh` rationnel borné, testés contre `std` |
| 18c | `oc_dsp::acid` : `Acid` et `Note` (compteur `strike`), `Coefficients::new` (D-040) ; `AcidVoice` : glissé suivi en écart d'octaves à la cible (un glissé suivi en hauteur absolue calait près de la cible, à l'ulp du `f32`), scie fondue en pulse, passe-haut à 20 Hz, diode ladder de Zavalishin en TPT (Thomas, retour par une division, `tanh` d'entrée ; auto-oscillation dès `k = 17` au pic, `√2·ωc`, vérifiée analytiquement), enveloppe du filtre (3 ms, puis au dixième en `DECAY`, 200 ms sous accent), VCA (1 ms, relâchement de 8 ms), *accent sweep* (5 ms + 95 ms × `RESO`), `DRIVE` ; onze tests de voix |
| 18d | générateur `AcidGenerator` (le son sur la voie 0, l'enveloppe sur la 1), troisième variante de `apps/sound.rs` |
| 18e | `AcidApp` : douze réglages en trois pages de quatre, tous assignables sauf `LEGATO`, `NOTE` sur `CV1` au départ, `CUTOFF` à un volt par octave ; ports `GATE` / `ACC` / `SLIDE` (`TR1`–`TR3`), accent capté jusqu'à 2 ms après le front, legato engagé après 2 ms de gate tenue (une CV de séquenceur qui arrive une milliseconde après sa gate saute, ne glisse pas) ; `AppId::Acid` (8), catégorie `SOUND` ; `Rate` déplacé de `MELODY` dans `oc_core::modulation` ; tests d'intégration (`MELODY` → `ACID` sans câble, ses pas liés glissent) ; menus et six scénarios `MELODY` décalés d'une entrée, écrans inchangés ; bancs `acid_sample_to_codes`, `acid_sliding_sample_to_codes`, `acid_setup` |
| 18f | scénario `acid` et son écran ; guide `apps/acid/README.md`, `README.md`, `docs/agents/code-map.md`, TESTING 9.3m |
| 18g | `scripts/profile-acid.sh` ; mesures sur le module ci-dessous ; écoute |

## Mesures

`cargo xtask size`, contre `master` (`a8e2fff`), compilé dans un worktree :

| | `master` | étape 18 | écart |
|---|---|---|---|
| `.text` (ITCM) | 0x24fb4, 44,1 Kio libres | 0x2775c, 34,2 Kio libres | +9,9 Kio (`ACID` 4,4 Kio, le reste dans `oc-dsp` inliné dans l'interruption et dans `Instance::new`) |
| `.data`, `.bss` | 0x23c4, 0x6208 | 0x23c4, 0x6208 | 0 |
| `.rodata` (OCRAM) | 0xa724 | 0xacc0 | +1 436 o |
| pile estimée (main + 3 interruptions) | 11 240 o, 5 144 o libres | 11 720 o, 4 664 o libres | +480 o : main +304 (`Instance::new` +336, à 1 640 o, grandit avec l'applet la plus grande), interruptions +176 (`Sound::apply`) |

Bancs sur l'hôte (criterion) : un échantillon de `ACID` 62 ns, 65 ns en glissant, contre 39 ns pour `SUPERSAW`.

Sur le module (firmware `35510e7` : `ACID` alors bâti sur la branche locale `melody-timing`, avant d'être rejoué sur `master` ; voix, générateur et applet identiques ; `scripts/profile-acid.sh`, `RESO` 90 %, `DRIVE` 50 %, `WAVE` 50 %, `CV1` sur
`NOTE`). La voix calcule tout son chemin, gate ou non : la mesure sans gate vaut pour le jeu.

| | `voice` moyen / max | `audio` moyen / max | `publish` moyen |
|---|---|---|---|
| 1 × `SUPERSAW` (même firmware, référence) | 1,14 / 1,19 µs | 4,08 / 5,51 µs | 16,8 µs |
| 1 × `ACID` | 1,25 / 1,46 µs | 4,11 / 5,07 µs | 14,0 µs |
| 4 × `ACID` (`OUT` seul, A à D) | 4,40 / 5,15 µs | 6,64 / 9,19 µs | 24,4 µs |

Glissé en cours : un carré de 4,3 Hz sur `TR1` (haut 120 ms sur 232, 52 %), `SLIDE` 200 ms ; pendant la gate haute,
le bruit de `CV1` donne à `NOTE` une hauteur nouvelle presque à chaque tick, et `LEGATO ON` y glisse. Comparé à
`LEGATO OFF` avec la même gate :

| | `LEGATO ON` moyen / max | `LEGATO OFF` moyen / max |
|---|---|---|
| 1 × `ACID`, `voice` | 1,31 / 1,47 µs | 1,20 / 1,25 µs |
| 4 × `ACID`, `voice` | 4,66 / 5,15 µs | 4,21 / 4,32 µs |
| 4 × `ACID`, `audio` | 6,91 / 9,24 µs | 6,47 / 8,50 µs |

Une voix qui glisse coûte 0,22 µs de plus par échantillon (`exp2` et l'inverse du pas). Le pire relevé, 9,24 µs à
quatre voix, reste sous la moitié de la période de 21 µs : la cible de D-051 (2,5 µs par voix) est tenue avec de la
marge, et le recalcul espacé des coefficients du filtre n'est pas nécessaire.

## Essai sur le module (2026-12-03)

Firmware `35510e7` (ci-dessus) flashé par `cargo xtask flash --yes`. Mesures par la sonde (ci-dessus). Écoute par l'utilisateur :
« ça sonne bien », sans relevé détaillé des points de TESTING 9.3m.

## Réserves

* Écoute sans relevé point par point (TESTING 9.3m : décroissance accentuée, *accent sweep*, auto-oscillation et
  retour, slides de `MELODY`, `ENV` à l'oscilloscope, PWM).
* Repliement à forte résonance ou sous `DRIVE` non mesuré (pas d'équivalent de l'exemple `aliasing`) ; c'est la
  condition de D-051 pour un suréchantillonnage du filtre.
* Module VCV Rack non recompilé ni écouté avec `ACID`.
* La pile perd 480 o (4 664 o libres, alerte sous 2 048) : la prochaine applet plus grande que `ACID` la rapproche
  du seuil. Les deux temporaires en cause (`Sound::apply`, `Instance::new` sous `read_target`) sont génériques : issue #38.
* Pas d'accent venu de `MELODY` (choix de l'utilisateur) : un séquenceur externe ou `TR2` le fournit.
* PR #39 non fusionnée.

## Suite hors étape : l'écran d'`ACIDITY` (2026-12-04, révision de D-051)

Titre sans la fréquence ; sous les réglages, la trace de la sortie `ENV` (l'enveloppe de la voix à 1 kHz,
`FilterEnvelope`, 98 colonnes de 16 ms), un visage de 23 px et les voyants serrés sur la dernière ligne. Échantillons
de la voix inchangés (tests de `oc-dsp`). Scénario `acidity.scn` porté à sept doubles-croches.

Mesuré par `cargo xtask size`, contre `master` (`d65ed7d`) :

| | `master` | cette branche |
|---|---|---|
| `.text` | 0x27d30 (32,7 Kio d'ITCM libres) | 0x28a64 (29,4 Kio libres), +3,3 Kio |
| `ACIDITY` (estimation par symbole) | 4,3 Kio | 8,3 Kio |
| pile au plus profond | 11 888 o (4 496 libres) | 12 856 o (3 528 libres) |
| `.bss` | 0x6208 | 0x6208 |

La pile perd 968 o, par `Instance::new` sous `AppHost::select_at` : l'état d'`ACIDITY` grandit de sa trace
(coefficients de l'enveloppe, 98 colonnes). Il reste 3 528 o, au-dessus du seuil d'alerte de 2 048. Non essayé sur le
module.

Après un essai sur le module (`cargo probe screen`, `LEGATO ON`, doubles-croches) : le visage passait de `Resting` à
`Sliding` à chaque note, et `Sliding` sur toute note tenue avec `LEGATO ON`, même sans changement de hauteur. Corrigé :
le visage suit la phrase (`Face` : une humeur plus vive s'affiche aussitôt, une plus calme après 250 ms demandées sans
interruption, il chante donc entre les doubles-croches) ; il ne siffle que si la hauteur demandée a bougé de plus de
1 % depuis moins que `SLIDE` ; les colonnes de la trace d'une note accentuée sont remplies, l'accent se lit d'un coup
d'œil. `cargo xtask size` : pile 12 792 o (3 592 libres, +96 o), ITCM 29,0 Kio libres. Captures des sept humeurs par
le simulateur ; à revoir sur le module.

## Suite hors étape : `GATE` et `STRIKE` séparés, `VCA DECAY` (2026-12-04, révisions de D-046 et D-051)

Ports d'entrée déclarant leur source de départ et leur normalisation (`Rest` : bas, haut, ou la source d'un autre
port) ; `ACIDITY` : `GATE` normalisé haut (`OPEN`), `STRIKE` normalisé sur `GATE` (`=GATE`), `VCA DECAY` de 0,1 à
3 s ou `HOLD`, la gate qui monte ouvre le VCA ; voyants en 4×6 avec `STRIKE` ; visage d'un pixel à droite.

Mesuré par `cargo xtask size`, contre `master` (`1bcc8b5`, l'écran fusionné) :

| | `master` | cette branche |
|---|---|---|
| `.text` | 0x28a64 (29,4 Kio d'ITCM libres) | 0x2906c (27,9 Kio libres), +1,5 Kio |
| `ACIDITY` (estimation par symbole) | 8,3 Kio | 8,8 Kio |
| pile au plus profond | 12 856 o (3 528 libres) | 13 072 o (3 312 libres) |

Une première version lisait les ports de l'instance avant de construire son emplacement (`Slot::new`) : une copie de
plus de l'instance sous `AppHost::select_at`, +992 o de pile (2 536 o libres). Lue une fois l'instance en place, la
carte ne coûte plus que 216 o. Non essayé sur le module.

## Suite hors étape : l'état d'`ACIDITY` allégé (2026-12-05, révision de D-051)

`cargo xtask size` donne la taille de l'état de chaque applet (DWARF du firmware). Celui d'`ACIDITY`, le plus gros,
se décomposait en `Modulations<12>` 420 o, `Trace` 260 o (dont `Coefficients` 104, colonnes 98, clé `Acidity` 32),
valeurs 52 o, reste ≈ 36 o. La trace ne garde plus que `EnvelopeCoefficients`, une clé de quatre champs et des
colonnes de quatre bits :

| | avant | après |
|---|---|---|
| état d'`ACIDITY` | 768 o | 628 o |
| `Instance` | 768 o | 632 o (`MELODY` : 500 o) |
| pile au plus profond | 13 072 o (3 312 libres) | 12 264 o (4 120 libres) |
| `.text` | 0x2906c | 0x28cb0 (−0,9 Kio, 28,8 Kio libres) |

La pile gagne bien plus que les 140 o de l'état : l'applet n'instancie plus `Coefficients::new` en entier. Écran de
référence inchangé. Non essayé sur le module.

## Suite hors étape : niveaux bornés sur leurs bits (2026-12-10, issue #104, D-039 R7)

`exp2` et `tanh` bornaient leur argument par `max` puis `min`, le plafond de la coupure aussi, et le glissement
comparait son écart en `f32` : 17 paires `vcmp` / `vmrs` par échantillon dans l'interruption, aucune après
(`oc_dsp::approx::hold`, plancher d'`exp2` et `blep::below` sur les bits). Échantillons identiques au bit
(`the_voice_plays_the_same_samples`). Sur l'hôte (aarch64) : 64,4 → 76,9 ns, en glissement 66,2 → 80,9 ns, `Setup`
44,8 → 56,6 ns ; `.text` d'`ACIDITY` 7 262 → 7 242 o. Sur le module (`TESTING.md` 9.3m point 1), `voice` 1,20 →
1,11 µs, quatre instances 4,14 → 3,83 µs ; le détail est dans `etape-20.md`.
