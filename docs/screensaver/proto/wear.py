"""The OLED's wear: python3 wear.py <module> <map.png>
Each pixel's share of the loop lit, and its longest run lit."""
import sys, importlib, numpy as np
from PIL import Image
module = importlib.import_module(sys.argv[1])
FPS, N = module.FPS, int(module.CYCLE * module.FPS)
frames = np.stack([module.frame(f / FPS, f) for f in range(N)])   # N × 64 × 128
on = frames.mean(0)
# the longest run lit, the loop going round
run = np.zeros(frames.shape[1:], int); longest = np.zeros_like(run)
for f in list(range(N)) * 2:
    run = np.where(frames[f], run + 1, 0); longest = np.maximum(longest, run)
longest = np.minimum(longest, N)
print(f"lit at most {on.max():.2f}  >90%: {(on>0.9).sum()}  >75%: {(on>0.75).sum()}  "
      f"always lit: {(longest>=N).sum()}  longest run {longest.max()/FPS:.1f}s  >2s: {(longest>2*FPS).sum()}  "
      f"screen lit on average {on.mean()*100:.1f}%")
img = (np.stack([on*255, on*120, 255-on*255], -1)).astype(np.uint8)
img[on == 0] = 0
Image.fromarray(img).resize((512, 256), Image.NEAREST).save(sys.argv[2])
