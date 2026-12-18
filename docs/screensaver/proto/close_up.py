"""A close-up of the gourd's bottom: an arc of glass, the liquid boiling, the fire licking it; 128 × 64, 1 bit."""
import math, os, random
import numpy as np
from common import FB, to_img

W, H = 128, 64
FPS = 20
CYCLE = 24.0
TW = 2 * math.pi / CYCLE
R = 100                         # the radius of the gourd's bottom, of which only the lowest part is seen
Y, X = np.mgrid[0:H, 0:W]
BAYER4 = (np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) + 0.5) / 16
ORDER = [(i % 4, i // 4) for i in np.argsort(BAYER4.ravel())]
BAY = np.tile((np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) + 0.5) / 16, (H // 4, W // 4))


def center(t):                  # the gourd sways gently over the fire
    return 64 + 4 * math.sin(2 * TW * t), -60 + 3 * math.sin(3 * TW * t + 1)


_f = random.Random(21)
def _gap(xb):
    return 64 - (-60 + math.sqrt(max(0.0, R * R - (xb - 64) ** 2)))


TONGUES = [dict(xb=xb + _f.uniform(-2, 2), L0=min(60, max(18, _gap(xb))) + _f.uniform(10, 26),
                r0=_f.uniform(4.0, 6.5),
                k1=_f.randint(28, 44), k2=_f.randint(55, 80), ks=_f.randint(150, 210),
                ph=_f.uniform(0, 6.28), kb=_f.choice([12, 16, 20, 24]))
           for xb in range(-8, 138, 8)]
_b = random.Random(5)
SITES = [(x + _b.uniform(-2, 2), _b.random(), _b.choice([1.0, 1.2, 1.5, 2.0, 3.0]), _b.uniform(0.7, 1.3))
         for x in range(8, 124, 9)]
SPARKS = [(_b.random(), _b.choice([0.8, 1.0, 1.2, 1.5])) for _ in range(12)]


def tongue_path(tg, t, cx, cy):
    margin = R + 3.5
    L = tg['L0'] * (0.72 + 0.2 * math.sin(tg['k1'] * TW * t + tg['ph'])
                    + 0.1 * math.sin(tg['k2'] * TW * t + 2 * tg['ph']))
    x, y, dx, dy = tg['xb'] + 3.0 * math.sin(tg['k1'] // 8 * TW * t + tg['ph']), 64.5, 0.0, -1.0
    side = 1 if tg['xb'] > cx else -1
    pts = []
    n = int(L)
    for s in range(n + 1):
        u = s / max(1, n)
        sway = 1.6 * u * math.sin(0.4 * s - tg['ks'] * TW * t + tg['ph'])
        pts.append((x - dy * sway, y + dx * sway, u))
        nx, ny = x + dx, y + dy
        d = math.hypot(nx - cx, ny - cy)
        if d < margin:                                   # the flame slides along the glass
            rx, ry = (nx - cx) / d, (ny - cy) / d
            tx, ty = -ry, rx
            if tx * side < 0:
                tx, ty = -tx, -ty
            ty = min(ty, 0.1)
            nrm = math.hypot(tx, ty)
            dx, dy = tx / nrm, ty / nrm
            nx, ny = cx + rx * margin + dx * 0.4, cy + ry * margin + dy * 0.4
        else:
            dx, dy = dx * 0.85, dy * 0.85 - 0.15
            nrm = math.hypot(dx, dy)
            dx, dy = dx / nrm, dy / nrm
        x, y = nx, ny
    return pts


def frame(t, f):
    cx, cy = center(t)
    dist = np.hypot(X - cx, Y - cy)
    rng = random.Random(f)

    # ---------------------------------------------------- fire
    F = np.zeros((H, W))
    for tg in TONGUES:
        pts = tongue_path(tg, t, cx, cy)
        for px_, py_, u in pts:
            r = tg['r0'] * (1 - u) ** 0.6 + 0.5
            x0, x1 = max(0, int(px_ - r - 1)), min(W, int(px_ + r + 2))
            y0, y1 = max(0, int(py_ - r - 1)), min(H, int(py_ + r + 2))
            if x0 >= x1 or y0 >= y1:
                continue
            d2 = ((X[y0:y1, x0:x1] - px_) ** 2 + (Y[y0:y1, x0:x1] - py_) ** 2) / (r * r)
            F[y0:y1, x0:x1] += 0.22 * np.clip(1 - d2, 0, None) ** 2
        u = (t * tg['kb'] / CYCLE + tg['ph']) % 1.0       # an ember that breaks away
        if u < 0.45 and pts:
            tx_, ty_, _ = pts[-1]
            w = u / 0.45
            bx, by, br = tx_ + math.sin(w * 6 + tg['ph']) * 1.5, ty_ - 2 - 8 * w, 2.0 * (1 - w) + 0.4
            d2 = ((X - bx) ** 2 + (Y - by) ** 2) / (br * br)
            F += 0.9 * np.clip(1 - d2, 0, None) ** 2
    F[dist <= R + 3] = 0
    S = F > 0.25
    inner = S.copy()
    inner[1:, :] &= S[:-1, :]; inner[:-1, :] &= S[1:, :]
    inner[:, 1:] &= S[:, :-1]; inner[:, :-1] &= S[:, 1:]
    edge = S & ~inner
    oxb, oyb = ORDER[(f * 7) % 16]
    bay_t = np.roll(np.roll(BAY, oyb, 0), oxb, 1)          # the dither moves from one frame to the next
    a = (edge & (bay_t < 0.8)) | (np.minimum(F, 0.3 + 0.9 * 0.74) > 0.3 + 0.9 * bay_t)

    fb = FB(128)
    fb.a = a

    # sparks
    for ph, P in SPARKS:
        cyc = int(t / P + ph)
        u = (t / P + ph) % 1.0
        rr = random.Random(cyc * 97 + int(ph * 1000))
        x0 = rr.uniform(4, 124)
        y0 = cy + math.sqrt(max(0.0, (R + 8) ** 2 - (x0 - cx) ** 2))
        y = y0 + 6 - u * rr.uniform(10, 22)
        x = x0 + math.sin(u * 7 + ph * 9) * 2 + (x0 - cx) * 0.15 * u
        if u < 0.8 and (f + int(ph * 7)) % 4 and 0 <= x < W and 0 <= y < H and dist[int(y), int(x)] > R + 3.5:
            fb.px(x, y)

    # ---------------------------------------------------- the thick glass and its halo
    a[(dist > R + 1.5) & (dist <= R + 3)] = False
    arc_s = np.arctan2(Y - cy, X - cx) * R                  # the distance along the arc
    outer_w = (dist > R + 0.5) & (dist <= R + 1.5) & (((arc_s + 9 * t) % 6) < 4.5)
    inner_w = (dist > R - 0.5) & (dist <= R + 0.5) & (((arc_s - 7 * t) % 7) < 5.2)
    a[(dist > R - 0.5) & (dist <= R + 1.5)] = False
    a[outer_w | inner_w] = True                             # a wall 2 px thick, its dashes running opposite ways
    # a glint on the wall: a dash that slides
    for k in range(6):
        ang = math.radians(90 + 32 * math.sin(TW * t) - 10 + k * 1.2)
        fb.px(cx + (R - 2.5) * math.cos(ang), cy + (R - 2.5) * math.sin(ang))

    # ---------------------------------------------------- liquid
    liquid = dist <= R - 1.5
    v = (np.sin(0.21 * X + 1.6 * np.sin(0.15 * Y + 2 * TW * t * 6) + 3 * TW * t)
         * np.sin(0.27 * Y + 0.9 * np.sin(0.11 * X - TW * t * 4) + 30 * TW * t))
    v = 0.5 + 0.5 * v + 0.15 * (Y - cy - R + 20) / 20      # hotter near the bottom
    convection = v > 0.72 + 0.28 * BAY                             # the dithered convection
    a[liquid] = False
    a[liquid & convection] = True

    # bubbles: born on the hot glass, they swell, let go and rise
    for sx, ph, P, sz in SITES:
        u = (t / P + ph) % 1.0
        sy = cy + math.sqrt(max(0.0, R * R - (sx - cx) ** 2))     # the bubble's site on the bottom
        nx_, ny_ = (sx - cx) / R, (sy - cy) / R                 # the glass's normal, outwards
        if u < 0.35:                                            # clinging to the glass, swelling
            w = u / 0.35
            r = (0.8 + 3.2 * w) * sz
            bx, by = sx - nx_ * (r + 2.2), sy - ny_ * (r + 2.2)
        else:                                                   # let go, rising and swaying
            w = (u - 0.35) / 0.65
            r = (4.0 + 1.5 * w) * sz
            bx0, by0 = sx - nx_ * (4.0 * sz + 2.2), sy - ny_ * (4.0 * sz + 2.2)
            bx = bx0 + 2.0 * math.sin(w * 9 + ph * 6) * w
            by = by0 - w * (by0 + r + 4) * (0.5 + 0.5 * w)
        if by + r < 0:
            continue
        m = np.hypot(X - bx, Y - by)
        a[(m < r - 0.6) & liquid] = False
        a[(np.abs(m - r) < 0.6) & liquid] = True
        if r > 2.5:                                             # a glint
            fb.px(bx - r * 0.45, by - r * 0.45)
        # small bubbles trailing it
        if u > 0.35:
            for k in (1, 2):
                tx_, ty_ = bx + math.sin(u * 20 + k * 2) * 1.5, by + r + 3 * k + 1
                if 0 <= ty_ < H and 0 <= tx_ < W and liquid[int(ty_), int(tx_)]:
                    fb.px(tx_ - 1, ty_); fb.px(tx_ + 1, ty_); fb.px(tx_, ty_ - 1); fb.px(tx_, ty_ + 1)
                    fb.px(tx_, ty_, False)
    return a


def main():
    os.makedirs('previews', exist_ok=True)
    frames = [to_img(frame(f / FPS, f)) for f in range(int(CYCLE * FPS))]
    frames[0].save('previews/close_up.gif', save_all=True, append_images=frames[1:],
                   duration=int(1000 / FPS), loop=0, disposal=1)
    for i in (0, 70, 150, 260):
        frames[i].convert('RGB').save(f'previews/close_up_{i}.png')


if __name__ == '__main__':
    main()
