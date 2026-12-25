"""Generates icon.svg, icon.ico and the images of the installer. Only needs to run when the drawing changes.

Requires Pillow: python app/assets/generate_icon.py
Small sizes have fewer and thicker slats, and no cord, so that they can be recognized.
"""

import io
import struct
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

# A window with its blind half down: whoever is inside decides what gets in.
FRAME, SKY = ("#5C63DB", "#3A3F9E"), ("#FFC24A", "#F2762E")
SLAT, SUN = "#F1F2FF", "#FFF1C9"

# Measured on a canvas of 48. Rectangles are (x, y, width, height, radius) and circles, (x, y, radius).
CANVAS = 48
LARGE = {
    "frame": (3, 3, 42, 42, 9),
    "glass": (8, 8, 32, 32, 4),
    "slats": [(8, 8, 32, 5, 0), (8, 15, 32, 5, 0), (8, 22, 32, 5, 0), (32.8, 27, 1.6, 5, 0)],
    "circles": [((19, 40, 8), SUN), ((33.6, 33, 2.4), SLAT)],
}
# The size of the taskbar. In steps of 1.5, which are whole pixels at 32.
MEDIUM = {
    "frame": (1.5, 1.5, 45, 45, 9),
    "glass": (6, 6, 36, 36, 3),
    "slats": [(6, 6, 36, 4.5, 0), (6, 12, 36, 4.5, 0), (6, 18, 36, 4.5, 0), (34.5, 22.5, 1.5, 6, 0)],
    "circles": [((18, 42, 9), SUN), ((35.25, 30, 2.25), SLAT)],
}
# In steps of 3, which are whole pixels at 16.
SMALL = {
    "frame": (0, 0, 48, 48, 9),
    "glass": (6, 6, 36, 36, 2),
    "slats": [(6, 6, 36, 6, 0), (6, 15, 36, 6, 0)],
    "circles": [((24, 42, 10), SUN)],
}
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
# Top corner of the installer, with the screen at 100, 150, 200 and 250 %.
INSTALLER_SIZES = [58, 87, 116, 145]
OVERSAMPLING = 8


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


def draw(side):
    shapes = SMALL if side <= 24 else MEDIUM if side <= 32 else LARGE
    n = side * OVERSAMPLING
    k = n / CANVAS
    image = Image.new("RGBA", (n, n))

    def mask_of(rect):
        x, y, w, h, r = rect
        m = Image.new("L", (n, n))
        box = (round(x * k), round(y * k), round((x + w) * k) - 1, round((y + h) * k) - 1)
        ImageDraw.Draw(m).rounded_rectangle(box, r * k, fill=255)
        return m

    def disc(x, y, r):
        return mask_of((x - r, y - r, 2 * r, 2 * r, r))

    def color(fill_color):
        return Image.new("RGBA", (n, n), rgb(fill_color) + (255,))

    def gradient(colors, rect):
        a, z = map(rgb, colors)
        column = Image.new("RGBA", (1, n))
        for row in range(n):
            t = min(1, max(0, (row / k - rect[1]) / rect[3]))
            column.putpixel((0, row), tuple(round(p + (q - p) * t) for p, q in zip(a, z)) + (255,))
        return column.resize((n, n))

    glass = mask_of(shapes["glass"])
    image.paste(gradient(FRAME, shapes["frame"]), mask=mask_of(shapes["frame"]))
    image.paste(gradient(SKY, shapes["glass"]), mask=glass)
    for circle, fill_color in shapes["circles"]:
        image.paste(color(fill_color), mask=ImageChops.multiply(glass, disc(*circle)))
    for slat in shapes["slats"]:
        image.paste(color(SLAT), mask=ImageChops.multiply(glass, mask_of(slat)))
    return image.resize((side, side), Image.Resampling.BOX)


def svg():
    def rect(shape, fill_color=None):
        x, y, w, h, r = shape
        paint = f' fill="{fill_color}"' if fill_color else ""
        return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"{paint}/>'

    def gradient(name, colors):
        return f"""<linearGradient id="{name}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="{colors[0]}"/>
      <stop offset="1" stop-color="{colors[1]}"/>
    </linearGradient>"""

    inside = [f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}"/>' for (x, y, r), c in LARGE["circles"]]
    inside += [rect(s, SLAT) for s in LARGE["slats"]]
    inside = "\n    ".join(inside)
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {CANVAS} {CANVAS}">
  <title>A window with its blind half down</title>
  <defs>
    {gradient("frame", FRAME)}
    {gradient("sky", SKY)}
    <clipPath id="glass">{rect(LARGE["glass"])}</clipPath>
  </defs>
  {rect(LARGE["frame"], "url(#frame)")}
  {rect(LARGE["glass"], "url(#sky)")}
  <g clip-path="url(#glass)">
    {inside}
  </g>
</svg>
"""


def ico(images):
    blobs = []
    for im in images:
        f = io.BytesIO()
        im.save(f, "PNG", optimize=True)
        blobs.append(f.getvalue())
    header = struct.pack("<HHH", 0, 1, len(blobs))
    offset = 6 + 16 * len(blobs)
    for im, d in zip(images, blobs):
        header += struct.pack("<BBBBHHII", im.width % 256, im.height % 256, 0, 0, 1, 32, len(d), offset)
        offset += len(d)
    return header + b"".join(blobs)


if __name__ == "__main__":
    folder = Path(__file__).parent
    (folder / "icon.svg").write_text(svg(), encoding="utf-8", newline="\n")
    (folder / "icon.ico").write_bytes(ico([draw(t) for t in SIZES]))
    for size in INSTALLER_SIZES:
        draw(size).save(folder / f"installer-{size}.png", optimize=True)
    print("icon.svg and icon.ico generated:", ", ".join(map(str, SIZES)))
