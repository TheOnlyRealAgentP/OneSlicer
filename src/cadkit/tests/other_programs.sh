#!/usr/bin/env bash
# Drawings and the programs of others: Inkscape reads our DXF, we read its DXF and SVG, and poppler draws our PDF. The sizes of
# all areas have to agree. Then the sheets of parts: page, texts and frame as they should be, and every line of the PDF drawn by
# poppler is in the DXF drawn by Inkscape and the other way round.
# usage: other_programs.sh FOLDER [MODEL.stl ...]   (needs inkscape, poppler and python3 with PIL; nothing is installed)
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd); T=$(mkdir -p "$1" && cd "$1" && pwd); shift; M=(); for m; do M+=("$(readlink -f "$m")"); done; cd "$H"
cargo build -q --release --example flat --example paper
flat() { cargo run -q --release --example flat -- "$@"; }
ink() { systemd-run -q --user --scope -p MemoryMax=2G -p MemorySwapMax=0 inkscape "$@" > /dev/null 2>&1; }
head='<svg xmlns="http://www.w3.org/2000/svg" width="180mm" height="120mm" viewBox="0 0 180 120"><g fill="none" stroke="black" stroke-width=".2">'
echo "$head"'<rect x="5" y="5" width="110" height="70" rx="6"/><circle cx="20" cy="20" r="5"/><ellipse cx="60" cy="40" rx="25" ry="12"/><path d="M90 20C95 10 110 15 108 30S85 45 90 20Z"/><path d="M12 60h20v8h-20z"/></g></svg>' > "$T/plate.svg"
# (curves in full: Inkscape 1.4 writes the short form "t" wrongly into its DXF. The areas ours has were worked out another way too)
echo "$head"'<g transform="translate(80 60) rotate(17)"><path d="M-40 0A40 40 0 0 1 40 0A20 20 0 0 1 0 0A20 20 0 0 0-40 0Z"/><path d="M-60 10q20 30 40 0q20-30 40 0v30h-80z"/></g><g transform="matrix(1 .3 -.2 .9 130 10)"><rect width="30" height="20" rx="8" ry="3"/><circle cx="15" cy="10" r="4"/></g></g></svg>' > "$T/turned.svg"
echo "$head"'<path d="M10 10H170V110H10Z"/>'"$(for i in $(seq 0 14); do for j in $(seq 0 9); do echo "<circle cx=\"$((15 + i * 10))\" cy=\"$((15 + j * 9))\" r=\"$((1 + (i + j) % 4)).25\"/>"; done; done)"'</g></svg>' > "$T/holes.svg"
bad=0
same() { python3 - "$@" <<'P' || bad=1
import sys
name, by, a, b = sys.argv[1], float(sys.argv[2]), *[[float(x) for x in s.split()] for s in sys.argv[3:5]]
off = max((abs(x - y) / (0.2 + max(x, y) * by) for x, y in zip(a, b)), default=9)
ok = len(a) == len(b) and off < 1
print("ok     " if ok else "FAILED ", name, f"{len(a)} and {len(b)} areas, {sum(a):.1f} and {sum(b):.1f} mm2"); sys.exit(not ok)
P
}
for n in ${ONLY-plate turned holes}; do
  ours=$(flat "$T/$n.svg" "$T/$n.our.dxf" | tail -1); flat "$T/$n.svg" "$T/$n.our.svg" > /dev/null; flat "$T/$n.svg" "$T/$n.our.pdf" > /dev/null
  same "$n: our DXF, read by us" 1e-5 "$ours" "$(flat "$T/$n.our.dxf" | tail -1)"
  same "$n: our SVG, read by us" 1e-5 "$ours" "$(flat "$T/$n.our.svg" | tail -1)"
  ink --export-type=dxf --export-extension=org.ekips.output.dxf_outlines -o "$T/$n.ink.dxf" "$T/$n.svg"
  same "$n: the DXF of Inkscape, read by us" 1e-3 "$ours" "$(flat "$T/$n.ink.dxf" | tail -1)"
  ink --export-type=svg --export-plain-svg -o "$T/$n.ink.svg" "$T/$n.our.dxf"
  same "$n: our DXF, read and saved by Inkscape" 1e-3 "$ours" "$(flat "$T/$n.ink.svg" | tail -1)"
  # 0.05 mm a pixel. An area is a white place that a border goes around; half the width of the line is missing all along it
  pdftoppm -r 508 -gray -singlefile "$T/$n.our.pdf" "$T/$n"
  same "$n: our PDF, drawn by poppler" 1e-2 "$(flat "$T/$n.svg" --inside 0.125 | tail -1)" "$(python3 -c "
import sys
f = open(sys.argv[1], 'rb'); f.readline(); w, h = map(int, f.readline().split()); f.readline(); d = bytearray(f.read())
out = []
for s in range(len(d)):
    if d[s] < 128: continue
    st, n = [s], 0; d[s] = 0
    while st:
        i = st.pop(); n += 1; x = i % w
        for j in (i - 1 if x else -1, i + 1 if x < w - 1 else -1, i - w, i + w):
            if 0 <= j < len(d) and d[j] > 127: d[j] = 0; st.append(j)
    out.append(n / 400)
out.remove(max(out))
print(*sorted(x for x in out if x > 0.5))" "$T/$n.pgm")"
done
for m in "${M[@]}"; do for paper in a4 letter; do
  n=$(basename "$m" .stl)-$paper; what=(); [ $paper = a4 ] || what=(cut holes)
  for k in pdf dxf; do for l in "" lines; do
    cargo run -q --release --example paper -- "$m" "$T/$n$l.$k" $paper "${what[@]}" $l "${FONT:-$H/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf}" > "$T/$n.said"
  done; done
  ink --export-type=svg --export-plain-svg --export-area-page -o "$T/$n.svg" "$T/$n.dxf"
  ink --export-type=png --export-area-drawing --export-dpi=254 --export-background=white -o "$T/$n.ink.png" "$T/${n}lines.dxf"
  pdftoppm -r 254 -gray -singlefile "$T/${n}lines.pdf" "$T/$n"
  pdftotext -layout "$T/$n.pdf" "$T/$n.txt"
  python3 - "$n" "$T/$n" "$(pdfinfo "$T/$n.pdf" | sed -n 's/^Page size: *//p')" $paper <<'P' || bad=1
import re, sys
from PIL import Image, ImageChops, ImageFilter
name, t, size, paper = sys.argv[1:5]
w, h = [float(x) / 72 * 25.4 for x in re.findall(r"[0-9.]+", size)[:2]]
want = {"a4": (297, 210), "letter": (279.4, 215.9)}[paper]
bad = []
if max(abs(w - want[0]), abs(h - want[1])) > 0.1: bad.append(f"page {w:.1f} x {h:.1f}")
text = open(t + ".txt").read(); lines = open(t + ".svg").read()
for word in (name.rsplit("-", 1)[0], "PLA", "2026-12-30", "mm"):
    if word not in text: bad.append(f"no {word} in the PDF")
    if word not in lines: bad.append(f"no {word} in the DXF")
dark = lambda f: Image.open(f).convert("L").point(lambda v: 255 if v < 200 else 0)
def frame(i):  # the frame of the sheet is the outermost thing on it
    return i.crop(i.getbbox())
a, b = frame(dark(t + ".pgm")), frame(dark(t + ".ink.png"))
if max(abs(a.width - b.width), abs(a.height - b.height)) > 8: bad.append(f"frames {a.size} and {b.size}")
b = b.crop((0, 0, *a.size))
def far(x, y, r=11):  # what has nothing of the other within half a millimetre
    return ImageChops.subtract(x, y.filter(ImageFilter.MaxFilter(r))).histogram()[255] / max(1, x.histogram()[255])
one, two = far(a, b), far(b, a)
if max(one, two) > 0.0002: bad.append(f"{one:.1%} of the PDF is not in the DXF, {two:.1%} the other way")
print("FAILED " if bad else "ok     ", f"{name}: sheet {w:.1f} x {h:.1f} mm, frame {a.width / 10:.1f} x {a.height / 10:.1f}, apart {one:.2%} and {two:.2%}", "; ".join(bad)); sys.exit(bool(bad))
P
done; done
exit $bad
