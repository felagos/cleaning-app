"""Generates icon.svg and icon.ico. Only needs to run when the drawing changes.

Requires Pillow: python assets/generate_icon.py
Small sizes use a thicker tool so that it can be recognized.
"""

import io
import struct
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

LIGHT_BLUE, DARK_BLUE = "#2F9BF0", "#0062B8"
UNWIPED, RUBBER, HANDLE = "#B4CBE0", "#FFFFFF", "#12344F"

# A squeegee that leaves blue the part of the window it has already wiped.
# Measured on a canvas of 48: (x, y, width, height, radius). Everything but the window is rotated by ANGLE degrees.
CANVAS, ANGLE = 48, -45
LARGE = {
    "window": (3, 3, 42, 42, 9),
    "wiped": (8, -12, 32, 32, 0),
    "rubber": (5, 17, 38, 3.5, 0),
    "holder": (5, 20, 38, 7, 2),
    "handle": (20, 26, 8, 17, 3),
}
SMALL = {
    "window": (0, 0, 48, 48, 9),
    "wiped": (4, -14, 40, 32, 0),
    "rubber": (3, 14, 42, 5, 0),
    "holder": (3, 18, 42, 8, 1),
    "handle": (19.5, 25, 9, 21, 2),
}
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
OVERSAMPLING = 8


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


def draw(side):
    shapes = SMALL if side <= 24 else LARGE
    n = side * OVERSAMPLING
    k = n / CANVAS
    image = Image.new("RGBA", (n, n))

    def mask_of(name):
        x, y, w, h, r = shapes[name]
        # Double canvas: the wiped strip starts outside the window and must not be clipped before rotating it.
        m, o = Image.new("L", (2 * n, 2 * n)), n // 2
        box = (o + round(x * k), o + round(y * k), o + round((x + w) * k) - 1, o + round((y + h) * k) - 1)
        ImageDraw.Draw(m).rounded_rectangle(box, r * k, fill=255)
        if name != "window":
            m = m.rotate(-ANGLE, Image.Resampling.BICUBIC)  # Pillow rotates the opposite way to SVG.
        return m.crop((o, o, o + n, o + n))

    def color(fill_color):
        return Image.new("RGBA", (n, n), rgb(fill_color) + (255,))

    a, z = rgb(LIGHT_BLUE), rgb(DARK_BLUE)
    gradient = Image.new("RGBA", (1, n))
    for row in range(n):
        t = min(1, row / k / 36)
        gradient.putpixel((0, row), tuple(round(p + (q - p) * t) for p, q in zip(a, z)) + (255,))

    pane = mask_of("window")
    image.paste(color(UNWIPED), mask=pane)
    image.paste(gradient.resize((n, n)), mask=ImageChops.multiply(pane, mask_of("wiped")))
    image.paste(color(RUBBER), mask=ImageChops.multiply(pane, mask_of("rubber")))
    image.paste(color(HANDLE), mask=mask_of("handle"))
    image.paste(color(HANDLE), mask=mask_of("holder"))
    return image.resize((side, side), Image.Resampling.BOX)


def svg():
    def rect(name, fill_color=None):
        x, y, w, h, r = LARGE[name]
        paint = f' fill="{fill_color}"' if fill_color else ""
        return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"{paint}/>'

    center = CANVAS // 2
    rotation = f'transform="rotate({ANGLE} {center} {center})"'
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {CANVAS} {CANVAS}">
  <title>A squeegee on a window</title>
  <defs>
    <linearGradient id="clean" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="36" gradientTransform="rotate({-ANGLE} {center} {center})">
      <stop offset="0" stop-color="{LIGHT_BLUE}"/>
      <stop offset="1" stop-color="{DARK_BLUE}"/>
    </linearGradient>
    <clipPath id="window">{rect("window")}</clipPath>
  </defs>
  {rect("window", UNWIPED)}
  <g clip-path="url(#window)">
    <g {rotation}>
      {rect("wiped", "url(#clean)")}
      {rect("rubber", RUBBER)}
    </g>
  </g>
  <g {rotation}>
    {rect("handle", HANDLE)}
    {rect("holder", HANDLE)}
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
    print("icon.svg and icon.ico generated:", ", ".join(map(str, SIZES)))
