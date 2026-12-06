# Avancement — étape 17 : patch dans un fichier (D-050, en cours)

`cargo probe save fichier.toml` lit par la sonde tout le patch (apps, routes, réglages, assignations, pas de `MELODY`) ;
`cargo probe load fichier.toml` le remet sur le module à la place de tout, sans toucher la calibration.

## Lots

| Lot | Contenu | État |
|---|---|---|
| 17a | ADR D-050 ; `App::save_state` / `load_state`, `melody::Steps` ; protocole 12 (`GetState`, `SetState` par morceaux de 32 octets, `Reply::State`) ; `oc_probe::patch` (TOML par noms), `save` / `load` ; tests `oc-probe/tests/patch.rs` ; `.text` +3,6 Kio (44,1 Kio d'ITCM libres), pile 5 144 o libres | ✅ |
| 17b | essai sur le module | ⏳ |
