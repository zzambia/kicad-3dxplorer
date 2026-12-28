"""Draws the KiCad 3Dxplorer icon: an isometric circuit board with a chip,
gold pads and an orbit ring (the 3D explorer), on a blue rounded square.

Writes assets/icon/app.ico (all Windows sizes), assets/icon/app.png (256 px,
used inside the program) and assets/icon/app-1024.png (master).

Usage: python tools/make_icon.py   (run from the app folder; needs Pillow)
"""
import math
import os
from PIL import Image, ImageDraw, ImageFilter

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "icon")


def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(len(a)))


def rounded_mask(size, radius):
    m = Image.new("L", (size, size), 0)
    ImageDraw.Draw(m).rounded_rectangle([0, 0, size - 1, size - 1], radius=radius, fill=255)
    return m


def draw(size, simple):
    """Draw the icon at `size` pixels, supersampled 4x. `simple` drops the
    fine details that turn to mush at 16-32 px."""
    ss = 4
    S = size * ss
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))

    # Background: blue gradient in a rounded square.
    bg = Image.new("RGBA", (S, S))
    top, bottom = (58, 120, 255), (20, 36, 104)
    px = bg.load()
    for y in range(S):
        c = lerp(top, bottom, y / (S - 1))
        for x in range(S):
            # A soft light from the top left.
            k = max(0.0, 1.0 - math.hypot(x - S * 0.2, y - S * 0.1) / (S * 1.1)) * 0.18
            px[x, y] = (min(255, int(c[0] + 255 * k)), min(255, int(c[1] + 255 * k)), min(255, int(c[2] + 255 * k)), 255)
    margin = 0 if simple else int(S * 0.03)
    inner = S - 2 * margin
    bg = bg.resize((inner, inner))
    img.paste(bg, (margin, margin), rounded_mask(inner, int(inner * 0.22)))

    d = ImageDraw.Draw(img)
    # The board's corners must stay inside the rounded square: half width 2a.
    cx, cy = S * 0.5, S * (0.53 if not simple else 0.52)
    a, b = S * (0.205 if not simple else 0.225), S * (0.118 if not simple else 0.13)
    thick = S * (0.04 if not simple else 0.055)

    def iso(u, v, h=0.0):
        """Board point (u, v in -1..1) at height h (board thicknesses) to picture."""
        return (cx + (u - v) * a, cy + (u + v) * b - h * thick)

    # Orbit ring behind the board (back half).
    ring_box = [cx - S * 0.415, cy - S * 0.13, cx + S * 0.415, cy + S * 0.15]
    ring_w = max(1, int(S * (0.022 if not simple else 0.035)))
    if not simple:
        d.arc(ring_box, start=180, end=360, fill=(170, 205, 255, 200), width=ring_w)

    # Soft shadow under the board.
    sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(sh).polygon([iso(-1, -1, -1.5), iso(1, -1, -1.5), iso(1, 1, -1.5), iso(-1, 1, -1.5)], fill=(0, 0, 20, 110))
    sh = sh.filter(ImageFilter.GaussianBlur(S * 0.025))
    img.alpha_composite(sh)
    d = ImageDraw.Draw(img)

    # Board: two visible side faces and the top.
    d.polygon([iso(-1, 1, 0), iso(1, 1, 0), iso(1, 1, 1), iso(-1, 1, 1)], fill=(14, 84, 44))
    d.polygon([iso(1, -1, 0), iso(1, 1, 0), iso(1, 1, 1), iso(1, -1, 1)], fill=(10, 64, 34))
    d.polygon([iso(-1, -1, 1), iso(1, -1, 1), iso(1, 1, 1), iso(-1, 1, 1)], fill=(28, 150, 78))
    # Copper edge of the board's top face.
    d.line([iso(-1, -1, 1), iso(1, -1, 1), iso(1, 1, 1), iso(-1, 1, 1), iso(-1, -1, 1)], fill=(60, 190, 110), width=max(1, int(S * 0.006)))

    if not simple:
        # Traces from the chip to the edges.
        tw = max(1, int(S * 0.012))
        # (The corner pair is left out so the two sets of traces never cross.)
        for k in (-0.5, -0.17, 0.17):
            d.line([iso(-0.38, k, 1), iso(-0.82, k, 1)], fill=(214, 172, 74), width=tw)
        for k in (-0.17, 0.17, 0.5):
            d.line([iso(k, 0.38, 1), iso(k, 0.82, 1)], fill=(214, 172, 74), width=tw)
        # Gold pads along two edges.
        for k in (-0.5, -0.17, 0.17, 0.5):
            for (u, v) in ((-0.86, k), (k, 0.86)):
                r = 0.06
                d.polygon([iso(u - r, v - r, 1), iso(u + r, v - r, 1), iso(u + r, v + r, 1), iso(u - r, v + r, 1)], fill=(246, 204, 92))
        # Mounting holes.
        for (u, v) in ((0.78, -0.78), (0.78, 0.78), (-0.78, -0.78)):
            x, y = iso(u, v, 1)
            rx, ry = a * 0.07, b * 0.07
            d.ellipse([x - rx * 1.6, y - ry * 1.6, x + rx * 1.6, y + ry * 1.6], fill=(246, 204, 92))
            d.ellipse([x - rx, y - ry, x + rx, y + ry], fill=(12, 40, 24))

    # The chip: a black block with silver pins.
    c0, c1, ch = -0.34, 0.34, 2.6 if not simple else 3.0
    if not simple:
        pw = 0.05
        for k in (-0.22, -0.07, 0.07, 0.22):
            for (u0, v0, u1, v1) in ((c1, k - pw, c1 + 0.12, k + pw), (k - pw, c1, k + pw, c1 + 0.12)):
                d.polygon([iso(u0, v0, 1.2), iso(u1, v0, 1.2), iso(u1, v1, 1.2), iso(u0, v1, 1.2)], fill=(210, 214, 222))
    d.polygon([iso(c0, c1, 1), iso(c1, c1, 1), iso(c1, c1, ch), iso(c0, c1, ch)], fill=(34, 36, 44))
    d.polygon([iso(c1, c0, 1), iso(c1, c1, 1), iso(c1, c1, ch), iso(c1, c0, ch)], fill=(22, 24, 30))
    d.polygon([iso(c0, c0, ch), iso(c1, c0, ch), iso(c1, c1, ch), iso(c0, c1, ch)], fill=(58, 62, 74))
    if not simple:
        # Pin-1 dot.
        x, y = iso(c0 + 0.12, c0 + 0.12, ch)
        r = S * 0.012
        d.ellipse([x - r * 1.7, y - r, x + r * 1.7, y + r], fill=(150, 156, 170))

    # Orbit ring in front (front half) with a small satellite: "explore in 3D".
    d.arc(ring_box, start=0, end=180, fill=(220, 236, 255, 255), width=ring_w)
    ang = math.radians(32)
    sx = cx + (ring_box[2] - ring_box[0]) / 2 * math.cos(ang)
    sy = (ring_box[1] + ring_box[3]) / 2 + (ring_box[3] - ring_box[1]) / 2 * math.sin(ang)
    r = S * (0.035 if not simple else 0.05)
    d.ellipse([sx - r, sy - r, sx + r, sy + r], fill=(255, 196, 0), outline=(255, 255, 255), width=max(1, int(S * 0.008)))

    return img.resize((size, size), Image.LANCZOS)


def main():
    os.makedirs(OUT, exist_ok=True)
    sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
    frames = {s: draw(s, simple=s <= 32) for s in sizes}
    draw(1024, simple=False).save(os.path.join(OUT, "app-1024.png"))
    frames[256].save(os.path.join(OUT, "app.png"))
    frames[256].save(os.path.join(OUT, "app.ico"), sizes=[(s, s) for s in sizes], append_images=[frames[s] for s in sizes if s != 256])
    # A preview of every size side by side, for checking by eye.
    sheet = Image.new("RGBA", (sum(sizes) + 10 * len(sizes) + 10, 276), (236, 238, 242, 255))
    x = 10
    for s in sizes:
        sheet.alpha_composite(frames[s], (x, 10 + (256 - s)))
        x += s + 10
    sheet.save(os.path.join(OUT, "preview.png"))
    print("icon written to", os.path.normpath(OUT))


if __name__ == "__main__":
    main()
