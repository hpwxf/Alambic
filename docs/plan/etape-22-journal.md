# Étape 22 — journal en anglais, texte en vigueur d'abord ; guides des applets

Plan de reprise de l'étape 22. Les lots 22a à 22d sont faits ; ce fichier sert surtout au lot 22e, la migration de
tous les ADR existants au nouveau format. Décisions : journal/D-001 (R3), journal/D-063 (R0, R1).

## État au 2026-12-06

Branche `journal-and-guides`, partie de `master` à `f084be5`, **non poussée**, neuf commits :

| Commit | Contenu |
|---|---|
| `e364f20` | nouveau format du journal (`journal/README.md` en anglais, index des décisions en vigueur), `docs/GLOSSARY.md`, D-001 consolidée en anglais (R3) |
| `e93e3cd` | D-063 : un répertoire par applet, test `xtask/tests/applet_guides.rs` |
| `c9c6b2e`, `8228229`, `e0ea01a`, `6f6a0d6` | guides de `RATCHET`, `RECORDER`, `TONE`, `SCOPE` |
| `a006026` | guides de `-`, `DIAGNOSTIC`, `GFX DEMO` (outils de développement) ; D-063 R1 : toutes les applets ont un guide, sans exception |
| `b9e098d` | relecture des six guides existants contre le code |

**Dans l'arbre de travail, non commités** : `journal/D-027-calibration-in-core.md` et
`journal/D-047-melody-applet.md`, brouillons consolidés en anglais d'une session précédente, gardés pour le commit de
traduction. À relire selon la méthode ci-dessous avant de les commiter : ils ont été écrits avant certaines règles
(D-027 garde au champ 3 les 13 étapes et les commandes de l'assistant de calibration, détail d'usage qu'on pourrait
renvoyer au `README.md` racine, section *Calibration*).

## Lot 22e — migrer les ADR existants

**Périmètre** : D-002 à D-062, sauf D-001 et D-063 (déjà au format) ; D-027 et D-047 à finir depuis leurs brouillons.
Chaque entrée passe en anglais et au format de `journal/README.md` : texte en vigueur (champs 1 à 5), puis
`## Revisions` (`R0` la décision initiale, `R1`… datées, ancres `<a id="rN"></a>`), glossaire `docs/GLOSSARY.md`.

### Méthode, par entrée

1. **Lire l'entrée entière**, révisions et points ouverts compris, et les entrées qui la révisent ou qu'elle révise
   (champ *Relations*).
2. **Vérifier l'état en vigueur contre le code**, pas contre le texte : noms de réglages, valeurs, chemins, ports,
   défauts, formats. Le texte a dérivé plusieurs fois sans révision : `PROB` devenu `CHANGE` (décidé dans D-058, absent
   de D-047), les pas de `MELODY` sauvegardés (D-050) alors que son guide disait le contraire, des commentaires de
   module qui donnaient encore à `up` / `down` des rôles perdus avec D-046.
3. **Consigner une dérive trouvée** comme une révision datée du jour, marquée « recorded on consolidation », avec la
   décision qui l'a causée.
4. **Rédiger** :
   * en-tête : `Date` = date de la dernière révision, avec son lien ; `Status` en anglais (`adopted`,
     `adopted, revised`, `adopted (retrospective)`, `proposed`, `abandoned`) ;
   * champ 2 par axe de choix, les options écartées aux révisions comprises ;
   * champ 3 : les choix seulement ; le détail d'usage renvoie au guide de l'applet ou au code ;
   * champ 4 : « X rather than Y » ;
   * champ 5 : les signaux encore valables ; les caducs dans la révision qui les a rendus caducs ;
   * révisions dans l'ordre des dates, résumées ; le détail reste dans `git log`, sauf un raisonnement dont une autre
     entrée dépend (ex. D-047 R4, la durée des pas, sur lequel s'appuie D-058).
5. **Ne pas dire qui a proposé quoi** ; une option défendue puis écartée va au champ 2, sa raison au champ 4. **Ne
   jamais inventer une raison** absente de la trace : écrire « rejected at review ». (Une première consolidation de
   D-047 avait inventé trois justifications, retirées depuis.)
6. **Termes** : ceux de `docs/GLOSSARY.md` ; un terme nouveau y entre dans le même commit.
7. **Mettre à jour** la ligne de l'index de `journal/README.md` (la décision en vigueur seule, statut en anglais) et,
   si la valeur actée change, la ligne de la table « Décisions actées » de `PLAN.md` (en français).
8. **Garder les renvois** : le code et les guides citent « journal/D-0NN, revision of AAAA-MM-JJ » ; les titres des
   `Rn` gardent leur date pour que ces renvois restent lisibles. Ne pas réécrire ces commentaires.

### Découpage

Un commit par entrée, message en anglais, documentation seule. Ordre proposé, du plus utile au moins utile :

| Lot | Entrées | Remarque |
|---|---|---|
| 22e1 | D-027, D-047 | finir les brouillons de l'arbre de travail |
| 22e2 | D-058, D-049, D-050 | liés à `MELODY` ; D-058 doit reprendre en entier le raisonnement de D-047 R4 |
| 22e3 | D-026, D-033, D-038, D-046, D-061 | les plus révisées ; leurs lignes d'index ont été réécrites d'après les seuls titres de révision, à vérifier |
| 22e4 | D-028, D-029, D-030, D-032, D-037, D-039, D-040, D-048, D-051, D-054, D-060, D-062 | révisées, de taille moyenne |
| 22e5 | D-002 à D-025 | rétrospectives pour la plupart ; « not recorded at the time » là où la trace se tait ; leurs points ouverts du 2026-11-16 à reprendre (`docs/plan/revue-decisions-2026-11-16.md`) |
| 22e6 | D-031, D-034, D-035, D-036, D-041 à D-045, D-052, D-053, D-055 à D-057, D-059 | le reste |

### Fin de l'étape

* `journal/README.md` : quand aucune entrée n'est plus en français, retirer le paragraphe *Transition* et la phrase
  sur les statuts en français ; le glossaire garde sa colonne française pour lire l'historique de git.
* CI locale complète (`AGENTS.md`, *Definition of done*), puis pousser la branche et ouvrir la PR. Les commits de
  documentation seule peuvent porter le marqueur de saut de CI, **jamais en tête d'un push** (`AGENTS.md`).
* Écrire `docs/plan/avancement/etape-22.md` et réduire la section de l'étape dans `PLAN.md` à une ligne.

## Repéré, hors de ce lot

* `SCOPE` affiche `CV1` dans son titre, et sa sonde nomme son observable `CV1`, quelle que soit la source que la page
  de routage donne à `IN` (`apps/scope/mod.rs`) ; le guide le dit tel quel. À corriger dans le code si l'on veut le
  nom de la source réelle.
* Le guide d'`ENTROPIC` décrit l'écran au pixel près et les formules DSP ; la relecture de 22d ne les a pas vérifiés.
* Commentaires de code devenus faux, relevés pendant la migration de 22e (à corriger dans un lot de code) :
  * `crates/oc-core/src/apps/mod.rs` : `App::id` appelle l'indice d'`AppId` « sa clé persistée », et les docs
    d'`AppId::Ratchet` et `AppId::Melody` en donnent la raison (l'applet de démarrage sauvée par son indice) : plus
    vrai depuis le format 5 des réglages et les patchs par nom (D-043, D-060) ; la doc du trait `App` dit encore
    « le moteur fait tourner une applet à la fois » ; `AppId::Recorder` dit « jusqu'à quatre CV », deux depuis
    D-062 ;
  * `crates/oc-core/src/apps/rhythm/mod.rs` : l'éditeur « change le poids » ; il règle la durée propre du pas
    (D-058, révision du 2026-12-05, suite) ;
  * `crates/oc-core/src/buttons.rs` : « sans minuterie, rien à régler », faux depuis l'appui long (D-046) ;
  * `crates/oc-web/src/lib.rs` : `Firmware` dit valider « un ELF », un HEX passe aussi (D-031) ;
  * `TESTING.md` 9.1, étape 4 : l'écran de démarrage passerait au diagnostic ; depuis D-060 le dernier patch est
    rechargé (non vérifié).
