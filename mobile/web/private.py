#!/usr/bin/env python3
"""Looks for traces of the person who built it in a folder that is to become public: the path of their home folder, their user name, their
full name as the system knows it. All three are asked from the system when this runs. Looks into gzip files, packs, ZIPs, the web font and PNGs
too, and into texts with two bytes a letter. usage: private.py FOLDER...     Ends with 1 when it finds something."""
import getpass, gzip, io, os, pwd, re, sys, zipfile, zlib
from pathlib import Path


def names():
    """what must not be found -> what it is"""
    me = pwd.getpwuid(os.getuid())
    n = {}
    for home in {os.path.expanduser('~'), me.pw_dir, os.path.realpath(me.pw_dir)}:
        n[home] = 'the path of the home folder'
    for user in {getpass.getuser(), me.pw_name, *(os.environ.get(k, '') for k in ('USER', 'LOGNAME', 'SUDO_USER'))} - {''}:
        n[user] = 'the user name'
    full = me.pw_gecos.split(',')[0].strip()
    if len(full) > 3:
        n.setdefault(full, 'the full name')
    return n


def pattern(name):
    # a very short name turns up by chance in 20 MB of code: then only as a part of a path
    text = re.escape(name) if len(name) > 3 else r'[/\\]' + re.escape(name) + r'[/\\]'
    wide = b'|'.join(re.escape(name.encode(c)) for c in ('utf-16-le', 'utf-16-be')) if len(name) > 3 else rb'(?!)'
    return re.compile(b'(?:' + text.encode() + b'|' + wide + b')', re.I)


def inside(data, depth=0):
    """the bytes themselves, and what is packed in them"""
    yield data
    if depth > 4:
        return
    if data[:2] == b'\x1f\x8b':
        yield from inside(gzip.decompress(data), depth + 1)
    elif data[:4] == b'PK\x03\x04':
        try:
            z = zipfile.ZipFile(io.BytesIO(data))
        except zipfile.BadZipFile:   # torn, as some test files are on purpose: what can still be unpacked, entry by entry
            for m in re.finditer(rb'PK\x03\x04', data):
                at = m.start()
                size = int.from_bytes(data[at + 26:at + 28], 'little') + int.from_bytes(data[at + 28:at + 30], 'little')
                if data[at + 8:at + 10] == b'\x08\x00':
                    try:
                        yield from inside(zlib.decompressobj(-15).decompress(data[at + 30 + size:]), depth + 1)
                    except zlib.error:
                        pass
            return
        for n in z.namelist():
            yield n.encode()
            yield from inside(z.read(n), depth + 1)
    elif data[:4] == b'wOF2':
        from fontTools.ttLib import TTFont
        f, o = TTFont(io.BytesIO(data)), io.BytesIO()
        f.flavor = None
        f.save(o)
        yield o.getvalue()
        yield '\n'.join(r.toUnicode() for r in f['name'].names).encode()
    elif data[:8] == b'\x89PNG\r\n\x1a\n':
        for m in re.finditer(rb'(zTXt|iTXt|iCCP)', data):
            for at in range(m.end(), min(m.end() + 200, len(data) - 2)):
                if data[at] == 0x78:
                    try:
                        yield zlib.decompressobj().decompress(data[at:])
                        break
                    except zlib.error:
                        pass


def traces(folder):
    """-> list of (file, what)"""
    look = [(pattern(n), what) for n, what in names().items()]
    found = []
    for p in sorted(Path(folder).rglob('*')):
        whole = [str(p.relative_to(folder)).encode()] + ([] if not p.is_file() else list(inside(p.read_bytes())))
        for what in sorted({w for r, w in look if any(r.search(d) for d in whole)}):
            found.append((str(p.relative_to(folder)), what))
    return found


if __name__ == '__main__':
    bad = [(d, *x) for d in sys.argv[1:] for x in traces(d)]
    for d, f, what in bad:
        print(f'NOT for the public: {f} holds {what}')
    print(f'{len(bad)} traces' if bad else 'no traces of who built it')
    sys.exit(1 if bad else 0)
