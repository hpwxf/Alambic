# D-055 — Entrées CV converties en continu par le matériel ; délai des triggers en temps, sans attente

| | |
|---|---|
| **Identifiant** | D-055 |
| **Date** | 2026-12-04 |
| **Auteur** | Pascal Havé |
| **Statut** | adoptée, révisée |
| **Commits** | ADR seul : `e656ff4` ; implémentation et révision du 2026-12-04 : le commit suivant (issue #42, étape 3) |
| **Relations** | tranche la piste « ADC en attente » de D-023 (pistes au-delà de C+) ; révisera D-053 (délai compté en ticks) et D-028 (format des réglages) ; boucle coopérative de D-008 ; PIT de D-033 ; règle `unsafe` de `AGENTS.md` |

## 1. Contexte

Chaque tick de la boucle de contrôle (D-008) convertit les quatre entrées CV l'une après l'autre sur l'ADC1 (canaux 5,
6, 15 et 11 ; 12 bits, `Avg4`, vitesse `Medium`), en attendant chaque conversion : environ 72 µs par canal, 288 µs
par tick, la plus grosse étape du tick (`docs/plan/avancement/etape-5.md`), près de 29 % du temps à 1 kHz. Cette
attente fixe aussi le choix de la cadence de la boucle : à 2 kHz, elle prendrait 58 % du temps (issue #42).

Depuis D-053, les triggers sont lus avant l'ADC, pour qu'un front rapporté aille avec une CV convertie après lui, et un
délai global (`TRIG DLY`) retarde toutes les entrées trigger, prise ou port interne, pour laisser la source
s'établir. Ce délai compte en ticks : changer de cadence changerait le sens de chaque réglage enregistré.

Le critère de l'utilisateur : la différence entre un routage interne et un câble doit être inaudible, et la cadence de
la boucle doit pouvoir changer sans revoir les entrées.

## 2. Options envisagées

* **Le mécanisme** (pistes de D-023, de la moins à la plus coûteuse) :
  1. une horloge d'ADC plus rapide, toujours en attente : 20 à 40 µs pour les quatre canaux, à vérifier en bruit ;
  2. des conversions lancées par la boucle et lues au tick suivant : l'attente sort du tick, un tick de retard sur les
     CV, la cadence de conversion liée à celle de la boucle ;
  3. une interruption de fin de conversion qui passe d'un canal au suivant : simple, mais une interruption de plus à
     côté du chemin audio ;
  4. **PIT → XBAR → ADC_ETC** : le matériel relance périodiquement une **chaîne** de quatre conversions (CV1 à CV4,
     l'une après l'autre), dont les résultats restent dans les registres d'ADC_ETC ; la boucle y lit les dernières
     valeurs, sans attente, sans interruption ni DMA ;
  5. la même chaîne, ses résultats copiés par DMA dans un anneau, pour moyenner en logiciel.
* **L'appariement d'un front et de sa CV**, une fois les conversions continues (la valeur lue a un âge, jusqu'à une
  période de la chaîne plus une conversion) :
  * attendre, au délai 0, une chaîne démarrée après la lecture des triggers (la relancer par logiciel) : l'ordre est
    garanti, pas l'établissement de la source, et la boucle attend encore jusqu'à une chaîne ;
  * s'appuyer sur le délai des triggers, comme squares-and-circles (`TRIG-In-Delay`) et Phazerville
    (`HEMISPHERE_ADC_LAG`) : sans attente, exact dès que le délai dépasse l'âge d'une conversion plus l'établissement
    de la source ;
  * accepter l'écart : une CV verrouillée sur un front peut garder la valeur d'avant pendant tout un pas (la fausse
    note de l'issue #42), et seulement par câble, une route interne apportant toujours trigger et CV ensemble.
* **L'unité du délai** : des ticks (aujourd'hui), ou un temps converti en ticks selon la cadence.

## 3. Ce que l'assistant a proposé

Le mécanisme 4. Pour l'appariement, d'abord l'attente au délai 0 seulement (en se trompant d'abord sur sa borne :
attendre la fin de la chaîne en cours ne suffit pas, celle-ci a pu convertir CV1 avant le front), puis, l'âge des
conversions et l'établissement de la source mis en regard du délai, un délai exprimé en temps et sans attente, son
défaut couvrant l'âge maximal d'une conversion. L'horloge de l'ADC mesurée sur le module avant d'être changée.

## 4. Ce que nous avons décidé, et pourquoi

Les propositions (réponses de l'utilisateur, 2026-12-04) :

* **ADC_ETC enchaîné par le PIT, par XBAR.** Un canal du PIT (le 1 ; le 0 cadence le DAC, D-033) déclenche par XBAR le
  déclencheur 0 d'ADC_ETC, dont la chaîne convertit CV1 à CV4 sur l'ADC1, dos à dos. La boucle lit les quatre derniers
  résultats dans les registres d'ADC_ETC au moment où elle lisait l'ADC, après les triggers : quelques accès registre,
  plus d'attente. Résolution, moyenne et vitesse de conversion restent celles d'aujourd'hui ; les codes bruts, la
  calibration (D-027) et tout `oc-core` sont inchangés, comme le simulateur et Rack.
* **Période de la chaîne** : la plus courte qui laisse la chaîne finir, avec une marge, déduite de la durée d'une
  conversion configurée (vitesse, moyenne, résolution) plutôt que d'une mesure d'un module (pas de constante calée sur
  l'unique module). Un déclenchement qui arriverait pendant une chaîne ne doit ni la couper ni s'accumuler.
* **Aucune attente dans la boucle.** L'appariement est tenu par le délai des triggers, en temps.
* **Le délai des triggers compte en temps** (D-053 sera révisée) : réglé dans `SETUP` en millisecondes, gardé en
  microsecondes dans `Settings`, converti en ticks à l'arrondi supérieur selon la période du tick (jamais plus court
  que demandé). Le registre par voie passe de 32 à 64 bits pour garder 31 ms à 2 kHz. Le format des réglages change
  (D-028 sera révisée) ; l'ancien est encore lu, son délai en ticks de 1 ms converti.
* **Délai par défaut** : l'âge maximal d'une conversion (période de la chaîne plus une conversion), arrondi au pas de
  réglage supérieur, calculé à partir de la configuration de la chaîne, et non zéro : un module neuf apparie alors
  chaque front à une CV convertie après lui, par câble comme en interne. `SETUP` permet de descendre jusqu'à 0, au prix
  de cette garantie ; le délai ne couvre l'établissement de la source qu'au-delà de ce minimum.
* **Code `unsafe`** : la prise des instances de registres d'XBAR et d'ADC_ETC (que le BSP ne fournit pas) et leur
  configuration, dans un module à lui, `#![allow(unsafe_code)]` et un commentaire `SAFETY:` par bloc, comme
  `flash_store.rs` (`AGENTS.md`). Les broches restent réclamées par `oc-board` (D-007). Où vit le canal 1 du PIT, que
  `oc-realtime` possède avec le reste du PIT, se règle à l'implémentation.
* **Horloge plus rapide (piste 1)** : pas dans ce lot. Elle raccourcirait la chaîne, donc l'âge des conversions et le
  délai par défaut ; à mesurer sur le module (`cargo probe inputs`, `sweep`, calibration) avant de l'adopter.
* **Vérification** : `cargo probe stats` (l'étape `sample` doit tomber de ≈ 288 µs à quelques µs), bruit et `sweep`
  inchangés, calibration inchangée ; le point 8 de 9.3 de `TESTING.md` (fausse note sur un front) au délai par défaut ;
  la cadence de la boucle se discutera ensuite sur `cargo probe stats`.

Pourquoi : la boucle ne dépend plus de l'ADC, ni en temps ni en cadence, sans interruption de plus à côté de l'audio ; le
délai, déjà là pour l'établissement de la source, tient aussi l'appariement, et parce qu'il compte en temps, il garde
son sens si la cadence change. Un front et sa CV vont ensemble par câble comme par une route interne.

## 5. Ce qui nous ferait changer d'avis

* Un bruit plus élevé en conversion continue (l'ADC tourne pendant le DMA de l'audio et l'écran) : `cargo probe
  inputs` et `sweep` le diraient ; moyenne logicielle par DMA (mécanisme 5).
* Un délai par défaut jugé trop audible (tout ce que jouent les applets en retard d'autant) : une chaîne plus courte
  (horloge plus rapide), ou l'attente au délai 0 en option.
* Une applet qui a besoin de CV plus fraîches que la chaîne (un suivi de CV à l'échantillon) : une chaîne plus rapide
  ou un anneau par DMA.
* Un conflit sur le PIT ou sur ADC_ETC avec le chemin audio : un autre déclencheur (GPT, QTimer).

## Révision du 2026-12-04 : à l'implémentation, durée mesurée, repli, défaut par backend

**Durée de la chaîne mesurée au démarrage**, et non calculée : l'horloge asynchrone de l'ADC (ADACK) varie d'une puce à
l'autre. Quatre chaînes lancées par logiciel sont chronométrées sur le compteur de cycles ; la plus longue, plus un
quart, donne la période du PIT. L'âge maximal d'un code lu vaut alors une période plus une chaîne ; le journal USB du
démarrage l'écrit.

**Vérification et repli.** Le démarrage compte les chaînes que le matériel termine en 10 ms. Si le PIT, XBAR ou
ADC_ETC ne les lancent pas, la lecture repasse à une chaîne lancée par logiciel et attendue à chaque tick (bloquante
comme avant, mais juste) ; si l'ADC ne finit aucune chaîne, les codes restent à 0. Le journal dit lequel.

**Le canal 1 du PIT** est configuré et lancé avant que le PIT ne soit remis à `oc-realtime`, qui ne touche qu'au canal
0 : la propriété du PIT ne change pas.

**Défaut du délai par backend** (choix de l'utilisateur, 2026-12-04). Le simulateur et Rack lisent triggers et CV au
même instant : aucun âge à couvrir. `Settings::DEFAULT` garde donc 0, et les tests comptent toujours les ticks depuis
le front ; le firmware démarre à `MODULE_TRIGGER_DELAY_MICROS` (1 ms) quand il ne trouve aucun réglage, et avertit
au démarrage si l'âge maximal mesuré le dépasse. C'est une constante vérifiée, non un calcul : le « défaut calculé »
du § 4 n'est pas retenu. 0 ms reste réglable partout ; `SETUP` affiche alors un signe d'avertissement à côté de la
valeur (demande de l'utilisateur).

**Le délai en temps** : microsecondes dans `Settings` (`trigger_delay_micros`), pas de 0,5 ms dans `SETUP`, converti
en ticks à l'arrondi supérieur selon `Engine::set_tick_period_micros` (1 ms par défaut, la période de `oc-board` sur le
module) ; registre de 64 bits, 63 ticks au plus. Format des réglages 3 ; les formats 2 (délai en ticks d'une
milliseconde) et 1 sont encore lus, à retirer une fois le module de l'utilisateur réenregistré (seul utilisateur).

**Sur le module (2026-12-04).** Premier essai : la chaîne ne tournait pas en matériel, et la lecture était repassée à
la chaîne logicielle. Le diagnostic de démarrage a relu `ADC_ETC CTRL` à `TRIG_ENABLE` = 0 : écrit dans le même accès
que la sortie de `SOFTRST`, il n'était pas pris. Écrits en deux temps, la chaîne tourne (`aeebd16`, mesures dans
`docs/plan/avancement/entrees-issue-42.md`). Le même essai a révélé le gel de l'écran après un `SAVE` (phase de
l'interruption audio décalée par la relance du DMA), corrigé dans `oc-realtime`. Les formats de réglages 1 et 2 sont
retirés.

**Pas du délai et âge des conversions (2026-12-04, demande de l'utilisateur).** `SETUP` règle le délai par pas d'un
tick (la période donnée au moteur, 1 ms aujourd'hui), et affiche la valeur appliquée, arrondie au tick supérieur :
un pas de 0,5 ms à 1 kHz affichait une valeur qui n'était pas celle en vigueur, et 0,5 ms ne couvrirait pas l'âge
des conversions même à 2 kHz. `cargo probe stats` montre `adc_age`, l'âge des codes lus depuis le début de leur
chaîne, lu sur le compteur du canal 1 du PIT (qui se recharge à chaque départ de chaîne) ; si aucune chaîne ne s'est
terminée depuis la lecture précédente, l'âge grandit avec le temps écoulé, ce qui rend visible une chaîne arrêtée.
ADC_ETC ne compte pas ses chaînes : un nombre de chaînes par seconde demanderait une interruption, que cette décision
écarte. Protocole 13 (une étape de plus dans le profil).

**Âge compté code par code (2026-12-04).** `ADC_ETC` met à jour chaque résultat à la fin de son propre segment : une
lecture pendant une chaîne tient déjà les codes des segments terminés. L'âge (`adc_age`, et le « codes at most » du
journal de démarrage) est celui du plus vieux des quatre codes, compté depuis le début de sa conversion : au plus une
période plus une conversion (≈ 430 µs sur le module), et non une période plus une chaîne (643 µs) comme d'abord
compté.
