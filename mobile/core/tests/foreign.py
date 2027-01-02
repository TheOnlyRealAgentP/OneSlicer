#!/usr/bin/env python3
"""Print files as other programs write them, for the look through a print file (src/toolpaths/src/check.rs): PrusaSlicer with its own printer
profiles, Cura with its standard start and end, Bambu Studio. None of these programs runs here: the head, the words for the kinds of lines, the order
and the settings at the end follow their source code, the start and the end are those of their profiles, filled in.
usage: foreign.py OUT --prusa DIR (resources/profiles) --cura fdmprinter.def.json --bambu DIR (resources/profiles/BBL)"""
import argparse, configparser, json, math, re
from pathlib import Path


def ini(path):
    """A bundle of PrusaSlicer: sections with `inherits = a; b`, kept as text"""
    p = configparser.RawConfigParser(strict=False, delimiters=('=',), comment_prefixes=('#',), interpolation=None); p.optionxform = str
    p.read_string('[vendor0]\n' + path.read_text(errors='replace')); known = {}
    def full(name):
        if name in known: return known[name]
        known[name] = {}; out = {}
        if not p.has_section(name): return out
        own = dict(p.items(name)); kind = name.split(':')[0]
        for b in own.get('inherits', '').split(';'):
            if b.strip(): out.update(full(f'{kind}:{b.strip()}'))
        out.update(own); known[name] = out; return out
    return [(s.split(':', 1)[1], full(s)) for s in p.sections() if s.startswith('printer:') and '*' not in s], lambda k, n: full(f'{k}:{n}')


class Cant(Exception): pass


def fill(text, values):
    """The little language of start and end G-code: [name], {expression}, {if}{elsif}{else}{endif}"""
    def value(e):
        e = re.sub(r'(?<![=!<>~])==?(?!=)', '==', e.replace('!~', ' not_like ').replace('=~', ' like '))
        q = re.match(r'^(.*?)\?([^:?]*):(.*)$', e)   # a ? b : c
        if q: return value(q[2]) if value(q[1]) else value(q[3])
        m = re.match(r'^(.*?) (not_)?like /(.*)/\s*$', e)
        if m: return bool(re.search(m[3], str(value(m[1])))) != bool(m[2])
        e = re.sub(r'!(?!=)', ' not ', e).replace('&&', ' and ').replace('||', ' or ')
        try: return eval(e, {'__builtins__': {}, 'min': min, 'max': max, 'int': int, 'round': round, 'is_nil': lambda x: False, 'true': True, 'false': False, 'digits': lambda v, a, b=0: f'{v:.{b}f}'}, values)
        except Exception as x: raise Cant(f'{e}: {x}')
    out, on = [], [True]; taken = []
    for part in re.split(r'(\{[^{}]*\}|\[[a-z_0-9]+\])', text):
        if part.startswith('{'):
            e = part[1:-1].strip()
            if re.match(r'if\b', e): t = on[-1] and bool(value(e[2:])); taken.append(t); on.append(t); continue
            if re.match(r'elsif\b', e): on.pop(); t = on[-1] and not taken[-1] and bool(value(e[5:])); taken[-1] |= t; on.append(t); continue
            if e == 'else': on.pop(); on.append(on[-1] and not taken[-1]); continue
            if e == 'endif': on.pop(); taken.pop(); continue
            if not on[-1]: continue
            if re.match(r'(local|global)\b', e) or ('=' in e and re.match(r'^\w+\s*=[^=]', e)): raise Cant(e)
            out.append(str(value(e)))
        elif part.startswith('['):
            if on[-1]: out.append(str(value(part[1:-1]))) if part[1:-1] in values else out.append(part)
        elif on[-1]: out.append(part)
    return ''.join(out)


def square(cx, cy, size, e_mm, feed):
    h = size / 2; c = [(cx - h, cy - h), (cx + h, cy - h), (cx + h, cy + h), (cx - h, cy + h)]
    return [f'G1 X{c[0][0]:.3f} Y{c[0][1]:.3f} F9000'] + [f'G1 F{feed}'] + [f'G1 X{x:.3f} Y{y:.3f} E{size * e_mm:.5f}' for x, y in c[1:] + c[:1]]


def number(v, otherwise=0.):
    m = re.match(r'-?[\d.]+', str(v).strip()); return float(m[0]) if m else otherwise


def prusa(name, m, other):
    f = {'temperature': 215, 'first_layer_temperature': 215, 'bed_temperature': 60, 'first_layer_bed_temperature': 60, 'filament_type': 'PLA', 'filament_diameter': 1.75, 'filament_max_volumetric_speed': 11.5, 'chamber_temperature': 0, 'chamber_minimal_temperature': 0, 'filament_notes': '', 'filament_vendor': 'Generic', 'filament_soluble': 0, 'filament_flexible': 0, 'filament_abrasive': 0, 'idle_temperature': 70, 'travel_speed': 150, 'total_layer_count': 5, 'elefant_foot_compensation': .2, 'perimeter_speed': 45, 'retract_length': .8, 'filament_retract_length': .8}
    bed = [tuple(float(v) for v in p.split('x')) for p in m.get('bed_shape', '0x0,200x0,200x200,0x200').split(',')]
    low, high = [min(p[k] for p in bed) for k in (0, 1)], [max(p[k] for p in bed) for k in (0, 1)]; cx, cy = (low[0] + high[0]) / 2, (low[1] + high[1]) / 2
    v = {**{k: (number(x) if re.fullmatch(r'-?[\d.]+', x.strip()) else x) for k, x in m.items()}, **f, 'initial_tool': 0, 'initial_extruder': 0, 'num_extruders': 1, 'total_toolchanges': 0, 'layer_height': .2, 'first_layer_height': .2, 'max_layer_z': 1., 'layer_z': 1.,
         'max_print_height': number(m.get('max_print_height', 200), 200.), 'first_layer_print_min': [cx - 20, cy - 20], 'first_layer_print_max': [cx + 20, cy + 20], 'first_layer_print_size': [40., 40.], 'print_bed_min': low, 'print_bed_max': high, 'print_bed_size': [high[0] - low[0], high[1] - low[1]],
         'nozzle_diameter': number(m.get('nozzle_diameter', .4), .4), 'printer_notes': m.get('printer_notes', ''), 'printer_model': m.get('printer_model', ''), 'layer_num': 4, 'is_extruder_used': [True, False, False, False, False], 'has_wipe_tower': False, 'has_single_extruder_multi_material_priming': False, 'printer_preset': name, 'z_offset': number(m.get('z_offset', 0)), 'is_nil_x': 0, 'timestamp': '', 'input_filename_base': 'cube', 'print_time': '5m', 'current_extruder': 0, 'next_extruder': 0, 'extruded_volume': [1.], 'filament_preset': ['PLA'], 'first_layer_print_convex_hull': [], 'extruder_colour': '', 'cooling_slowdown_logic': 'x'}
    class Value(float):   # temperature and temperature[0] are both right
        def __getitem__(self, i): return float(self)
    class Text(str):
        def __getitem__(self, i): return str(self) if isinstance(i, int) else str.__getitem__(self, i)
    v = {k: Value(x) if isinstance(x, (int, float)) and not isinstance(x, bool) else Text(x) if isinstance(x, str) else x for k, x in v.items()}
    for k in ('temperature', 'first_layer_temperature', 'bed_temperature', 'first_layer_bed_temperature', 'initial_tool', 'initial_extruder'):
        v[k] = type('Whole', (int,), {'__getitem__': lambda s, i: int(s)})(int(v[k]))
    text = lambda k: fill(m.get(k, '').replace('\\n', '\n').replace('\\"', '"').strip('"'), v)
    start, end = text('start_gcode'), text('end_gcode'); relative = m.get('use_relative_e_distances', '0').strip() == '1'
    l = ['; generated by PrusaSlicer 2.9.0 on 2026-12-01 at 10:00:00 UTC', '', ';', '; external perimeters extrusion width = 0.45mm', '; perimeters extrusion width = 0.45mm', '', 'M73 P0 R5', ';TYPE:Custom', *start.split('\n'), 'G21 ; set units to millimeters', 'G90 ; use absolute coordinates', 'M83 ; use relative distances for extrusion']
    for k in range(5):
        z = .2 * (k + 1); l += [';LAYER_CHANGE', f';Z:{z:.1f}', ';HEIGHT:0.2', 'G1 E-.8 F2100', f'G1 Z{z:.1f} F9000', 'G1 E.8 F1500']
        if k == 0: l += [';TYPE:Skirt/Brim', ';WIDTH:0.5'] + square(cx, cy, 40, .0392, 1200)
        for kind, s in (('Perimeter', 20), ('External perimeter', 20.9), ('Internal infill', 12)): l += [f';TYPE:{kind}', ';WIDTH:0.45'] + square(cx, cy, s, .0333, 2400)
    l += [';TYPE:Custom', '; Filament-specific end gcode', *end.split('\n'), 'M73 P100 R0', '; filament used [mm] = 300.00', '; estimated printing time (normal mode) = 5m 0s', '', '; prusaslicer_config = begin']
    keep = {k: x for k, x in m.items() if k not in ('inherits', 'renamed_from')}; keep.update({k: str(x) for k, x in f.items()}); l += [f'; {k} = {keep[k]}'.replace('\n', '\\n') for k in sorted(keep)]
    return '\n'.join(l + ['; prusaslicer_config = end', ''])


def cura(d, width=220, hot=200, bed=60):
    s = {}
    def walk(n):
        for k, x in n.items(): s[k] = x; walk(x.get('children', {}))
    walk(d['settings']); start, end = s['machine_start_gcode']['default_value'], s['machine_end_gcode']['default_value']
    l = [';FLAVOR:Marlin', ';TIME:300', ';Filament used: 0.3m', ';Layer height: 0.2', f';MINX:{width / 2 - 20}', f';MINY:{width / 2 - 20}', ';MINZ:0.2', f';MAXX:{width / 2 + 20}', f';MAXY:{width / 2 + 20}', ';MAXZ:1.0', ';TARGET_MACHINE.NAME:Custom FFF printer', ';Generated with Cura_SteamEngine 5.9.0',
         f'M140 S{bed}', 'M105', f'M190 S{bed}', f'M104 S{hot}', 'M105', f'M109 S{hot}', 'M82 ;absolute extrusion mode', *start.split('\n'), 'G92 E0', 'G92 E0', 'G1 F1500 E-6.5', ';LAYER_COUNT:5']; e = [0.]
    def sq(size, feed):
        h = size / 2; c = width / 2; p = [(c - h, c - h), (c + h, c - h), (c + h, c + h), (c - h, c + h)]; o = [f'G0 F6000 X{p[0][0]} Y{p[0][1]}']
        for i, (x, y) in enumerate(p[1:] + p[:1]): e[0] += size * .0333; o.append(f'G1 {"F%d " % feed if i == 0 else ""}X{x} Y{y} E{e[0]:.5f}')
        return o
    for k in range(5):
        l += [f';LAYER:{k}', 'M107', f'G0 F6000 X{width / 2} Y{width / 2} Z{.2 * (k + 1):.1f}']
        if k == 0: l += [';TYPE:SKIRT', f'G1 F1500 E0'] + sq(40, 1200)
        l += [';MESH:cube.stl', ';TYPE:WALL-INNER'] + sq(20, 1800) + [';TYPE:WALL-OUTER'] + sq(20.9, 1800) + [';TYPE:FILL'] + sq(12, 3000) + [f';TIME_ELAPSED:{60 * (k + 1)}.0']
    return '\n'.join(l + [f'G1 F1500 E{e[0] - 6.5:.5f}', 'M140 S0', 'M107', *end.split('\n'), 'M82 ;absolute extrusion mode', 'M104 S0', ';End of Gcode', ';SETTING_3 {"global_quality": "[general]\\\\nversion = 4\\\\n"}', ''])


def bambu(name, m):
    bed = m['printable_area']; w = max(float(p.split('x')[0]) for p in bed); c = w / 2
    l = ['; HEADER_BLOCK_START', '; BambuStudio 02.00.00.95', '; model printing time: 5m 0s; total estimated time: 11m 0s', '; total layer number: 5', '; HEADER_BLOCK_END', '', '; CONFIG_BLOCK_START', f'; printable_area = {",".join(bed)}', f'; printable_height = {m.get("printable_height", "250")}', f'; printer_model = {name}',
         '; nozzle_temperature_range_low = 190', '; nozzle_temperature_range_high = 240', '; filament_max_volumetric_speed = 21', '; filament_diameter = 1.75', *[f'; {k} = ' + str(m[k] if isinstance(m[k], str) else m[k][0]).replace('\n', '\\n') for k in ('machine_start_gcode', 'machine_end_gcode', 'change_filament_gcode', 'layer_change_gcode', 'time_lapse_gcode') if m.get(k)], '; CONFIG_BLOCK_END', '', '; EXECUTABLE_BLOCK_START', 'M73 P0 R11', 'M201 X20000 Y20000 Z500 E5000', '; FEATURE: Custom', 'G90', 'M104 S220', 'M109 S220', 'G1 X20 Y-1 F12000' if w > 200 else 'G1 X-13.5 Y0 F10000', 'G1 E20 F300', '; filament start gcode', 'G90', 'G21', 'M83 ; only support relative e']
    for k in range(5):
        z = .2 * (k + 1); l += ['; CHANGE_LAYER', f'; Z_HEIGHT: {z:.1f}', '; LAYER_HEIGHT: 0.2', f'G1 Z{z:.1f} F42000']
        for kind, s in (('Inner wall', 20), ('Outer wall', 20.9), ('Sparse infill', 12)): l += [f'; FEATURE: {kind}', '; LINE_WIDTH: 0.45'] + square(c, c, s, .0333, 9000)
    return '\n'.join(l + ['; close powerlost recovery', 'M1003 S0', '; FEATURE: Custom', '; filament end gcode', 'M140 S0', 'M104 S0', '; EXECUTABLE_BLOCK_END', ''])


def broken(text):
    """The same file with one thing wrong in the middle of it: {name: text}. Each of these has to be stopped."""
    l = text.split('\n'); wall = [i for i, x in enumerate(l) if re.match(r';\s?(TYPE|FEATURE): ?(External perimeter|WALL-OUTER|Outer wall)', x)][2]
    line = next(i for i in range(wall, len(l)) if re.match(r'G1 .*X.*E', l[i])); put = lambda i, *more: '\n'.join(l[:i] + list(more) + l[i:])
    out = {'cold': put(wall + 1, 'M104 S0'), 'below': put(wall + 1, 'G1 Z-0.5 F600'), 'cut': text[:len(text) * 2 // 3].rsplit('\n', 1)[0] + '\nG1 X1'}
    if 'bed_shape' in text or 'printable_area' in text:
        out['far'] = '\n'.join(l[:line] + [re.sub(r'X[\d.-]+', 'X1500', l[line])] + l[line + 1:])
        out['high'] = put(wall + 1, 'G1 Z2900 F600')
    return out


def main():
    a = argparse.ArgumentParser(); a.add_argument('out', type=Path); a.add_argument('--prusa', type=Path); a.add_argument('--cura', type=Path); a.add_argument('--bambu', type=Path); a.add_argument('--broken', type=Path, help='every tenth file once more with each fault in it'); o = a.parse_args(); o.out.mkdir(parents=True, exist_ok=True); n, cant = 0, {}
    clean = lambda t: re.sub(r'[^\w.-]+', '_', t)[:80]
    for f in sorted(o.prusa.glob('*.ini')) if o.prusa else []:
        if 'SLA' in f.name: continue
        try: printers, other = ini(f)
        except configparser.Error as e: cant[f.name] = str(e)[:80]; continue
        for name, m in printers:
            if m.get('printer_technology', 'FFF') != 'FFF': continue
            try: (o.out / f'prusa_{clean(f.stem)}_{clean(name)}.gcode').write_text(prusa(name, m, other)); n += 1
            except (Cant, ValueError, IndexError) as e: cant[name] = str(e)[:90]
    if o.cura:
        d = json.load(open(o.cura)); (o.out / 'cura_220.gcode').write_text(cura(d)); (o.out / 'cura_120.gcode').write_text(cura(d, 120)); (o.out / 'cura_cold.gcode').write_text(cura(d, hot=0)); n += 3
    if o.bambu:
        known = {p.stem: json.load(open(p)) for p in (o.bambu / 'machine').glob('*.json')}
        def full(k): x = known[k]; b = full(x['inherits']) if x.get('inherits') in known else {}; return {**b, **x}
        for k in sorted(known):
            if k.startswith('Bambu Lab') and k.endswith('nozzle'): (o.out / f'bambu_{clean(k)}.gcode').write_text(bambu(full(k).get('printer_model', k), full(k))); n += 1
    if o.broken:
        o.broken.mkdir(parents=True, exist_ok=True)
        for f in sorted(o.out.glob('*.gcode'))[::10]:
            if f.stem != 'cura_cold':
                for k, t in broken(f.read_text()).items(): (o.broken / f'{k}_{f.name}').write_text(t)
    print(f'{n} files; {len(cant)} profiles of PrusaSlicer could not be filled in')
    for k, e in list(cant.items())[:8]: print('  ', k, '|', e)


if __name__ == '__main__': main()
