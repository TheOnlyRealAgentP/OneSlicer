#!/usr/bin/env bash
# A design is the same everywhere: the program for Linux saves some in projects, the page opens them with their steps and the same volume, and saves
# two of its own, which the program for Linux opens again.   usage: design.sh PAGE-FOLDER [options of page.mjs: --chrome, --models, --tmp, --shots]
# Needs the engine for Linux and core_cli (linux/engine.sh, linux/rust.sh). NODE: the command that starts node. Every run has a folder of its own in
# tmp of the root folder.
set -euo pipefail
W=$(cd "$(dirname "$0")/.." && pwd)
S=${SLICERS:-$(cd "$W/../.." && pwd)}
P=$(readlink -f "$1")
shift
mkdir -p "$S/tmp"
T=$(mktemp -d "$S/tmp/both-ways.XXXXXX")
R=/w/build/resources-linux
core() { SLICERS=$S "$W/../linux/core.sh" --out "$T" "$1" > "$T/log.txt" 2>&1 || { tail -5 "$T/log.txt"; exit 1; }; }

python3 - "$T" "$R" <<'EOF'
import json, sys
from pathlib import Path
out, res = Path(sys.argv[1]), sys.argv[2]
l = ['printer {"name": "Bambu Lab A1 0.4 nozzle"}']
do = lambda **k: l.append('cad.call ' + json.dumps(k))
def save(name):
    do(do='settle', seconds=60)
    l.append('write ' + json.dumps({'file': f'linux_{name}.json', 'at': ''}))
    l.append('cad.print {}')
    l.append('project.save ' + json.dumps({'path': '${out}/' + f'linux_{name}.3mf'}))
    l.append('objects.delete_all {}')
do(do='prepare', font=f'{res}/fonts/HarmonyOS_Sans_SC_Regular.ttf', folder='${out}/design')
for n, o in enumerate(('name_sign', 'bolt_and_nut', 'planter')):
    do(do='object', path=f'{res}/objects/{o}/design.json', sheet=n + 2)
    save(o)
# a model from elsewhere with a hole in it
do(do='new', sheet=9)
l.append('cad.open_file ' + json.dumps({'path': f'{res}/objects/washer/model.stl', 'name': 'washer.stl', 'sheet': 9}))
do(do='settle', seconds=60)
do(do='arm', kind='hole')
do(do='touch', phase=4, ray=[7, 0, 300, 0, 0, -1, 0.2, 300])
save('changed')
(out / 'save.steps').write_text('\n'.join(l) + '\n')
EOF
core "$T/save.steps"

${NODE:-node} "$W/test/page.mjs" --page "$P" --designs "$T" --only designboth "$@"

python3 - "$T" "$R" <<'EOF'
import json, sys
from pathlib import Path
out, res = Path(sys.argv[1]), sys.argv[2]
l = ['cad.call ' + json.dumps({'do': 'prepare', 'font': f'{res}/fonts/HarmonyOS_Sans_SC_Regular.ttf', 'folder': '${out}/design3'})]
for n, f in enumerate(sorted(out.glob('page_*.3mf'))):
    l.append('project.load ' + json.dumps({'paths': ['${out}/' + f.name]}))
    l.append('cad.edit ' + json.dumps({'obj': 0, 'sheet': 20 + n}))
    l.append('cad.call ' + json.dumps({'do': 'settle', 'seconds': 60}))
    l.append('write ' + json.dumps({'file': f'{f.stem}.again.json', 'at': ''}))
    l.append('objects.delete_all {}')
assert len(l) > 6, 'the page saved nothing'
(out / 'open.steps').write_text('\n'.join(l) + '\n')
EOF
core "$T/open.steps"

python3 - "$T" <<'EOF'
import json, sys
from pathlib import Path
bad = 0
for f in sorted(Path(sys.argv[1]).glob('page_*.again.json')):
    a, b = json.loads(f.read_text()), json.loads(f.with_name(f.name.replace('.again', '')).read_text())
    ok = abs(a['volume'] - b['volume']) <= 1e-9 * b['volume'] and [s['name'] for s in a['steps']] == b['steps'] and not any(s['note'] for s in a['steps'])
    bad += not ok
    print('ok   ' if ok else 'OTHER', f.name.split('.')[0], b['volume'], 'in the page,', a['volume'], 'on Linux')
sys.exit(bad > 0)
EOF
