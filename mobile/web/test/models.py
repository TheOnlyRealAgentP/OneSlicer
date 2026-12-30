#!/usr/bin/env python3
"""Makes the models of the page tests that are made and not found. usage: models.py OUT
Besides these the tests want 3DBenchy.stl, testpart.stl, cube20.stl, cube_a.stl and cube_b.stl, ball300k.stl in the same folder."""
import math, struct, sys
from pathlib import Path


def store(path, triangles):
    rec = struct.Struct('<12fH')
    path.write_bytes(bytes(80) + struct.pack('<I', len(triangles)) + b''.join(rec.pack(0, 0, 0, *a, *b, *c, 0) for a, b, c in triangles))
    print(path.name, len(triangles))


def boxes(*list_):
    out = []
    for x0, y0, z0, x1, y1, z1 in list_:
        v = [(a, b, c) for a in (x0, x1) for b in (y0, y1) for c in (z0, z1)]
        for a, b, c, d in [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]:
            out += [(v[a], v[b], v[c]), (v[a], v[c], v[d])]
    return out


def bridge(depth=20):
    """a beam on two legs, one closed surface"""
    p = [(0, 0), (5, 0), (5, 20), (25, 20), (25, 0), (30, 0), (30, 23), (0, 23)]
    v = lambda i, y: (p[i][0], y, p[i][1])
    t = []
    for a, b, c, d in [(0, 1, 2, 7), (2, 3, 6, 7), (3, 4, 5, 6)]:
        t += [(v(a, 0), v(b, 0), v(c, 0)), (v(a, 0), v(c, 0), v(d, 0)), (v(a, depth), v(c, depth), v(b, depth)), (v(a, depth), v(d, depth), v(c, depth))]
    for i in range(len(p)):
        j = (i + 1) % len(p)
        t += [(v(i, 0), v(i, depth), v(j, depth)), (v(i, 0), v(j, depth), v(j, 0))]
    volume = sum(a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]) for a, b, c in t) / 6
    return t if volume > 0 else [(a, c, b) for a, b, c in t]


def ball(n, m, r=40):
    """a bumpy ball with a flat foot"""
    pts = []
    for i in range(m + 1):
        a = math.pi * i / m
        sa, ca = math.sin(a), math.cos(a)
        row = []
        for j in range(n):
            b = 2 * math.pi * j / n
            k = r * (1 + 0.01 * math.sin(40 * a) * math.sin(40 * b))
            row.append((k * sa * math.cos(b), k * sa * math.sin(b), max(k * ca + r, 5.0)))
        pts.append(row)
    t = []
    for i in range(m):
        for j in range(n):
            a, b, c, d = pts[i][j], pts[i + 1][j], pts[i + 1][(j + 1) % n], pts[i][(j + 1) % n]
            t += ([(a, b, c)] if i < m - 1 else []) + ([(a, c, d)] if i > 0 else [])
    return t


out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
store(out / 'slab.stl', boxes((0, 0, 0, 235, 235, 4)))
store(out / 'tee.stl', boxes((20, 20, 0, 30, 30, 20.2), (0, 0, 20, 50, 50, 24)))
store(out / 'bridge.stl', bridge())
store(out / 'ball500k.stl', ball(640, 391))
store(out / 'ball800k.stl', ball(800, 500))
store(out / 'ball2m.stl', ball(1400, 715))
