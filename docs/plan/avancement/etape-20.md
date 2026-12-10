# Étape 20 — applet `ENTROPIC`, bruits « à la » Noise Plethora (avancement, terminée le 2026-12-06)

Décision : D-061 (le brouillon du 2026-11-18, numéroté D-036, repris et révisé au fil de l'étape). Plan :
`etape-20-entropic.md`, retiré (`git show 58f5c5c:docs/plan/etape-20-entropic.md`). Branche `entropic` (PR #55), sur `master` ; la première version est
gardée en local sur `entropic-wip`.

## Bilan

**20** — applet `ENTROPIC`, bruits à la Noise Plethora (2026-12-06) : ✅ brouillon du 2026-11-18 repris sur `master` ; générateur `Entropic` (D-044), DSP `oc_dsp::entropic` en `f32` aux phases entières, coefficients et état en enums ; `ALGO` parmi dix-sept (dix programmes, `GRIT`, `COLOR` à pente continue, `BAND`, `METAL`, `CHAOS`, `VELVET`, `BYTE`), réglages contextuels, filtre TPT et `CRUSH`, `TRIG` / `DECAY`, `LOOP`, `DIST` ; port `RANDOM` lisible par le routage interne (`Params::held_level`) ; illustration : spectre en vingt bandes et histogramme, mesurés sur une copie de la voie ; `xtask size` sans `snapshot` (D-052) ; état 608 o, pile 5 112 o libres ; essayé sur le module (D-061). Réserves : pas de relevé `cargo probe stats`, Rack non écouté

## Fait

| Lot | Contenu |
|---|---|
| 20a | ADR D-061 (le brouillon D-036 renuméroté, son numéro ayant été pris), plan, `PLAN.md` |
| 20b | `oc_dsp::approx` (`sine`, `tan` en `const`, `MAX_CUTOFF_RATIO`) ; `oc_dsp::entropic` : seize programmes en `f32` aux phases entières, filtre TPT par voie, voix, analyse (vingt bandes d'une demi-octave, histogramme) ; tests |
| 20c | générateur `Sound::Entropic` ; `EntropicApp` (`AppId` 11, `SOUND`) : dix-huit réglages en six pages, ports `NOISE1`, `NOISE2`, `GRIT`, `COLOR`, CV1–CV4 par défaut sur coupures et fréquences des deux générateurs ; illustration ; tests |
| 20d | scénarios `entropic`, `entropic_colors` ; dix scénarios décalés d'une ligne de menu (écrans inchangés) ; bancs `voice/entropic_*` (hôte : 58 ns par échantillon, `Setup` 214 ns, `update` 1,7 µs) |
| 20e | docs ; `cargo xtask size` : `.text` +10,1 Kio estimés (42,3 Kio d'ITCM libres), état 620 o (le plus gros, `Instance` 624 o), pile 4 192 o libres après compactage des coefficients |
| 20f | essai sur le module (TESTING 9.3p) : concluant (utilisateur, 2026-12-06) |
| 20g | la voie de la page au titre (`NOISE1`…) au lieu du programme, montré deux fois ; libellés à l'écran sans le numéro de la voie (`PROG`), `1 PROG` gardé pour la sonde et le patch ; capture du bruit rose expliquée dans le guide (`apps/entropic/pink.png`) |
| 20h | révision de D-061 : un seul générateur (le second était le même moteur en double) ; ports `NOISE`, `GRIT`, `COLOR` sur A–C, D libre ; douze réglages en quatre pages, noms sans numéro, CV1 et CV2 seules au départ ; état 596 o, pile 4 608 o libres |
| 20i | révision de D-061 : une voie, port `OUT` ; page 1 `ALGO` (seize) et ses réglages contextuels (`FREQ` / `SHAPE`, `DENSITY` ou rien), page 2 `FILTER` (`OFF` ajouté) / `CUTOFF` / `RESO`, page 3 `LEVEL` ; trois lignes au plus, illustration de 32 px ; état 604 o, pile 5 056 o libres ; `xtask size` ne prend plus `snapshot` pour une applet (révision de D-052) |
| 20j | révision de D-061 : `COLOR` remplace les cinq couleurs, `SLOPE` de −6 à +6 dB/oct (nommée `BROWN` … `VIOLET`, rouge = brun), `RATE` (échantillonneur-bloqueur, `OFF` en haut) ; filtre `OFF` au départ ; état 620 o, pile 4 968 o libres |
| 20k | titre sans nom d'algorithme ; illustration de 28 px (histogramme de 28 niveaux), une demi-ligne sous les réglages |
| 20l | retour à quatre lignes : page 1 `ALGO` et ses réglages (ligne vide gardée), page 2 `FILTER`, `CUTOFF`, `RESO`, `LEVEL` ; illustration de 24 px à 2 dB par pixel |
| 20m | révision de D-061 : `BAND`, `METAL`, `CHAOS`, `VELVET`, `BYTE` (`ALGO` parmi dix-sept) ; `DIST` (`GRIT`, `COLOR`) ; `CRUSH` en page 2 ; entrée `TRIG`, `DECAY`, `LOOP`, `RND RATE` en page 3 ; port `RANDOM` (`Cv`, 0–5 V) lu par le routage interne (`Params::held_level`) ; test `ACIDITY` ← `1:RANDOM` ; `.text` +15,1 Kio estimés (35,6 Kio d'ITCM libres), état 776 o, pile 4 224 o libres |
| 20n | révision de D-061 : coefficients et état d'une voie en enums (`Kind` par programme, `State` par famille) : `LaneCoefficients` 140 → 96 o, `Source` 136 → 60 o, voix 316 → 196 o ; état de l'applet 656 o, pile 4 896 o libres ; sortie identique. Analyse partagée par l'hôte écartée : l'image d'une instance doit survivre au changement de focus |
| 20o | histogramme de l'illustration en `u16` (seizièmes, perte arrondie au-dessus) : état 608 o, pile 5 112 o libres ; vingt bandes gardées |

## Mesures

`cargo xtask size` en fin d'étape, contre `master` (lot 19e) :

| | `master` | étape 20 |
|---|---|---|
| `.text` (ITCM) | 201,4 Kio, 54,6 Kio libres | environ 35 Kio libres ; `ENTROPIC` 16,0 Kio estimés |
| état de la plus grande applet (`Instance`) | 488 o (`RHYTHM`) | 608 o (`ENTROPIC`) |
| pile estimée | 5 568 o libres | 5 112 o libres |

Évolution de la place au fil des révisions : première version à quatre voies, voix 916 o et `Setup` 468 o, 2 160 o de
pile libres ; coefficients compactés (64 o), 4 192 o ; une voie, 5 056 o ; cinq algorithmes, enveloppe, `RANDOM`,
4 224 o (état 776 o) ; coefficients et état en enums, 4 896 o (état 656 o) ; histogramme en `u16`, 5 112 o (état
608 o).

Bancs sur l'hôte (criterion) : un échantillon de `METAL` filtré et écrasé 38 ns, son `Setup` 118 ns, l'`update` de
l'applet avec son illustration 1,7 µs.

Sur le module : essai concluant (utilisateur, 2026-12-06), sans relevé de `cargo probe stats`.

## Corrigé en cours d'étape

* Une première version à 24 pixels de haut puis 32, 28 et de nouveau 24 : l'histogramme lit aussi bien à 24 niveaux.
* `METAL` presque muet à basse fréquence : son niveau ramené par la bande équivalente de bruit de chaque résonateur.
* Histogramme en `u16` compté par unités : la perte arrondie au-dessus rognait la cloche ; comptes en seizièmes.
* `cargo xtask size` prenait le module `snapshot` pour une applet (défaut antérieur, révision de D-052).

## Réserves

* Pas de relevé de `voice`, `audio` ni `update` sur le module (une puis quatre instances).
* Les oscillateurs (`CLUSTER`, `SAWS`, `RING`, `XMOD`) ne sont pas limités en bande, comme sur l'original.
* Rack : C++ non recompilé ici, `ENTROPIC` non écouté.
* L'analyse de l'illustration reste dans chaque instance (environ 500 o) : la partager par l'hôte est écarté, l'image
  d'une instance devant survivre au changement de focus.

## Suite hors étape : niveaux bornés sur leurs bits (2026-12-10, issue #104, D-039 R7, D-061 R7)

Les bornes par `max` puis `min` d'`f32` étaient des comparaisons sur la cible (FPv4, sans `VMAXNM`) : elles passent
par `oc_dsp::approx::hold`, sur les bits ; les fondus de `PRIMES` sont préparés avec les coefficients ; la sortie de
`CHAOS` et le plancher d'`exp2` se décident sur les bits. Échantillons identiques au bit
(`every_program_plays_the_same_samples`, `the_voice_plays_the_same_samples`, pris avant le changement).

Paires `vcmp` / `vmrs` du firmware lié (attribuées par `llvm-symbolizer --inlining`) :

| | avant | après |
|---|---|---|
| interruption audio (`DMA0_DMA16`), dont `ENTROPIC` / `ACIDITY` | 54 (37 / 17) | 0 |
| `EntropicApp::update` (l'illustration, 32 échantillons par tick) | 25 | 0 |
| `Generator::setup` | 21 | 2 |
| instructions de `DMA0_DMA16` | 3 610 | 3 543 |

`cargo xtask size` : `.text` 252 908 → 252 036 o (−872), `ENTROPIC` 16 636 → 16 388 o estimés, `ACIDITY` 7 262 →
7 242 ; état (608 o) et pile estimée (4 200 o libres) inchangés.

Bancs sur l'hôte (aarch64, où `fmaxnm` est une instruction : la forme sur les bits y coûte plus, comme les
comparaisons par bits de D-039), les deux binaires alternés trois fois, meilleure médiane : `METAL` 32,2 → 34,3 ns,
`COLOR` 27,6 → 29,6 ns, `PRIMES` 30,2 → 30,3 ns ; `ACIDITY` 64,4 → 76,9 ns, en glissement 66,2 → 80,9 ns, son `Setup`
44,8 → 56,6 ns.

Revue : un agent neuf (Claude Code, `docs/agents/review.md`).

Sur le module (TLM, 2026-12-10, `TESTING.md` 9.3p point 1 et 9.3m point 1) : l'image de la correction (`7c606aa`)
contre celle de son parent (`cad5100`), même module, une instance dans le slot 1, `cargo probe stats --fresh` sur
6 s par cas (10 s pour `ACIDITY`), `voice` moyen en µs. Le filtre (`OFF` ou `LP`) ne change rien : ses trois poids
sont calculés sans branche.

| | avant | après |
|---|---|---|
| `PRIMES` | 0,60 | 0,40 |
| `COLOR` (`SLOPE` 0) | 0,60 | 0,52 |
| `METAL` | 0,58 | 0,54 |
| `BAND` | 0,47 | 0,41 |
| `CLUSTER` | 0,41 | 0,39 |
| `WALK` | 0,37 | 0,36 |
| `CHAOS` | 0,36 | 0,34 |
| `GRIT` | 0,35 | 0,35 |
| `ACIDITY`, une instance (`RESO` 90 %, `DRIVE` 50 %) | 1,20 | 1,11 |
| `ACIDITY`, quatre instances | 4,14 | 3,83 |

Plus bas partout où une borne a quitté l'échantillon, au plus égal ailleurs ; l'interruption entière (`audio`) avec
quatre `ACIDITY` passe de 6,35 à 6,06 µs. L'hôte allait en sens inverse, comme pour D-039 R2.
