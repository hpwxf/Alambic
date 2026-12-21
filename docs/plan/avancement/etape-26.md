# Avancement — étape 26 : applet `CATALYST` (D-068, terminée le 2026-12-21)

Branche `catalyst`. Plan, retiré à la clôture : `git show 584739ea:docs/plan/etape-26-catalyst.md`.

## Bilan

**26** — `CATALYST` (2026-12-15 → 12-21) : ✅ générateur de rythme dans le style du Multi Repetitor, déterministe, à
côté de `RHYTHM` qui tire au hasard, dans la catégorie `TRIGGERS`. Un motif `PRIME` pris dans une banque : `NUMERIC`
(les 72 motifs de 16 pas qui remplissent les critères publiés du Numeric Repetitor), `MOTHER` (30 rythmes
traditionnels de 4 à 16 pas, d'après Toussaint), `EUCLID` (les 33 `E(k, n)` pour `n` = 16, 12 et 8) ; son nom, quand
il en a un, à la place du libellé. Quatre voies qui en dérivent chacune par son `FACTOR` selon `MODIFY` (`SHIFT`,
`MULT`, `MASK`, `SWAP`), chacune bouclant sur sa longueur (compteur sur 720 720 pas) ; accents (`NEXT`, `PREV`) tirés
de la coïncidence entre voies voisines, jamais deux de suite. Depuis l'étape 28, neuf sorties fixes groupées par voie
(`TRG1`, `ACC1`… `LOOP`), la première voie seule sur les jacks au départ. Catalogue des motifs `PATTERNS.md`, écrit
par un test et servi par la version web, dont le panneau des guides gagne son *Back*. Une revue en contexte neuf par
lot ; essai sur le module (`TESTING.md` 9.3s) bon.

## Fait

| Lot | Contenu | État |
|---|---|---|
| 26a | ADR D-068, index `journal/README.md`, plan `etape-26-catalyst.md`, `PLAN.md`, feuille de route (la « seconde applet de déclenchement » retirée, `NOTES` à quatre voies ajouté) | ✅ |
| 26b | `bank.rs` (banques `NUMERIC` 72, `MOTHER` 15, `EUCLID` 33) et `lanes.rs` (voies `SHIFT` / `MULT` / `SWAP`, accents, compteur sur 48 pas) ; 11 tests unitaires | ✅ |
| 26c | `CatalystApp`, guide, `AppId::Catalyst` dans `TRIGGERS`, 7 tests `Standalone`, 2 tests d'intégration (`tests/catalyst.rs`), scénario `catalyst` ; 21 scénarios recalés d'un appui de `down` (écrans inchangés), tests du menu et de `tui.rs` ; `README.md`, `docs/agents/code-map.md`, `TESTING.md` 9.3s | ✅ |
| 26d | Revue en contexte neuf, ci-dessous, et corrections | ✅ |
| — | Après la revue, à la demande de l'utilisateur : les choix des ports nommés `TRIG1`–`TRIG4` et `ACC1`–`ACC4` (au lieu de `T1`–`T4`, `A1`–`A4`), plus explicites | ✅ |
| 26e | À la demande de l'utilisateur (D-068 R1) : mode `PRODUCT` (masques `0x0F0F` et `0xF003` du Numeric Repetitor sur les voies 3 et 4, puis le produit) ; `MOTHER` de 15 à 30 motifs, les quinze ajoutés tirés de la liste de Toussaint (2005, lue dans l'article) dans la rotation où ils se jouent, de 4 à 16 pas ; compteur bouclant sur 720 720 pas (PPCM de 1 à 16) ; 3 tests ajoutés, écrits avec le code et non vus échouer d'abord ; revue en contexte neuf, ci-dessous | ✅ |
| 26f | À la demande de l'utilisateur (D-068 R2) : le nom du motif entre `PRIME` et sa valeur, quand il en a un (les 30 de `MOTHER`, 8 de `NUMERIC`, 10 de `EUCLID`), en formes courtes (`4/FLOOR`) ; 4 tests ; écran `catalyst` régénéré ; revue en contexte neuf, ci-dessous | ✅ |
| 26g | À la demande de l'utilisateur : `PATTERNS.md`, le catalogue des motifs (formules ; chaque motif dessiné `■`/`◆`/`·`/`│`, ses coups, ses intervalles ; exemples des quatre modes et des accents), tableaux et exemples écrits par `tests/catalyst_patterns.rs` (`UPDATE_PATTERNS=1`) ; la version web rend les pages compagnes d'un guide (`xtask/src/guides.rs`, D-064 R4) ; revue en contexte neuf, ci-dessous | ✅ |
| 26h | À la demande de l'utilisateur (D-068 R3) : le nom du motif à la place du libellé `PRIME`, le libellé gardé pour un motif sans nom ; test de place renommé `every_name_fits_left_of_prime_s_value` ; écran `catalyst` régénéré ; revue en contexte neuf (sous-agent Claude Code) : aucun bug, trois détails corrigés (la note sur ses tests, R3 qui cite le lot et l'entrée qui cache le numéro, la largeur de la valeur tirée de la plus grande banque plutôt que `"72"` écrit en dur) | ✅ |
| 26i | À la demande de l'utilisateur (D-064 R4) : dans la version web, les liens du panneau des guides s'ouvrent dans le panneau sans ajouter de pas à l'historique de la page ; un bouton *Back* parcourt l'historique propre au panneau, puis revient à la liste des guides, où il se désactive ; *open in a new tab* suit la page affichée. Essayé dans Chrome sur `cargo xtask web` servi en local : `history.length` resté à 2 de la liste au catalogue et retour, *Back* jusqu'à la liste puis désactivé ; catalogue vu dans le panneau, schémas alignés ; revue en contexte neuf, ci-dessous | ✅ |
| 26j | À la demande de l'utilisateur (D-068 R4) : les noms en entier (`FOUR ON FLOOR`, `SON CLAVE`, `RUMBA CLAVE`, `BOSSA NOVA`, `OFF-BEATS`, `ROCK KICK`, `KHAFIF-E-RAMAL`, `AGSAG-SAMAI`, `TUAREG BENDIR`, `VENDA CLAP`), tous tenant à gauche de la valeur ; `MOTHER` 30 devient la cloche Ngbaka-Maibo, E(9,16) depuis son avant-dernier coup selon Toussaint, `NGBAKA-MAIBO` aussi dans `EUCLID` ; catalogue et écran régénérés ; revue en contexte neuf (sous-agent Claude Code) : aucun bug, le test de rotation vu échouer sur l'ancien motif ; corrigés : l'alignement de l'exemple d'accents du catalogue (noms plus longs), deux noms du guide coupés sur deux lignes | ✅ |
| 26k | À la demande de l'utilisateur (D-068 R5) : `PRODUCT` renommé `MASK`, ce qui le distingue de `MULT` ; `MODIFY` ordonné `SHIFT`, `MULT`, `MASK`, `SWAP`, du plus proche de `PRIME` au plus éloigné ; relu avec les gates (qui vont dans une pull request à part) par un sous-agent Claude Code en contexte neuf : rien sur `MASK` | ✅ |
| 26l | Essai sur le module (`TESTING.md` 9.3s), bon (2026-12-21, par l'utilisateur) ; clôture | ✅ |

Les tests de 26b, 26c, 26f et 26g ont été écrits avec le code, pas avant : ils n'ont pas été vus échouer d'abord.
Celui de 26h est le test de place de 26f renommé, sa borne élargie : il ne pouvait pas échouer d'abord.

## Empreinte (`cargo xtask size`, 2026-12-15)

| | Valeur |
|---|---|
| `CATALYST`, code estimé par ses symboles | 4 630 o (4,5 Kio), 24 fonctions |
| `CATALYST`, état | 140 o (`Instance` inchangé) |
| `.text` (ITCM, 320 Kio) | 264 640 o, 63 040 o (61,6 Kio) libres |

## Revue 26d (2026-12-15)

Sous-agent Claude Code en contexte neuf, brief `docs/agents/review.md`, sur le diff non commité de la ligne contre
`master` ; partie matérielle sans objet (ni `oc-board`, ni `unsafe`, ni flash, ni interruption audio). Constats et
suites :

1. Le titre prenait le pas latché mais la longueur du `PRIME` du panneau, sans son entrée (`01/16`…`08/16` sur un
   tresillo choisi par CV ; `12/08` après un changement de banque à l'arrêt). Corrigé : en marche, pas et longueur
   latchés ensemble ; armé, la longueur que donnent `PRIME` et son entrée.
2. L'échelle de l'entrée de `PRIME` couvrait toujours 72 motifs : un LFO ajusté restait sur le dernier motif de
   `MOTHER` 80 % du temps. Corrigé : l'échelle, le balayage et l'accélération de l'encodeur suivent la taille de la
   banque ; test `an_input_on_prime_stays_within_the_bank` (une entrée à 5 V tenue au dernier motif de `MOTHER`,
   balayage de 0 à 1,4 V).
3. « lane », « bank », « timeline » avaient déjà un sens dans le glossaire. Corrigé : lignes `pattern`, `bank (of
   patterns)`, `lane (of CATALYST)`, `hit`, `accent` dans `docs/GLOSSARY.md` ; « timeline » remplacé par « pattern ».
4. Le chemin CV de `PRIME` n'était pas testé : test du point 2.
5. ADR ambiguë sur l'accent (« that lane's last hit ») : « its own last hit ».
6. `Lanes::step` : « below `CYCLE` ».
7. Rien ne vérifiait que chaque longueur de motif divise 48 : assertion ajoutée à `every_pattern_fits_its_length`.
8. `every_value_fits_its_column` ne vérifiait que les valeurs par défaut : tous les noms de choix, `PRIME` 72,
   `FACTOR` 15.
9. L'accélération de `PRIME` sur 72 valeurs dans une banque de 15 : avec le point 2.

## Revue 26e (2026-12-15)

Sous-agent Claude Code en contexte neuf, sur le diff du lot contre le commit de 26c–26d. Constats et suites :

1. York-Samai dans la mauvaise rotation (`x x x x . x`, départ au troisième coup) : corrigé, `x x x x x .`, départ
   au deuxième coup de E(5,6) comme le dit l'article ; test `the_added_mother_patterns_are_toussaint_s_in_their_rotation`,
   qui transcrit à part les formes imprimées et le coup de départ de chacun des quinze ; vu échouer sur
   l'ancienne rotation, puis passer.
2. La ligne du lot ne disait pas si ses tests avaient été vus échouer : dit (non).
3. « Deux mesures impaires du XXᵉ siècle » faux pour Moussorgsky (1874) : « Zappa, Moussorgsky ».
4. `TESTING.md` 9.3s, étape 2, imprécis sur les longueurs : corrigé.
5. Le « Fait quand » de 26f oubliait `PRODUCT` et un motif de longueur impaire : ajoutés.
6. Commentaire de test (« every step ») : « every other step ».
7. `factor_zero_gives_the_prime_in_every_mode` ne vérifiait pas `PRODUCT` sur la voie 2 : vérifié.
8. Deux styles pour la même conversion `u32` → `usize` : un seul.
9. L'ordre des bits des masques du Numeric Repetitor n'est pas publié pas à pas : l'ADR dit qu'il est déduit de son
   manuel, le guide parle de produits « à la manière » du Numeric Repetitor.

## Revue 26f (2026-12-16)

Sous-agent Claude Code en contexte neuf, sur le diff du lot. Aucun bug (les huit index de `NUMERIC` vérifiés par
un script indépendant comme toutes ses rotations de motifs de `MOTHER`). Suites :

1. Ligne 26f hors du tableau et sans revue : corrigé.
2. `E(7,12)` nommé `BEMBE` dans `EUCLID`, `MPRE` dans `MOTHER` : `MPRE` partout ; test
   `a_name_euclid_shares_with_mother_is_a_rotation_of_it`.
3. `E(4,16)` n'est pas dans la liste de Toussaint (vérifié dans l'article) : « neuf noms de Toussaint, plus
   `4/FLOOR` ».
4. Guide : `NUMERIC` 1 est bien dans la rotation jouée : « possibly in another rotation ».
5. ADR, champ 3 : quels motifs de `NUMERIC` et `EUCLID` sont nommés, dit exactement.
6. Commentaire de `NAME_GAP` : l'écart minimal, pas un écart de chaque côté.
7. Aucun test ne vérifiait un nom partagé : test du point 2.
8. `TESTING.md` 9.3s : un nom de `NUMERIC`, un de `EUCLID`, une absence de nom.

## Revue 26g (2026-12-16)

Sous-agent Claude Code en contexte neuf. Aucun bug : l'exemple d'accents refait à la main, `MULT` et `PRODUCT`
vérifiés. Suites :

1. `MULT` parlait de « facteur » pour `f + 1`, et les retenues ne font pas qu'ajouter des coups : reformulé.
2. Les formules comptaient les pas depuis 0 sans le dire : dit.
3. Rien ne disait dans le catalogue qu'un nom de `NUMERIC` ou `EUCLID` peut être une rotation : une phrase avant
   les tableaux.
4. Les masques sur un motif court : dit.
5. Générateur : message d'erreur sur un marqueur de fin manquant.
6. `guides.rs` : une page compagne nommée `index`, ou deux homonymes, écraserait une page : refusé, test
   `a_companion_named_index_is_refused` ; le lien vers la page compagne porte l'empreinte de sa source (`?v=`).
7. D-064 : un point au champ 4, la ligne *Commits* sans mention de branche.

## Revue 26i (2026-12-16)

Sous-agent Claude Code en contexte neuf. Un bug : `sim.js`, module différé, pouvait s'abonner au chargement du
panneau après que sa première page (la liste) avait fini de charger ; ses liens n'étaient alors pas pris en charge,
et le défaut corrigé revenait au premier chargement. Corrigé : la page déjà chargée est prise en charge au démarrage.
Détails corrigés : l'adresse d'un lien prise résolue (`link.href`, jamais d'exception avant `preventDefault`), un
lien vers la page affichée ou un double clic ne double plus une étape, seuls les liens sous `guides/` restent dans le
panneau, `Back` revient à `guides/` même sans `index.json`, l'en-tête du panneau passe à la ligne sur un écran
étroit, la flèche du bouton cachée aux lecteurs d'écran, D-064 reformulé. Reste comme sur toute la page : la barre
d'espace sur un bouton met le module en pause.

## Réserves

* Une horloge de triggers de 1 ms donne des sorties de 1 ms : à vérifier sur les modules de percussion en aval.
