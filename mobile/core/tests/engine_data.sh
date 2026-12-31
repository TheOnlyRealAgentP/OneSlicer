#!/usr/bin/env bash
# New settings in the recorded answers of the engine that the page's tests and the wiki read (web/pagekit/tests/data/engine.json.gz), without a
# browser: asks the engine for Linux and takes over what begins with one of the given words; the order of the pages comes from
# build/assets-linux/settings_layout.json (linux/engine.sh resources). usage: engine_data.sh WORD...     web/test/data.mjs makes all of it anew.
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../../.." && pwd)}; T=$S/tmp/engine_data; rm -rf "$T"; mkdir -p "$T"
cat > "$T/ask.steps" <<'E'
printer {"name": "Bambu Lab A1 0.4 nozzle", "process": "0.20mm Standard @BBL A1"}
config.schema {}
write {"file": "schema.json"}
config.get {"type": "print"}
write {"file": "print.json"}
config.get {"type": "filament"}
write {"file": "filament.json"}
E
"$H/../../linux/core.sh" -q --data "$T/data" --out "$T" "$T/ask.steps" >&2
python3 -I - "$S" "$T" "$@" <<'E'
import gzip,json,sys
S,T,*words=sys.argv[1:]; f=S+'/app/web/pagekit/tests/data/engine.json.gz'; d=json.load(gzip.open(f)); n=[]
mine=lambda k: any(k.startswith(w) for w in words)
def take(old,new):
    for k in [k for k in old if mine(k)]: del old[k]
    for k,v in new.items():
        if mine(k): old[k]=v; n.append(k)
schema,conf,fila=(json.load(open(f'{T}/{x}.json')) for x in ('schema','print','filament'))
take(d['schema'],schema)
for home,c in (('print',conf),('filament',fila)):
    for part in ('values','enabled','visible','why','labels'): take(d[home].setdefault(part,{}),c.get(part,{}))
d['filament'].update({k:fila[k] for k in ('otherwise','otherwise_print') if k in fila})
layout=json.load(open(S+'/build/assets-linux/settings_layout.json')); d['layout']=layout
open(f,'wb').write(gzip.compress(json.dumps(d,separators=(',',':'),ensure_ascii=False).encode(),9,mtime=0)); print(len(set(n)),'settings:',', '.join(sorted(set(n))))
E
