"""Primitives communes aux prototypes : framebuffer 1-bit, tracés, export GIF."""
import math
import numpy as np
from PIL import Image

H = 64
SCALE = 4
OFF = (5, 7, 12)
ON = (205, 228, 255)

FONT = {
    'A': [".#.", "#.#", "###", "#.#", "#.#"], 'B': ["##.", "#.#", "##.", "#.#", "##."],
    'C': ["###", "#..", "#..", "#..", "###"], 'D': ["##.", "#.#", "#.#", "#.#", "##."],
    'E': ["###", "#..", "##.", "#..", "###"], 'G': ["###", "#..", "#.#", "#.#", "###"],
    'I': ["###", ".#.", ".#.", ".#.", "###"], 'L': ["#..", "#..", "#..", "#..", "###"],
    'N': ["##.", "#.#", "#.#", "#.#", "#.#"], 'O': ["###", "#.#", "#.#", "#.#", "###"],
    'R': ["##.", "#.#", "##.", "#.#", "#.#"], 'S': ["###", "#..", "###", "..#", "###"],
    'T': ["###", ".#.", ".#.", ".#.", ".#."], 'U': ["#.#", "#.#", "#.#", "#.#", "###"],
}

class FB:
    def __init__(s, w=128):
        s.w = w
        s.a = np.zeros((H, w), bool)
        s.ox = s.oy = 0

    def px(s, x, y, v=True):
        x = int(round(x)) + s.ox
        y = int(round(y)) + s.oy
        if 0 <= x < s.w and 0 <= y < H:
            s.a[y, x] = v

    def line(s, x0, y0, x1, y1, v=True):
        x0, y0, x1, y1 = (int(round(t)) for t in (x0, y0, x1, y1))
        dx, dy = abs(x1 - x0), -abs(y1 - y0)
        sx, sy = (1 if x0 < x1 else -1), (1 if y0 < y1 else -1)
        err = dx + dy
        while True:
            s.px(x0, y0, v)
            if x0 == x1 and y0 == y1:
                break
            e2 = 2 * err
            if e2 >= dy:
                err += dy; x0 += sx
            if e2 <= dx:
                err += dx; y0 += sy

    def arc(s, cx, cy, r, skip=()):
        n = int(2 * math.pi * r * 3) + 12
        for i in range(n):
            a = 2 * math.pi * i / n
            deg = math.degrees(a) % 360
            if any(lo <= deg <= hi for lo, hi in skip):
                continue
            s.px(cx + r * math.cos(a), cy + r * math.sin(a))

    def region(s, x0, x1, y0, y1, pred, v=True):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                if pred(x, y):
                    s.px(x, y, v)

    def text(s, x, y, txt, keep=None):
        for k, ch in enumerate(txt):
            for j, row in enumerate(FONT[ch]):
                for i, c in enumerate(row):
                    if c == '#' and (keep is None or keep()):
                        s.px(x + 4 * k + i, y + j)


def along(path, u):
    seg = [math.dist(path[i], path[i + 1]) for i in range(len(path) - 1)]
    d = u * sum(seg)
    for i, sl in enumerate(seg):
        if d <= sl:
            f = d / sl
            return (path[i][0] + f * (path[i + 1][0] - path[i][0]),
                    path[i][1] + f * (path[i + 1][1] - path[i][1]))
        d -= sl
    return path[-1]



def to_img(a, scale=SCALE):
    h, w = a.shape
    big = np.kron(a.astype(np.uint8), np.ones((scale, scale), np.uint8))
    cell = np.ones((scale, scale), np.uint8)
    cell[-1, :] = 0
    cell[:, -1] = 0
    big = big & np.tile(cell, (h, w))
    im = Image.fromarray(big.astype(np.uint8), 'P')
    im.putpalette(list(OFF) + list(ON) + [0] * (254 * 3))
    return im


