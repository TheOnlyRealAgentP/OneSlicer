#!/usr/bin/env bash
# A relief is the same everywhere: the page and the program for Linux put the same textures on the same parts, and the triangles are compared.
# usage: texture.sh PAGE-FOLDER ROOT [options of page.mjs: --chrome, --models, --tmp, --shots]
# ROOT: a project folder with build/engine-linux, build/rust-linux and build/resources-linux (see ../../linux/core.sh). NODE: the command that starts node.
set -euo pipefail
W=$(cd "$(dirname "$0")/.." && pwd); P=$(readlink -f "$1"); L=$(readlink -f "$2"); shift 2
S=${SLICERS:-$(cd "$W/../.." && pwd)}; mkdir -p "$S/tmp"; T=$(mktemp -d "$S/tmp/relief.XXXXXX"); M=
a=("$@"); for ((i = 0; i < ${#a[@]}; i++)); do [ "${a[i]}" = --models ] && M=$(readlink -f "${a[i + 1]}"); done
[ -n "$M" ] || { echo "--models is missing"; exit 2; }

python3 - "$T" "$L/build/resources-linux" "$M" <<'PY'
import json, sys
from pathlib import Path
out, res, models = map(Path, sys.argv[1:])
cases = [
    ['cube', 'cube20.stl', 'Bricks', {'depth': 0.6, 'tile_size': 12.0, 'rotation': 30.0}],
    ['part', 'testpart.stl', 'Bark', {'depth': 0.4, 'tile_size': 20.0, 'projection': 'cylindrical'}],
    ['deep', 'cube20.stl', 'Bubbles', {'depth': 1.5, 'tile_size': 9.0, 'midlevel': 0.5, 'projection': 'spherical', 'edge_smoothing': True}],
]
(out / 'cases.json').write_text(json.dumps(cases))
l = ['printer {"name": "Bambu Lab A1 0.4 nozzle"}']
do = lambda cmd, **k: l.append(cmd + ' ' + json.dumps(k))
for name, model, texture, layer in cases:
    do('project.load', paths=[str(models / model)])
    do('selection.set', items=[{'obj': 0, 'inst': -1, 'vol': -1}])
    do('gizmo.set', name='Texture displacement')
    do('texdisp.set_texture', slot=0, path=str(res / 'textures/displacement' / f'{texture}.png'))
    do('texdisp.layer', slot=0, **layer)
    do('texdisp.select_all', paint=True)
    do('texdisp.bake')
    do('export.stl', path='${out}/linux_' + name + '.stl')
    do('gizmo.set', name='')
    do('objects.delete_all')
(out / 'save.steps').write_text('\n'.join(l) + '\n')
PY
SLICERS=$L ON=host "$L/app/linux/core.sh" --out "$T" "$T/save.steps" > "$T/log.txt" 2>&1 || { tail -5 "$T/log.txt"; exit 1; }

${NODE:-node} "$W/test/page.mjs" --page "$P" --same "$T" --only texturesame "$@"

python3 - "$T" <<'PY'
import json, sys, struct
from array import array
from pathlib import Path
out, bad = Path(sys.argv[1]), 0
def triangles(f):
    b = f.read_bytes()
    n = struct.unpack_from('<I', b, 80)[0]
    return [struct.unpack_from('<9f', b, 84 + 50 * i + 12) for i in range(n)]
def volume(l):
    return sum(a * (e * k - f * h) - b * (d * k - f * g) + c * (d * h - e * g) for a, b, c, d, e, f, g, h, k in l) / 6
for name, *_ in json.loads((out / 'cases.json').read_text()):
    a, b = triangles(out / f'linux_{name}.stl'), triangles(out / f'page_{name}.stl')
    far = max((max(abs(x - y) for x, y in zip(p, q)) for p, q in zip(a, b)), default=0) if len(a) == len(b) else None
    va, vb = volume(a), volume(b)
    ok = abs(len(a) - len(b)) <= 0.001 * len(a) and abs(va - vb) <= 1e-5 * abs(va) and len(a) > 1000
    bad += not ok
    print('ok   ' if ok else 'OTHER', name, f'{len(b)} triangles in the page, {len(a)} on Linux;', f'{vb:.4f} and {va:.4f} mm3;', 'the same places' if far is not None and far < 1e-4 else f'up to {far} mm apart in the order of the file')
sys.exit(bad > 0)
PY
rm -rf "$T"
