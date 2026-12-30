#!/usr/bin/env python3
"""The program's mark as icons for the page: a one of five layers, one of them lit (numbers as in icons/Mark.kt). usage: icon.py OUT"""
import struct, sys, zlib
from pathlib import Path
L = [(10, 3, 15, 6), (6, 7, 15, 10), (10, 11, 15, 14), (10, 15, 15, 18), (6, 19, 19, 22)]
GROUND, INK, LIT = (0x18, 0x19, 0x1b), (0xf0, 0xf1, 0xf3), (0xff, 0xd6, 0x0a)
out = Path(sys.argv[1])
hx = lambda c: '#%02x%02x%02x' % c
# the mark fills 60 % of the tile, so that a round mask cuts nothing off
place = lambda v: (v - 12.5) * 0.76 + 12.5
box = [(place(l), place(t), place(r), place(b)) for l, t, r, b in L]
(out / 'icon.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 25 25"><path fill="{hx(GROUND)}" d="M0 0h25v25H0z"/>' + ''.join(
    f'<path fill="{hx(LIT if i == 1 else INK)}" d="M{l:.2f} {t:.2f}H{r:.2f}V{b:.2f}H{l:.2f}z"/>' for i, (l, t, r, b) in enumerate(box)) + '</svg>')
for n in (192, 512):
    px = [[GROUND] * n for _ in range(n)]
    for i, b in enumerate(box):
        l, t, r, d = (round(v / 25 * n) for v in b)
        for y in range(t, d):
            px[y][l:r] = [LIT if i == 1 else INK] * (r - l)
    raw = b''.join(b'\0' + bytes(c for p in row for c in p) for row in px)
    chunk = lambda k, d: struct.pack('>I', len(d)) + k + d + struct.pack('>I', zlib.crc32(k + d))
    (out / f'icon-{n}.png').write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', n, n, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))
