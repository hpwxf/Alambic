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

`cargo xtask size`, image par défaut (SH1106), avec et sans `formats-0.8` :

| | avec `formats-0.8` (défaut de `master`) | défaut 0.9.0 | écart |
|---|---|---|---|
| `.text` (ITCM) | 304 372 o | 301 348 o | −3 024 o |
| ITCM libre | 23 308 o (22,8 Kio) | 26 332 o (25,7 Kio) | +3 024 o |
| `.rodata` | 58 744 o | 58 680 o | −64 o |
| `.data`, `.bss` | 11 328 o, 29 100 o | identiques | 0 |
| pile estimée | ≈ 11 896 o | identique | 0 |

## Relecture

À faire.
