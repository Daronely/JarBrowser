from pathlib import Path
import struct
from PIL import Image, ImageDraw

out = Path(__file__).resolve().parents[1] / "assets"
out.mkdir(exist_ok=True)
im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle((7, 8, 25, 29), radius=5, fill=(51, 120, 230, 255))
d.rounded_rectangle((8, 3, 24, 9), radius=2, fill=(36, 56, 84, 255))
d.line((10, 6, 22, 6), fill=(160, 185, 216, 255), width=1)
d.rounded_rectangle((10, 14, 22, 23), radius=2, fill=(244, 249, 255, 255))
d.line((13, 15, 13, 20, 15, 21, 18, 20, 18, 16), fill=(36, 56, 84, 255), width=2)
d.line((10, 10, 10, 12), fill=(188, 218, 255, 255), width=1)
(out / "jar.rgba").write_bytes(im.tobytes())
pixels = bytearray()
for y in range(31, -1, -1):
    for x in range(32):
        r, g, b, a = im.getpixel((x, y))
        pixels.extend((b, g, r, a))
mask = bytearray()
for y in range(31, -1, -1):
    bits = 0
    for x in range(32):
        if im.getpixel((x, y))[3] == 0:
            bits |= 1 << (31 - x)
    mask.extend(struct.pack(">I", bits))
dib = struct.pack("<IiiHHIIiiII", 40, 32, 64, 1, 32, 0, len(pixels), 0, 0, 0, 0) + pixels + mask
ico = struct.pack("<HHH", 0, 1, 1) + struct.pack("<BBBBHHII", 32, 32, 0, 0, 1, 32, len(dib), 22) + dib
(out / "jar.ico").write_bytes(ico)
im.resize((256, 256)).save(out / "jar.png")
