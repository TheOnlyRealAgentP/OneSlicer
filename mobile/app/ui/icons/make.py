#!/usr/bin/env python3
"""Makes Icons.kt from own.txt and lucide.txt. usage: make.py LUCIDE-FOLDER [SHEET.svg]
LUCIDE-FOLDER: the unpacked package lucide-static (only needed when lucide.txt changes; the result is checked in)."""
import json, pathlib, re, sys
here = pathlib.Path(__file__).parent
nodes = json.loads((pathlib.Path(sys.argv[1]) / 'icon-nodes.json').read_text())

def n(x): return f'{float(x):.4f}'.rstrip('0').rstrip('.')
def shape(tag, a):
    f = lambda k, d=0: float(a.get(k, d))
    if tag == 'path': return a['d']
    if tag == 'line': return f"M{n(f('x1'))} {n(f('y1'))}L{n(f('x2'))} {n(f('y2'))}"
    if tag in ('circle', 'ellipse'):
        rx, ry = (f('r'), f('r')) if tag == 'circle' else (f('rx'), f('ry'))
        return f"M{n(f('cx')-rx)} {n(f('cy'))}a{n(rx)} {n(ry)} 0 1 0 {n(2*rx)} 0a{n(rx)} {n(ry)} 0 1 0 {n(-2*rx)} 0z"
    if tag == 'rect':
        x, y, w, h = f('x'), f('y'), f('width'), f('height'); r = min(float(a.get('rx', a.get('ry', 0))), w/2, h/2)
        if r == 0: return f"M{n(x)} {n(y)}h{n(w)}v{n(h)}h{n(-w)}z"
        return f"M{n(x+r)} {n(y)}h{n(w-2*r)}a{n(r)} {n(r)} 0 0 1 {n(r)} {n(r)}v{n(h-2*r)}a{n(r)} {n(r)} 0 0 1 {n(-r)} {n(r)}h{n(-(w-2*r))}a{n(r)} {n(r)} 0 0 1 {n(-r)} {n(-r)}v{n(-(h-2*r))}a{n(r)} {n(r)} 0 0 1 {n(r)} {n(-r)}z"
    if tag in ('polyline', 'polygon'):
        p = re.split(r'[ ,]+', a['points'].strip())
        return 'M' + 'L'.join(f'{p[i]} {p[i+1]}' for i in range(0, len(p), 2)) + ('z' if tag == 'polygon' else '')
    raise SystemExit(f'unknown shape {tag}')

icons = []
for l in (here / 'own.txt').read_text().splitlines():
    if not l.strip() or l.startswith('#'): continue
    name, *parts = [p.strip() for p in l.split('|')]
    icons.append((name, [(p[0], p[2:].strip()) for p in parts], 'own'))
for l in (here / 'lucide.txt').read_text().splitlines():
    if not l.strip() or l.startswith('#'): continue
    name, src = l.strip().split('=')
    icons.append((name, [('l', shape(t, a)) for t, a in nodes[src]], 'lucide'))
names = [i[0] for i in icons]
assert len(set(names)) == len(names), sorted(x for x in names if names.count(x) > 1)

k = ['// Made by ui/icons/make.py from own.txt and lucide.txt. Do not change by hand.',
     '// The names under "ordinary things" are drawings of Lucide (https://lucide.dev), ISC license, see ui/icons/lucide-license.txt.',
     'package bench.icons', '', 'import androidx.compose.ui.graphics.vector.ImageVector', '', 'object Icons {']
for kind, title in (('own', "the slicer's and the designer's things"), ('lucide', 'ordinary things')):
    k.append(f'    // {title}')
    for name, parts, w in icons:
        if w != kind: continue
        cap = name[0].upper() + name[1:]
        k.append(f'    val {cap}: ImageVector by icon("{name}", ' + ', '.join(f'"{t} {d}"' for t, d in parts) + ')')
k.append('\n    /** all of them, for the overview picture and the tests */\n    val all: Map<String, () -> ImageVector> = mapOf(')
for name, _, _ in icons: k.append(f'        "{name}" to {{ {name[0].upper() + name[1:]} }},')
k += ['    )', '}', '']
out = here.parent / 'src/commonMain/kotlin/bench/icons/Icons.kt'
out.parent.mkdir(parents=True, exist_ok=True); out.write_text('\n'.join(k))

if len(sys.argv) > 2:
    cols, cell = 16, 84; rows = -(-len(icons) // cols); s = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{cols*cell}" height="{rows*cell}" style="background:#222426"><rect width="100%" height="100%" fill="#222426"/>']
    for i, (name, parts, w) in enumerate(icons):
        x, y = (i % cols) * cell, (i // cols) * cell
        s.append(f'<g transform="translate({x+18} {y+8}) scale(2)" stroke="#F1F4F7" fill="none" stroke-width="1.75">')
        for t, d in parts:
            s.append(f'<path d="{d}" ' + ('fill="#F1F4F7" stroke="none" fill-rule="evenodd"' if t == 'f' else 'stroke-linejoin="miter" stroke-linecap="butt"' if t == 's' else 'stroke-linejoin="round" stroke-linecap="square" stroke-width="1.6"') + '/>')
        s.append(f'</g><text x="{x+cell/2}" y="{y+76}" fill="#A2A6AC" font-size="11" font-family="IBM Plex Sans,sans-serif" text-anchor="middle">{name}</text>')
    pathlib.Path(sys.argv[2]).write_text('\n'.join(s) + '</svg>')
print(len(icons), 'icons')
