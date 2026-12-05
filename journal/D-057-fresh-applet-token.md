# D-057 — Une applet neuve : une constante écrite en place, puis démarrée, gardée par un jeton

| | |
|---|---|
| **Identifiant** | D-057 |
| **Date** | 2026-12-05 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée |
| **Commits** | branche `stack-in-place` (PR #50, issue #38) : cette entrée avec le code qu'elle décrit |
| **Relations** | précise le trait `App` de D-043 ; budget de pile de D-038 ; s'appuie sur D-056 (états d'applet réduits) ; `oc-core` sans `unsafe` (D-002) |

## 1. Contexte

Construire une applet à l'exécution (`Self::App(App::new())`) la bâtit sur la pile puis la déplace : Rust ne promet pas
de construire en place, et LLVM ne superpose pas les bras d'un `match`. `Instance::new` portait ainsi un temporaire de
chaque applet, sur le chemin le plus profond de la boucle (D-038, issue #38). Écrire une **constante** directement là
où vit l'applet supprime ces temporaires (mesures : `docs/plan/avancement/pile-38.md`).

Une applet n'est pas toujours une constante : `MELODY` tire sa séquence au départ, ce qu'une `const fn` ne peut pas
faire. Il faut donc deux temps : la constante, puis un démarrage sur place. Entre les deux existe une applet **non
démarrée**, qu'il ne doit pas être possible de faire tourner, d'afficher ou de copier dans un emplacement. Un premier
essai (`App::start`, vide par défaut, appelé par `Instance::restart`) changeait le sens de `MelodyApp::new` (plus de
séquence) et laissait l'appel à `start` à la discipline de chaque appelant : rien n'empêchait de l'oublier. L'exigence
de l'utilisateur : que le chemin d'initialisation soit sûr par construction, indépendamment des tests.

## 2. Options envisagées

1. **Encapsulation et test** : la constante en `pub(crate)`, seul `restart` l'utilise ; `new()` rend une applet
   démarrée ; un test compare `Instance::new(id)` à `XApp::new()` pour chaque applet. Sans `unsafe`, mais la garantie
   dans `oc-core` repose sur le test.
2. **Typestate par valeur** : `Blank<A>` distinct de `A`, `fn start(self: Blank<A>) -> A`. Garanti par le type, mais
   `start` prend et rend l'applet par valeur : c'est le déplacement qu'on cherche à supprimer.
3. **Typestate sur place par `MaybeUninit`** : la place est un `MaybeUninit<A>` tant que l'applet n'est pas démarrée,
   une seule fonction l'écrit, la démarre et rend `&mut A`. Il faut alors refaire `Instance` en union étiquetée à la
   main (`app`, `app_mut`, `find`, `Clone`, `Debug`, constantes), avec de l'`unsafe` dans `oc-core`, contraire à
   D-002, et un invariant que le compilateur ne vérifie plus.
4. **Un jeton de capacité** : un type vide `fresh::Blank`, au champ privé, que seul le module `apps::fresh` peut
   fabriquer. La constante d'une applet s'obtient par `const fn blank(_: Blank) -> Self`, son démarrage par
   `App::start(&mut self, _: &Blank)` : sans jeton, ni l'une ni l'autre. Le module `fresh` est le seul à en tenir, et
   ses deux chemins démarrent toujours l'applet.

## 3. Ce que l'assistant a proposé

D'abord l'option 1, puis, sur l'exigence d'une garantie indépendante des tests, l'option 4 ; l'option 3 esquissée
pour en montrer la portée et écartée.

## 4. Ce que nous avons décidé, et pourquoi

**L'option 4.**

* **`apps::fresh`** tient le jeton (`Blank`, taille nulle, champ privé, ni `Clone` ni `Copy`) et les seuls chemins vers
  une applet neuve :
  * `Instance::restart(&mut self, id)` : la constante de l'applet écrite bras par bras dans `*self`, puis `start`
    sur place ; `Instance::new` passe par lui ;
  * `fresh::started(blank)` : la constante prise par valeur puis démarrée, pour `XApp::new()` (tests, bancs,
    `Default`), hors du chemin du firmware.
* **Chaque applet** fournit `pub const fn blank(_: Blank) -> Self` (ses réglages par défaut, rien de calculé),
  `pub fn new() -> Self` qui passe par `fresh::started`, et implémente `App::start(&mut self, _: &Blank)`, **sans
  implémentation par défaut** : chaque applet écrit le sien, vide s'il n'y a rien à calculer.
* **`new()` garde son sens** : une applet prête, `MELODY` avec sa séquence tirée.
* **`Instance::NOTHING`**, la constante des emplacements vides, est écrite dans `fresh` : `NOTHING` n'a pas d'état,
  son `start` est vide.

Pourquoi : la garantie vient du compilateur (visibilité d'un champ), sans `unsafe` et sans changer la forme
d'`Instance`. Qui n'est pas dans `fresh` ne peut ni obtenir une applet non démarrée ni démarrer une applet ; ce qui
doit être relu se limite à un module de quelques dizaines de lignes, comme les modules `unsafe` du firmware.

Limite connue : le module d'une applet peut toujours écrire `Self { .. }` lui-même, ce qu'aucune règle de visibilité
n'empêche ; c'est le corps de son `blank`, et nulle part ailleurs.

## 5. Ce qui nous ferait changer d'avis

* Une applet dont le démarrage a besoin d'un contexte (l'hôte, une assignation, le temps) : `start` prendrait alors
  plus qu'un jeton, et la question de qui le fournit reviendrait.
* Une version de Rust qui construit en place de façon garantie (ou des `const fn` capables du tirage de `MELODY`) :
  le jeton et le démarrage en deux temps deviendraient inutiles.
* Un jeton qui fuit : une fonction qui en rendrait un hors de `fresh` annulerait la garantie ; `Blank` ne doit jamais
  devenir `Clone`, `Copy` ou `Default`.
