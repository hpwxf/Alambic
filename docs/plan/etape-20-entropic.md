# Étape 20 — applet `ENTROPIC` : bruits filtrés

> Plan de l'étape 20, suivi par git (journal/D-061). Branche `entropic`, reprise sur `master` le 2026-12-06 ; la
> première version (2026-11-18, commit `wip`) est gardée sur la branche `entropic-wip`.

## Contexte

L'utilisateur demande une applet de bruit « à la Befaco Noise Plethora ». Une première version, écrite sur le chemin
audio de D-033 (un canal `Noise` de la voix, calcul en entiers, entrées fixes), n'a jamais été fusionnée. Elle est
reprise au standard d'aujourd'hui : un générateur de plus (D-044), le DSP dans `oc-dsp` en `f32` (D-038, D-039),
préparé dans la boucle (D-040), une applet à ports routés (D-046), réglages au modèle de paramètres (D-043), entrées
assignables (D-045, D-056), née par `fresh` (D-057). Chaque applet ayant une illustration dynamique, celle-ci montre
la voie de la page comme elle sonne : son spectre et la distribution de ses niveaux.

## Comportement

**Voies.** Trois ports, sur A, B, C au départ, D libre : `NOISE` joue l'un de dix programmes (`CLUSTER`, `SAWS`,
`PRIMES`, `RING`, `XMOD`, `FM`, `S&H`, `WALK`, `LFSR`, `DUST`), réglé par une fréquence (10 Hz à 10 kHz) et une forme ;
`GRIT` des impulsions de signe et d'amplitude aléatoires à une densité ; `COLOR` un bruit blanc, rose, brun, bleu ou
violet. `NOISE` et `GRIT` passent chacun par son filtre (passe-bas, passe-bande, passe-haut ; coupure de 20 Hz à
20 kHz, résonance jusqu'à un sifflement). Un `LEVEL` commun, 0 à 3 V crête. Une voie routée nulle part n'est pas
calculée. Un second générateur identique a été retiré (révision de D-061) : une seconde instance en donne un.

**Réglages.** Douze, quatre pages d'une voie chacune : source de `NOISE` (`PROG`, `FREQ`, `SHAPE`), son filtre
(`FILTER`, `CUTOFF`, `RESO`), le grit (`DENSITY`, `G FILTER`, `G CUTOFF`, `G RESO`), la couleur et le niveau (`COLOR`,
`LEVEL`). Fréquences, densité et coupures suivent leur entrée à 1 V/oct ; au départ CV1 sur `CUTOFF`, CV2 sur `FREQ`.

**Écran.** Titre et voie de la page (`NOISE`, `GRIT`, `COLOR`) ; quatre lignes de réglages au plus, libellés sans le
`G` du grit (nom gardé pour la sonde) ; dessous, le spectre de la voie de la page (vingt barres d'une demi-octave,
25 Hz à 18 kHz, 2 dB par pixel) et son histogramme couché (24 niveaux de −1 à +1).

## Lots

| Lot | Contenu |
|---|---|
| 20a | ADR D-061 (révision du brouillon D-036), ce plan, `PLAN.md` |
| 20b | `oc_dsp::approx` : `sine`, `tan` en `const`, `MAX_CUTOFF_RATIO` partagé avec `ACIDITY` ; `oc_dsp::entropic` : programmes, filtre TPT, voix, analyse ; tests (bornes, déterminisme, longueur des registres, densité, couleurs ordonnées, réponses et stabilité du filtre, spectre et histogramme) |
| 20c | générateur et `apps/sound.rs` ; `EntropicApp` (`AppId` 11, `SOUND`), réglages, ports, assignations, illustration (`view.rs`) ; registre, `fresh` ; tests unitaires et `mock_engine` |
| 20d | scénarios `entropic`, `entropic_colors` et leurs écrans ; scénarios qui parcourent le menu jusqu'à `SEQUENCE` décalés d'une ligne ; bancs `voice/entropic_*` |
| 20e | docs (`README.md`, guide `apps/entropic/README.md`, `code-map.md`, `TESTING.md` 9.3p, `CHANGELOG.md`) ; `cargo xtask size` |
| 20g | la voie au titre, libellés sans son numéro ; capture du bruit rose dans le guide (`pink.png`) |
| 20h | un seul générateur : trois ports `NOISE`, `GRIT`, `COLOR`, douze réglages en quatre pages (révision de D-061) |
| 20f | essai sur le module (TESTING 9.3p) : `voice` et `audio` avec une puis quatre instances, `update`, écoute |

## Vérification

* Commandes de la CI (définition de « fait », D-001, D-017).
* `cargo xtask size` : plus de 16 Kio d'ITCM libres, pile au-dessus de l'avertissement de 2 048 octets.
