# Avancement — étape 22 : journal en anglais, guides des applets (D-001 R3, R4 ; D-063)

Étape close le 2026-12-06. Documentation seule : ni code ni mesure de firmware.

## Bilan

**22** — journal en anglais, guides des applets (2026-12-06) : ✅ format du journal (texte en vigueur d'abord, révisions datées, index des décisions en vigueur), glossaire `docs/GLOSSARY.md` ; un répertoire et un guide par applet, test de présence sans exception (D-063) ; D-002 à D-062 migrées et vérifiées contre le code, les dérives consignées en révisions datées ; D-001 R4 ; commentaires de code devenus faux corrigés, définition du « fini » d'`AGENTS.md` alignée sur la CI (D-017 R5)

## Ce qui est fait

* **Format du journal** (22a) : `journal/README.md` en anglais, texte en vigueur d'abord, révisions datées à la suite
  (`<a id="rN">`), index des seules décisions en vigueur ; glossaire `docs/GLOSSARY.md`.
* **Un répertoire et un guide par applet** (22b, 22c) : les treize applets, `-` et les outils de développement
  compris ; test `xtask/tests/applet_guides.rs` sans exception (D-063 R1).
* **Guides relus contre le code** (22d).
* **Migration des ADR** (22e) : D-002 à D-062 en anglais et au nouveau format, un commit par entrée, chacune vérifiée
  contre le code ; D-001 R4 clôt la transition (`journal/README.md` n'a plus de paragraphe *Transition*,
  `AGENTS.md` ne parle plus d'entrées en français). Glossaire : 40 termes de plus.

## Méthode de 22e

Plan et méthode : `etape-22-journal.md`, retiré (`git show dc069e5:docs/plan/etape-22-journal.md`). 22e1 à 22e3 (D-026, D-027, D-033, D-038, D-046,
D-047, D-049, D-050, D-058, D-061) à la main ; 22e4 à 22e6 par neuf sous-agents en parallèle, chacun dans un
worktree, ne touchant que ses fichiers d'entrée ; les lignes d'index de `journal/README.md` et la table « Décisions
actées » de `PLAN.md` appliquées ensuite, au moment d'intégrer chaque commit.

## Dérives trouvées contre le code

Chacune est une révision datée du 2026-12-06, « recorded on consolidation », qui nomme la décision qui l'a causée.
Les plus notables :

* D-033 : le titre et l'index disaient 48 kHz (47 619 Hz depuis le lot 7c) ; le moteur ne rend plus de voix (D-040).
* D-027, D-026 : l'assistant s'ouvre sur les réglages en vigueur (`CALIBRATE` sur la page globale, D-054) ;
  `TRIG DLY` gardé en µs, toujours affiché en ms (D-055), `ENC ACCEL` (D-059).
* D-047, D-049 : la page d'options n'a plus de geste sur `down` (D-046, D-054) ; les assignations du freeze passent
  par la réserve de l'hôte (D-056).
* D-038, D-046 : l'applet de démarrage a cédé la place au dernier patch (D-060) ; `NOTHING` est `-` (D-054).
* D-043 : l'indice d'`AppId` n'est plus persisté (patchs par nom) ; D-056 : seules `SUPERSAW` et `ACIDITY` partent
  avec `NOTE` sur `CV1`.
* D-028, D-059, D-060 : seul le format 5 des réglages est lu ; les traits viennent d'`embedded-storage-async`.
* D-053 : registre d'un `u64` par voie (63 ticks), pas d'un `u32`.
* D-016 : `cargo xtask flash` redémarre le module à 134 bauds depuis le 2026-11-25, sans entrée jusqu'ici.

## CI locale (2026-12-06)

`cargo fmt --check`, clippy hôte et cible, `cargo test --all-features` (1 151 tests), `cargo xtask build`,
`cargo xtask size` (24,5 Kio d'ITCM libres, pile 4 240 o libres) : tout passe.

## Suites (2026-12-06)

* Commentaires de code devenus faux, repérés pendant la migration, corrigés : `App` et `AppId` (plusieurs
  applets à la fois, indice ni persisté ni figé, `RECORDER` à deux voies), l'éditeur de `RHYTHM` (la durée du
  pas, son guide aussi), `buttons.rs` (seul l'appui long compte le temps), `oc-web` (un HEX passe aussi),
  `TESTING.md` 9.1 (le dernier patch rechargé au démarrage, la ligne `patch` du journal USB).
* La définition du « fini » d'`AGENTS.md` reprend les trois commandes que la CI passait seule
  (`cargo xtask hex`, `cargo xtask flash --dry-run`, `cargo bench --no-run`) : D-017 R5.
* D-026 : `TRIG DLY` est gardé en µs mais toujours affiché et réglé en ms ; la formulation qui laissait croire
  le contraire est corrigée.
* CI locale avec ces trois commandes : tout passe.

## Repéré, hors de l'étape

Repris du plan de l'étape, retiré.

* `SCOPE` affiche `CV1` dans son titre, et sa sonde nomme son observable `CV1`, quelle que soit la source que la page
  de routage donne à `IN` (`apps/scope/mod.rs`) ; le guide le dit tel quel. À corriger dans le code si l'on veut le
  nom de la source réelle.
* Le guide d'`ENTROPIC` décrit l'écran au pixel près et les formules DSP ; la relecture de 22d ne les a pas vérifiés.
