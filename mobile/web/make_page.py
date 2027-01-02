#!/usr/bin/env python3
"""Puts the page together: static files only, ready for any web space, also below an address like /OneSlicer/app/.
usage: make_page.py OUT [--mt DIR] [--st DIR] [--caches DIR] --kit DIR     the page (wasm-bindgen's output in DIR), all brands
       make_page.py OUT ... --trial [--vendors BBL,...]                    the bare page for measuring (test/trial)
The start page and the service worker lie at the top; everything else is in a folder named after its contents and never changes.
Needs fonttools and brotli for the font. OUT is only replaced when nothing in it tells who built it (private.py)."""
import sys
sys.dont_write_bytecode = True   # such files hold the path they were made at
import private
import argparse, gzip, hashlib, json, os, re, shutil, struct, subprocess, sys, tempfile, zipfile, zlib
from pathlib import Path
import brotli

W = Path(__file__).resolve().parent
LETTERS = 'HarmonyOS_Sans_SC_Regular.ttf'   # the program's usual font; TextGizmo.cpp, designing.rs and CadView.cpp name it too
ORCA = next(p for p in (W / '../../work/orca', W / '../..') if (p / 'version.inc').is_file()).resolve()   # the second one in the public repository
RES = ORCA / 'resources'


def pack(files, out):
    """One file out of many: JSON list of [path, size], then the contents; gzip, because every Chrome can open that by itself."""
    index, body = [], []
    for name, data in files:
        index.append([name, len(data)])
        body.append(data)
    head = json.dumps(index, separators=(',', ':')).encode()
    raw = struct.pack('<I', len(head)) + head + b''.join(body)
    out.write_bytes(gzip.compress(raw, 9, mtime=0))
    return len(raw), out.stat().st_size


def tree(folder, base, keep=lambda p: True):
    return [(str(p.relative_to(base)), p.read_bytes()) for p in sorted((base / folder).rglob('*')) if p.is_file() and keep(p)]


def is_plate(n):
    return n.endswith('.stl') and 'hotend' not in n or n.endswith('.svg') or n.endswith('.png') and not n.endswith('_cover.png')


def stamp():
    """What the fast preset files are made from: the presets and the engine's version. Old ones would be read without a word and give other values."""
    h = hashlib.sha256((ORCA / 'version.inc').read_bytes() + (ORCA / 'src/libslic3r/PresetCacheFormat.cpp').read_bytes())
    for p in sorted((RES / 'profiles').rglob('*.json')):
        h.update(str(p.relative_to(RES)).encode() + b'\0' + p.read_bytes())
    return h.hexdigest()[:16]


a = argparse.ArgumentParser()
a.add_argument('out')
a.add_argument('--mt'); a.add_argument('--st'); a.add_argument('--step', help='the program for STEP files (engine.sh step)'); a.add_argument('--vendors', default='BBL'); a.add_argument('--caches')
a.add_argument('--kit'); a.add_argument('--source', help='the public address of the source; the license asks for it as soon as the page is public'); a.add_argument('--trial', action='store_true')
a.add_argument('--objects', default=str(RES / 'objects'), help='the useful objects: a folder with entry.json, model and picture for each')
a.add_argument('--before', nargs='*', default=[], help='the folders of versions that were online: an update from them fetches only what is not the same')
a.add_argument('--packed', help='a folder that keeps what was packed, for the next time'); a.add_argument('--quality', type=int, default=11, help='of brotli: 11 for the public, 4 for a quick try')
a.add_argument('--unpack', help='the program that unpacks it in the browser (../unpack)')
o = a.parse_args()
if not o.trial:
    o.vendors = 'all'
made = Path(o.caches) / 'stamp' if o.caches else None
assert not made or made.exists() and made.read_text() == stamp(), 'the fast preset files are older than the presets: test/caches.mjs'
if o.vendors == 'all':
    o.vendors = ','.join(sorted(p.stem for p in (RES / 'profiles').glob('*.json') if p.stem not in ('blacklist', 'OrcaFilamentLibrary')))
goal = Path(o.out)
out = goal.with_name(goal.name + '.part')
shutil.rmtree(out, ignore_errors=True)
top, out = out, out if o.trial else out / 'v'
(out / 'res').mkdir(parents=True)
if o.trial:
    for f in (W / 'test/trial').iterdir():
        shutil.copy(f, out / f.name)
sizes = {}
base = []
for d in ('info', 'flush', 'filament_mixing', 'shaders/ES'):
    base += tree(d, RES)
base.append(('printers/bambu_filament_ids.json', (RES / 'printers/bambu_filament_ids.json').read_bytes()))   # Bambu's numbers of the filaments, for print files
sizes['base'] = pack(base, out / 'res/base.pack')
# The letters of the design tool and of text on a part, the program's own file as it is: large, so it is fetched when somebody first writes.
# Both ask for it at this one address, so that nobody fetches it twice.
sizes['letters'] = pack([(f'fonts/{LETTERS}', (RES / 'fonts' / LETTERS).read_bytes())], out / 'res/letters.pack')


def stub(names):
    """A font file that has its names and nothing else: the engine lists it, and the real one is fetched when it is chosen."""
    return struct.pack('>IHHHH4sIII', 0x00010000, 1, 16, 0, 0, b'name', 0, 28, len(names)) + names


def fonts():
    """The other fonts, one file each. fontnames.pack stands in for them until then; `list` tells the page which file has which face."""
    from fontTools.ttLib import TTFont
    stubs, listed = [], []
    for p in sorted((RES / 'fonts').glob('*.ttf')):
        f = TTFont(p)
        n = f['name']
        family, style = n.getDebugName(16) or n.getDebugName(1), n.getDebugName(17) or n.getDebugName(2) or ''
        face = family if style.lower() in ('', 'regular') else f'{family} {style}'
        key = 'letters' if p.name == LETTERS else 'font-' + p.stem
        listed.append([face, family, 'bold' in style.lower(), key])
        if p.name != LETTERS:
            sizes[key] = pack([(f'fonts/{p.name}', p.read_bytes())], out / f'res/{key}.pack')
            stubs.append((f'fonts/{p.name}', stub(f.reader['name'])))
    sizes['fontnames'] = pack(stubs, out / 'res/fontnames.pack')
    (out / 'fonts.json').write_text(json.dumps(listed, separators=(',', ':'), ensure_ascii=False))
fonts()
# what "How fast is this device?" slices
sizes['benchy'] = pack([('handy_models/3DBenchy.drc', (RES / 'handy_models/3DBenchy.drc').read_bytes())], out / 'res/benchy.pack')
# the ready models of the menu ("Add Handy models"): fetched when one is chosen
sizes['handy'] = pack(tree('handy_models', RES), out / 'res/handy.pack')
# the pictures of the tool "Texture", fetched when it is opened for the first time
sizes['textures'] = pack(tree('textures/displacement', RES), out / 'res/textures.pack')
# what is printed on the plates, one picture for each kind of plate; fetched together with the first brand's plates
sizes['plates'] = pack([(f'images/{f.name}', f.read_bytes()) for f in sorted((RES / 'images').glob('*.svg')) if f.name.startswith('bbl_bed_') or f.name == 'orca_bed_pct_left.svg' or '_extruder_only_area' in f.name], out / 'res/plates.pack')
# the parts of the test prints, fetched when somebody makes one
sizes['calib'] = pack(tree('calib', RES, lambda p: p.suffix != '.py'), out / 'res/calib.pack')
lib = 'OrcaFilamentLibrary'
for v in [lib] + o.vendors.split(','):
    cache = Path(o.caches) / f'{v}.opc' if o.caches else None
    if cache and cache.exists():
        files = [(f'profiles/{v}.opc', cache.read_bytes())]
    else:
        files = [(f'profiles/{v}.json', (RES / f'profiles/{v}.json').read_bytes())] + tree(f'profiles/{v}', RES, lambda p: p.suffix == '.json')
    sizes[v] = pack(files, out / f'res/{v}.pack')
    # the build plates of the brand's printers, a file of their own: they are fetched when the page can be used already
    plates = [(f'profiles/{v}/{p.name}', p.read_bytes()) for p in sorted((RES / f'profiles/{v}').glob('*')) if p.is_file() and is_plate(p.name.lower())]
    if plates:
        sizes[v + '.plate'] = pack(plates, out / f'res/{v}.plate.pack')
for kind in ('mt', 'st'):
    src = getattr(o, kind)
    if src:
        (out / kind).mkdir()
        # patches/emscripten-grow-exactly.patch: without it the engine stops up to 5 % below its limit, and nothing else would tell
        if not re.search(r'growMemory\(alignMemory\(requestedSize,\s*65536\)\)', (Path(src) / 'engine.mjs').read_text()):
            sys.exit(f'{src}/engine.mjs was linked without patches/emscripten-grow-exactly.patch: engine.sh {kind} build')
        for f in ('engine.mjs', 'engine.wasm'):
            shutil.copy(Path(src) / f, out / kind / f)
if o.step:   # fetched only when somebody opens a STEP file
    (out / 'step').mkdir()
    for f in ('step.mjs', 'step.wasm'):
        shutil.copy(Path(o.step) / f, out / 'step' / f)
    shutil.copy(W / 'page/step.js', out / 'step.js')
if o.trial:
    (out / 'version.json').write_text(json.dumps({'kinds': [k for k in ('mt', 'st') if getattr(o, k)], 'vendors': o.vendors.split(','), 'stamp': stamp()}))


# the worker tells how much of the engine has come: for that it knows how large it is
worker = out / 'worker.js'
worker.write_text((W / 'page/worker.js').read_text().replace('@BYTES@', json.dumps({k: (out / k / 'engine.wasm').stat().st_size for k in ('mt', 'st') if getattr(o, k)})))


def brands():
    """What the printer search knows before any preset is loaded: brand, printers, nozzles."""
    l = []
    for v in o.vendors.split(','):
        d = json.loads((RES / f'profiles/{v}.json').read_text())
        models, was = [], {}
        for m in d.get('machine_model_list', []):
            x = json.loads((RES / f'profiles/{v}' / m['sub_path']).read_text())
            # the first is what a new printer begins with: 0.4 where there is one, the list of the maker is often sorted by size
            nozzles = [n for n in x.get('nozzle_diameter', '').split(';') if n]
            models.append([x['name'], sorted(nozzles, key=lambda n: n != '0.4')])
            # until 30 December 2026 the page began with the first of the maker's list: whoever still has that one is asked once (page.rs, nozzle_note)
            if '0.4' in nozzles and nozzles[0] != '0.4':
                was[x['name']] = nozzles[0]
        if models:
            l.append({'id': v, 'name': d.get('name', v), 'bytes': sizes[v][1], 'plate': sizes.get(v + '.plate', (0, 0))[1], 'models': models, 'was': was})
    return l


def corners(f):
    """The size of a model in mm, to say it before the model is fetched."""
    if f.suffix == '.stl':
        d = f.read_bytes()
        n = struct.unpack_from('<I', d, 80)[0]
        assert len(d) == 84 + 50 * n, f'{f.name} is no binary STL'
        p = [struct.unpack_from('<9f', d, 96 + 50 * i) for i in range(n)]
        p = [t[k:k + 3] for t in p for k in (0, 3, 6)]
    else:
        with zipfile.ZipFile(f) as z:
            assert not [x for x in z.namelist() if re.search('config|gcode', x, re.I)], f'{f}: only the parts, no settings'
            t = ''.join(z.read(x).decode() for x in z.namelist() if x.endswith('.model'))
        assert 'transform=' not in t.replace('transform="1 0 0 0 1 0 0 0 1 0 0 0"', ''), f'{f}: moved parts'
        p = [tuple(map(float, v)) for v in re.findall(r'<vertex x="([^"]+)" y="([^"]+)" z="([^"]+)"', t)]
    return [round(max(q[i] for q in p) - min(q[i] for q in p), 2) for i in range(3)]


def makers(folder, out):
    """What is made from a picture, a text or a few numbers: the first cards of the shelf, in the order of the list."""
    l = [e for e in json.loads((folder / 'index.json').read_text())] if (folder / 'index.json').is_file() else []
    (out / 'makers').mkdir()
    for i, e in enumerate(l):
        assert re.fullmatch('[a-z0-9_]{1,64}', e['id']), e
        e |= {'group': 'maker', 'maker': True, 'order': i}
        if (folder / f'{e["id"]}.png').is_file():
            shutil.copyfile(folder / f'{e["id"]}.png', out / 'makers' / f'{e["id"]}.png')
            e['picture'] = f'makers/{e["id"]}.png'
    return l


def objects(folder, out, first):
    """The shelf of useful objects: a list for the page, and for each a picture and a model that are only fetched when they are looked at. It begins
    with the makers."""
    l = []
    for d in sorted(p for p in Path(folder).glob('*') if (p / 'entry.json').is_file()):
        e = json.loads((d / 'entry.json').read_text())
        assert e['id'] == d.name and re.fullmatch('[a-z0-9_]{1,64}', d.name), d
        model = next(p for p in (d / 'model.stl', d / 'model.3mf') if p.is_file())
        (out / 'objects' / d.name).mkdir(parents=True)
        design = d / 'design.json'   # its steps, for the design tool
        for p in (model, d / 'picture.png', *([design] if design.is_file() else [])):
            shutil.copyfile(p, out / 'objects' / d.name / p.name)
        l.append({k: e[k] for k in ('id', 'name', 'group', 'line', 'order', 'words', 'settings', 'sizes', 'texts') if k in e} | {'model': f'objects/{d.name}/{model.name}', 'picture': f'objects/{d.name}/picture.png', 'size': corners(model)} | ({'design': f'objects/{d.name}/design.json'} if design.is_file() else {}))
    if l or first:
        (out / 'objects').mkdir(exist_ok=True)
        (out / 'objects/index.json').write_text(json.dumps(first + l, separators=(',', ':'), ensure_ascii=False))
    return len(l)


def pieces(t):
    """The rules and declarations of a block of CSS: (what stands before the brace or the whole declaration, what is inside or None)."""
    at = 0
    while t[at:].strip():
        brace, end = t.find('{', at), t.find(';', at)
        if end >= 0 and (brace < 0 or end < brace):
            yield t[at:end].strip(), None
            at = end + 1
            continue
        if brace < 0:   # the last one may stand without its semicolon
            yield t[at:].strip(), None
            return
        depth, i = 1, brace + 1
        while depth:
            depth += {'{': 1, '}': -1}.get(t[i], 0)
            i += 1
        yield t[at:brace].strip(), t[brace + 1:i - 1]
        at = i


def commas(t):
    """A list of selectors, without falling for the commas inside of :is(…)."""
    out, depth = [''], 0
    for c in t:
        depth += {'(': 1, ')': -1}.get(c, 0)
        if c == ',' and not depth:
            out.append('')
        else:
            out[-1] += c
    return [s.strip() for s in out]


def flat(css):
    """Rules inside of rules are written out: browsers know them only since the end of 2023. One level is all that is used."""
    css = re.sub(r'/\*.*?\*/', '', css, flags=re.S)
    out = []
    for head, body in pieces(css):
        if body is None or head.startswith('@') or '{' not in body:
            out.append(f'{head};' if body is None else f'{head} {{{body}}}')
            continue
        own = []
        for h, b in pieces(body):
            if b is None:
                own.append(h)
                continue
            assert '{' not in b, h
            if own:
                out.append(f'{head} {{ {"; ".join(own)}; }}')
                own = []
            out.append(', '.join(s.replace('&', head) if '&' in s else f'{head} {s}' for s in commas(h)) + f' {{{b}}}')
        if own:
            out.append(f'{head} {{ {"; ".join(own)}; }}')
    text = '\n'.join(re.sub(r'\s+', ' ', r) for r in out)
    assert '&' not in text, 'a rule that is not written out'
    return text


def release():
    """One version for Android, Linux and the page: the first word of VERSION."""
    v = (W / '../VERSION').read_text().split()[0]
    assert re.fullmatch(r'\d+\.\d+\.\d+', v), v
    return v


def app_name():
    return re.search(r'"([^"]+)"', (W / '../core/src/AppName.h').read_text()).group(1)


def address():
    """The page's main address: search engines take that one, wherever the page stands."""
    return re.search(r'#define APP_PAGE "([^"]+)"', (W / '../core/src/AppName.h').read_text()).group(1)


if not o.trial:
    name = app_name()
    shutil.copy(W / 'page/start.js', out / 'start.js')
    shutil.copy(W / 'page/move.js', out / 'move.js')
    (out / 'app.css').write_text(flat((W / 'page/app.css').read_text()))
    if o.unpack:
        shutil.copy(o.unpack, out / 'unpack.wasm')
    for f in ('page.js', 'page_bg.wasm'):
        shutil.copy(Path(o.kit) / f, out / f)
    # the pages of Pro: where the program's desktop version has each setting
    with tempfile.TemporaryDirectory() as t:
        subprocess.run([sys.executable, str(W / '../tools/gen_settings_layout.py'), str(ORCA), f'{t}/l.json', str(W / '../layout/layout_overrides.json')], check=True, stdout=subprocess.DEVNULL)
        (out / 'layout.json').write_text(json.dumps(json.loads(Path(f'{t}/l.json').read_text()), separators=(',', ':'), ensure_ascii=False))
    (out / 'examples').mkdir()
    for p in sorted((RES / 'examples').glob('*.png')):
        shutil.copyfile(p, out / 'examples' / p.name)
    made = makers(Path(o.objects).parent / 'makers', out)
    things = objects(o.objects, out, made)
    b = brands()
    (out / 'brands.json').write_text(json.dumps(b, separators=(',', ':'), ensure_ascii=False))
    # Latin, Greek and Cyrillic letters, all weights. The narrow ones and the typewriter's are for looks that want them, and loaded only then.
    fonts = W / '../app/ui/src/commonMain/composeResources/font'
    with tempfile.TemporaryDirectory() as t:
        for name, ttf, width in [('sans', 'plex_sans.ttf', 100), ('narrow', 'plex_sans.ttf', 88), ('mono', 'plex_mono.ttf', None)]:
            f = fonts / ttf
            if width:
                subprocess.run([sys.executable, '-m', 'fontTools.varLib.instancer', '-q', '--no-recalc-timestamp', str(f), f'wdth={width}', '-o', f'{t}/f.ttf'], check=True)
                f = f'{t}/f.ttf'
            subprocess.run([sys.executable, '-m', 'fontTools.subset', str(f), '--unicodes=U+20-17F,U+2B0-2FF,U+370-45F,U+2010-2044,U+20AC,U+2122,U+2190-2193,U+2212,U+2264-2265',
                            '--layout-features=*', '--flavor=woff2', f'--output-file={out}/{name}.woff2'], check=True)
    h = hashlib.sha256()
    for p in sorted(out.rglob('*')):
        if p.is_file():
            h.update(str(p.relative_to(out)).encode() + b'\0' + p.read_bytes())
    version = h.hexdigest()[:12]
    # The largest files once more, packed with brotli (sw.js). That takes minutes at the best quality, so what was packed before is taken from --packed.
    large = [f for f in ('mt/engine.wasm', 'st/engine.wasm', 'page_bg.wasm', 'step/step.wasm') if (out / f).is_file()]
    for f in large:
        d = (out / f).read_bytes()
        was = Path(o.packed) / f'{hashlib.sha256(d).hexdigest()[:24]}-{o.quality}.br' if o.packed else None
        small = was.read_bytes() if was and was.is_file() else brotli.compress(d, quality=o.quality, lgwin=22)
        assert brotli.decompress(small) == d
        if was and not was.is_file():
            was.parent.mkdir(parents=True, exist_ok=True)
            was.write_bytes(small)
        (out / f'{f}.br').write_bytes(small)
    out = out.rename(top / f'v-{version}')
    # which files of the versions before are still the same: the service worker takes them from there
    mine, same = {str(p.relative_to(out)): hashlib.sha256(p.read_bytes()).digest() for p in out.rglob('*') if p.is_file() and p.suffix != '.br'}, {}
    for folder in o.before:
        for was in Path(folder).glob('v-*'):
            l = sorted(f for f, h in mine.items() if (was / f).is_file() and (was / f).stat().st_size == (out / f).stat().st_size and hashlib.sha256((was / f).read_bytes()).digest() == h)
            if was.name != out.name and l:
                same[was.name[2:]] = l
    # The icons (made by lookkit, src/bin/logo.rs) lie in a folder named after their contents: browsers keep an icon by its address, and an
    # installed page looks for a new one only when the manifest names another address.
    pics = sorted((W / 'page/icons').iterdir())
    icons = f"icons-{hashlib.sha256(b''.join(p.name.encode() + p.read_bytes() for p in pics)).hexdigest()[:8]}"
    shutil.copytree(W / 'page/icons', top / icons)
    # what pages ask for that were opened or installed before that: the same pictures
    for old, p in (('icon.svg', 'icon.svg'), ('icon-192.png', 'icon-maskable-192.png'), ('icon-512.png', 'icon-maskable-512.png')):
        shutil.copy(W / 'page/icons' / p, top / old)
    source = f'The complete source, with everything needed to build it: <a href="{o.source}">{o.source}</a>' if o.source else '<strong>This is a test copy that is not public.</strong> Before it becomes public, the address of the source has to stand here.'
    for f in ('index.html', 'move.html', 'sw.js', 'manifest.webmanifest', 'source.html'):
        t = (W / 'page' / f).read_text().replace('@NAME@', name).replace('@ADDRESS@', address()).replace('@VERSION@', version).replace('@SAME@', json.dumps(same, separators=(',', ':'))).replace('@PACKED@', json.dumps({f: zlib.crc32((out / f).read_bytes()) for f in large} if o.unpack else {})).replace('@BASE@', f'v-{version}/').replace('@ICONS@', f'{icons}/').replace('@SOURCE@', source).replace('@OBJECTS@', str(things)).replace('@RELEASE@', release())
        assert not re.search('@[A-Z]+@', t), f
        (top / f).write_text(t)
    shutil.copy(ORCA / 'LICENSE.txt', top / 'LICENSE.txt')
    (top / 'speed').mkdir()
    (top / 'speed/index.html').write_text((W / 'page/speed.html').read_text().replace('@NAME@', name))
    subprocess.run([sys.executable, str(W / 'licenses.py'), str(top / 'licenses.txt'), str(Path(os.environ['SLICERS']) / 'build/web-deps-mt/src')], check=True)
    (top / '.nojekyll').write_text('')
    print(f'{name} {release()}, version {version}: {len(b)} brands, {sum(len(x["models"]) for x in b)} printers, {things} objects')
big = [p for p in top.rglob('*') if p.is_file() and p.stat().st_size >= 100_000_000]
assert not big, f'too large for GitHub Pages: {big}'
raw, gz = map(sum, zip(*sizes.values()))
print(f'presets: {raw / 1e6:.2f} MB, {gz / 1e6:.2f} MB to download; largest: ' + ', '.join(f'{k} {v[1] / 1e6:.2f}' for k, v in sorted(sizes.items(), key=lambda x: -x[1][1])[:4]))
for p in sorted(out.rglob('*')):
    if p.is_file() and p.stat().st_size > 20_000 and p.suffix != '.pack':
        print(f'{p.relative_to(out)}: {p.stat().st_size / 1e6:.2f} MB, {len(gzip.compress(p.read_bytes(), 9)) / 1e6:.2f} MB with gzip')
print(f'all files: {sum(p.stat().st_size for p in top.rglob("*") if p.is_file()) / 1e6:.1f} MB')
bad = private.traces(top)
for f, what in bad:
    print(f'NOT for the public: {f} holds {what}', file=sys.stderr)
if bad:
    sys.exit(f'refused: {len(bad)} traces of who built it. {goal} stays as it was, look at {top}')
shutil.rmtree(goal, ignore_errors=True)
top.rename(goal)
