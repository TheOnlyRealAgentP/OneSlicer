#!/usr/bin/env python3
"""Writes the notices of everything that is inside the page into one text. usage: licenses.py OUT DEPS_SRC (the unpacked libraries of deps.sh)
Stops when a part has no notice: then somebody has to look."""
import json, os, re, subprocess, sys
from pathlib import Path

W = Path(__file__).resolve().parent
S = Path(os.environ['SLICERS'])
ORCA = next(p for p in (W / '../../work/orca', W / '../..') if (p / 'version.inc').is_file()).resolve()   # the second one in the public repository
EM = S / 'env/emsdk/upstream/emscripten'
out, deps = Path(sys.argv[1]), Path(sys.argv[2])
usr = deps.parent / 'usr/include'
seen, text = {}, []


def add(name, *files):
    files = [Path(f) for f in files]
    assert files and all(f.is_file() for f in files), f'no notice for {name}: {files}'
    body = '\n\n'.join(f.read_text(errors='replace').strip() if not f.suffix in ('.h', '.hpp') else head(f) for f in files)
    if body in seen:
        text.append(f'{"=" * 100}\n{name}\n(the same text as for {seen[body]})\n')
        return
    seen[body] = name
    text.append(f'{"=" * 100}\n{name}\n{"-" * 100}\n{body}\n')


def head(f):
    """The comments at the start of a header: that is where the small libraries keep their license."""
    t = f.read_text(errors='replace').lstrip('\ufeff \n')
    m = re.match(r'((?:\s*/\*.*?\*/|\s*//[^\n]*\n|\s*#\s*(?:ifndef|define|pragma)[^\n]*\n)+)', t, re.S)
    assert m and re.search('licen|copyright|warranty', m.group(1), re.I), f
    return m.group(1).strip()


d, D = ORCA / 'deps_src', deps
add('OrcaSlicer, Bambu Studio, PrusaSlicer, Slic3r, and this program (AGPL-3.0)', ORCA / 'LICENSE.txt')
for name, files in {
    'Boost': [D / 'boost/LICENSE_1_0.txt'], 'GMP': [D / 'gmp/COPYING.LESSERv3', D / 'gmp/COPYINGv3'], 'MPFR': [D / 'mpfr/COPYING.LESSER'],
    'oneTBB': [D / 'tbb/LICENSE.txt'], 'NLopt': [D / 'nlopt/COPYING'], 'Qhull': [D / 'qhull/COPYING.txt'], 'libpng': [D / 'png/LICENSE'], 'zlib': [D / 'zlib/LICENSE'],
    'libjpeg-turbo': [D / 'jpeg/LICENSE.md'], 'libnoise (LGPL-2.1-or-later)': [D / 'noise/src/basictypes.h'], 'Expat': [D / 'expat/COPYING'], 'Draco (Apache-2.0)': [D / 'draco/LICENSE'],
    'Open CASCADE Technology, only in the program for STEP files (LGPL-2.1 with exception)': [D.parent.parent / 'web-deps-st/src/occt/LICENSE_LGPL_21.txt', D.parent.parent / 'web-deps-st/src/occt/OCCT_LGPL_EXCEPTION.txt'],
    'Eigen (MPL-2.0, https://mozilla.org/MPL/2.0/)': [usr / 'eigen3/Eigen/Core'], 'cereal (BSD-3-Clause)': [usr / 'cereal/cereal.hpp'],
    'CGAL (GPL-3.0-or-later and LGPL-3.0-or-later; text of the GPL under GMP)': [usr / 'CGAL/version.h'],
    'ADMesh (GPL-2.0-or-later)': [d / 'admesh/stl.h'], 'Anti-Grain Geometry': [d / 'agg/copying'], 'ankerl::unordered_dense': [d / 'ankerl/unordered_dense.h'],
    'Clipper2 (Boost license)': [d / 'clipper2/Clipper2Lib/include/clipper2/clipper.h'], 'earcut': [d / 'earcut/LICENSE'], 'fast_float': [d / 'fast_float/fast_float.h'],
    'libtess': [d / 'glu-libtess/include/glu-libtess.h'], 'libigl (MPL-2.0)': [d / 'libigl/igl/AABB.h'], 'libnest2d (LGPL-3.0)': [d / 'libnest2d/LICENSE.txt'],
    'mcut (LGPL-3.0)': [d / 'mcut/LICENSE.txt'], 'miniz': [d / 'miniz/LICENSE'], 'NanoSVG': [d / 'nanosvg/nanosvg.h'], 'JSON for Modern C++': [d / 'nlohmann/json.hpp'],
    'semver': [d / 'semver/semver.h'], 'QOI': [d / 'qoi/qoi.h'],
    'Emscripten': [EM / 'LICENSE'], 'musl': [EM / 'system/lib/libc/musl/COPYRIGHT'], 'LLVM libraries (libc++, libc++abi, compiler-rt, libunwind)': [EM / 'system/lib/libcxx/LICENSE.TXT'],
    'mimalloc': [EM / 'system/lib/mimalloc/LICENSE'], 'IBM Plex Sans (letters)': [W / '../app/ui/src/commonMain/composeResources/files/plex-license.txt'],
    'Lucide (some icons)': [W / '../app/ui/icons/lucide-license.txt'],
}.items():
    add(name, *files)
# OrcaSlicer brings this file along without a text for it
text.append(f'{"=" * 100}\nHarmonyOS Sans SC (the letters of the design tool)\nCopyright 2021 Huawei Device Co., Ltd. All Rights Reserved. Made by Hanyi Fonts.\nThe font file comes with OrcaSlicer and is passed on unchanged.\n')
text.append(f'{"=" * 100}\nGridfinity\nThe bins and base plates work with Gridfinity by Zack Freedman. Only the published measures (gridfinity.xyz/specification) are used here, no files.\n')
text.append(f'{"=" * 100}\nCreality Print\nThe steps of a filament change on the Creality K2 Plus (purge_by_file) come from its profiles: https://github.com/CrealityOfficial/CrealityPrint\nAGPL-3.0, the text stands at the top.\n')
env = dict(os.environ, RUSTC_BOOTSTRAP='1')
crates = {}
for toml in (ORCA / 'src/oneslicer-rs/Cargo.toml', W / 'pagekit/Cargo.toml', W / 'unpack/Cargo.toml'):
    m = json.loads(subprocess.run(['cargo', 'metadata', '--format-version', '1', '--offline', '--locked', '--filter-platform', 'wasm32-unknown-unknown', '--manifest-path', str(toml)], env=env, capture_output=True, text=True, check=True).stdout)
    for p in m['packages']:
        if p['source']:
            crates[p['name'], p['version']] = p
for (name, version), p in sorted(crates.items()):
    root = Path(p['manifest_path']).parent
    files = sorted(f for f in root.iterdir() if f.is_file() and re.match('licen[sc]e|copying|unlicense', f.name, re.I))
    mit = [f for f in files if 'mit' in f.name.lower()]
    if files:
        add(f'Rust crate {name} {version} ({p["license"]})', *(mit or files))
    else:
        text.append(f'{"=" * 100}\nRust crate {name} {version} ({p["license"]}) by {", ".join(p["authors"]) or "its authors"}, {p["repository"]}\n')
text.append(f'{"=" * 100}\nRust standard library, MIT or Apache-2.0, Copyright (c) The Rust Project Contributors, https://github.com/rust-lang/rust\n(texts as for the Rust crates above)\n')
out.write_text('\n'.join(text))
print(f'{out.name}: {len(text)} parts, {out.stat().st_size / 1000:.0f} kB')
