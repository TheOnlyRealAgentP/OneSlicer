#!/usr/bin/env python3
"""Makes the pictures in tests/pictures with Pillow: the same 80 x 60 picture in each kind of file. usage: pictures.py"""
from pathlib import Path
from PIL import Image
out = Path(__file__).with_name('pictures')
out.mkdir(exist_ok=True)
p = Image.new('RGB', (80, 60))
p.putdata([(220, 20, 20) if x < 20 and y < 15 else (x * 255 // 80,) * 3 for y in range(60) for x in range(80)])
p.save(out / 'plain.jpg', quality=95, subsampling=0)
p.save(out / 'passes.jpg', quality=95, progressive=True)
p.save(out / 'quarter_color.jpg', quality=92, subsampling=2)
p.convert('L').save(out / 'gray.jpg', quality=95)
p.convert('CMYK').save(out / 'cmyk.jpg', quality=95)
# how the camera was held: the file holds the picture turned, and says so
back = {2: Image.Transpose.FLIP_LEFT_RIGHT, 3: Image.Transpose.ROTATE_180, 4: Image.Transpose.FLIP_TOP_BOTTOM, 5: Image.Transpose.TRANSPOSE, 6: Image.Transpose.ROTATE_90, 7: Image.Transpose.TRANSVERSE, 8: Image.Transpose.ROTATE_270}
for o, t in back.items():
    e = Image.Exif()
    e[0x0112] = o
    p.transpose(t).save(out / f'held_{o}.jpg', quality=95, exif=e)
p.save(out / 'plain.webp', lossless=True)
p.save(out / 'lossy.webp', quality=95)
e = Image.Exif()
e[0x0112] = 6
p.transpose(back[6]).save(out / 'held_6.webp', lossless=True, exif=e)
clear = p.convert('RGBA')
clear.putdata([(r, g, b, 0 if y > 55 else 255) for y in range(60) for x in range(80) for (r, g, b, _) in [clear.getpixel((x, y))]])
clear.save(out / 'clear.png')
clear.save(out / 'clear.webp', lossless=True)
p.convert('P', palette=Image.Palette.ADAPTIVE).save(out / 'palette.png')
p.convert('L').save(out / 'gray.png')
