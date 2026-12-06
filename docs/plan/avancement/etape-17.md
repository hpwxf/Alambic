# Avancement — étape 17 : patch dans un fichier (D-050, terminée le 2026-12-06)

`cargo probe save fichier.toml` lit par la sonde tout le patch (apps, routes, réglages, assignations, pas de `MELODY`) ;
`cargo probe load fichier.toml` le remet sur le module à la place de tout, sans toucher la calibration.

## Bilan

**17** — patch dans un fichier (2026-11-27 → 12-06) : ✅ `cargo probe save` / `load` : tout le patch (apps, routes, réglages, assignations, états) dans un TOML lisible par noms, calibration intacte, réglage inconnu signalé et le reste chargé ; protocole 12 ; `.text` +3,6 Kio ; essayé sur le module (TESTING 9.3l) (D-050)

## Lots

| Lot | Contenu | État |
|---|---|---|
| 17a | ADR D-050 ; `App::save_state` / `load_state`, `melody::Steps` ; protocole 12 (`GetState`, `SetState` par morceaux de 32 octets, `Reply::State`) ; `oc_probe::patch` (TOML par noms), `save` / `load` ; tests `oc-probe/tests/patch.rs` ; `.text` +3,6 Kio (44,1 Kio d'ITCM libres), pile 5 144 o libres | ✅ |
| 17b | essai sur le module (TESTING 9.3l) | ✅ concluant (utilisateur, 2026-12-06) |
