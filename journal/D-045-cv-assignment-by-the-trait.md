# D-045 — L'assignation des CV par le trait `App` : un mécanisme commun, atteint par la sonde

| | |
|---|---|
| **Identifiant** | D-045 |
| **Date** | 2026-11-22 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | `cab6b5d` (ADR et plan) ; `fc4c04c` (cœur, 12b), `06c97b8` (protocole 8, 12c), `0cc4889` (CLI, 12d), `8b44f2b` (page web, 12e), `e25b47d` (pile, 12f) ; adoptée en `1a6d35b` ; `CENTER` de la page à la clôture de l'étape (12g) |
| **Relations** | prolonge D-035 (le sous-menu d'assignation) et D-036 (sa mécanique dans `oc_core::modulation`) ; étend le modèle de D-043 (trait `App`, protocole de la sonde) ; prépare la persistance des assignations (réserve de l'étape 8, D-028) |

## 1. Contexte

La sonde règle les paramètres d'une app par le trait `App` (`param_specs`, `get`, `set`, D-043) ; `ParamSpec::assignable`
dit déjà qu'un paramètre prend une CV. Mais l'assignation elle-même (`modulation::Assign` : entrée, `SCALE`, `SHIFT`,
`MIN` / `MAX`, effet) ne se lit ni ne se règle que sur le panneau : la page web montre une marque CV sans rien
derrière.

Sur le module, le sous-menu est commun (`modulation::editor::AssignEditor`, D-036), mais l'état qui l'entoure est
recopié dans chacune des trois apps qui prennent des CV (`TONE`, `RATCHET`, `SUPERSAW`) : un tableau
`assigns: [Assign; N]`, un `assigning: Option<AssignEditor>`, les dernières CV, les accesseurs `assign()`,
`assigning()`, la lecture d'une entrée, l'ouverture, `follow`, `observe` et le dessin du sous-menu.

Constat : dans les trois apps, l'emplacement d'un `Assign` est **le rang du paramètre parmi les `assignable`** de ses
`PARAM_SPECS` (`RATCHET` : `COUNT` 0, `FIRST` 1, `SHAPE` 2, `PROB` 3, les faces `GATE` et `DIVISION` n'en prenant
pas). L'index d'un paramètre suffit donc à nommer son assignation, sans table propre à chaque app.

## 2. Options envisagées

* **A — par app, des actions de sonde.** Chaque app expose ses assignations comme des paramètres de plus
  (`NOTE CV`, `NOTE SCALE`…). Rien à changer au protocole, mais six paramètres de plus par réglage assignable, des
  noms inventés par app, et la page ne sait pas qu'ils forment un sous-panneau.
* **B — au trait, emplacement par le rang parmi les `assignable`.** Le trait gagne `assigns()` / `assigns_mut()`
  (la tranche des assignations de l'app) et `assign_sweep(param)`, la plage qui balaie le paramètre ;
  `assign(param)` / `set_assign(param, assign)` s'en déduisent, une fois pour toutes, en méthodes de `dyn App` :
  en méthodes par défaut du trait, chaque app en aurait une copie dans sa table (≈ 1,9 Kio de `.text` pour sept
  apps, mesuré en 12b). L'état et l'aiguillage du sous-menu sortent dans un
  type commun de `modulation`. Le protocole gagne `GetAssign` / `SetAssign` et une réponse `Assign`.
* **C — un registre de modulations dans le moteur**, hors des apps, que le moteur appliquerait avant `update`.
  C'est la forme d'un routage interne à venir, mais l'effet d'une CV sur une valeur (`MUL` sur un compte, `SET` sur
  une note) est propre à l'app (D-036) : le moteur devrait connaître ce que chaque paramètre veut dire.

## 3. Ce que l'assistant a proposé

B. L'app reste propriétaire de ses assignations et de ce qu'elles font à ses valeurs ; le trait n'en voit qu'une
tranche et une plage. Une valeur venue de la sonde passe les mêmes bornes que le panneau (`Assign::check`, comme
`ParamSpec::check`). `CENTER`, qui a besoin des lectures vues, se fait côté hôte : la sonde lit les CV dans `Stream`
et appelle la même fonction `Assign::center` que le module, avec la plage `assign_sweep` ; le module n'a pas à garder
de fenêtre de lectures hors du sous-menu. `DescribeApp` envoie l'assignation de chaque paramètre assignable après son
`Spec`, pour que la page n'ait qu'un échange à faire. La page bâtit un seul sous-panneau, instancié sous chaque réglage
assignable.

## 4. Ce que nous avons décidé, et pourquoi

B, adoptée le 2026-11-22 sur les deux critères posés à la proposition :

* **les écrans de référence restent identiques** après la mise en commun dans `Modulations` (12b) : les scénarios
  d'`oc-sim` passent sans `UPDATE_SCREENS` ;
* **la CLI règle une assignation sur le module** (12d) : `cargo probe assign supersaw detune input=cv2 effect=add`
  appliquée, relue par `assign` et marquée `+CV2` à l'écran ; `cargo probe app` décrit les six applets.

Pourquoi B : l'app garde ce qu'une CV fait à ses valeurs (D-036), le trait n'en voit qu'une tranche et une plage, et
l'index d'un paramètre suffit à nommer son entrée, si bien que le panneau, la sonde, la CLI et la page web passent par
un seul mécanisme sans code propre à chaque app. Deux précisions venues de la mise en œuvre :
`assign` / `set_assign` sont des méthodes de `dyn App`, pas des méthodes par défaut du trait (une copie par table
d'app coûtait ≈ 1,9 Kio de `.text`) ; `CENTER` se fait côté hôte, sur les lectures de `Stream`, avec le même
`Assign::center`.

Restaient à essayer sur le module, sans enjeu pour la décision : le sous-panneau web champ par champ (TESTING 9.1c) et
`--center` sous un LFO (TESTING 9.1b) ; essayés, concluants (2026-11-24). Le plan est
`docs/plan/etape-12-assignation-sonde.md`, l'avancement `docs/plan/avancement/etape-12.md`.

### Complément du 2026-11-24 : `CENTER` dans la page

La page gagne le `CENTER` de la CLI, sans rien changer à la décision : elle lit le flux à chaque tick pendant
quelques secondes, garde les échantillons sur une durée de l'horloge du module, comme `cargo probe`, et
ajuste l'entrée par `oc_probe::apps::centered`, donc par le même `Assign::center` que le module. Firmware inchangé.

## 5. Ce qui nous ferait changer d'avis

* Une app dont l'assignation ne suit pas le rang des `assignable` (deux paramètres partageant une entrée, un
  paramètre à deux entrées) : il faudrait une table explicite paramètre → emplacement.
* Le routage entre apps (D-043, à terme) qui demanderait qu'une modulation vienne d'ailleurs qu'une entrée CV : C
  redeviendrait d'actualité, l'`Assign` gagnant une source plus générale.
* `CENTER` côté hôte trop imprécis (la sonde échantillonne `Stream` moins souvent que le module ne lit ses CV) :
  une action `Center` sur le module, avec une fenêtre gardée par emplacement.

## Révision du 2026-12-05 : les assignations quittent l'applet (D-056)

Les assignations et leurs lectures ne sont plus gardées par chaque applet dans un `Modulations<N>`, une case par
réglage assignable, mais par l'hôte, dans une réserve commune où une entrée n'existe que pour une assignation
différente de `Assign::NONE` (D-056). L'emplacement d'une entrée reste le rang du réglage parmi les `assignable` ; la
sonde garde `GetAssign` / `SetAssign`, qui passent par `AppHost` au lieu de `dyn App::assign` / `set_assign`, et
gagne le refus `Full`. L'applet ne garde que l'état de son sous-menu (`AssignMenu`).
