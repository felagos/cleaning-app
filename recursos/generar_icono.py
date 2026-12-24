"""Genera icono.svg e icono.ico. Solo hace falta ejecutarlo si cambia el dibujo.

Requiere Pillow: python recursos/generar_icono.py
Los tamaños pequeños llevan la herramienta más gruesa para que se reconozca.
"""

import io
import struct
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

AZUL_CLARO, AZUL_OSCURO = "#2F9BF0", "#0062B8"
SIN_LIMPIAR, GOMA, MANGO = "#B4CBE0", "#FFFFFF", "#12344F"

# Un limpiacristales que deja azul la parte de la ventana por la que ya ha pasado.
# Medidas en un lienzo de 48: (x, y, ancho, alto, radio). La ventana va recta y lo demás, girado GIRO grados.
LIENZO, GIRO = 48, -45
GRANDE = {
    "ventana": (3, 3, 42, 42, 9),
    "pasada": (8, -12, 32, 32, 0),
    "goma": (5, 17, 38, 3.5, 0),
    "soporte": (5, 20, 38, 7, 2),
    "mango": (20, 26, 8, 17, 3),
}
PEQUENO = {
    "ventana": (0, 0, 48, 48, 9),
    "pasada": (4, -14, 40, 32, 0),
    "goma": (3, 14, 42, 5, 0),
    "soporte": (3, 18, 42, 8, 1),
    "mango": (19.5, 25, 9, 21, 2),
}
TAMANOS = [16, 20, 24, 32, 40, 48, 64, 128, 256]
MUESTREO = 8


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


def dibujar(lado):
    medidas = PEQUENO if lado <= 24 else GRANDE
    n = lado * MUESTREO
    k = n / LIENZO
    imagen = Image.new("RGBA", (n, n))

    def mascara(nombre):
        x, y, w, h, r = medidas[nombre]
        # Lienzo doble: la pasada empieza fuera de la ventana y no debe recortarse antes de girarla.
        m, o = Image.new("L", (2 * n, 2 * n)), n // 2
        caja = (o + round(x * k), o + round(y * k), o + round((x + w) * k) - 1, o + round((y + h) * k) - 1)
        ImageDraw.Draw(m).rounded_rectangle(caja, r * k, fill=255)
        if nombre != "ventana":
            m = m.rotate(-GIRO, Image.Resampling.BICUBIC)  # Pillow gira en sentido contrario al de SVG.
        return m.crop((o, o, o + n, o + n))

    def color(relleno):
        return Image.new("RGBA", (n, n), rgb(relleno) + (255,))

    a, z = rgb(AZUL_CLARO), rgb(AZUL_OSCURO)
    degradado = Image.new("RGBA", (1, n))
    for fila in range(n):
        t = min(1, fila / k / 36)
        degradado.putpixel((0, fila), tuple(round(p + (q - p) * t) for p, q in zip(a, z)) + (255,))

    cristal = mascara("ventana")
    imagen.paste(color(SIN_LIMPIAR), mask=cristal)
    imagen.paste(degradado.resize((n, n)), mask=ImageChops.multiply(cristal, mascara("pasada")))
    imagen.paste(color(GOMA), mask=ImageChops.multiply(cristal, mascara("goma")))
    imagen.paste(color(MANGO), mask=mascara("mango"))
    imagen.paste(color(MANGO), mask=mascara("soporte"))
    return imagen.resize((lado, lado), Image.Resampling.BOX)


def svg():
    def rect(nombre, relleno=None):
        x, y, w, h, r = GRANDE[nombre]
        pintura = f' fill="{relleno}"' if relleno else ""
        return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"{pintura}/>'

    centro = LIENZO // 2
    giro = f'transform="rotate({GIRO} {centro} {centro})"'
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {LIENZO} {LIENZO}">
  <title>Un limpiacristales sobre una ventana</title>
  <defs>
    <linearGradient id="limpia" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="36" gradientTransform="rotate({-GIRO} {centro} {centro})">
      <stop offset="0" stop-color="{AZUL_CLARO}"/>
      <stop offset="1" stop-color="{AZUL_OSCURO}"/>
    </linearGradient>
    <clipPath id="ventana">{rect("ventana")}</clipPath>
  </defs>
  {rect("ventana", SIN_LIMPIAR)}
  <g clip-path="url(#ventana)">
    <g {giro}>
      {rect("pasada", "url(#limpia)")}
      {rect("goma", GOMA)}
    </g>
  </g>
  <g {giro}>
    {rect("mango", MANGO)}
    {rect("soporte", MANGO)}
  </g>
</svg>
"""


def ico(imagenes):
    datos = []
    for im in imagenes:
        f = io.BytesIO()
        im.save(f, "PNG", optimize=True)
        datos.append(f.getvalue())
    cabecera = struct.pack("<HHH", 0, 1, len(datos))
    desplazamiento = 6 + 16 * len(datos)
    for im, d in zip(imagenes, datos):
        cabecera += struct.pack("<BBBBHHII", im.width % 256, im.height % 256, 0, 0, 1, 32, len(d), desplazamiento)
        desplazamiento += len(d)
    return cabecera + b"".join(datos)


if __name__ == "__main__":
    carpeta = Path(__file__).parent
    (carpeta / "icono.svg").write_text(svg(), encoding="utf-8", newline="\n")
    (carpeta / "icono.ico").write_bytes(ico([dibujar(t) for t in TAMANOS]))
    print("icono.svg e icono.ico generados:", ", ".join(map(str, TAMANOS)))
