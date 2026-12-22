# Version 0.9.0 (hors étape, 2026-12-22)

Préparation de la version 0.9.0 (plugin VCV Rack 2.9.0) : étapes 25 à 28 et travail hors étape depuis 0.8.0. Branche
`release-0.9`.

## Ce qui change

* **Formats lus par défaut** (D-077 R-new-release, D-028 R-new-settings-off, D-060 R-new-patches-off) : le firmware de
  0.9.0 ne lit par défaut que ses propres formats (réglages 7, patchs 3), pour gagner de la place sur le module.
  `formats-0.8` (réglages 5 et 6, patchs 1 et 2) reste, accessible seulement par un build spécifique
  (`cargo xtask flash --features formats-0.8`) ; la version n'en publie aucune image. VCV Rack, les simulateurs (terminal,
  navigateur) et la sonde gardent `all-formats` ou `formats-0.8`. Nouvelle feature `formats-0.9`, vide, par défaut
  dans `oc-core` et `oc-firmware` : elle prendra les lecteurs des formats de 0.9.0 au prochain changement de format, la
  règle « version courante + précédente » s'appliquant à partir de là.
* Versions : espace de travail 0.9.0, plugin Rack 2.9.0 ; écrans de référence qui montrent la version régénérés.
* `CHANGELOG.md` : section 0.9.0, et les sections passées réécrites plus courtes, renvoyant aux pull requests.

## Mesures

`cargo xtask size`, image par défaut (SH1106), avec et sans `formats-0.8`, sur `master` après la mise à jour des
dépendances (#149) :

| | avec `formats-0.8` (défaut de `master`) | défaut 0.9.0 | écart |
|---|---|---|---|
| `.text` (ITCM) | 303 988 o | 301 172 o | −2 816 o |
| ITCM libre | 23 692 o (23,1 Kio) | 26 508 o (25,9 Kio) | +2 816 o |
| `.rodata` | 58 744 o | 58 688 o | −56 o |
| `.data`, `.bss` | 11 328 o, 29 100 o | identiques | 0 |
| pile estimée | ≈ 11 896 o | identique | 0 |

Avant #149, le même écart valait −3 024 o de `.text` et −64 o de `.rodata`.

## La mise à jour des dépendances (#149) sur le module

Mesurée le 2026-12-22 sur le module de référence (SH1106), en A/B : **A** = `master` avant #149 (`d74ce5dc`),
**B** = après (`ff6d5693`), mêmes features. Chaque charge : `cargo probe stats --fresh 10`, trois fois ; moyenne des
moyennes et plus grand max, en µs. Lève la réserve que #149 avait ouverte (`cortex-m` 0.7.10, `imxrt-usbd` 0.4.3,
`usb-device` 0.3.3).

| Charge | `tick` moy. A → B | `update` moy. A → B | `audio` moy. A → B | `audio` max A → B | `audio_period` max A → B |
|---|---|---|---|---|---|
| `DIAGNOSTIC` | 38,7 → 39,1 | 21,7 → 22,0 | 4,33 → 3,61 | 5,02 → 5,02 | 23,55 → 23,56 |
| `TONE` | 39,2 → 39,5 | 21,8 → 22,0 | 4,34 → 3,69 | 5,02 → 5,02 | 23,55 → 23,55 |
| `SUPERSAW` C8, `DETUNE` 100 %, CV sur `NOTE` et `DETUNE` | 40,9 → 41,5 | 24,7 → 24,6 | 4,40 → 3,96 | 5,40 → 5,32 | 23,55 → 23,55 |
| quatre `SUPERSAW` ainsi | 57,1 → 56,8 | 39,3 → 39,1 | 5,77 → 5,71 | 7,84 → 7,65 | 23,55 → 23,55 |
| `SUPERSAW`, `ACIDITY`, `ENTROPIC`, `MORTAR` | 118,7 → 116,8 | 101,7 → 100,1 | 4,59 → 4,56 | 6,57 → 6,50 | 23,55 → 23,55 |

* **L'interruption audio** : aucune hausse. Les sections critiques désormais en ligne (`msr PRIMASK` + `isb`) ne se
  voient pas ; `audio` baisse même à vide (−15 %), mais il inclut l'attente de l'écho du DAC (D-039) : seul compte
  qu'il ne monte pas. `voice` identique (3,47 → 3,45 à quatre `SUPERSAW`).
* **La boucle** : `tick`, `update`, `render`, `publish`, `frame` à ±2 % ; `period` 1 000 µs. Le max d'`usb` passe
  parfois de 10 à 15–17 µs, en A comme en B (un pic par série de trois, où tombe la requête de la sonde) : du bruit.
* **La flash sous charge** (patch mixte qui joue ; `cargo probe slot check --slot 6 --rounds 10`, puis cinq
  `settings-save`) : tout relu, dans A comme dans B ; `audio_period` max 52,0 ms (A) et 48,2 ms (B), les sorties
  au repos pendant l'écriture comme prévu (D-060), `audio` max 9,5 / 9,3 µs, `tick` max 396 / 389 µs.
* **Le démarrage** : ≈ 1,1 s de plus, répétable. Écran du module flashé → boucle à 1,47 et 1,50 s (A), 2,55 et
  2,66 s (B) ; ports USB à 0,79–0,83 s (A), 0,90–1,01 s (B) ; ligne `usb cdc up` 0,08 s après les ports (A),
  0,56 s (B). Cause : `cortex_m::asm::delay` attend depuis 0.7.8 au moins les cycles demandés, quand il n'en
  faisait qu'environ 0,63 × : les attentes du démarrage (`boot_led`, étapes 1 à 3, 310 + 430 + 550 ms nominales ;
  l'attente USB, 1 000 ms) durent désormais ce qu'elles annoncent. Les impulsions de reset de l'écran respectent
  enfin leur durée. Si ce démarrage gêne, raccourcir ces constantes, pas revenir en arrière.
* Les deux ports USB, le journal de démarrage (`audio at 47619 Hz`, interruption 4 µs moyenne et max) et la
  sonde répondent dans B ; le flash depuis B vers A, qui passe par la vidange au redémarrage (`RESTART_DRAIN_MS`),
  fonctionne.

## Relecture

Relue par un agent neuf (Claude, sans part au lot) d'après `docs/agents/review.md`, sur `fcb9df01`. Corrigé dans le lot :

* **Piège pour le joueur** : le module dit `TOO OLD: SAVE IN SETUP` et le README conseille l'assistant de calibration ;
  des réglages sauvés par l'image par défaut masquent ensuite ceux de 0.8.0, qu'un firmware `formats-0.8` ne propose
  plus de migrer (de même pour un patch `????` écrasé). Le README (ligne `TOO OLD` et « Updating from v0.8.0 »), le
  CHANGELOG et D-077 disent de ne rien sauver avant la migration.
* La commande de migration donnait une image SH1106 seule : variantes `,ssd1306` / `,ssd1309` et `cargo xtask hex`
  pour la page du navigateur ajoutés ; un renvoi depuis « In the browser ».
* L'index du journal annonçait une image `formats-0.8` dans la version : corrigé.
* `TESTING.md` (niveau 0 et « What is not tested yet ») et `docs/agents/tools.md` visaient `--no-default-features` :
  ils visent le build `formats-0.8`, compilé par aucune étape de CI (vérifié à la main : `cargo clippy -p oc-firmware
  --target thumbv7em-none-eabihf --features formats-0.8,ssd1306 -- -D warnings`, propre).
* D-077 : l'option « image de migration publiée / build depuis les sources » au champ 2, sa raison (demandée) au
  champ 4, un signal au champ 5 ; lignes trop longues rebouclées. Formulations vraies seulement après 0.9.0
  (`formats/mod.rs`, aide de `--no-default-features`, D-028) reprises.
* La sonde prend `all-formats` au lieu de `formats-0.8`, pour ne pas manquer les lecteurs futurs de `formats-0.9`.

Laissé : le lien du CHANGELOG vers la PR de cette version, à ajouter une fois ouverte. Réserve ouverte : le passage
de 0.8.0 à 0.9.0 par le build `formats-0.8` n'est pas essayé sur le module (`TESTING.md` 9.3w, roadmap).
