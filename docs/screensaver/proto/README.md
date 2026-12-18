# Prototype Python de l'économiseur

Référence d'où vient l'image de l'économiseur (journal/D-070), expliquée dans
`../economiseur-d-ecran.md`, section « Le prototype Python ». Mode d'emploi :

```sh
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python close_up.py                                # previews/close_up.gif et quatre images fixes
.venv/bin/python wear.py close_up previews/wear_map.png    # usure de l'OLED sur la boucle
```
