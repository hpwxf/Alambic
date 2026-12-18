# Prototype Python de l'économiseur

Référence d'où vient l'image de l'économiseur (journal/D-070), expliquée dans
`../economiseur-d-ecran.md`, section « Le prototype Python ». Mode d'emploi :

```sh
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python gros_plan.py                                  # apercus/gros_plan.gif et quatre images fixes
.venv/bin/python usure.py gros_plan apercus/carte_usure.png    # usure de l'OLED sur la boucle
```
