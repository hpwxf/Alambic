"""Mesure d'usure OLED : python3 usure.py <module> <carte.png>
Taux d'allumage par pixel et plus long allumage continu sur la boucle."""
import sys, importlib, numpy as np
from PIL import Image
mod = importlib.import_module(sys.argv[1])
FPS, N = mod.FPS, int(mod.CYCLE * mod.FPS)
st = np.stack([mod.frame(f / FPS, f) for f in range(N)])          # N×64×128
duty = st.mean(0)
# plus longue séquence allumée (boucle cyclique)
run = np.zeros(st.shape[1:], int); best = np.zeros_like(run)
for f in list(range(N)) * 2:
    run = np.where(st[f], run + 1, 0); best = np.maximum(best, run)
best = np.minimum(best, N)
print(f"duty max {duty.max():.2f}  >90%: {(duty>0.9).sum()}  >75%: {(duty>0.75).sum()}  "
      f"allumés 100%: {(best>=N).sum()}  run max {best.max()/FPS:.1f}s  >2s: {(best>2*FPS).sum()}  "
      f"moyenne écran {duty.mean()*100:.1f}%")
img = (np.stack([duty*255, duty*120, 255-duty*255], -1)).astype(np.uint8)
img[duty == 0] = 0
Image.fromarray(img).resize((512, 256), Image.NEAREST).save(sys.argv[2])
