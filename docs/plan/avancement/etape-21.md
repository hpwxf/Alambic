# Avancement — étape 21 : applet `RECORDER` (D-062)

Étape en cours ; ce fichier reçoit ses mesures.

## Empreinte (`cargo xtask size`, 2026-12-06, branche `recorder`)

| | Valeur |
|---|---|
| `RECORDER`, code estimé par ses symboles | 7 904 o (7,7 Kio), 28 fonctions ; 7 964 o après la révision à deux voix |
| `RECORDER`, état | 168 o, puis 152 o à deux voix (`Instance` reste à 488 o, `RHYTHM` le plus gros) |
| `.text` | 0x34298 (213,1 Kio) ; 47,4 Kio d'ITCM libres ; 0x34418, 47,0 Kio libres à deux voix |
| `.uninit` (arena) | 0x40000 (256 Kio) à `0x2020_eeac`, en OCRAM |
| pile | ≈ 11 504 o au plus profond, 4 880 o libres ; méthode d'applet la plus profonde : `RHYTHM` (`render_with_memory` par défaut) |

## Tests

* `crates/oc-core/tests/recorder.rs` : 23 tests (21, puis le début qui recule et la tête ramenée au nouveau début) (lecture fidèle, `APPEND`, gates `REC` / `PLAY`, `RESET`, `ONCE`,
  OU des gates sur une trame, interpolation, arena pleine, `VOICES`, rapport, `SPEED CLOCK`, `SAMPLE CLOCK`, `Busy`,
  bail de l'hôte, aperçu par morceaux égal au min / max direct, `TRANSPORT` au panneau, plage).
* Scénario `recorder` : une seconde enregistrée (1 240 trames, l'horloge simulée comptant ses lectures), rejouée.
* `cargo test --all-features` : 1 091 tests, puis 1 093 après la révision, tous passent.

## Constat en cours de route

Le pas de lecture en 16.16 tronqué dérivait : à 100 Hz, 6 553 au lieu de 6 553,6 par tick, une trame jouée onze
ticks au lieu de dix. Le reste est maintenant reporté d'un tick au suivant.
