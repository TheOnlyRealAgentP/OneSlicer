#!/usr/bin/env python3
"""A closed, freely shaped model with many triangles, as from a model site: a twisted, wavy vase. usage: vase.py OUT.stl [AROUND UP]"""
import math, struct, sys
out = sys.argv[1]; n, m = (int(x) for x in sys.argv[2:4]) if len(sys.argv) > 3 else (240, 180)
def at(i, k):
    a, z = 2 * math.pi * i / n, 110 * k / m; r = 34 + 9 * math.sin(z / 17) + (2 + z / 40) * math.sin(7 * a + z / 14) + 0.6 * math.sin(23 * a - z / 5)
    return (r * math.cos(a), r * math.sin(a), z)
p = [at(i, k) for k in range(m + 1) for i in range(n)] + [(0, 0, 0), (0, 0, 110)]; t = []
for k in range(m):
    for i in range(n):
        a, b = k * n + i, k * n + (i + 1) % n; t += [(a, b, a + n), (b, b + n, a + n)]
for i in range(n): t += [(len(p) - 2, (i + 1) % n, i), (len(p) - 1, m * n + i, m * n + (i + 1) % n)]
with open(out, 'wb') as f:
    f.write(b'vase'.ljust(80, b' ') + struct.pack('<I', len(t)))
    for q in t: f.write(struct.pack('<12fH', 0, 0, 0, *p[q[0]], *p[q[1]], *p[q[2]], 0))
print(len(t), 'triangles')
