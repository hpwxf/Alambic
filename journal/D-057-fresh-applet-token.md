# D-057 — Une applet neuve : une constante écrite en place, puis démarrée, gardée par un jeton

| | |
|---|---|
| **Identifiant** | D-057 |
| **Date** | 2026-12-05 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée deux fois (2026-12-05 : `Unstarted`, puis `blank` rend un `Unstarted` ; voir en fin) |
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

## Révision du 2026-12-05 : l'oubli de `start` rendu impossible (`Unstarted`)

**Ce qui manquait.** Le jeton dit *qui* peut fabriquer et démarrer une applet, pas *que* `start` soit appelé : dans
`apps::fresh`, un nouveau chemin qui écrit une constante et oublie `start` compilait. Seule la relecture le voyait
(relevé par l'utilisateur).

**Ce qui change.** Une constante d'applet ne sort plus de `fresh` que sous une forme qui oblige à la démarrer :

* **par valeur** : `fresh::blank(make) -> Unstarted<A>`, dont le champ est privé ; l'applet ne s'obtient que par
  `Unstarted::start(self) -> A`. Un vrai typestate : oublier `start`, c'est ne pas avoir d'applet, ce que le
  compilateur refuse dès qu'on veut s'en servir. Chaque applet : `new()` = `fresh::blank(Self::blank).start()`.
  Déplacement par valeur, hors du chemin du firmware. `fresh::started` disparaît.
* **sur place** : `write_blank(instance, id) -> UnstartedIn<'_>`, seule fonction qui écrit une constante dans une
  `Instance` ; le garde ne tient qu'un pointeur, et son `Drop` démarre l'applet. `Instance::restart` se réduit à
  `drop(write_blank(self, id))`. Le typestate par valeur ne s'applique pas ici (la constante est déjà dans
  l'`Instance`), d'où le garde.
* **`clippy::mem_forget` interdit dans `oc-core`** : oublier le garde par `mem::forget` ne compile plus.

**Ce qui reste possible**, chaque fois explicite : `ManuallyDrop::new(garde)` (aucun lint ne l'interdit) ; écrire
`Self { .. }` dans le module d'une applet (le corps de son `blank`) ; `Instance::NOTHING`, la seule constante écrite
hors d'un garde, `NOTHING` n'ayant ni état ni démarrage. Le jeton n'est fabriqué que par `blank`,
`Unstarted::start`, le `drop` d'`UnstartedIn`, les bras de `write_blank` et `Instance::NOTHING`, aucun ne le rendant
ni ne le gardant.

**Coût** : une quarantaine de lignes dans `fresh.rs` ; pile, cadres et tailles inchangés (le garde est inliné dans
`restart`, `.rodata` +8 o). Un troisième doctest `compile_fail` vérifie qu'on ne prend pas l'applet d'un `Unstarted`
sans la démarrer.

## Révision du 2026-12-05, suite : `blank` ne rend plus une applet nue

**Ce qui restait.** `blank(_: Blank) -> Self` rendait une applet nue, non démarrée : là où il y a un jeton (dans
`fresh`), on pouvait encore la prendre et s'en servir sans la démarrer (relevé par l'utilisateur).

**Ce qui change.** `blank(token: Blank) -> Unstarted<Self>` : l'applet sort de sa constante déjà enfermée, par
`Unstarted::new(app, token)` (une `const fn`, qui prend elle aussi le jeton). `fresh::blank(make)` ne fait plus que
fournir le jeton. Une applet non démarrée n'existe plus nue qu'à trois endroits, tous dans `fresh.rs` et visibles à la
relecture : le corps d'`Unstarted::start`, les bras de `write_blank` (`const { App::blank(Blank(())).0 }`, la
constante passée aussitôt au garde) et `Instance::NOTHING` ; plus le littéral `Self { .. }` dans le corps du `blank`
de chaque applet, que Rust ne permet pas d'interdire au module qui définit le type. Pile, cadres et tailles
inchangés : la projection `.0` se fait dans le bloc `const`, la constante reste écrite en place.

