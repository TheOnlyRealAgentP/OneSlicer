#!/usr/bin/env python3
"""All settings of the engine for the pretend one: pages and groups as the desktop's tabs have them, names, units and
explanations from PrintConfig.cpp, values from a system preset. usage: make_settings.py ORCA-SOURCE LAYOUT.json OUT.tsv
(LAYOUT.json comes from tools/gen_settings_layout.py)"""
import json, pathlib, re, sys
src, layout, out = pathlib.Path(sys.argv[1]), json.load(open(sys.argv[2])), sys.argv[3]
code = (src / 'src/libslic3r/PrintConfig.cpp').read_text()
S = r'"((?:[^"\\]|\\.)*)"'
def strings(t): return ''.join(re.findall(S, t)).encode().decode('unicode_escape', 'ignore').encode('latin1', 'ignore').decode('utf8', 'ignore')
defs = {}
parts = re.split(r'(?=\bdef\s*=\s*this->add(?:_nullable)?\()', code)
for b in parts:
    m = re.match(r'def\s*=\s*this->add(?:_nullable)?\(\s*"([a-z0-9_]+)"\s*,\s*co(\w+)', b)
    if not m: continue
    b = re.split(r'\n\s*(?:auto|for|void|#)\b', b)[0] if 'enum' not in b else b
    d = {'type': m[2]}
    for f in ('label', 'full_label', 'tooltip', 'sidetext'):
        x = re.search(r'def->' + f + r'\s*=\s*((?:L\(|_L\(|L_CONTEXT\()?\s*' + S + r'(?:\s*' + S + r')*)', b)
        if x: d[f] = strings(x[1])
    d['labels'] = [strings(x) for x in re.findall(r'enum_labels\.(?:push_back|emplace_back)\((.*?)\);', b)]
    d['values'] = [strings(x) for x in re.findall(r'enum_values\.(?:push_back|emplace_back)\((.*?)\);', b)]
    x = re.search(r'set_default_value\(new ConfigOption\w+(?:<\w+>)?\s*[\({](.*?)[\)}]+\s*\)?;', b, re.S)
    d['default'] = re.sub(r'\s+', ' ', x[1]).strip(' {}"') if x else ''
    x = re.search(r'def->mode\s*=\s*co(\w+)', b); d['mode'] = x[1] if x else 'mAdvanced'
    defs.setdefault(m[1], d)
print(len(defs), 'definitions', file=sys.stderr)

prof = src / 'resources/profiles/Creality'
def load(kind, name):
    f = prof / kind / (name + '.json')
    if not f.exists():
        c = list(prof.glob(f'{kind}/**/{name}.json')) + list((src / 'resources/profiles/OrcaFilamentLibrary').glob(f'{kind}/**/{name}.json'))
        if not c: return {}
        f = c[0]
    j = json.loads(f.read_text()); base = load(kind, j['inherits']) if j.get('inherits') else {}
    base.update(j); return base
values = {}
for kind, name in (('machine', 'Creality K1C 0.4 nozzle'), ('filament', 'Generic PLA @K1C-all'), ('process', '0.20mm Standard @Creality K1C 0.4 nozzle')):
    v = load(kind, name); print(kind, name, len(v), file=sys.stderr)
    values.update(v)
print({k: values.get(k) for k in ('layer_height','initial_layer_print_height','wall_loops','sparse_infill_density','sparse_infill_pattern','outer_wall_speed','inner_wall_speed','nozzle_temperature','hot_plate_temp','seam_position','top_shell_layers','bottom_shell_layers','brim_type','brim_width','support_threshold_angle','support_type','support_top_z_distance','fan_max_speed','filament_max_volumetric_speed','filament_flow_ratio','elefant_foot_compensation','travel_speed','sparse_infill_speed','initial_layer_speed','support_interface_top_layers','enable_prime_tower','retraction_length','printable_height','printable_area','top_surface_pattern','ironing_type','wall_generator','fuzzy_skin','skirt_loops','default_acceleration','overhang_1_4_speed')}, file=sys.stderr)

rows, missing = [], 0
def clean(s): return re.sub(r'\s+', ' ', s or '').strip()
def pretty(k): return k.replace('_', ' ').capitalize()
for tab in ('print', 'filament', 'printer'):
    for pg in layout[tab]['pages'] if isinstance(layout[tab], dict) else layout[tab]:
        for g in pg.get('groups', []):
            for l in g['lines']:
                keys = l.get('options') or ([l['option']] if 'option' in l else [])
                for o in keys:
                    k = o if isinstance(o, str) else o.get('option', o.get('key', ''))
                    if not k: continue
                    k0 = k.split('#')[0]; d = defs.get(k0) or defs.get(re.sub('^filament_', '', k0))
                    if d is None: missing += 1; d = {'type': '?', 'labels': [], 'values': [], 'default': '', 'mode': ''}
                    v = values.get(k0, d['default']); v = v[0] if isinstance(v, list) and v else v if not isinstance(v, list) else ''
                    v = clean(str(v))
                    if d['labels'] and v in d['values']: v = d['labels'][d['values'].index(v)] if d['values'].index(v) < len(d['labels']) else v
                    name = clean(d.get('label')) or clean(d.get('full_label')) or pretty(k0)
                    if len(keys) > 1 and l.get('label'): name = f"{clean(l['label'])}: {name}"
                    kind = 'switch' if d['type'].startswith('Bool') else 'choice' if d['type'].startswith('Enum') else 'number' if re.match(r'(Float|Int|Percent)', d['type']) else 'text'
                    if kind == 'number': v = v.rstrip('f').rstrip('%') if re.match(r'^-?[\d.]+[f%]?$', v) else (v if len(v) < 9 else '')
                    if kind == 'number' and re.match(r'^-?\d+\.\d+$', v): v = v.rstrip('0').rstrip('.')
                    if kind == 'switch': v = '1' if v in ('1', 'true') else '0'
                    if kind == 'text' and len(v) > 60: v = v[:60]
                    if kind == 'choice' and (len(v) > 40 or '::' in v or v.startswith('(')): v = d['labels'][0] if d['labels'] else ''
                    unit = clean(d.get('sidetext')); unit = {'mm or %': 'mm', 'mm/s or %': 'mm/s', 'mm/s² or %': 'mm/s²', 'mm/s\\u00b2': 'mm/s²'}.get(unit, unit)
                    rows.append('\t'.join([tab, pg['title'], clean(g.get('title')) or pg['title'], k, name, v, unit, kind, '|'.join(d['labels']), clean(d.get('tooltip'))[:400]]))
pathlib.Path(out).write_text('\n'.join(rows) + '\n'); print(len(rows), 'settings,', missing, 'without a definition', file=sys.stderr)
