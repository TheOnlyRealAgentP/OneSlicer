#!/usr/bin/env python3
"""A part with a painted surface as a 3MF: painted.py OUT.3mf
A T that is 40 wide, 40 deep and 25 high. Painted: supports under the right arm, supports blocked under the left one, a seam
on the front of the foot, the second color on top, fuzzy skin on the left end."""
import sys, zipfile

outline = [(-5, 0), (5, 0), (5, 20), (20, 20), (20, 25), (-20, 25), (-20, 20), (-5, 20)]          # x and z
front = [(x, -20, z) for x, z in outline]
back = [(x, 20, z) for x, z in outline]
corners = front + back
paint = {2: 'paint_supports="4"', 6: 'paint_supports="8"', 4: 'paint_color="8"', 5: 'paint_fuzzy_skin="4"'}   # by the side after that corner
triangles = []
for k in range(8):
    a, b = k, (k + 1) % 8
    for t in ((b, a, a + 8), (b, a + 8, b + 8)):
        triangles.append((t, paint.get(k, '')))
for t in ((0, 1, 2), (0, 2, 7), (4, 5, 6), (4, 6, 7), (4, 7, 2), (4, 2, 3)):
    triangles.append((t, 'paint_seam="4"' if 4 not in t else ''))
    triangles.append(((t[0] + 8, t[2] + 8, t[1] + 8), ''))
xml = ['<?xml version="1.0" encoding="UTF-8"?>\n<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">\n<resources><object id="1" name="Tee" type="model"><mesh><vertices>']
xml += ['<vertex x="%g" y="%g" z="%g"/>' % c for c in corners] + ['</vertices><triangles>']
xml += ['<triangle v1="%d" v2="%d" v3="%d" %s/>' % (*t, p) for t, p in triangles]
xml += ['</triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 100 100 0"/></build></model>']
with zipfile.ZipFile(sys.argv[1], 'w', zipfile.ZIP_DEFLATED) as z:
    def put(name, text): z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), text)
    put('[Content_Types].xml', '<?xml version="1.0" encoding="UTF-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>')
    put('_rels/.rels', '<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>')
    put('3D/3dmodel.model', ''.join(xml))
# closed and pointing outwards: each edge once in each direction, and the volume is right
edges = [(t[i], t[(i + 1) % 3]) for t, _ in triangles for i in range(3)]
assert len(set(edges)) == len(edges) and all((b, a) in set(edges) for a, b in edges)
def det(a, b, c): return a[0]*(b[1]*c[2]-b[2]*c[1]) - a[1]*(b[0]*c[2]-b[2]*c[0]) + a[2]*(b[0]*c[1]-b[1]*c[0])
v = sum(det(*(corners[i] for i in t)) for t, _ in triangles) / 6
assert abs(v - (10*20 + 40*5) * 40) < 1e-6, v
