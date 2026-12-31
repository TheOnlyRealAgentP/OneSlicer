#!/usr/bin/env python3
"""A smooth, wavy vase of 720,000 triangles, 40 mm wide and 36 high: freely shaped, and it can be hollowed out. usage: waves.py OUT.stl"""
import math, struct, sys
N, R = 800, 450
ring = lambda z, k: [((r := 20 + 5 * math.sin(3 * (a := i / N * math.tau) + k)) * math.cos(a), r * math.sin(a), z) for i in range(N)]
p = [q for k in range(R + 1) for q in ring(k * 36 / R, k * 2.4 / R)] + [(0, 0, 0), (0, 0, 36)]
last, t = (R + 1) * N, []
for k in range(R):
    for i in range(N):
        a, b = k * N + i, k * N + (i + 1) % N
        t += [(a, b, a + N), (b, b + N, a + N)]
for i in range(N):
    j = (i + 1) % N
    t += [(last, j, i), (last + 1, R * N + i, R * N + j)]
with open(sys.argv[1], "wb") as f:
    f.write(b"\0" * 80 + struct.pack("<I", len(t)))
    for c in t: f.write(struct.pack("<12fH", 0, 0, 0, *(v for i in c for v in p[i]), 0))
