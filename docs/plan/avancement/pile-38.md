# Pile : temporaires de construction (issue #38) (avancement, 2026-12-05)

Travail hors étape, sur la branche `stack-in-place`, posée sur `master` `0985a78` (réserve d'assignations D-056,
`ACIDITY`). Mesures : `cargo xtask size` (estimation statique, D-038) et prologues lus dans `llvm-objdump`, sur
`master` puis sur la branche.

## 1. `Sound::apply` : l'état neuf écrit en place

`Generator::start()` devient une constante, `Generator::START` ; quand un emplacement change de genre, `Sound::apply`
range la constante dans l'état puis l'applique par une réemprunt (`if let`, sans chemin de panique dans
l'interruption). Plus de `fresh` local par bras, donc plus un état de chaque genre côte à côte dans le cadre.

## 2. `read_target` sans construire : non fait

Proposition de l'issue : une instance neuve par applet en `static`, `read_target` rendant `&'static dyn App`. Elle
demande un `MelodyApp::new` entièrement `const` (tirage, fenêtre, gamme, accord en style `const` : `while` au lieu de
`for`, `as` au lieu de `From`, ni fermeture ni `sort_unstable`). Mesurée avant la réserve d'assignations, elle ne
rapportait que 216 o, le chemin le plus profond passant alors par la sélection d'une applet ; après le §3, elle
n'ôterait plus que l'`Option<Instance>` (280 o) du cadre de `send_state`, hors du chemin le plus profond.

## 3. `Instance::restart` : l'applet écrite en place

* `Instance::restart(&mut self, id)` range dans `*self`, bras par bras, la constante de l'applet
  (`const { App::blank(..) }`) ; `*self = match id { … }` construit encore l'`Instance` à côté, l'affectation par bras
  non. Puis `restart` appelle `App::start` sur l'applet en place : ce qu'une applet calcule au départ se calcule là,
  sans cas particulier. `MELODY` y tire sa séquence et calcule ses sorties (un tirage ne peut pas être `const`, §2) ;
  les autres ont un `start` vide. `DiagnosticApp` et `CvPresence` deviennent constants.
* **Le chemin est sûr par construction (D-057)** : `blank` rend un `Unstarted<Self>`, jamais l'applet nue ; `blank`
  et `start` prennent un jeton, `fresh::Blank`, que seul le
  module `apps::fresh` peut fabriquer (champ privé). Hors de ce module, impossible d'obtenir une applet non démarrée
  ou d'en démarrer une. Dans ce module, une constante ne sort que comme `Unstarted` (par valeur, pour `new()` :
  l'applet ne s'obtient que par `start`) ou sous le garde `UnstartedIn` (sur place, `Instance::restart` : son `drop`
  démarre l'applet) ; `mem::forget` est interdit dans `oc-core`. L'oubli de `start` ne compile donc pas. `start` n'a pas d'implémentation par défaut. `new()` garde son sens,
  une applet prête (`MELODY` avec sa séquence). Trois doctests `compile_fail` le vérifient. Ni `unsafe` ni
  `MaybeUninit` : une union étiquetée écrite à la main aurait donné la même garantie au prix d'`unsafe` dans
  `oc-core`, contraire à D-002.

  *Note du 2026-12-14* : le garde `UnstartedIn` et l'interdiction de `mem::forget` ont été retirés depuis ;
  `write_fresh` écrit la constante par une fonction imbriquée, `write`, puis démarre l'applet, sans rien rendre
  (journal/D-057, [R-new-one-body](../../../journal/D-057-fresh-applet-token.md#r-new-one-body)). Mesuré contre
  `master` à `44887ac`, même `OC_BUILD_ID` des deux côtés :
  * `cargo xtask size` identique : pile ≈ 12192 o (main 11432, trois handlers 760), mêmes sections ;
  * mêmes instructions et mêmes tailles de tous les symboles (`llvm-objdump`, `llvm-nm`) ;
  * `dist/oc-firmware.hex` diffère de 3137 octets, tous des adresses : les constantes anonymes d'`oc-core`
    (les chaînes des libellés) sont renommées, donc rangées dans un autre ordre dans `.rodata` ; changent les
    pointeurs vers elles, dans les tables de `.rodata` et les `movw` du `.text`. La première forme, écriture et
    démarrage dans un seul corps, donnait un `.hex` identique.
* `Instance::new` passe par `restart` sur `Instance::NOTHING` ; `AppHost::select_at` appelle `restart` sur
  l'instance de l'emplacement et en remet les champs (`history`, entrées par port, route), `Slot::new` retiré ;
  `read_target` écrit `Instance::NOTHING` dans `fresh` puis appelle `restart`.

## Mesures

| | `master` | branche | écart |
|---|---|---|---|
| pile estimée (`main` + 3 gestionnaires) | 10 384 o, 6 000 o libres | 9 864 o, **6 520 o libres** | −520 o |
| chemin le plus profond depuis `main` | 9 232 o (sonde → `read_target` → `Instance::new`) | 9 144 o (sonde → `send_screen`) | −88 o |
| chemin de la construction (sonde → applet neuve) | 9 232 o | ≈ 8 830 o estimés (dont 900 o comptés à l'appel `dyn` de `start`), ≈ 8 000 o réels | −400 à −1 230 o |
| interruption la plus profonde | 912 o | **480 o** | −432 o |
| `.text` (ITCM) | 0x293f0 (27,0 Kio libres) | 0x28ee4 (28,3 Kio libres) | −1 292 o |
| `.rodata` (OCRAM) | 0xb750 | 0xc300 | +2 992 o (les constantes de départ, chacune un enum entier) |
| `.data`, `.bss` (DTCM) | 0x23c4, 0x6208 | 0x23c4, 0x6208 | inchangés |

Cadres (prologues) :

| Cadre | `master` | branche |
|---|---|---|
| `Sound::apply` (interruption) | 464 o | 32 o |
| `Instance::new` / `Instance::restart` | 632 o | 16 o, plus 60 o pour `MelodyApp::start` |
| `read_target` | 300 o | 20 o |
| `AppHost::select_at` | 36 o | 104 o |

La réserve d'assignations (D-056) avait déjà fait la plus grande part : `Instance` de 504 à 280 o, `Instance::new` de
1 640 à 632 o. Sur la branche, le chemin le plus profond ne construit plus d'applet : il passe par la capture d'écran
de la sonde (`send_screen`, 1 568 o, son tampon), autre chantier.

### En place, vérifié au désassemblage

Une première forme, `*instance = Instance::Ratchet(const { RatchetApp::blank(..).0 })`, n'était pas entièrement en
place. Pour une variante dont la charge suit l'étiquette après un bourrage, LLVM copie la constante dans la pile,
écrit l'étiquette, puis recopie bourrage et charge depuis la pile : `Ratchet` dans `restart` (160 o, aligné sur 8 par
le `u64` de `Running`), `Basic` (80 o) et `Acidity` (172 o) dans `Sound::apply`. Les variantes à niche (`Melody`,
`SoundState::Supersaw`) et la constante d'enum entière `Instance::NOTHING` passaient en direct. D'où les cadres de
188 o (`restart`) et 208 o (`apply`), chacun celui d'un seul temporaire.

Écrire la constante de l'**enum entier**, étiquette comprise (`const { Instance::Ratchet(..) }`,
`const { SoundState::Acidity(..) }`), supprime ces copies : `restart` ne fait plus qu'une copie de 280 o de `.rodata`
vers l'instance (une table d'adresses de constantes), `apply` une copie de 176 o vers l'état, sans rien réserver sur la
pile. Prix : chaque constante a la taille de l'enum (`.rodata` +1 088 o), `.text` −220 o.

## Ce que l'avenir en fait

* **`Sound::apply`** : sur `master`, chaque générateur ajouté met son état temporaire dans le cadre de
  l'interruption (170 à 250 o chacun), qui s'ajoute à toute la pile de la boucle. Sur la branche, le cadre ne grandit
  plus.
* **`Instance::new`** : sur `master`, chaque applet ajoutée met son temporaire dans le cadre (LLVM ne superpose pas
  les bras), moins qu'avant la réserve puisque les états ont rétréci. Sur la branche, le cadre est plat.
* **`.rodata`** : une constante par applet et par générateur, de la taille de son état, en OCRAM.

## Le prix

* Tout générateur fournit `const START` (déjà le cas de tous) ; toute applet fournit `const fn blank(_: Blank)`,
  `new()` et son `start` : une règle pour toute applet (`AGENTS.md`, D-057), quelques lignes chacune.
* Limite de la garantie : le module d'une applet peut toujours écrire `Self { .. }` lui-même ; c'est le corps de son
  `blank`, et nulle part ailleurs.
* `start` est appelé par `dyn App` : l'estimation de `cargo xtask size` compte à cet appel la méthode d'applet la plus
  profonde (900 o), soit ≈ 9 000 o pour le chemin de la construction, encore sous `send_screen` ; en réalité
  `MelodyApp::start` prend 60 o et ce qu'il appelle.
* La forme du code (`*self = …` par bras, `if let` dans `Sound::apply`) tient au comportement de LLVM, pas à une garantie du
  langage : une réécriture d'apparence plus propre ferait revenir les temporaires sans rien casser. `cargo xtask size`
  ne le verrait que si le chemin redevenait le plus profond ; une borne par cadre (`Sound::apply`,
  `Instance::restart`) le rendrait visible.

Échantillons et écrans de référence inchangés (`cargo test --all-features`) ; commandes de CI d'`AGENTS.md` passées
localement.

## Sur le module (2026-12-05)

`a689a5a` (rebasé sur `master` : jeton, `Unstarted`, garde, constantes d'enum entier) flashé, par la sonde :

* `cargo probe apps`, `cargo probe app melody` : les applets qui ne tournent pas sont lues ; `MELODY` neuve donne sa
  note (G3), donc sa séquence tirée et ses sorties calculées par `start`.
* `cargo probe select <app> @4` pour les neuf applets, puis douze changements de suite dans `@3` entre `TONE`,
  `SUPERSAW`, `ACIDITY` et `RATCHET` (`restart` et, à chaque changement de genre, `Sound::apply` dans
  l'interruption) : chacune s'installe, le module tourne sans faute.
* `MELODY` choisie puis sauvée (`cargo probe save`) : `places`, `plays` et `ties` identiques, au pas près, à
  l'hôte et aux essais précédents.
* Sur l'hôte, `crates/oc-core/tests/fresh.rs` : pour les neuf applets, `Instance::new(id)` (sur place) et
  `XApp::new()` (par valeur, `Unstarted::start`) donnent le même état, y compris écrite par-dessus chacune des neuf ;
  `Instance::NOTHING` est un `NOTHING` démarré. Le `match` sur `AppId` est exhaustif : une nouvelle applet doit y être
  ajoutée. Le test casse si le garde ne démarre plus l'applet (essayé).
* `cargo probe stats --fresh 10` avec `SUPERSAW`, `RATCHET` et `MELODY` : `audio_period` 21,00 µs (18,44 à 23,55),
  `audio` 3,58 µs en moyenne (5,00 au plus), `voice` 0,89 µs, `tick` 44,6 µs en moyenne.
* Un patch sauvé avant le flash (`MELODY`, `ACIDITY`) rechargé ensuite sans perte.

Menu du panneau non essayé à la main : il passe par le même `select_at` que la sonde.
