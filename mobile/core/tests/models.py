#!/usr/bin/env python3
"""Makes the model collection of the comparison run: good, unusual, broken and hostile files. The same files every time.

usage: models.py DIR [--orca PATH/TO/orca]     --orca: also copies the engine's own examples (STEP, 3MF, DRC)
Only Python's own library is used.
"""
import math, os, random, shutil, struct, sys, zipfile, zlib
from pathlib import Path

# ------------------------------------------------------------------------------------------------ shapes: lists of (a, b, c)


def box(x0, y0, z0, x1, y1, z1):
    v = [(x, y, z) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
    f = [(0, 2, 3), (0, 3, 1), (4, 5, 7), (4, 7, 6), (0, 1, 5), (0, 5, 4), (2, 6, 7), (2, 7, 3), (0, 4, 6), (0, 6, 2), (1, 3, 7), (1, 7, 5)]
    return [tuple(v[i] for i in t) for t in f]


def moved(tris, dx=0, dy=0, dz=0, s=1.0):
    return [tuple((x * s + dx, y * s + dy, z * s + dz) for x, y, z in t) for t in tris]


def ball(r, around, rings):
    """2 * around * (rings - 1) triangles, closed, resting on z = 0"""
    def p(i, k):
        if i == 0: return (0.0, 0.0, 0.0)
        if i == rings: return (0.0, 0.0, 2 * r)
        a, b = math.pi * i / rings, 2 * math.pi * (k % around) / around
        return (r * math.sin(a) * math.cos(b), r * math.sin(a) * math.sin(b), r - r * math.cos(a))
    out = []
    for i in range(rings):
        for k in range(around):
            if i < rings - 1: out.append((p(i, k), p(i + 1, k + 1), p(i + 1, k)))
            if i > 0: out.append((p(i, k), p(i, k + 1), p(i + 1, k + 1)))
    return out


def prism(outline, z0, z1):
    """a convex or star shaped outline (counterclockwise), closed at both ends from its middle"""
    n, cx, cy = len(outline), sum(p[0] for p in outline) / len(outline), sum(p[1] for p in outline) / len(outline)
    out = []
    for i in range(n):
        (x0, y0), (x1, y1) = outline[i], outline[(i + 1) % n]
        out += [((x0, y0, z0), (x1, y1, z0), (x1, y1, z1)), ((x0, y0, z0), (x1, y1, z1), (x0, y0, z1)),
                ((cx, cy, z0), (x1, y1, z0), (x0, y0, z0)), ((cx, cy, z1), (x0, y0, z1), (x1, y1, z1))]
    return out


def ring(outer, inner, z0, z1, n=64):
    out = []
    p = lambda r, i: (r * math.cos(2 * math.pi * i / n), r * math.sin(2 * math.pi * i / n))
    for i in range(n):
        a, b, c, d = p(outer, i), p(outer, i + 1), p(inner, i), p(inner, i + 1)
        q = lambda p0, p1, p2, p3: [(p0, p1, p2), (p0, p2, p3)]
        out += q((*a, z0), (*b, z0), (*b, z1), (*a, z1)) + q((*d, z0), (*c, z0), (*c, z1), (*d, z1))
        out += q((*a, z1), (*b, z1), (*d, z1), (*c, z1)) + q((*b, z0), (*a, z0), (*c, z0), (*d, z0))
    return out


# ----------------------------------------------------------------------------------------------------------------- writers


def stl(tris, count=None, header=b'made by models.py'):
    out = [header.ljust(80, b'\0'), struct.pack('<I', len(tris) if count is None else count)]
    for a, b, c in tris:
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        l = math.sqrt(sum(x * x for x in n)) if all(map(math.isfinite, n)) else 0
        n = tuple(x / l for x in n) if l > 0 and math.isfinite(l) else (0.0, 0.0, 0.0)
        out.append(struct.pack('<12fH', *n, *a, *b, *c, 0))
    return b''.join(out)


def stl_text(tris, name='part'):
    s = [f'solid {name}']
    for t in tris: s += ['facet normal 0 0 0', ' outer loop'] + [f'  vertex {x!r} {y!r} {z!r}' for x, y, z in t] + [' endloop', 'endfacet']
    return '\n'.join(s + [f'endsolid {name}', '']).encode()


def indexed(tris):
    seen, v, f = {}, [], []
    for t in tris:
        r = []
        for p in t:
            if p not in seen: seen[p] = len(v); v.append(p)
            r.append(seen[p])
        f.append(tuple(r))
    return v, f


def obj(tris, colors=None):
    v, f = indexed(tris)
    s = ['# made by models.py'] + [f'v {x:g} {y:g} {z:g}' + (f' {colors(x, y, z)}' if colors else '') for x, y, z in v]
    return '\n'.join(s + [f'f {a + 1} {b + 1} {c + 1}' for a, b, c in f] + ['']).encode()


def zipped(files, method=zipfile.ZIP_DEFLATED):
    import io
    b = io.BytesIO()
    with zipfile.ZipFile(b, 'w', method) as z:
        for name, data in files:
            i = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)); i.compress_type = method; i.external_attr = 0o644 << 16
            z.writestr(i, data)
    return b.getvalue()


TYPES = ('[Content_Types].xml', '<?xml version="1.0" encoding="UTF-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
         '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
         '<Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>')
RELS = ('_rels/.rels', '<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>')


def mesh_xml(tris):
    v, f = indexed(tris)
    return ('<mesh><vertices>' + ''.join(f'<vertex x="{x:g}" y="{y:g}" z="{z:g}"/>' for x, y, z in v) + '</vertices><triangles>'
            + ''.join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a, b, c in f) + '</triangles></mesh>')


def model_xml(objects, items, unit='millimeter', head='', meta=''):
    return (f'<?xml version="1.0" encoding="UTF-8"?>\n{head}<model unit="{unit}" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">'
            f'{meta}<resources>{objects}</resources><build>{items}</build></model>')


def threemf(model, more=()):
    return zipped([TYPES, RELS, ('3D/3dmodel.model', model), *more])


CUBE = box(0, 0, 0, 20, 20, 20)
ONE = f'<object id="1" type="model">{mesh_xml(CUBE)}</object>'
AS = '<metadata name="Application">OrcaSlicer-2.4.0</metadata><metadata name="BambuStudio:3mfVersion">1</metadata>'

# ------------------------------------------------------------------------------------------------------------------- files


def painted_prism(side, deep, paint):
    """An outline seen from the front (x, z), counterclockwise, pulled `deep` to the back. paint: the attribute of the faces after a corner"""
    n = len(side); corner = [(x, 0, z) for x, z in side] + [(x, deep, z) for x, z in side]; tris = []
    for k in range(n):
        a, b = k, (k + 1) % n
        for tri in ((b, a, a + n), (b, a + n, b + n)): tris.append((tri, paint.get(k, '')))
    # the ends: cut into triangles by ears
    left = list(range(n))
    while len(left) > 2:
        for i in range(len(left)):
            p, q, r = (left[(i + d) % len(left)] for d in (-1, 0, 1)); (ax, az), (bx, bz), (cx, cz) = side[p], side[q], side[r]
            turn = lambda ux, uz, vx, vz, wx, wz: (vx - ux) * (wz - uz) - (vz - uz) * (wx - ux)
            inside = lambda o: all(turn(*side[s], *side[e], *side[o]) >= 0 for s, e in ((p, q), (q, r), (r, p)))
            if turn(ax, az, bx, bz, cx, cz) > 0 and not any(inside(o) for o in left if o not in (p, q, r)):
                tris += [((p, q, r), ''), ((r + n, q + n, p + n), '')]; left.pop(i); break
        else:
            raise ValueError('no ear')
    edges = [(t[i], t[(i + 1) % 3]) for t, _ in tris for i in range(3)]
    assert len(set(edges)) == len(edges) and all((b, a) in set(edges) for a, b in edges)
    mesh = '<mesh><vertices>' + ''.join('<vertex x="%g" y="%g" z="%g"/>' % c for c in corner) + '</vertices><triangles>' + ''.join('<triangle v1="%d" v2="%d" v3="%d" %s/>' % (*t, p) for t, p in tris) + '</triangles></mesh>'
    return model_xml(f'<object id="1" name="Stairs" type="model">{mesh}</object>', '<item objectid="1"/>')


def good(w):
    w('cube.stl', stl(CUBE))
    w('cube_text.stl', stl_text(CUBE))
    w('cube.obj', obj(CUBE))
    w('cube.3mf', threemf(model_xml(ONE, '<item objectid="1"/>')))
    w('ball_300k.stl', stl(ball(25, 500, 301)))   # exactly 300,000 triangles
    w('ball_5k.stl', stl(ball(15, 50, 51)))
    walls = []
    for i, t in enumerate((0.2, 0.3, 0.42, 0.5, 0.8, 1.0, 1.25, 1.6, 2.4)): walls += box(0, i * 6, 0, 40, i * 6 + t, 15)
    w('thin_walls.stl', stl(walls))
    w('table.stl', stl(box(0, 0, 0, 8, 8, 20) + box(-15, -15, 20, 25, 25, 24)))   # needs supports; touching parts
    lean = [((x, y, z) if z == 0 else (x + 30, y, z)) for x, y, z in [(0, 0, 0), (15, 0, 0), (15, 15, 0), (0, 15, 0), (0, 0, 25), (15, 0, 25), (15, 15, 25), (0, 15, 25)]]
    q = lambda a, b, c, d: [(lean[a], lean[b], lean[c]), (lean[a], lean[c], lean[d])]
    w('leaning.stl', stl(q(0, 3, 2, 1) + q(4, 5, 6, 7) + q(0, 1, 5, 4) + q(1, 2, 6, 5) + q(2, 3, 7, 6) + q(3, 0, 4, 7)))
    w('bridge.stl', stl(box(0, 0, 0, 5, 20, 10) + box(45, 0, 0, 50, 20, 10) + box(0, 0, 10, 50, 20, 13)))
    w('pipe.stl', stl(ring(15, 12, 0, 30)))
    w('cone_tip.stl', stl(prism([(10 * math.cos(i * math.pi / 24), 10 * math.sin(i * math.pi / 24)) for i in range(48)], 0, 1)
                          + [((10 * math.cos(i * math.pi / 24), 10 * math.sin(i * math.pi / 24), 1), (10 * math.cos((i + 1) * math.pi / 24), 10 * math.sin((i + 1) * math.pi / 24), 1), (0, 0, 21)) for i in range(48)]
                          + [((0, 0, 1), (10 * math.cos((i + 1) * math.pi / 24), 10 * math.sin((i + 1) * math.pi / 24), 1), (10 * math.cos(i * math.pi / 24), 10 * math.sin(i * math.pi / 24), 1)) for i in range(48)]))
    star = [((14 if i % 2 == 0 else 6) * math.cos(i * math.pi / 5), (14 if i % 2 == 0 else 6) * math.sin(i * math.pi / 5)) for i in range(10)]
    w('star.stl', stl(prism([(x, y) for x, y in star], 0, 8)))
    w('two_parts_a.stl', stl(box(0, 0, 0, 20, 20, 5)))
    w('two_parts_b.stl', stl(box(5, 5, 5, 15, 15, 12)))
    w('tiny.stl', stl(box(0, 0, 0, 0.8, 0.8, 1)))
    w('large.stl', stl(box(0, 0, 0, 200, 180, 6)))
    w('small.stl', stl(prism([(4 * math.cos(i * math.pi / 3), 4 * math.sin(i * math.pi / 3)) for i in range(6)], 0, 4)))
    w('tall.stl', stl(box(0, 0, 0, 12, 12, 150)))
    w('ledge.stl', stl(box(0, 0, 0, 80, 60, 18) + box(0, 0, 18, 40, 60, 38)))   # room for infill, a top in the middle
    # stairs, 15 wide and 30 deep each; the first is painted to be ironed, the second never to be, the third not at all, the slope behind them to be ironed
    side = [(0, 0), (80, 0), (60, 20), (45, 20), (45, 15), (30, 15), (30, 10), (15, 10), (15, 5), (0, 5)]
    paint = {8: 'paint_ironing="4"', 6: 'paint_ironing="8"', 1: 'paint_ironing="4"'}
    w('painted_tops.3mf', threemf(painted_prism(side, 30, paint)))
    w('wheel.stl', stl(ring(30, 6, 0, 30)))
    w('ball_wide.stl', stl(ball(30, 90, 61)))
    w('colors.obj', obj(CUBE, lambda x, y, z: '1 0 0' if z > 10 else '0 0 1'))
    v, f = indexed(CUBE)
    w('texture.mtl', b'newmtl skin\nKd 1 1 1\nmap_Kd texture.png\n')
    w('texture.obj', ('mtllib texture.mtl\n' + ''.join(f'v {x} {y} {z}\n' for x, y, z in v) + 'vt 0 0\nvt 1 0\nvt 1 1\nusemtl skin\n' + ''.join(f'f {a+1}/1 {b+1}/2 {c+1}/3\n' for a, b, c in f)).encode())
    w('texture.png', png(16, 16, lambda x, y: (255, 0, 0) if (x // 4 + y // 4) % 2 else (0, 0, 255)))
    w('drawing.svg', b'<svg xmlns="http://www.w3.org/2000/svg" width="30mm" height="20mm" viewBox="0 0 30 20"><path fill="#ff8800" d="M2 2h26v16H2z M8 6v8h14V6z" fill-rule="evenodd"/><circle cx="15" cy="10" r="2.5"/></svg>')
    w('names \u00fc \u7acb\u65b9 \U0001f419 \'quote" $x.stl', stl(CUBE))
    two = ONE + f'<object id="2" type="model">{mesh_xml(ball(8, 16, 9))}</object><object id="3" type="model"><components><component objectid="1"/><component objectid="2" transform="1 0 0 0 1 0 0 0 1 10 10 20"/></components></object>'
    quarters = ''.join(f'<object id="{i + 1}" type="model">{mesh_xml(box(x, y, 0, x + 30, y + 30, 12))}</object>' for i, (x, y) in enumerate([(0, 0), (30, 0), (0, 30), (30, 30)]))
    w('quarters.3mf', threemf(model_xml(quarters + '<object id="5" type="model"><components>' + ''.join(f'<component objectid="{i}"/>' for i in range(1, 5)) + '</components></object>', '<item objectid="5" transform="1 0 0 0 1 0 0 0 1 100 100 0"/>')))   # one object of four parts, for colors
    w('assembly.3mf', threemf(model_xml(two, '<item objectid="3" transform="1 0 0 0 1 0 0 0 1 100 100 0"/><item objectid="1" transform="0.5 0 0 0 0.5 0 0 0 0.5 30 30 0"/>')))
    w('inches.3mf', threemf(model_xml(f'<object id="1" type="model">{mesh_xml(box(0, 0, 0, 1, 1, 1))}</object>', '<item objectid="1"/>', unit='inch')))
    w('models.zip', zipped([('a/cube.stl', stl(CUBE)), ('b/small.stl', stl(CUBE[:0] + box(0, 0, 0, 5, 5, 5))), ('readme.txt', 'hello')]))


def lace():
    """a round lace, 120 mm wide: one shape of cubic curves with thousands of holes that touch neither each other nor the rim"""
    n = lambda v: f'{v:.4f}'.rstrip('0').rstrip('.')
    def curve(r, t, points):   # points around a place at this radius and angle: out from the middle, and across
        c, s = math.cos(t), math.sin(t)
        q = [(n(60 + (r + a) * c - b * s), n(60 + (r + a) * s + b * c)) for a, b in points]
        return 'M' + ' '.join(q[0]) + ''.join('C' + ' '.join(' '.join(p) for p in q[i:i + 3]) for i in range(1, len(q), 3)) + 'Z'
    d, m = [], 144
    rim = []   # scallops all around
    for i in range(m):
        t0, t1 = 2 * math.pi * i / m, 2 * math.pi * (i + 1) / m
        at = lambda r, t: (n(60 + r * math.cos(t)), n(60 + r * math.sin(t)))
        if not i: rim.append('M' + ' '.join(at(57, t0)))
        rim.append('C' + ' '.join(' '.join(p) for p in (at(59.8, t0 + (t1 - t0) * .1), at(59.8, t1 - (t1 - t0) * .1), at(57, t1))))
    d.append(''.join(rim) + 'Z')
    for k in range(38):
        r = 4 + k * 1.4
        count = max(6, int(2 * math.pi * r / 1.75))
        wide = 2 * math.pi * r / count / 2 - .28
        for i in range(count):   # drops, leaves and four-leaved ones in turns
            t = 2 * math.pi * (i + (k % 2) / 2) / count
            h = .52
            kind = (i // 2 + k) % 3
            if kind == 0: q = [(-h, 0), (-h * .2, wide), (h, wide), (h, 0), (h, -wide), (-h * .2, -wide), (-h, 0)]
            elif kind == 1: q = [(-h, 0), (-h, wide * .55), (-h * .55, wide), (0, wide), (h * .55, wide), (h, wide * .55), (h, 0), (h, -wide * .55), (h * .55, -wide), (0, -wide), (-h * .55, -wide), (-h, -wide * .55), (-h, 0)]
            else: q = [(-h, 0), (-h * .3, wide * .3), (-h * .3, wide * .3), (0, wide), (h * .3, wide * .3), (h * .3, wide * .3), (h, 0), (h * .3, -wide * .3), (h * .3, -wide * .3), (0, -wide), (-h * .3, -wide * .3), (-h * .3, -wide * .3), (-h, 0)]
            d.append(curve(r, t, q))
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="120mm" height="120mm" viewBox="0 0 120 120"><path fill="#222222" fill-rule="evenodd" d="{"".join(d)}"/></svg>'


def coast():
    """a map, 180 x 120 mm: a jagged coast of 24,000 short lines, islands and lakes, and rivers that are drawn as strokes"""
    r = random.Random(7)
    def shore(x, y, size, points, rough):   # round about; bays within bays, each half as deep as the one before
        waves = [(2 ** k * 3 + r.randrange(3), rough * .62 ** k, r.random() * 7) for k in range(12)]
        out = []
        for i in range(points):
            t = 2 * math.pi * i / points
            q = size * (1 + sum(a * math.sin(f * t + p) for f, a, p in waves if f * 3 < points))
            out.append(f'{x + 1.4 * q * math.cos(t):.3f} {y + q * math.sin(t):.3f}')
        return 'M' + 'L'.join(out) + 'Z'
    land = [shore(84, 60, 38, 24_000, .11)] + [shore(84 + 23 * math.cos(k * math.pi / 4), 60 + 17 * math.sin(k * math.pi / 4), 1.5 + r.random() * 2, 500, .1) for k in range(8)]
    islands = ''.join(f'<path fill="#557755" d="{shore(165 + r.random() * 6, 8 + k * 8, 1.2 + r.random() * 1.6, 400, .1)}"/>' for k in range(14))
    rivers = ''
    for k in range(10):
        x, y, t = 84 + 14 * math.cos(k), 60 + 8 * math.sin(k), k * 2 * math.pi / 10
        way = [f'M{x:.2f} {y:.2f}']
        for _ in range(60):
            t += (r.random() - .5) * 1.1; x += .45 * math.cos(t); y += .45 * math.sin(t); way.append(f'L{x:.2f} {y:.2f}')
        rivers += f'<path fill="none" stroke="#3366aa" stroke-width="0.6" d="{"".join(way)}"/>'
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="180mm" height="120mm" viewBox="0 0 180 120"><path fill="#88aa66" fill-rule="evenodd" d="{"".join(land)}"/>{islands}{rivers}</svg>'


# Small drawings, one kind each: holes and islands drawn the same way round or the other, shapes that lie apart, touch, overlap or cross themselves, both fill
# rules, open and closed strokes, and an outline with a step too small to count. scripts/drawings.steps knows the volume of each.
DRAWINGS = {
    'apart': '<path fill="#222" d="M2 2h20v20h-20zM28 28h15v15h-15z"/>',
    'apart_holes': '<path fill="#222" fill-rule="evenodd" d="M2 2h20v20h-20zM6 6h8v8h-8zM26 26h16v16h-16zM30 30h6v6h-6z"/>',
    'apart_turned': '<path fill="#222" d="M2 2h20v20h-20zM28 28v15h15v-15z"/>',
    'both': '<path fill="#222" stroke="#c00" stroke-width="3" d="M8 8h30v30h-30z"/>',
    'bow': '<path fill="#222" d="M5 5L45 45V5L5 45z"/>',
    'circle': '<circle cx="25" cy="25" r="18" fill="#222"/>',
    'curves': '<path fill="#222" d="M25 5C40 5 45 10 45 25C45 40 40 45 25 45C10 45 5 40 5 25C5 10 10 5 25 5zM25 15C31 15 35 19 35 25C35 31 31 35 25 35C19 35 15 31 15 25C15 19 19 15 25 15z"/>',
    'double': '<path fill="#222" d="M5 5h40v40h-40zM5 5h40v40h-40z"/>',
    'hole': '<path fill="#222" fill-rule="evenodd" d="M5 5h40v40h-40zM15 15h20v20h-20z"/>',
    'hole_nonzero_same': '<path fill="#222" d="M5 5h40v40h-40zM15 15h20v20h-20z"/>',
    'hole_turned': '<path fill="#222" d="M5 5h40v40h-40zM15 15v20h20v-20z"/>',
    'island': '<path fill="#222" fill-rule="evenodd" d="M5 5h40v40h-40zM12 12h26v26h-26zM20 20h10v10h-10z"/>',
    'island_turned': '<path fill="#222" fill-rule="evenodd" d="M5 5h40v40h-40zM12 12v26h26v-26zM20 20h10v10h-10z"/>',
    'line': '<path fill="none" stroke="#222" stroke-width="2" d="M5 25H45"/>',
    'open_filled': '<path fill="#222" d="M5 5h40v30h-20v-10h-10"/>',
    'overlap': '<path fill="#222" d="M2 2h25v25h-25zM15 15h25v25h-25z"/>',
    'overlap_eo': '<path fill="#222" fill-rule="evenodd" d="M2 2h25v25h-25zM15 15h25v25h-25z"/>',
    'star': '<path fill="#222" d="M25.000 5.000L36.756 41.180L5.979 18.820L44.021 18.820L13.244 41.180z"/>',
    'star_eo': '<path fill="#222" fill-rule="evenodd" d="M25.000 5.000L36.756 41.180L5.979 18.820L44.021 18.820L13.244 41.180z"/>',
    'stroke_closed': '<path fill="none" stroke="#222" stroke-width="3" d="M8 8h30v30h-30z"/>',
    'stroke_cross': '<path fill="none" stroke="#222" stroke-width="3" d="M5 5L45 45M45 5L5 45"/>',
    'stroke_open': '<path fill="none" stroke="#222" stroke-width="3" d="M5 5h40v30h-20v-10h-10"/>',
    'stroke_two_closed': '<path fill="none" stroke="#222" stroke-width="3" d="M5 5h15v15h-15zM28 28h15v15h-15z"/>',
    'touch': '<path fill="#222" fill-rule="evenodd" d="M5 5h20v20h-20zM25 25h20v20h-20z"/>',
    'gap': '<path fill="#222" d="M5 5H45V45H25.0008V44.9995H25V45H5z"/>'}
def drawings(w):
    for name, inside in DRAWINGS.items(): w(f'{name}.svg', f'<svg xmlns="http://www.w3.org/2000/svg" width="50mm" height="50mm" viewBox="0 0 50 50">{inside}</svg>')


def step_blocks(products):
    """a STEP file (AP214) of blocks, as text alone. products: (name, [(x, y, z, width, depth, height), ...]); a product with several blocks is one shape with several bodies"""
    out = []
    def e(s): out.append(s); return len(out)
    vec = lambda v: '(%s)' % ','.join(f'{x:.6f}' for x in v)
    app = e("APPLICATION_CONTEXT('automotive design')"); e(f"APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})")
    made, design = e(f"PRODUCT_CONTEXT('',#{app},'mechanical')"), e(f"PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')")
    mm, rad, sr = e('(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))'), e('(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.))'), e('(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT())')
    near = e(f"UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#{mm},'distance_accuracy_value','')")
    space = e(f"(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{near})) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr})) REPRESENTATION_CONTEXT('','3D'))")
    point, way = lambda v: e(f"CARTESIAN_POINT('',{vec(v)})"), lambda v: e(f"DIRECTION('',{vec(v)})")
    place = lambda o, z, x: e(f"AXIS2_PLACEMENT_3D('',#{point(o)},#{way(z)},#{way(x)})")
    zero = place((0, 0, 0), (0, 0, 1), (1, 0, 0))
    def block(x, y, z, w_, d, h):
        c = [(x + w_ * (i & 1), y + d * (i >> 1 & 1), z + h * (i >> 2)) for i in range(8)]; v = [e(f"VERTEX_POINT('',#{point(p)})") for p in c]; edges = {}
        def edge(i, j):
            k = (min(i, j), max(i, j))
            if k not in edges:
                a, b = c[k[0]], c[k[1]]; l = sum((q - p) ** 2 for p, q in zip(a, b)) ** .5
                line = e(f"LINE('',#{point(a)},#{e(f"VECTOR('',#{way([(q - p) / l for p, q in zip(a, b)])},1.)")})"); edges[k] = e(f"EDGE_CURVE('',#{v[k[0]]},#{v[k[1]]},#{line},.T.)")
            return e(f"ORIENTED_EDGE('',*,*,#{edges[k]},.{'T' if i < j else 'F'}.)")
        faces = []
        for ring, n, u in (((0, 2, 3, 1), (0, 0, -1), (1, 0, 0)), ((4, 5, 7, 6), (0, 0, 1), (1, 0, 0)), ((0, 1, 5, 4), (0, -1, 0), (1, 0, 0)), ((2, 6, 7, 3), (0, 1, 0), (1, 0, 0)), ((0, 4, 6, 2), (-1, 0, 0), (0, 1, 0)), ((1, 3, 7, 5), (1, 0, 0), (0, 1, 0))):
            loop = e("EDGE_LOOP('',(%s))" % ','.join(f'#{edge(ring[i], ring[(i + 1) % 4])}' for i in range(4)))
            faces.append(e(f"ADVANCED_FACE('',(#{e(f"FACE_OUTER_BOUND('',#{loop},.T.)")}),#{e(f"PLANE('',#{place(c[ring[0]], n, u)})")},.T.)"))
        return e(f"MANIFOLD_SOLID_BREP('',#{e("CLOSED_SHELL('',(%s))" % ','.join(f'#{f}' for f in faces))})")
    for name, blocks in products:
        p = e(f"PRODUCT('{name}','{name}','',(#{made}))"); e(f"PRODUCT_RELATED_PRODUCT_CATEGORY('part','',(#{p}))")
        d = e(f"PRODUCT_DEFINITION('design','',#{e(f"PRODUCT_DEFINITION_FORMATION('','',#{p})")},#{design})"); s = e(f"PRODUCT_DEFINITION_SHAPE('','',#{d})")
        e(f"SHAPE_DEFINITION_REPRESENTATION(#{s},#{e(f"ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{zero},{','.join(f'#{block(*b)}' for b in blocks)}),#{space})")})")
    head = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('blocks'),'2;1');\nFILE_NAME('blocks','2027-01-01T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n"
    return head + ''.join(f'#{i}={s};\n' for i, s in enumerate(out, 1)) + 'ENDSEC;\nEND-ISO-10303-21;\n'
def crates():
    """blocks enough for a file that is read in pieces: twenty products with one, and two with so many that they don't fit into one piece"""
    at = lambda i, z: (3.0 * (i % 40), 3.0 * (i // 40), z, 2.0, 2.0, 1.0 + i % 3)
    return step_blocks([(f'Block {i + 1}', [at(i, 0)]) for i in range(20)] + [('Floor', [at(i, 10) for i in range(650)]), ('Roof', [at(i, 20) for i in range(650)])])


def large(w):
    """drawings with very many lines, for scripts/large_drawings.steps (not sliced one by one: thousands of holes in every layer take the slicer minutes)"""
    w('lace.svg', lace()); w('map.svg', coast())
    w('crates.step', crates())   # for scripts/step_large.steps


def odd(w):
    """files that are not right, but could come from a real person"""
    w('open_box.stl', stl(CUBE[:-2]))                                             # a side is missing
    w('inside_out.stl', stl([(a, c, b) for a, b, c in CUBE]))
    w('double_faces.stl', stl(CUBE + CUBE))
    w('crossing.stl', stl(CUBE + moved(CUBE, 10, 10, 5)))
    w('sharing_an_edge.stl', stl(box(0, 0, 0, 10, 10, 10) + box(10, 10, 0, 20, 20, 10)))
    w('sharing_a_point.stl', stl(box(0, 0, 0, 10, 10, 10) + box(10, 10, 10, 20, 20, 20)))
    w('floating.stl', stl(moved(CUBE, 0, 0, 5) + box(30, 0, 0, 40, 10, 10)))
    w('below_the_bed.stl', stl(moved(CUBE, 0, 0, -10)))
    w('far_away.stl', stl(moved(CUBE, 1e6, 1e6, 0)))
    w('meters.stl', stl(moved(CUBE, s=0.001)))
    w('inches.stl', stl(moved(CUBE, s=1 / 25.4)))
    w('too_big.stl', stl(box(0, 0, 0, 900, 900, 900)))
    w('enormous.stl', stl(box(0, 0, 0, 5e6, 5e6, 5e6)))
    w('empty_facets.stl', stl([((1, 1, 1),) * 3] * 50 + CUBE + [((0, 0, 0), (1, 1, 1), (2, 2, 2))] * 20))
    w('wrong_count_more.stl', stl(CUBE, count=1000))
    w('wrong_count_less.stl', stl(CUBE, count=5))
    w('no_newline_end.stl', stl_text(CUBE)[:-1])
    w('upper_case.STL', stl(CUBE))
    w('windows_lines.stl', stl_text(CUBE).replace(b'\n', b'\r\n'))
    w('comma_numbers.obj', obj(CUBE).replace(b'20', b'20,5'))
    w('quads_and_negative.obj', b'v 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\nv 0 0 10\nv 10 0 10\nv 10 10 10\nv 0 10 10\nf -5 -6 -7 -8\nf -4 -3 -2 -1\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n')
    w('stl_called_3mf.3mf', stl(CUBE))
    w('3mf_called_stl.stl', threemf(model_xml(ONE, '<item objectid="1"/>')))
    w('picture_called_stl.stl', png(64, 64, lambda x, y: (x * 4, y * 4, 0)))
    w('no_ending', stl(CUBE))
    w('x' * 180 + '.stl', stl(CUBE))


def png(wd, ht, color):
    raw = b''.join(b'\0' + bytes(c for x in range(wd) for c in color(x, y)) for y in range(ht))
    part = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + part(b'IHDR', struct.pack('>IIBBBBB', wd, ht, 8, 2, 0, 0, 0)) + part(b'IDAT', zlib.compress(raw)) + part(b'IEND', b'')


ENDINGS = ('stl', '3mf', 'obj', 'amf', 'step', 'stp', 'drc', 'svg', 'gcode', 'zip', 'glb', 'fbx')


def hostile(w):
    """files made to hurt: each must give an error in words, never a crash, a hang or a full memory"""
    r = random.Random(20261229)
    inf, nan = float('inf'), float('nan')
    for e in ENDINGS:
        w(f'empty.{e}', b'')
        w(f'one_byte.{e}', b'P')
        w(f'random.{e}', bytes(r.randrange(256) for _ in range(5000)))
        w(f'zeros.{e}', bytes(5000))
        w(f'text.{e}', b'This is a letter, not a model.\n' * 40)
    full = {'stl': stl(CUBE), 'txt.stl': stl_text(CUBE), 'obj': obj(CUBE), '3mf': threemf(model_xml(ONE, '<item objectid="1"/>'))}
    for e, data in full.items():
        for part in (10, 50, 90): w(f'cut_{part}.{e}', data[:len(data) * part // 100])
        for k in range(6):
            b = bytearray(data)
            for _ in range(1 + len(b) // 200): b[r.randrange(len(b))] = r.randrange(256)
            w(f'damaged_{k}.{e}', bytes(b))
    bad = lambda x: [((x, 0, 0), (10, 0, 0), (0, 10, 0))]
    w('nan.stl', stl(CUBE + bad(nan))); w('all_nan.stl', stl([((nan,) * 3,) * 3] * 12)); w('infinite.stl', stl(CUBE + bad(inf)))
    w('minus_infinite.stl', stl(CUBE + bad(-inf))); w('biggest_number.stl', stl(CUBE + bad(3.4e38))); w('smallest_number.stl', stl(CUBE + bad(1e-45)))
    w('nan_text.stl', stl_text(CUBE).replace(b'20', b'nan', 3)); w('infinite_text.stl', stl_text(CUBE).replace(b'20', b'inf', 3)); w('huge_text.stl', stl_text(CUBE).replace(b'20', b'1e999', 3))
    w('count_4_billion.stl', stl(CUBE, count=0xFFFFFFFF)); w('count_overflow.stl', stl(CUBE, count=0x55555556)); w('count_zero.stl', stl(CUBE, count=0))
    w('one_triangle.stl', stl(CUBE[:1])); w('flat.stl', stl([((0, 0, 0), (20, 0, 0), (20, 20, 0)), ((0, 0, 0), (20, 20, 0), (0, 20, 0))]))
    w('endless_line.stl', b'solid ' + b'a' * 3_000_000); w('facet_without_end.stl', b'solid x\n' + b'facet normal 0 0 0\nouter loop\nvertex 0 0 0\n' * 1000)
    v = obj(CUBE).split(b'\n')
    w('index_too_big.obj', b'\n'.join(v[:9] + [b'f 1 2 999999999', b'f 1 2 2147483648', b'f 1 2 99999999999999999999']))
    w('index_zero.obj', b'\n'.join(v[:9] + [b'f 0 0 0', b'f 1 2 0'])); w('index_negative.obj', b'\n'.join(v[:9] + [b'f -1 -2 -900', b'f -2147483648 1 2']))
    w('face_of_100000.obj', b'\n'.join(v[:9] + [b'f ' + b' '.join(str(1 + i % 8).encode() for i in range(100_000))]))
    w('nan.obj', b'v nan nan nan\nv inf 0 0\nv 1e400 0 0\nv 0 1 0\nf 1 2 3\nf 2 3 4\n'); w('only_faces.obj', b'f 1 2 3\n' * 100); w('mtl_itself.obj', b'mtllib mtl_itself.obj\nmtllib ../../../../etc/passwd\n' + obj(CUBE))
    # 3MF: the archive
    model = model_xml(ONE, '<item objectid="1"/>')
    w('no_model.3mf', zipped([TYPES, RELS])); w('empty_zip.3mf', zipped([])); w('empty_zip.zip', zipped([]))
    w('stored.3mf', zipped([TYPES, RELS, ('3D/3dmodel.model', model)], zipfile.ZIP_STORED))
    up = [('../../../../../../../tmp/slicer_was_here.txt', 'x'), ('/tmp/slicer_was_here_2.txt', 'x'), ('Metadata/../../../../../../../../tmp/slicer_was_here_3.gcode', 'x'),
          ('Auxiliaries/../../../../../../../../tmp/slicer_was_here_4.txt', 'x'), ('Auxiliaries/a\\..\\..\\b.txt', 'x'), ('Metadata/plate_1.gcode/../../../../../../tmp/slicer_was_here_5.gcode', 'x')]
    w('climbing_names.3mf', threemf(model_xml(ONE, '<item objectid="1"/>', meta=AS), up)); w('climbing_names.zip', zipped([(n.replace('.txt', '.stl').replace('.gcode', '.stl'), stl(CUBE)) for n, _ in up]))
    zeros = bytes(1 << 20)
    def bomb(name, megabytes, inner, head=b'', tail=b''):   # written piece by piece: megabytes of nothing in a few kilobytes
        import io
        b = io.BytesIO()
        with zipfile.ZipFile(b, 'w', zipfile.ZIP_DEFLATED) as z:
            for n, d in (TYPES, RELS): z.writestr(zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0)), d)
            i = zipfile.ZipInfo(inner, (2026, 1, 1, 0, 0, 0)); i.compress_type = zipfile.ZIP_DEFLATED
            with z.open(i, 'w', force_zip64=True) as f:
                f.write(head)
                for _ in range(megabytes): f.write(zeros if not head else b' ' * (1 << 20))
                f.write(tail)
        w(name, b.getvalue())
    cut = model.index('<resources>')
    bomb('bomb_model.3mf', 6000, '3D/3dmodel.model', model[:cut].encode(), model[cut:].encode()); bomb('bomb_settings.3mf', 6000, 'Metadata/project_settings.config')
    bomb('bomb_picture.3mf', 6000, 'Metadata/plate_1.png'); bomb('bomb_extra.3mf', 6000, 'Auxiliaries/big.txt'); bomb('bomb.zip', 6000, 'cube.stl')
    big = bytearray(zipped([('cube.stl', stl(CUBE))])); at = big.index(b'PK\1\2'); big[at + 24:at + 28] = struct.pack('<I', 0xFFFFFFF0); w('size_lie.zip', bytes(big))
    big = bytearray(threemf(model)); at = big.rindex(b'PK\1\2'); big[at + 24:at + 28] = struct.pack('<I', 0xFFFFFFF0); w('size_lie.3mf', bytes(big))
    w('many_files.3mf', threemf(model, [(f'Metadata/f{i}.txt', 'x') for i in range(20000)]))
    # 3MF: the model
    x = lambda s: s.replace
    w('entity_bomb.3mf', threemf(model_xml(ONE, '<item objectid="1"/>', head='<!DOCTYPE a [<!ENTITY a "aaaaaaaaaa">' + ''.join(f'<!ENTITY {chr(98 + i)} "{("&" + chr(97 + i) + ";") * 10}">' for i in range(9)) + ']>', meta='<metadata name="Title">&j;</metadata>')))
    w('entity_file.3mf', threemf(model_xml(ONE, '<item objectid="1"/>', head='<!DOCTYPE a [<!ENTITY a SYSTEM "file:///etc/passwd">]>', meta='<metadata name="Title">&a;</metadata>')))
    w('object_of_itself.3mf', threemf(model_xml(ONE + '<object id="2" type="model"><components><component objectid="2"/></components></object>', '<item objectid="2"/>')))
    w('objects_in_a_circle.3mf', threemf(model_xml(ONE + '<object id="2" type="model"><components><component objectid="3"/></components></object><object id="3" type="model"><components><component objectid="2"/><component objectid="1"/></components></object>', '<item objectid="3"/>')))
    w('billion_parts.3mf', threemf(model_xml(ONE + ''.join(f'<object id="{i}" type="model"><components>{"".join(f"<component objectid={chr(34)}{i - 1}{chr(34)}/>" for _ in range(10))}</components></object>' for i in range(2, 12)), '<item objectid="11"/>')))
    w('missing_object.3mf', threemf(model_xml(ONE, '<item objectid="77"/>'))); w('no_build.3mf', threemf(model_xml(ONE, '')))
    w('index_too_big.3mf', threemf(model.replace('v1="0"', 'v1="4000000000"', 1))); w('index_negative.3mf', threemf(model.replace('v1="0"', 'v1="-1"', 1)))
    w('nan.3mf', threemf(model.replace('x="20"', 'x="nan"', 1))); w('infinite.3mf', threemf(model.replace('x="20"', 'x="1e39"', 1)))
    w('transform_zero.3mf', threemf(model_xml(ONE, '<item objectid="1" transform="0 0 0 0 0 0 0 0 0 0 0 0"/>'))); w('transform_nan.3mf', threemf(model_xml(ONE, '<item objectid="1" transform="nan 0 0 0 1 0 0 0 1 0 0 0"/>')))
    w('transform_short.3mf', threemf(model_xml(ONE, '<item objectid="1" transform="1 0 0"/>'))); w('transform_huge.3mf', threemf(model_xml(ONE, '<item objectid="1" transform="1e30 0 0 0 1e30 0 0 0 1e30 0 0 0"/>')))
    w('half_xml.3mf', threemf(model[:len(model) // 2])); w('deep_xml.3mf', threemf(model.replace('<resources>', '<a>' * 200_000 + '<resources>'))); w('not_utf8.3mf', threemf(model.encode().replace(b'en-US', b'\xff\xfe\xc0')))
    # 3MF: the settings
    s = lambda t, name='Metadata/project_settings.config': threemf(model_xml(ONE, '<item objectid="1"/>', meta=AS), [(name, t)])
    w('settings_not_json.3mf', s('{"layer_height": ')); w('settings_deep.3mf', s('[' * 500_000)); w('settings_deep_objects.3mf', s('{"a":' * 200_000 + '1' + '}' * 200_000)); w('settings_wrong_types.3mf', s('{"layer_height": {"a": [1]}, "nozzle_diameter": 5, "printable_area": true, "filament_colour": 7}'))
    full = lambda **k: s('{' + ', '.join(f'"{a}": {b}' for a, b in {'name': '"project_settings"', 'from': '"project"', 'version': '"2.4.0.0"', 'printer_settings_id': '"x"', 'print_settings_id': '"y"', 'filament_settings_id': '["z"]', **k}.items()) + '}')
    w('settings_zero_nozzle.3mf', full(nozzle_diameter='["0"]')); w('settings_negative_layer.3mf', full(layer_height='"-0.2"')); w('settings_zero_layer.3mf', full(layer_height='"0"', initial_layer_print_height='"0"')); w('settings_nan.3mf', full(layer_height='"nan"', line_width='"inf"'))
    w('settings_bed_empty.3mf', full(printable_area='[]')); w('settings_bed_line.3mf', full(printable_area='["0x0", "100x0"]')); w('settings_bed_nan.3mf', full(printable_area='["nanx0", "100x0", "100x100", "0xinf"]')); w('settings_bed_huge.3mf', full(printable_area='["0x0", "1e30x0", "1e30x1e30", "0x1e30"]'))
    w('settings_million_filaments.3mf', full(filament_colour='[' + ', '.join(['"#FFFFFF"'] * 100_000) + ']')); w('settings_code.3mf', full(machine_start_gcode='"' + '{if 1}' * 20_000 + '"'))
    w('settings_loop_code.3mf', full(machine_start_gcode='"{' + '(' * 100_000 + '1' + ')' * 100_000 + '}"'))
    w('settings_signs_code.3mf', full(before_layer_change_gcode='"G92 E0\\n{' + '-' * 100_000 + '1}"')); w('settings_nots_name.3mf', full(filename_format='"{if ' + 'not ' * 100_000 + 'true}a{endif}"', before_layer_change_gcode='"G92 E0"'))
    # a condition is read as soon as the file is opened
    w('settings_loop_condition.3mf', full(compatible_printers_condition='"' + '(' * 100_000 + '1==1' + ')' * 100_000 + '"', compatible_machine_expression_group='["' + '(' * 100_000 + '1==1' + ')' * 100_000 + '"]'))
    w('model_settings_bad.3mf', s('<?xml version="1.0"?><config><object id="1"><metadata key="extruder" value="999999"/><part id="1" subtype="normal_part"><metadata key="matrix" value="nan nan"/></part></object><plate><metadata key="plater_id" value="-5"/><model_instance><metadata key="object_id" value="99"/><metadata key="instance_id" value="-1"/></model_instance></plate></config>', 'Metadata/model_settings.config'))
    w('many_plates.3mf', s('<?xml version="1.0"?><config>' + ''.join(f'<plate><metadata key="plater_id" value="{i}"/></plate>' for i in range(1, 5001)) + '</config>', 'Metadata/model_settings.config'))
    # print files, drawings
    w('nan.gcode', b'; HEADER_BLOCK_START\n; generated by OrcaSlicer\n; HEADER_BLOCK_END\nG1 X10 Y10 Znan F6000\nG1 Xinf Y1e99 E5\nG1 X20 Y20 E1\nM73 P-5 R999999999999\nT999999\nT-3\nM104 S99999999999\nG2 X0 Y0 I0 J0 E1\nG3 I1e30 J1e30 P999999999 E1\n')
    w('long_line.gcode', b'G1 X1 ' + b'9' * 2_000_000 + b'\nG1 X10 Y10 E1\n'); w('million_tools.gcode', b''.join(b'T%d\nG1 X%d E1\n' % (i, i % 200) for i in range(60_000)))
    w('layers.gcode', b'G90\nM83\n' + b''.join(b';LAYER_CHANGE\n;Z:%g\n;HEIGHT:0.0001\nG1 Z%g\nG1 X%d Y0 E.1\n' % (i / 1000, i / 1000, i % 200) for i in range(120_000)))
    w('deep.svg', b'<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">' + b'<g>' * 100_000 + b'<path d="M0 0h5v5z"/>'); w('nan.svg', b'<svg xmlns="http://www.w3.org/2000/svg" width="nan" height="1e99" viewBox="0 0 0 0"><path d="M nan nan L 1e99 1e99 L 0 inf z M0 0h0v0z"/></svg>')
    w('long_path.svg', b'<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><path d="M0 0' + b' c1 1 2 -2 3 0' * 50_000 + b'z"/></svg>')
    w('step_circle.step', b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n#1=PRODUCT_DEFINITION_SHAPE('','',#1);\n#2=SHAPE_REPRESENTATION('',(#2,#2),#2);\n#3=CLOSED_SHELL('',(#3));\n#4=MANIFOLD_SOLID_BREP('',#3);\nENDSEC;\nEND-ISO-10303-21;\n")


def main():
    if len(sys.argv) < 2: sys.exit(__doc__)
    root = Path(sys.argv[1])
    for name, make in (('good', good), ('drawings', drawings), ('large', large), ('odd', odd), ('hostile', hostile)):
        d = root / name; d.mkdir(parents=True, exist_ok=True); n = 0
        def write(file, data, d=d):
            nonlocal n
            (d / file).write_bytes(data.encode() if isinstance(data, str) else data); n += 1
        make(write); print(f'{d}: {n} files')
    if '--orca' in sys.argv:
        o = Path(sys.argv[sys.argv.index('--orca') + 1]); d = root / 'orca'; d.mkdir(exist_ok=True); n = 0
        for f in [*sorted((o / 'tests/data').glob('*.*')), *sorted((o / 'resources/handy_models').iterdir()), *sorted((o / 'tests/data/test_stl/ASCII').glob('*'))]:
            if f.is_file() and f.suffix.lower() in ('.obj', '.step', '.stl', '.3mf', '.drc'): shutil.copyfile(f, d / f.name); n += 1
        print(f'{d}: {n} files')
    odd_dir = root / 'hostile' / 'a_folder.stl'; odd_dir.mkdir(exist_ok=True)


main()
