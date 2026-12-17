"""Dibuja el logo de Tinta (gota de tinta con cursor de texto) y genera Resources/Tinta.icns."""
import math
import os
import subprocess
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageFilter

S = 2048          # lienzo de trabajo (se reduce a 1024 al final)
K = S / 1024


def squircle_mask(size, margin, radius):
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).rounded_rectangle([margin, margin, S - margin, S - margin], radius=radius, fill=255)
    return m


def vgradient(top, bottom, box):
    """Degradado vertical; fuera de la caja se mantiene el color del extremo."""
    _, y0, _, y1 = box
    g = Image.new("RGB", (S, S), top)
    px = ImageDraw.Draw(g)
    for y in range(S):
        t = min(1.0, max(0.0, (y - y0) / (y1 - y0)))
        px.line([(0, y), (S, y)], fill=tuple(round(top[i] + (bottom[i] - top[i]) * t) for i in range(3)))
    return g


def drop_points(cx, cy_top, height, half_width, m=1.35, n=900):
    """Gota orgánica (curva paramétrica): punta arriba, base redonda."""
    raw = []
    for i in range(n):
        t = 2 * math.pi * i / n
        raw.append((math.sin(t) * math.sin(t / 2) ** m, -math.cos(t)))
    max_x = max(abs(x) for x, _ in raw)
    return [(cx + x / max_x * half_width, cy_top + (y + 1) / 2 * height) for x, y in raw]


def build():
    margin = 100 * K
    box = (margin, margin, S - margin, S - margin)
    mask = squircle_mask(S, margin, 185 * K)

    # Fondo: índigo profundo con resplandor violeta detrás de la gota.
    icon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    icon.paste(vgradient((74, 66, 222), (14, 12, 64), box), (0, 0), mask)
    halo = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(halo).ellipse([S * 0.18, S * 0.30, S * 0.82, S * 0.92], fill=(150, 110, 255, 120))
    halo = halo.filter(ImageFilter.GaussianBlur(120 * K))
    halo.putalpha(ImageChops.multiply(halo.getchannel("A"), mask))
    icon = Image.alpha_composite(icon, halo)

    # Brillo suave superior del ícono.
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse([S * 0.05, -S * 0.55, S * 0.95, S * 0.42], fill=(255, 255, 255, 38))
    glow = glow.filter(ImageFilter.GaussianBlur(90 * K))
    glow.putalpha(ImageChops.multiply(glow.getchannel("A"), mask))
    icon = Image.alpha_composite(icon, glow)

    # Gota.
    cx, top, height, half = S / 2, 190 * K, 650 * K, 250 * K
    drop = Image.new("L", (S, S), 0)
    ImageDraw.Draw(drop).polygon(drop_points(cx, top, height, half), fill=255)
    drop = drop.filter(ImageFilter.GaussianBlur(1.2 * K)).point(lambda v: 255 if v > 127 else int(v * 2))

    shadow = Image.new("RGBA", (S, S), (6, 4, 40, 0))
    shadow.putalpha(drop.filter(ImageFilter.GaussianBlur(34 * K)).point(lambda v: int(v * 0.6)))
    icon = Image.alpha_composite(icon, ImageChops.offset(shadow, 0, int(26 * K)))

    fill = vgradient((255, 255, 255), (198, 194, 255), (top, top, top + height, top + height)).convert("RGBA")
    fill.putalpha(drop)
    icon = Image.alpha_composite(icon, fill)

    # Brillo de cristal: media luna blanca en el lado izquierdo de la gota.
    a_mask = Image.new("L", (S, S), 0)
    b_mask = Image.new("L", (S, S), 0)
    bulb_y = top + height * 0.64
    ImageDraw.Draw(a_mask).ellipse([cx - 205 * K, bulb_y - 205 * K, cx + 205 * K, bulb_y + 205 * K], fill=255)
    ImageDraw.Draw(b_mask).ellipse([cx - 175 * K, bulb_y - 190 * K, cx + 235 * K, bulb_y + 220 * K], fill=255)
    crescent = ImageChops.subtract(a_mask, b_mask)
    crescent = ImageChops.multiply(crescent, drop).filter(ImageFilter.GaussianBlur(5 * K)).point(lambda v: int(v * 0.85))
    shine = Image.new("RGBA", (S, S), (255, 255, 255, 0))
    shine.putalpha(crescent)
    icon = Image.alpha_composite(icon, shine)

    # Cursor de texto (I) con degradado índigo -> violeta, centrado en el bulbo.
    caret = Image.new("L", (S, S), 0)
    cd = ImageDraw.Draw(caret)
    bar_w, c_top, c_bot = 40 * K, bulb_y - 120 * K, bulb_y + 120 * K
    cd.rounded_rectangle([cx - bar_w / 2, c_top, cx + bar_w / 2, c_bot], radius=bar_w / 2, fill=255)
    sw, sh = 140 * K, 38 * K
    cd.rounded_rectangle([cx - sw / 2, c_top - 4 * K, cx + sw / 2, c_top + sh - 4 * K], radius=sh / 2, fill=255)
    cd.rounded_rectangle([cx - sw / 2, c_bot - sh + 4 * K, cx + sw / 2, c_bot + 4 * K], radius=sh / 2, fill=255)
    pad = 10 * K
    caret_fill = vgradient((84, 60, 228), (36, 28, 130), (c_top - pad, c_top - pad, c_bot + pad, c_bot + pad)).convert("RGBA")
    caret_fill.putalpha(caret)
    icon = Image.alpha_composite(icon, caret_fill)

    return icon.resize((1024, 1024), Image.LANCZOS)


def main():
    root = os.path.dirname(os.path.abspath(__file__))
    out = os.path.join(root, "Resources")
    os.makedirs(out, exist_ok=True)
    master = build()
    master.save(os.path.join(out, "Tinta-1024.png"))
    with tempfile.TemporaryDirectory() as tmp:
        iconset = os.path.join(tmp, "Tinta.iconset")
        os.makedirs(iconset)
        for base in (16, 32, 128, 256, 512):
            master.resize((base, base), Image.LANCZOS).save(os.path.join(iconset, f"icon_{base}x{base}.png"))
            master.resize((base * 2, base * 2), Image.LANCZOS).save(os.path.join(iconset, f"icon_{base}x{base}@2x.png"))
        subprocess.run(["iconutil", "-c", "icns", iconset, "-o", os.path.join(out, "Tinta.icns")], check=True)
    print("Listo: Resources/Tinta.icns")


if __name__ == "__main__":
    main()
