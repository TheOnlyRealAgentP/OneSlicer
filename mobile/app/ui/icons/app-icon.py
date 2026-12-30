#!/usr/bin/env python3
"""The launcher icon in every form it is needed, from the numbers in Mark.kt: Android's three layers (front, back, one
color) and the files for Linux. usage: app-icon.py   (writes into icons/launcher/)"""
import pathlib, re
here = pathlib.Path(__file__).parent; out = here / 'launcher'; out.mkdir(exist_ok=True)
src = (here.parent / 'src/commonMain/kotlin/bench/icons/Mark.kt').read_text()
layers = [[float(v) for v in re.findall(r'([\d.]+)f', a)] for a in re.findall(r'floatArrayOf\(([^)]*)\)', src)]
lit = int(re.search(r'LIT = (\d+)', src)[1])
INK, LIT, BACK = '#F1F4F7', '#FFD606', '#1E2023'
n = lambda v: f'{v:.3f}'.rstrip('0').rstrip('.')
def path(r, k, o): l, t, a, b = r; return f'M{n(o[0]+l*k)},{n(o[1]+t*k)}H{n(o[0]+a*k)}V{n(o[1]+b*k)}H{n(o[0]+l*k)}Z'
# Android: 108 x 108 dp, launchers cut a shape out of the middle; the mark is 46 dp high and its middle is the middle of the icon
k = 46 / 19; o = (54 - 12.5 * k, 54 - 12.5 * k)
def vector(color): return ('<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">\n'
    + ''.join(f'    <path android:fillColor="{color(i)}" android:pathData="{path(r, k, o)}"/>\n' for i, r in enumerate(layers)) + '</vector>\n')
(out / 'ic_launcher_foreground.xml').write_text(vector(lambda i: LIT if i == lit else INK))
(out / 'ic_launcher_monochrome.xml').write_text(vector(lambda i: '#FFFFFF'))
(out / 'ic_launcher_background.xml').write_text(f'<?xml version="1.0" encoding="utf-8"?>\n<resources><color name="ic_launcher_background">{BACK}</color></resources>\n')
(out / 'ic_launcher.xml').write_text('<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n    <background android:drawable="@color/ic_launcher_background"/>\n    <foreground android:drawable="@drawable/ic_launcher_foreground"/>\n    <monochrome android:drawable="@drawable/ic_launcher_monochrome"/>\n</adaptive-icon>\n')
# Linux: a square with small corners, and the mark alone in the color of the panel
k = 340 / 19; o = (256 - 12.5 * k, 256 - 12.5 * k)
(out / 'icon.svg').write_text('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><rect x="16" y="16" width="480" height="480" rx="56" fill="%s"/>%s</svg>\n' % (BACK, ''.join(f'<path fill="{LIT if i == lit else INK}" d="{path(r, k, o)}"/>' for i, r in enumerate(layers))))
(out / 'icon-symbolic.svg').write_text('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">%s</svg>\n' % ''.join(f'<path fill="currentColor" d="{path(r, 1, (0, 0))}"/>' for r in layers))
print('written to', out)
