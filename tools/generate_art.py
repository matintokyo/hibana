#!/usr/bin/env python3
"""Generate Hibana's sprite set. Deterministic; re-run from the repo root.

    python3 tools/generate_art.py

Writes the sprites the Rust build embeds (assets/sprites) and the page
icons (repository root). The stone and arch are baked once per act palette.
"""

from __future__ import annotations

import math
import os
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[1]
SPRITE = ROOT / "assets" / "sprites"
PREVIEW = ROOT / "tools" / "preview"
SITE = ROOT

PIX_X = 64
PIX_Z = 40
TILE_W = PIX_X * 8  # 512, authored at 4x a radius-1 stone
TILE_H = PIX_Z * 8  # 320


def clamp(v: float, a: float = 0.0, b: float = 1.0) -> float:
    return a if v < a else b if v > b else v


def smoothstep(e0: float, e1: float, x: float) -> float:
    if e0 == e1:
        return 0.0 if x < e0 else 1.0
    t = clamp((x - e0) / (e1 - e0))
    return t * t * (3.0 - 2.0 * t)


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def lerp3(a, b, t):
    return tuple(lerp(a[i], b[i], t) for i in range(3))


def hash2(x: int, y: int) -> float:
    n = (x * 374761393 + y * 668265263) & 0xFFFFFFFF
    n = (n ^ (n >> 13)) * 1274126177 & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def save(img: Image.Image, name: str) -> None:
    SPRITE.mkdir(parents=True, exist_ok=True)
    img.save(SPRITE / name, "PNG", optimize=True)
    print(f"  {name:18} {img.size[0]}x{img.size[1]}")


def make_tile() -> Image.Image:
    w, h = TILE_W, TILE_H
    pix_u = 2.0 / w
    pix_v = 2.0 / h
    aa = max(pix_u, pix_v) * 1.35
    buf = []
    for y in range(h):
        v = ((y + 0.5) / h) * 2.0 - 1.0  # -1 top, +1 bottom
        row_noise = hash2(0, y)
        for x in range(w):
            u = ((x + 0.5) / w) * 2.0 - 1.0
            d = abs(u) + abs(v)
            if d >= 1.0 + aa:
                buf.append((0, 0, 0, 0))
                continue
            cov = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, d)
            top = clamp(0.5 - v * 0.5)
            n = hash2(x // 2, y // 2)
            brush = 0.5 + 0.5 * math.sin(u * 9.0 + row_noise * 4.0)
            light = 0.05 + 0.95 * (top ** 0.72)
            light *= 1.0 - 0.42 * smoothstep(0.15, 0.95, d)
            light *= 1.0 - 0.10 * abs(u)
            light *= 0.94 + 0.06 * n
            light *= 0.97 + 0.03 * brush
            # Top facet, like a lacquered plane catching the moon.
            if v < -0.02 and d < 0.86:
                facet = smoothstep(0.05, -0.62, v) * (1.0 - smoothstep(0.55, 0.86, d))
                light = min(1.0, light + 0.22 * facet)
            # Soft lower belly so the stone has thickness.
            light *= 1.0 - 0.28 * smoothstep(0.35, 1.0, v) * smoothstep(0.2, 0.8, d)
            lip = smoothstep(0.905, 0.985, d)
            light = lerp(light, 0.015, lip)

            rim = smoothstep(0.74, 0.90, d) * (1.0 - smoothstep(0.945, 0.995, d))
            rim *= 0.42 + 0.58 * (top ** 0.65)
            # Thin inlay, brighter toward the moon.
            inlay = math.exp(-((d - 0.60) ** 2) / 0.00028)
            inlay *= 0.22 + 0.35 * top
            rim = clamp(rim + inlay * 0.45)

            spec = math.exp(-((u - 0.06) ** 2) / 0.16 - ((v + 0.46) ** 2) / 0.040)
            spec += 0.55 * math.exp(-((u + 0.20) ** 2) / 0.030 - ((v + 0.30) ** 2) / 0.014)
            spec *= 1.0 - smoothstep(0.62, 0.95, d)
            spec = clamp(spec)

            buf.append(
                (
                    int(clamp(light) * 255 + 0.5),
                    int(clamp(rim) * 255 + 0.5),
                    int(clamp(spec) * 255 + 0.5),
                    int(clamp(cov) * 255 + 0.5),
                )
            )
    img = Image.new("RGBA", (w, h))
    img.putdata(buf)
    return img


def _radial(draw_px, w, h, cx, cy, radius, rgba, power=1.6, add=True):
    r2 = radius * radius
    x0 = max(0, int(cx - radius))
    x1 = min(w, int(cx + radius) + 1)
    y0 = max(0, int(cy - radius))
    y1 = min(h, int(cy + radius) + 1)
    for y in range(y0, y1):
        dy = y + 0.5 - cy
        for x in range(x0, x1):
            dx = x + 0.5 - cx
            d2 = dx * dx + dy * dy
            if d2 >= r2:
                continue
            t = (1.0 - math.sqrt(d2) / radius) ** power
            src = (rgba[0], rgba[1], rgba[2], rgba[3] * t)
            i = y * w + x
            dst = draw_px[i]
            if add:
                a = src[3]
                draw_px[i] = tuple(
                    clamp(dst[c] + src[c] * a, 0, 1) for c in range(3)
                ) + (clamp(dst[3] + a * (1.0 - dst[3]), 0, 1),)
            else:
                a = src[3]
                out_a = a + dst[3] * (1 - a)
                if out_a <= 0:
                    draw_px[i] = (0, 0, 0, 0)
                else:
                    draw_px[i] = tuple(
                        (src[c] * a + dst[c] * dst[3] * (1 - a)) / out_a for c in range(3)
                    ) + (out_a,)


def _to_image(px, w, h) -> Image.Image:
    img = Image.new("RGBA", (w, h))
    img.putdata(
        [
            (
                int(clamp(p[0]) * 255 + 0.5),
                int(clamp(p[1]) * 255 + 0.5),
                int(clamp(p[2]) * 255 + 0.5),
                int(clamp(p[3]) * 255 + 0.5),
            )
            for p in px
        ]
    )
    return img


def make_glow(size=256, power=2.15) -> Image.Image:
    w = h = size
    px = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    _radial(px, w, h, w / 2, h / 2, w * 0.48, (1, 1, 1, 1), power=power)
    return _to_image(px, w, h)


def make_spark() -> Image.Image:
    w = h = 256
    px = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    cx = cy = w / 2.0
    _radial(px, w, h, cx, cy, 122, (1.0, 0.36, 0.12, 0.22), power=1.05)
    _radial(px, w, h, cx, cy, 70, (1.0, 0.52, 0.20, 0.72), power=1.3)
    _radial(px, w, h, cx, cy, 34, (1.0, 0.80, 0.52, 1.0), power=1.4)
    _radial(px, w, h, cx, cy, 13, (1.0, 0.98, 0.94, 1.0), power=1.05)
    img = _to_image(px, w, h)
    rays = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(rays)

    def ray(angle: float, length: float, width: float, alpha: int) -> None:
        a = math.radians(angle)
        tip = (cx + math.cos(a) * length, cy + math.sin(a) * length)
        pxn, pyn = -math.sin(a), math.cos(a)
        draw.polygon(
            [tip, (cx + pxn * width, cy + pyn * width), (cx - pxn * width, cy - pyn * width)],
            fill=(255, 246, 232, alpha),
        )

    for ang in (-90, 0, 90, 180):
        ray(ang, 70, 3.4, 130)
    for ang in (45, 135, 225, 315):
        ray(ang, 40, 2.4, 80)
    rays = rays.filter(ImageFilter.GaussianBlur(radius=1.25))
    return Image.alpha_composite(img, rays)


def make_gem() -> Image.Image:
    """A lacquer crystal in white and warm gray, so a tint can turn it any color."""
    w = h = 192
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = w / 2, h / 2 + 2
    halo = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    hp = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    _radial(hp, w, h, cx, cy - 6, 78, (1.0, 0.96, 0.90, 0.62), power=1.7)
    halo = _to_image(hp, w, h)
    body = [
        (cx, 14),
        (cx + 40, cy - 10),
        (cx + 26, cy + 52),
        (cx, cy + 76),
        (cx - 26, cy + 52),
        (cx - 40, cy - 10),
    ]
    d.polygon(body, fill=(236, 228, 214, 238))
    d.polygon([(cx, 14), (cx + 40, cy - 10), (cx, cy + 4), (cx - 40, cy - 10)], fill=(255, 252, 246, 250))
    d.polygon([(cx, cy + 4), (cx + 40, cy - 10), (cx + 26, cy + 52), (cx, cy + 76)], fill=(186, 170, 148, 230))
    d.polygon([(cx, cy + 4), (cx - 40, cy - 10), (cx - 26, cy + 52), (cx, cy + 76)], fill=(214, 204, 186, 220))
    d.polygon([(cx, cy + 8), (cx - 12, cy + 28), (cx, cy + 70)], fill=(255, 250, 242, 170))
    d.line([(cx, 20), (cx, cy + 68)], fill=(255, 252, 246, 180), width=2)
    img = Image.alpha_composite(halo, img)
    return img.filter(ImageFilter.GaussianBlur(radius=0.3))


def tile_uv():
    """The stone tile's own coordinates: u and v from -1 to 1, and its diamond
    distance d (|u| + |v|), so overlays line up with the stone exactly."""
    import numpy as np

    yy, xx = np.mgrid[0:TILE_H, 0:TILE_W].astype(np.float32)
    u = (xx + 0.5) / TILE_W * 2 - 1
    v = (yy + 0.5) / TILE_H * 2 - 1
    return u, v, np.abs(u) + np.abs(v)


def rgba(rgb, alpha) -> Image.Image:
    import numpy as np

    data = np.dstack([np.clip(rgb, 0, 1), np.clip(alpha, 0, 1)])
    return Image.fromarray((data * 255 + 0.5).astype(np.uint8), "RGBA")


def make_stone_rim() -> Image.Image:
    """The stone's bright edge band as a white mask, the same band the stone
    tile draws, so the game can make a stone's edge glow in any color."""
    import numpy as np

    _, _, d = tile_uv()

    def sm(e0, e1, x):
        t = np.clip((x - e0) / (e1 - e0), 0, 1)
        return t * t * (3 - 2 * t)

    rim = sm(0.74, 0.90, d) * (1.0 - sm(0.945, 0.995, d))
    white = np.ones(d.shape + (3,), np.float32)
    return rgba(white, rim)


def make_tether_face() -> Image.Image:
    """The face of a Tether stone, laid inside the stone's edge: dark smoked
    glass with a fine engraved grid that follows the stone's sides."""
    import numpy as np

    u, v, d = tile_uv()
    inside = np.clip((0.73 - d) / 0.03, 0, 1)
    a = (u + v) * 7.0
    b = (u - v) * 7.0
    grid = np.maximum(np.exp(-((a - np.round(a)) / 0.035) ** 2), np.exp(-((b - np.round(b)) / 0.035) ** 2))
    top = np.clip(0.5 - v * 0.5, 0, 1)
    base = 0.06 + 0.06 * top
    value = base + 0.10 * grid * (0.5 + 0.5 * top)
    rgb = np.dstack([value * 0.86, value * 0.95, value * 1.12])
    return rgba(rgb, inside * 0.92)


def make_bomb() -> tuple[Image.Image, Image.Image]:
    """A Rift: a plate of dark glass set inside a stone's edge, filled by a
    mine's face: a trigger light in a seam, inside a ring of angled warning
    stripes, with a fine glowing line along the plate's edge.

    Two pictures in the stone's plane: the cuts, dark with lit edges, and the
    magma's light, white with its strength in alpha, which the game adds in
    its own color (red while armed, green once hopped). Authored top-down on
    a square, then squashed to the stone tile's size.
    """
    import numpy as np

    S = 1024
    c = S / 2
    yy, xx = np.mgrid[0:S, 0:S].astype(np.float32)
    r = np.sqrt((xx - c) ** 2 + (yy - c) ** 2) / c
    diamond = (np.abs(xx - c) + np.abs(yy - c)) / c
    ang = np.arctan2(yy - c, xx - c)

    def blur(a: np.ndarray, radius: float) -> np.ndarray:
        img = Image.fromarray(np.clip(a * 255, 0, 255).astype(np.uint8))
        return np.asarray(img.filter(ImageFilter.GaussianBlur(radius)), np.float32) / 255

    def ramp(x: np.ndarray, a: float, b: float) -> np.ndarray:
        return np.clip((x - a) / (b - a), 0, 1)

    # The stone's face inside its edge reaches about half the square's width.
    band = ramp(r, 0.335, 0.350) * ramp(0.500 - r, 0.0, 0.015)
    stripes = band * ramp(np.cos(ang * 16 + (r - 0.42) * 30), 0.2, 0.45)
    seam = ramp(r, 0.205, 0.220) * ramp(0.270 - r, 0.0, 0.015)
    trigger = ramp(0.210 - r, 0.0, 0.02)
    # The plate sits inside the stone's edge band, with a bevel.
    plate = ramp(0.73 - diamond, 0.0, 0.035)

    # Relief: the stripes and seam are cut in; the trigger is a raised cap.
    height = plate * 1.0 + trigger * 0.8 - seam * 0.6 - stripes * 0.35
    hy, hx = np.gradient(blur(np.clip(height / 2 + 0.5, 0, 1), 1.2) * 2 * 90.0)
    lx, ly, lz = -0.55, -0.62, 0.56
    lit = (-hx * lx - hy * ly + lz) / np.sqrt(hx * hx + hy * hy + 1.0) / lz
    lit = np.clip(lit, 0.2, 1.9)
    sheen = np.exp(-(((xx - c) / c + (yy - c) / c + 0.45) / 0.30) ** 2) * 0.10
    glass = (0.13 + 0.05 * (1 - r) + sheen) * lit
    value = glass * (1 - trigger) + 0.26 * trigger * lit
    value = value * (1.0 - 0.7 * seam) * (1.0 - 0.5 * stripes)
    alpha = plate * 0.97
    rgb = np.dstack([value * 0.94, value * 0.96, value * 1.04])
    cuts_img = rgba(rgb, alpha)

    light = np.exp(-(r / 0.09) ** 2)
    glow = seam * 1.0 + stripes * 0.85 + light * 1.0 + blur(light, 26) * 0.6
    glow += blur(stripes, 10) * 0.35
    glow += np.exp(-((diamond - 0.685) / 0.004) ** 2) * 0.35
    glow *= plate
    white = np.ones((S, S, 3), np.float32)
    glow_img = rgba(white, glow)
    size = (TILE_W, TILE_H)
    return cuts_img.resize(size, Image.Resampling.LANCZOS), glow_img.resize(size, Image.Resampling.LANCZOS)


def make_lantern(lit: bool, cap: str = "glass") -> Image.Image:
    """A modern lantern: four white boards around an open frame, a slate cap,
    a thin wooden base, and a warm light inside.

    Drawn in the game's own view of the ground (64 px across, 40 px deep and
    50 px up per stone unit), corner first like the stones, at 4x.
    The footprint's center is the middle of the picture's width, at FOOT_Y.
    """
    k = 4
    w, h = 72 * k, 128 * k
    cx, foot = w / 2, h - 22 * k
    a = 0.46  # half the footprint's diagonal, in stone units

    def P(x, z, y):
        return (cx + x * 64 * k, foot - z * 40 * k - y * 50 * k)

    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    L, F, R, B = (-a, 0.0), (0.0, -a), (a, 0.0), (0.0, a)

    def lerp2(p, q, t):
        return (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)

    def quad(p, q, y0, y1, col, inset=0.0):
        p = (p[0] * (1 - inset), p[1] * (1 - inset))
        q = (q[0] * (1 - inset), q[1] * (1 - inset))
        d.polygon([P(*p, y0), P(*q, y0), P(*q, y1), P(*p, y1)], fill=col)

    def slab(scale, y0, y1, top, left, right):
        l, f, r, b = [(x * scale, z * scale) for x, z in (L, F, R, B)]
        quad(l, f, y0, y1, left)
        quad(f, r, y0, y1, right)
        d.polygon([P(*l, y1), P(*f, y1), P(*r, y1), P(*b, y1)], fill=top)

    base0, base1, top0, cap1 = 0.0, 0.10, 1.62, 1.76
    warm = lit
    inner = (255, 222, 160, 255) if warm else (122, 132, 150, 255)
    inner_hi = (255, 240, 204, 255) if warm else (140, 150, 168, 255)
    board_l = (226, 224, 220, 255) if warm else (150, 158, 172, 255)
    board_r = (246, 244, 238, 255) if warm else (176, 184, 198, 255)
    edge = (255, 214, 140, 255) if warm else (112, 122, 140, 255)
    slots = ((0.0, 0.32), (0.68, 1.0))

    # The far boards, seen from inside through the open slots.
    for p, q in ((L, B), (B, R)):
        for t0, t1 in ((0.0, 0.44), (0.56, 1.0)):
            quad(lerp2(p, q, t0), lerp2(p, q, t1), base1, top0, inner)
            quad(lerp2(p, q, t0), lerp2(p, q, t1), base1, base1 + 0.55, inner_hi)
    # The base, with a pool of light on it.
    slab(1.04, base0, base1, (170, 146, 116, 255) if warm else (104, 98, 96, 255),
         (128, 104, 80, 255) if warm else (78, 74, 76, 255), (150, 124, 96, 255) if warm else (90, 86, 88, 255))
    if warm:
        pool = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        pp = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
        bx, by = P(0.0, 0.0, base1)
        _radial(pp, w, h, bx, by, 30 * k, (1.0, 0.93, 0.74, 0.95), power=1.6)
        pool = _to_image(pp, w, h)
        img.alpha_composite(pool)
        d = ImageDraw.Draw(img)
    if warm:
        # The light inside, between the boards.
        glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        gd = ImageDraw.Draw(glow)
        gd.polygon([P(*L, base1), P(*F, base1), P(*R, base1), P(*R, top0), P(*B, top0), P(*L, top0)], fill=(255, 214, 150, 110))
        img.alpha_composite(glow)
        d = ImageDraw.Draw(img)
    # The near boards, their inner edges lit.
    for p, q, col in ((L, F, board_l), (F, R, board_r)):
        for t0, t1 in slots:
            quad(lerp2(p, q, t0), lerp2(p, q, t1), base1, top0, col)
        for t in (0.32, 0.68):
            e = lerp2(p, q, t)
            quad(e, (e[0] * 0.86, e[1] * 0.86), base1, top0, edge)
    # The cap, a small box on it, and a handle. The cap is slate, silver,
    # or frosted glass, which the light inside shines through once lit.
    if cap == "silver":
        caps = ((206, 210, 218, 255), (138, 142, 152, 255), (168, 172, 182, 255))
        box = ((228, 230, 236, 255), (150, 154, 164, 255), (182, 186, 196, 255))
    elif cap == "glass":
        if warm:
            caps = ((255, 238, 204, 235), (236, 196, 138, 225), (248, 216, 164, 225))
            box = ((255, 246, 224, 235), (240, 206, 150, 225), (250, 224, 178, 225))
        else:
            caps = ((214, 226, 238, 215), (150, 166, 186, 200), (176, 192, 210, 200))
            box = ((226, 236, 246, 215), (160, 176, 196, 200), (186, 200, 218, 200))
    else:
        caps = ((92, 96, 104, 255), (52, 54, 60, 255), (66, 68, 76, 255))
        box = ((64, 66, 74, 255), (34, 36, 40, 255), (44, 46, 52, 255))
    slab(1.08, top0, cap1, *caps)
    slab(0.52, cap1, cap1 + 0.08, *box)
    if cap == "silver":
        # A bright line where the cap's top meets its front faces.
        d.line([P(-0.46 * 1.08, 0.0, cap1), P(0.0, -0.46 * 1.08, cap1), P(0.46 * 1.08, 0.0, cap1)], fill=(246, 248, 252, 255), width=int(1.4 * k))
    # The handle lies flat along the cap's near left edge.
    h0 = lerp2(L, F, 0.22)
    h1 = lerp2(L, F, 0.78)
    d.line([P(h0[0] * 0.86, h0[1] * 0.86, cap1 + 0.02), P(h1[0] * 0.86, h1[1] * 0.86, cap1 + 0.02)], fill=(214, 216, 220, 255), width=int(2.4 * k))
    return img.resize((w // k, h // k), Image.Resampling.LANCZOS)


def make_moon() -> Image.Image:
    """A full moon of rock: bright-rimmed craters, rays from a young crater,
    and ridged mountain ranges with relief lit from the upper left, their
    shadows a soft blue. The far side fades into the sky and the rim is
    soft. Square, so it is round on any screen."""
    import numpy as np

    n = 1024
    rng = np.random.default_rng(29)
    yy, xx = np.mgrid[0:n, 0:n].astype(np.float32)
    u = (xx - n / 2 + 0.5) / (n / 2 - 4)
    v = (yy - n / 2 + 0.5) / (n / 2 - 4)
    r = np.sqrt(u * u + v * v)

    def noise(cells: int, seed: int, X=None, Y=None) -> np.ndarray:
        X = xx / n if X is None else X
        Y = yy / n if Y is None else Y
        g = np.random.default_rng(seed).random((cells + 3, cells + 3)).astype(np.float32)
        fx, fy = np.clip(X, 0, 0.999) * cells, np.clip(Y, 0, 0.999) * cells
        ix, iy = fx.astype(int), fy.astype(int)
        tx, ty = fx - ix, fy - iy
        tx = tx * tx * tx * (tx * (tx * 6 - 15) + 10)
        ty = ty * ty * ty * (ty * (ty * 6 - 15) + 10)
        top = g[iy, ix] * (1 - tx) + g[iy, ix + 1] * tx
        bottom = g[iy + 1, ix] * (1 - tx) + g[iy + 1, ix + 1] * tx
        return top * (1 - ty) + bottom * ty

    def fbm(base: int, seed: int, octaves: int, X=None, Y=None, ridged=False) -> np.ndarray:
        out = np.zeros((n, n), np.float32)
        amp, total = 1.0, 0.0
        for o in range(octaves):
            layer = noise(base * 2 ** o, seed + o, X, Y)
            if ridged:
                layer = 1.0 - np.abs(layer * 2 - 1)
                layer = layer * layer
            out += amp * layer
            total += amp
            amp *= 0.55
        return out / total

    def blur(a: np.ndarray, radius: float) -> np.ndarray:
        img = Image.fromarray(np.clip(a * 255, 0, 255).astype(np.uint8))
        return np.asarray(img.filter(ImageFilter.GaussianBlur(radius)), np.float32) / 255

    speckle = blur(rng.random((n, n)).astype(np.float32), 1.2)
    albedo = 0.80 + 0.10 * (fbm(24, 3, 4) - 0.5) + 0.10 * (speckle - 0.5)

    # Mountain ranges where the old seas were, with ridges that wander.
    ranges = blur(np.clip((fbm(3, 11, 6) - 0.47) / 0.12, 0, 1), 16)
    wx = xx / n + 0.06 * (fbm(4, 41, 3) - 0.5)
    wy = yy / n + 0.06 * (fbm(4, 43, 3) - 0.5)
    height = ranges * (0.35 + fbm(10, 51, 5, wx, wy, ridged=True)) * 1.6
    albedo *= 1.0 - 0.10 * ranges

    # Craters: a bowl with a raised rim, and a bright ring.
    for _ in range(420):
        cx, cy = rng.uniform(-1, 1, 2)
        if cx * cx + cy * cy > 1.0:
            continue
        rad = min(0.012 / rng.uniform(0.08, 1.0) ** 0.9, 0.09)
        px, py = int((cx + 1) * n / 2), int((cy + 1) * n / 2)
        reach = int(rad * n / 2 * 1.6) + 2
        y0, y1 = max(py - reach, 0), min(py + reach, n)
        x0, x1 = max(px - reach, 0), min(px + reach, n)
        du = u[y0:y1, x0:x1] - cx
        dv = v[y0:y1, x0:x1] - cy
        d = np.sqrt(du * du + dv * dv) / rad
        bowl = np.clip(1.0 - d * d, 0, 1)
        rim = np.exp(-((d - 1.0) / 0.16) ** 2)
        height[y0:y1, x0:x1] += rad * 9.0 * (0.45 * rim - bowl)
        albedo[y0:y1, x0:x1] *= 1.0 - 0.08 * bowl
        albedo[y0:y1, x0:x1] += 0.08 * rim

    # A young crater with bright rays, low on the face.
    du, dv = u - 0.18, v - 0.56
    dist = np.sqrt(du * du + dv * dv)
    ang = np.arctan2(dv, du)
    rays = np.zeros((n, n), np.float32)
    for a in rng.uniform(-np.pi, np.pi, 24):
        width = rng.uniform(0.015, 0.045)
        length = rng.uniform(0.4, 1.1)
        delta = np.angle(np.exp(1j * (ang - a)))
        rays += np.exp(-(delta / width) ** 2) * np.clip(1 - dist / length, 0, 1)
    albedo += 0.08 * np.clip(rays, 0, 1) * (dist > 0.03)
    albedo += 0.18 * np.exp(-(dist / 0.022) ** 2)

    # Relief, lit from the upper left. Shadows lean blue, not black.
    hy, hx = np.gradient(height * n * 0.02)
    light = np.array([-0.55, -0.62, 0.56], np.float32)
    light /= np.linalg.norm(light)
    norm = np.sqrt(hx * hx + hy * hy + 1.0)
    lit = (-hx * light[0] - hy * light[1] + light[2]) / norm / light[2]
    lit = np.clip(lit, 0.25, 1.6)
    land = np.array([0.96, 0.97, 1.0], np.float32)
    shadow = np.array([0.70, 0.78, 0.94], np.float32)
    dark = np.clip(1.0 - lit, 0, 1)[..., None]
    color = land * (1 - dark) + shadow * dark
    limb = np.sqrt(np.clip(1.0 - r * r, 0, 1))
    shade = albedo * (0.84 + 0.16 * limb ** 0.6) * (0.55 + 0.45 * lit)

    # The far side fades softly into the sky.
    side = u * -0.6 + v * -0.8
    phase = np.clip((side + 0.80) / 1.10, 0, 1)
    phase = phase * phase * (3 - 2 * phase)
    rgb = np.clip(shade[..., None] * color * 1.22 * (0.35 + 0.65 * phase[..., None]), 0, 1)
    edge = np.clip((1.0 - r) / 0.07, 0, 1)
    alpha = edge * edge * (3 - 2 * edge) * (0.10 + 0.90 * phase)
    img = np.dstack([rgb, alpha[..., None]])
    out = Image.fromarray((img * 255 + 0.5).astype(np.uint8), "RGBA")
    return out.resize((320, 320), Image.Resampling.LANCZOS)


def make_vignette() -> Image.Image:
    """Black that thickens toward the edges, clear in the middle. The game
    lays it over the sky and hills, centered on the spark, as the dark
    comes in between lanterns."""
    import numpy as np

    n = 256
    yy, xx = np.mgrid[0:n, 0:n].astype(np.float32)
    r = np.sqrt(((xx + 0.5) / n * 2 - 1) ** 2 + ((yy + 0.5) / n * 2 - 1) ** 2)
    t = np.clip((r - 0.30) / 0.65, 0, 1)
    alpha = t * t * (3 - 2 * t)
    black = np.zeros((n, n, 3), np.float32)
    data = np.dstack([black, alpha])
    return Image.fromarray((data * 255 + 0.5).astype(np.uint8), "RGBA")


def make_mote() -> Image.Image:
    w = h = 64
    px = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    _radial(px, w, h, w / 2, h / 2, 8, (1, 1, 1, 1), power=1.0)
    _radial(px, w, h, w / 2, h / 2, 22, (1, 0.9, 0.75, 0.55), power=2.4)
    img = _to_image(px, w, h)
    d = ImageDraw.Draw(img)
    c = w // 2
    d.line((c, 4, c, h - 4), fill=(255, 250, 240, 200), width=1)
    d.line((4, c, w - 4, c), fill=(255, 250, 240, 180), width=1)
    return img


def make_ring() -> Image.Image:
    w = h = 256
    px = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    cx = cy = w / 2
    outer = 112
    inner = 86
    for y in range(h):
        for x in range(w):
            dx = x + 0.5 - cx
            dy = y + 0.5 - cy
            dist = math.hypot(dx, dy)
            outer_a = 1.0 - smoothstep(outer - 2, outer + 8, dist)
            inner_a = smoothstep(inner - 10, inner + 2, dist)
            a = outer_a * inner_a
            # Hotter on the upper arc.
            a *= 0.75 + 0.25 * clamp(0.5 - dy / outer)
            px[y * w + x] = (1.0, 0.96, 0.90, a)
    return _to_image(px, w, h)


def make_shadow() -> Image.Image:
    w, h = 384, 160
    px = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    _radial(px, w, h, w / 2, h / 2, w * 0.46, (0, 0, 0, 0.55), power=1.35)
    # Squash visually by clearing top and bottom a little via the ellipse math.
    img = _to_image(px, w, h)
    return img


def make_ridge(width: int, height: int, seed: int, jagged: float, base: float) -> Image.Image:
    # Drawn wider than the tile, then cropped, so the blur doesn't eat the
    # edges and the silhouette still repeats.
    pad = 64
    blur = 2.6 if jagged <= 1.0 else 1.3

    def y_at(x: float) -> float:
        u = (x / float(width)) * math.tau
        y = height * base
        y += math.sin(u * 2.0 + seed) * height * 0.16
        y += math.sin(u * 5.0 + seed * 1.3) * height * 0.07 * jagged
        y += math.sin(u * 9.0 + seed * 0.4) * height * 0.03 * jagged
        return y

    canvas_w = width + pad * 2
    pts = []
    for x in range(-pad - 4, width + pad + 5, 2):
        pts.append((x + pad, int(clamp(y_at(x), 6, height - 6))))
    poly = [(0, height), *pts, (canvas_w, height)]
    img = Image.new("RGBA", (canvas_w, height), (0, 0, 0, 0))
    ImageDraw.Draw(img).polygon(poly, fill=(255, 255, 255, 255))
    img = img.filter(ImageFilter.GaussianBlur(radius=blur))
    return img.crop((pad, 0, pad + width, height))


def make_mist() -> Image.Image:
    w, h = 1024, 256
    px = []
    for y in range(h):
        v = (y + 0.5) / h
        band = math.sin(v * math.pi) ** 1.4
        for x in range(w):
            u = (x + 0.5) / w
            n = hash2(x // 3, y // 3)
            a = band * (0.35 + 0.65 * n) * (0.65 + 0.35 * math.sin(u * math.pi))
            a *= 0.55
            px.append((255, 255, 255, int(clamp(a) * 255)))
    img = Image.new("RGBA", (w, h))
    img.putdata(px)
    return img.filter(ImageFilter.GaussianBlur(radius=6))


def make_kanji() -> Image.Image:
    candidates = [
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    ]
    font_path = next(p for p in candidates if os.path.exists(p))
    font = ImageFont.truetype(font_path, 96)
    text = "火花"
    probe = Image.new("L", (8, 8))
    bbox = ImageDraw.Draw(probe).textbbox((0, 0), text, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    pad_x, pad_y = 24, 18
    img = Image.new("RGBA", (tw + pad_x * 2, th + pad_y * 2), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.text((pad_x - bbox[0], pad_y - bbox[1]), text, font=font, fill=(246, 236, 214, 255))
    return img


def make_icon(tile: Image.Image) -> Image.Image:
    w = h = 256
    img = Image.new("RGBA", (w, h), (0, 0, 0, 255))
    px = img.load()
    for y in range(h):
        t = y / h
        col = lerp3((11, 18, 36), (7, 8, 14), t)
        for x in range(w):
            px[x, y] = (int(col[0]), int(col[1]), int(col[2]), 255)
    # Moon.
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gp = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    _radial(gp, w, h, 176, 78, 90, (0.95, 0.9, 0.82, 0.35), power=1.6)
    _radial(gp, w, h, 176, 78, 28, (0.98, 0.95, 0.90, 1.0), power=1.8)
    glow = _to_image(gp, w, h)
    img = Image.alpha_composite(img, glow)
    stone = composite_tile_fast(tile, (16, 22, 40), (86, 110, 156), (240, 216, 164))
    stone = stone.resize((150, 94), Image.Resampling.LANCZOS)
    img.alpha_composite(stone, (53, 96))
    spark = make_spark().resize((72, 72), Image.Resampling.LANCZOS)
    img.alpha_composite(spark, (92, 78))
    # Rounded mask.
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, w - 1, h - 1), radius=48, fill=255)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    out.paste(img, mask=mask)
    return out


def composite_tile_fast(tile: Image.Image, lo, hi, edge) -> Image.Image:
    w, h = tile.size
    src = list(tile.getdata())
    buf = []
    for r, g, b, a in src:
        if a == 0:
            buf.append((0, 0, 0, 0))
            continue
        rf, gf, bf, af = r / 255.0, g / 255.0, b / 255.0, a / 255.0
        body = lerp3(lo, hi, rf)
        mixed = lerp3(body, edge, clamp(gf))
        col = (
            clamp(mixed[0] + 255.0 * bf, 0, 255),
            clamp(mixed[1] + 250.0 * bf, 0, 255),
            clamp(mixed[2] + 236.0 * bf, 0, 255),
        )
        buf.append((int(col[0] + 0.5), int(col[1] + 0.5), int(col[2] + 0.5), int(af * 255 + 0.5)))
    img = Image.new("RGBA", (w, h))
    img.putdata(buf)
    return img


PALETTES = {
    "night": dict(lo=(14, 20, 38), hi=(92, 118, 168), edge=(240, 214, 156),
                  sky0=(10, 16, 34), sky1=(6, 7, 12), moon=(244, 238, 226), glow=(120, 150, 214)),
    "tide": dict(lo=(10, 28, 34), hi=(64, 140, 146), edge=(186, 244, 230),
                 sky0=(6, 22, 32), sky1=(4, 10, 14), moon=(214, 244, 238), glow=(80, 200, 196)),
    "storm": dict(lo=(22, 14, 40), hi=(122, 86, 168), edge=(230, 200, 255),
                  sky0=(18, 10, 32), sky1=(8, 6, 14), moon=(236, 220, 255), glow=(170, 120, 230)),
    "ember": dict(lo=(36, 14, 16), hi=(150, 64, 48), edge=(255, 186, 140),
                  sky0=(32, 12, 14), sky1=(10, 6, 8), moon=(255, 214, 186), glow=(255, 120, 70)),
}


def paint_sky(w, h, pal) -> Image.Image:
    img = Image.new("RGBA", (w, h))
    px = img.load()
    for y in range(h):
        t = y / max(1, h - 1)
        t = t * t * (3 - 2 * t)
        col = lerp3(pal["sky0"], pal["sky1"], t)
        for x in range(w):
            px[x, y] = (int(col[0]), int(col[1]), int(col[2]), 255)
    glow = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    _radial(glow, w, h, w * 0.74, h * 0.16, w * 0.42, (*(c / 255 for c in pal["glow"]), 0.40), power=1.5)
    _radial(glow, w, h, w * 0.74, h * 0.16, w * 0.055, (*(c / 255 for c in pal["moon"]), 1.0), power=1.6)
    # Vignette multiplied after composite.
    sky = Image.alpha_composite(img, _to_image(glow, w, h))
    vig = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    vp = vig.load()
    cx, cy = w * 0.5, h * 0.42
    for y in range(h):
        for x in range(w):
            dx = (x - cx) / (w * 0.62)
            dy = (y - cy) / (h * 0.72)
            d = math.sqrt(dx * dx + dy * dy)
            a = smoothstep(0.45, 1.25, d)
            vp[x, y] = (0, 0, 0, int(a * 150))
    return Image.alpha_composite(sky, vig)


def build_preview(tile: Image.Image, spark: Image.Image, gem: Image.Image, ring: Image.Image,
                  ridge_far: Image.Image, ridge_near: Image.Image, mist: Image.Image, kanji: Image.Image) -> None:
    PREVIEW.mkdir(parents=True, exist_ok=True)
    font_bold = ImageFont.truetype(str(ROOT / "assets" / "fonts" / "Inter-Bold.ttf"), 78)
    font_med = ImageFont.truetype(str(ROOT / "assets" / "fonts" / "Inter-Medium.ttf"), 22)
    font_small = ImageFont.truetype(str(ROOT / "assets" / "fonts" / "Inter-Medium.ttf"), 18)
    stones = {name: composite_tile_fast(tile, p["lo"], p["hi"], p["edge"]) for name, p in PALETTES.items()}

    def paste_stone(canvas, name, sx, sy, radius=1.12):
        stone = stones[name]
        dw = int(2 * PIX_X * radius)
        dh = int(2 * PIX_Z * radius)
        spr = stone.resize((dw, dh), Image.Resampling.LANCZOS)
        canvas.alpha_composite(spr, (int(sx - dw / 2), int(sy - dh / 2)))

    def project(x, z, cam_x, cam_z, anchor, zoom=1.0):
        return (
            (x - cam_x) * PIX_X * zoom + anchor[0],
            -(z - cam_z) * PIX_Z * zoom + anchor[1],
        )

    # A short scripted path: legs 3,3,2 then a turn.
    path = [(0, 0), (1, 1), (2, 2), (1, 3), (0, 4), (-1, 5), (0, 6), (1, 7), (0, 8), (-1, 9)]
    corners = {2, 5, 7}

    def scene(kind: str) -> Image.Image:
        w, h = 540, 960
        pal_name = {"title": "night", "play": "tide", "over": "storm"}[kind]
        pal = PALETTES[pal_name]
        canvas = paint_sky(w, h, pal)
        # Ridges.
        rf = ridge_far.resize((1200, 220), Image.Resampling.LANCZOS)
        tint = Image.new("RGBA", rf.size, (*pal["sky0"], 0))
        # Colorize white ridge by multiplying toward a dark color.
        colored = Image.new("RGBA", rf.size, (0, 0, 0, 0))
        rp = rf.getdata()
        col = tuple(max(0, c // 3) for c in pal["sky0"])
        colored.putdata([(col[0], col[1], col[2], a) for _, _, _, a in rp])
        canvas.alpha_composite(colored, (-80, 560))
        rn = ridge_near.resize((1200, 260), Image.Resampling.LANCZOS)
        coln = tuple(max(0, int(c * 0.45)) for c in pal["sky1"])
        near = Image.new("RGBA", rn.size, (0, 0, 0, 0))
        near.putdata([(coln[0], coln[1], coln[2], a) for _, _, _, a in rn.getdata()])
        canvas.alpha_composite(near, (-40, 640))
        ms = mist.resize((540, 140), Image.Resampling.LANCZOS)
        mist_t = Image.new("RGBA", ms.size, (0, 0, 0, 0))
        mist_t.putdata([(*pal["glow"], int(a * 0.35)) for _, _, _, a in ms.getdata()])
        canvas.alpha_composite(mist_t, (0, 600))

        anchor = (w * 0.5, h * 0.64)
        cam = (0.2, 1.2)
        zoom = 0.96
        order = sorted(range(len(path)), key=lambda i: path[i][1])
        for i in order:
            x, z = path[i]
            sx, sy = project(x, z, cam[0], cam[1], anchor, zoom)
            paste_stone(canvas, pal_name, sx, sy, 1.22 if i == 7 else 1.12)
            if i in (3, 8):
                g = gem.resize((40, 40), Image.Resampling.LANCZOS)
                canvas.alpha_composite(g, (int(sx - 20), int(sy - 36)))
        # Spark on the second stone.
        sx, sy = project(path[1][0], path[1][1], cam[0], cam[1], anchor, zoom)
        sp = spark.resize((78, 78), Image.Resampling.LANCZOS)
        canvas.alpha_composite(sp, (int(sx - 39), int(sy - 58)))
        if kind == "title":
            cx, cy = project(path[2][0], path[2][1], cam[0], cam[1], anchor, zoom)
            rg = ring.resize((86, 54), Image.Resampling.LANCZOS)
            canvas.alpha_composite(rg, (int(cx - 43), int(cy - 27)))

        draw = ImageDraw.Draw(canvas)
        if kind == "title":
            title = "HIBANA"
            # Manual tracking.
            size = 72
            f = ImageFont.truetype(str(ROOT / "assets" / "fonts" / "Inter-Bold.ttf"), size)
            gap = 8
            widths = []
            for ch in title:
                b = draw.textbbox((0, 0), ch, font=f)
                widths.append(b[2] - b[0])
            total = sum(widths) + gap * (len(title) - 1)
            x = (w - total) / 2
            y = 150
            for ch, cw in zip(title, widths):
                draw.text((x, y), ch, font=f, fill=(246, 241, 231, 255))
                x += cw + gap
            k = kanji.resize((kanji.size[0] // 2, kanji.size[1] // 2), Image.Resampling.LANCZOS)
            canvas.alpha_composite(k, (int((w - k.size[0]) / 2), 240))
            hint = "Tap to veer"
            hb = draw.textbbox((0, 0), hint, font=font_med)
            draw.text(((w - (hb[2] - hb[0])) / 2, h - 118), hint, font=font_med, fill=(246, 241, 231, 230))
        elif kind == "play":
            score = "24"
            f = font_bold
            b = draw.textbbox((0, 0), score, font=f)
            draw.text(((w - (b[2] - b[0])) / 2, 56), score, font=f, fill=(246, 241, 231, 255))
            sub = "BEST  61"
            sb = draw.textbbox((0, 0), sub, font=font_small)
            draw.text(((w - (sb[2] - sb[0])) / 2, 148), sub, font=font_small, fill=(190, 198, 214, 220))
            combo = "×3"
            cb = draw.textbbox((0, 0), combo, font=font_med)
            draw.text(((w - (cb[2] - cb[0])) / 2, 176), combo, font=font_med, fill=(240, 214, 156, 255))
        else:
            label = "NEW BEST"
            lb = draw.textbbox((0, 0), label, font=font_small)
            draw.text(((w - (lb[2] - lb[0])) / 2, 620), label, font=font_small, fill=(240, 214, 156, 255))
            f = ImageFont.truetype(str(ROOT / "assets" / "fonts" / "Inter-Bold.ttf"), 96)
            b = draw.textbbox((0, 0), "64", font=f)
            draw.text(((w - (b[2] - b[0])) / 2, 650), "64", font=f, fill=(246, 241, 231, 255))
            sub = "BEST  64    ·    9 PERFECT"
            sb = draw.textbbox((0, 0), sub, font=font_small)
            draw.text(((w - (sb[2] - sb[0])) / 2, 770), sub, font=font_small, fill=(190, 198, 214, 230))
            hint = "Tap to retry"
            hb = draw.textbbox((0, 0), hint, font=font_med)
            draw.text(((w - (hb[2] - hb[0])) / 2, h - 118), hint, font=font_med, fill=(246, 241, 231, 230))
        return canvas

    for kind in ("title", "play", "over"):
        img = scene(kind)
        img.save(PREVIEW / f"{kind}.png", "PNG")
        print(f"  preview {kind}")

    # Palette stones sheet.
    sheet = Image.new("RGBA", (TILE_W, TILE_H * 4), (8, 10, 16, 255))
    for i, name in enumerate(PALETTES):
        sheet.alpha_composite(stones[name], (0, i * TILE_H))
    sheet.save(PREVIEW / "stones.png", "PNG")
    print("  preview stones")


# Moon gate, authored so the stone center sits at STONE_X, STONE_Y.
# The game scales by ARCH_SCALE * stone_radius * zoom and pins that point
# on the stone. The numeral sits at NUMBER_X, NUMBER_Y.
ARCH_W = 880
ARCH_H = 720
ARCH_CX = 440.0
ARCH_RX = 252.0
ARCH_RY = 236.0
ARCH_CY = 392.0
ARCH_FOOT = 456.0
STONE_X = 440.0
STONE_Y = 448.0
NUMBER_X = 440.0
NUMBER_Y = 252.0
ARCH_SCALE = 0.295


_ARCH_CACHE = None


def _arch_fields():
    """Lighting channels for the gate, same packing as the stones."""
    global _ARCH_CACHE
    if _ARCH_CACHE is not None:
        return _ARCH_CACHE
    import numpy as np

    w, h = ARCH_W, ARCH_H
    dist = np.full((h, w), 1e6, np.float32)
    along = np.zeros((h, w), np.float32)
    inward = np.zeros((h, w), np.float32)
    reach = np.ones((h, w), np.float32)

    def stamp(px, py, hw, al, ix, iy):
        rad = hw + 2.2
        x0 = max(0, int(px - rad))
        x1 = min(w, int(px + rad) + 1)
        y0 = max(0, int(py - rad))
        y1 = min(h, int(py + rad) + 1)
        if x0 >= x1 or y0 >= y1:
            return
        xs = np.arange(x0, x1, dtype=np.float32) + 0.5
        ys = np.arange(y0, y1, dtype=np.float32) + 0.5
        gx, gy = np.meshgrid(xs, ys)
        d = np.hypot(gx - px, gy - py)
        sub_d = dist[y0:y1, x0:x1]
        closer = d < sub_d
        dist[y0:y1, x0:x1] = np.where(closer, d, sub_d)
        along[y0:y1, x0:x1] = np.where(closer, al, along[y0:y1, x0:x1])
        reach[y0:y1, x0:x1] = np.where(closer, hw, reach[y0:y1, x0:x1])
        # Positive toward the opening.
        signed = (gx - px) * ix + (gy - py) * iy
        inward[y0:y1, x0:x1] = np.where(closer, signed, inward[y0:y1, x0:x1])

    crown = ARCH_CY - ARCH_RY
    span = ARCH_FOOT - crown
    samples = 420
    for i in range(samples + 1):
        t = math.pi * i / samples
        px = ARCH_CX + ARCH_RX * math.cos(t)
        py = ARCH_CY - ARCH_RY * math.sin(t)
        al = (ARCH_FOOT - py) / span
        ivx = ARCH_CX - px
        ivy = (ARCH_CY - ARCH_RY * 0.08) - py
        norm = math.hypot(ivx, ivy) or 1.0
        # Thick enough that the lacquer still reads after the game scales it down.
        hw = 20.0 + 16.0 * (math.sin(t) ** 1.05)
        stamp(px, py, hw, al, ivx / norm, ivy / norm)

    for sgn in (-1.0, 1.0):
        spring_x = ARCH_CX + sgn * ARCH_RX
        foot_x = ARCH_CX + sgn * (ARCH_RX + 4.0)
        steps = 40
        for i in range(steps + 1):
            u = i / steps
            px = lerp(spring_x, foot_x, u)
            py = lerp(ARCH_CY, ARCH_FOOT - 10.0, u)
            al = (ARCH_FOOT - py) / span
            stamp(px, py, 18.0, al, -sgn, 0.0)
        # A short flat shoe, so the post stands on the stone instead of ending in a ball.
        foot_cx = foot_x
        foot_cy = ARCH_FOOT - 6.0
        for i in range(17):
            px = foot_cx + (i / 16.0 - 0.5) * 40.0
            stamp(px, foot_cy, 10.0, 0.04, 0.0, -1.0)

    al = np.clip(along, 0.0, 1.0)
    bow = np.clip((al - (ARCH_FOOT - ARCH_CY) / span) / max(1e-3, ARCH_RY / span), 0.0, 1.0)
    hw = np.maximum(reach, 1.0)
    edge = dist / hw
    cov = np.clip(1.0 - _np_smooth(hw - 1.35, hw + 1.35, dist), 0.0, 1.0)
    s = np.clip(inward / hw, -1.25, 1.25)

    # The face is the same bright lacquer as a stone. The dark values are only the lip.
    light = 0.34 + 0.42 * np.power(al, 0.55)
    light *= 1.0 - 0.18 * _np_smooth(0.1, 0.95, s)
    light *= 1.0 - 0.55 * _np_smooth(0.86, 1.0, np.minimum(edge, 1.2))
    yy, xx = np.mgrid[0:h, 0:w]
    grain = 0.985 + 0.015 * np.sin(xx * 0.21 + np.sin(yy * 0.07))
    light *= grain
    crown_y = ARCH_CY - ARCH_RY
    dx = (xx + 0.5 - ARCH_CX) / 96.0
    dy = (yy + 0.5 - (crown_y + 6.0)) / 32.0
    facet = np.exp(-(dx * dx + dy * dy)) * cov
    light = np.clip(light + 0.95 * facet, 0.0, 1.0)

    # Gold band on the outer lip, wide enough to survive the downscale, like the stone's rim.
    band = _np_smooth(0.28, 0.62, edge) * (1.0 - _np_smooth(0.90, 1.04, edge))
    band *= np.where(s < 0.15, 1.0, 0.28)
    band *= 0.55 + 0.6 * np.power(al, 0.4)
    inlay = np.exp(-(dist ** 2) / 2.4) * bow * 0.28
    rim = np.clip(band + inlay, 0.0, 1.0)
    spec = np.clip(facet * 1.05, 0.0, 1.0)
    _ARCH_CACHE = (light, rim, spec, cov)
    return _ARCH_CACHE


def _np_smooth(e0, e1, x):
    import numpy as np

    t = np.clip((x - e0) / (e1 - e0 + 1e-6), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def make_arch(lo, hi, edge) -> Image.Image:
    """A lacquer moon gate. Dark body, gold rim, one moon on the crown."""
    import numpy as np

    light, rim, spec, cov = _arch_fields()
    h, w = cov.shape
    body = np.empty((h, w, 3), np.float32)
    for c in range(3):
        body[..., c] = lo[c] + (hi[c] - lo[c]) * light
    for c in range(3):
        body[..., c] = body[..., c] + (edge[c] - body[..., c]) * rim
    body[..., 0] = np.clip(body[..., 0] + 255.0 * spec, 0, 255)
    body[..., 1] = np.clip(body[..., 1] + 250.0 * spec, 0, 255)
    body[..., 2] = np.clip(body[..., 2] + 236.0 * spec, 0, 255)

    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px = np.zeros((h, w, 4), np.uint8)
    px[..., 0] = body[..., 0].astype(np.uint8)
    px[..., 1] = body[..., 1].astype(np.uint8)
    px[..., 2] = body[..., 2].astype(np.uint8)
    px[..., 3] = np.clip(cov * 255.0, 0, 255).astype(np.uint8)
    img = Image.fromarray(px, "RGBA")

    # Soft light in the opening, the color of the gate you are about to enter.
    veil = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    vp = np.zeros((h, w, 4), np.float32)
    yy, xx = np.mgrid[0:h, 0:w]
    vx = (xx + 0.5 - ARCH_CX) / (ARCH_RX * 0.62)
    vy = (yy + 0.5 - (ARCH_CY - ARCH_RY * 0.46)) / (ARCH_RY * 0.42)
    ell = vx * vx + vy * vy
    alpha = np.clip(1.0 - ell, 0.0, 1.0) ** 1.6
    alpha *= 0.22
    # Keep the veil in the upper opening so it does not wash the stone.
    alpha *= np.clip((STONE_Y - 70 - yy) / 120.0, 0.0, 1.0)
    glow_col = tuple(lerp(edge[c], 255.0, 0.42) for c in range(3))
    for c in range(3):
        vp[..., c] = glow_col[c]
    vp[..., 3] = alpha * 255.0
    veil = Image.fromarray(vp.astype(np.uint8), "RGBA")

    mask = img.getchannel("A")
    bloom = mask.filter(ImageFilter.GaussianBlur(7))
    bloom_a = bloom.point(lambda a: int(a * 0.18))
    haze_col = Image.new("RGBA", (w, h), (*tuple(int(c) for c in edge), 255))
    haze_col.putalpha(bloom_a)

    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    out.alpha_composite(haze_col)
    out.alpha_composite(veil)
    out.alpha_composite(img)
    return out


def make_site_icon(size: int = 1024) -> Image.Image:
    """The site's icon: a small scene from the title screen. A zigzag of
    stones over the night sky, the spark on its way to the bend with its
    trail, a lit lantern over the far stone, and the moon. Built from the
    game's own pictures in assets/sprites, so run after they are made."""
    import numpy as np

    S = size
    img = Image.new("RGBA", (S, S))
    # The night sky, with a few stars.
    sky = np.zeros((S, S, 4), np.float32)
    t = np.linspace(0, 1, S, dtype=np.float32)[:, None]
    top, bottom = np.array([11, 18, 36]), np.array([6, 7, 14])
    sky[..., :3] = (top[None, None, :] * (1 - t[..., None]) + bottom[None, None, :] * t[..., None]) / 255
    sky[..., 3] = 1
    img = Image.fromarray((np.clip(sky, 0, 1) * 255).astype(np.uint8), "RGBA")
    d = ImageDraw.Draw(img)
    rng = np.random.default_rng(4)
    for _ in range(26):
        x, y = rng.uniform(0, S), rng.uniform(0, S * 0.55)
        r = rng.uniform(1.0, 2.4) * S / 1024
        a = int(rng.uniform(90, 200))
        d.ellipse((x - r, y - r, x + r, y + r), fill=(230, 236, 255, a))

    def sprite(name: str) -> Image.Image:
        return Image.open(SPRITE / name).convert("RGBA")

    def paste(im: Image.Image, center, width: float, alpha: float = 1.0, add: bool = False) -> None:
        h = width * im.height / im.width
        im = im.resize((max(1, int(width)), max(1, int(h))), Image.Resampling.LANCZOS)
        if alpha < 1.0:
            a = im.getchannel("A").point(lambda v: int(v * alpha))
            im.putalpha(a)
        pos = (int(center[0] - im.width / 2), int(center[1] - im.height / 2))
        if add:
            base = np.asarray(img, np.float32)
            layer = np.zeros_like(base)
            x0, y0 = pos
            x1, y1 = x0 + im.width, y0 + im.height
            src = np.asarray(im, np.float32)
            sx0, sy0 = max(0, -x0), max(0, -y0)
            x0c, y0c = max(0, x0), max(0, y0)
            x1c, y1c = min(S, x1), min(S, y1)
            sub = src[sy0:sy0 + (y1c - y0c), sx0:sx0 + (x1c - x0c)]
            layer[y0c:y1c, x0c:x1c, :3] = sub[..., :3] * (sub[..., 3:4] / 255)
            base[..., :3] = np.clip(base[..., :3] + layer[..., :3], 0, 255)
            img.paste(Image.fromarray(base.astype(np.uint8), "RGBA"))
        else:
            img.alpha_composite(im, (max(0, pos[0]), max(0, pos[1])), (max(0, -pos[0]), max(0, -pos[1])))

    # The moon, top left, with its glow.
    paste(sprite("glow.png"), (S * 0.20, S * 0.17), S * 0.42, 0.35, add=True)
    paste(sprite("moon.png"), (S * 0.20, S * 0.17), S * 0.17)

    # Hills behind the stones, as on the title screen.
    for name, tint, top_frac in (("ridge_far.png", (36, 54, 86), 0.50), ("ridge_near.png", (16, 22, 36), 0.62)):
        ridge = sprite(name)
        h = int(S * (1.0 - top_frac) + S * 0.1)
        w = int(ridge.width * h / ridge.height)
        ridge = ridge.resize((w, h), Image.Resampling.LANCZOS)
        r, g_, b_, a_ = ridge.split()
        tinted = Image.merge("RGBA", [r.point(lambda v, k=tint[0]: v * k // 255), g_.point(lambda v, k=tint[1]: v * k // 255), b_.point(lambda v, k=tint[2]: v * k // 255), a_])
        left = (w - S) // 3
        img.alpha_composite(tinted.crop((left, 0, left + S, h)), (0, int(S * top_frac)))

    # The stones, in the game's view: one stone unit across is u pixels,
    # and one unit deep is 0.625 u.
    u = S * 0.19
    path = [(0, 0), (1, 1), (2, 2), (1, 3), (0, 4)]
    ox, oy = S * 0.5 - u, S * 0.86

    def at(x: float, z: float):
        return (ox + x * u, oy - z * u * 0.625)

    tile = sprite("tile_night.png")
    shadow = sprite("shadow.png")
    for x, z in reversed(path):
        c = at(x, z)
        paste(shadow, (c[0], c[1] + u * 0.12), u * 2.6, 0.4)
        paste(tile, c, u * 2.2)

    # A lit lantern over the far stone.
    far = at(*path[-1])
    lantern = sprite("lantern_on.png")
    lw = u * 0.32
    lc = (far[0], far[1] - u * 0.10 - lw * 128 / 72 * 0.5 + lw * 128 / 72 * 0.17)
    paste(sprite("glow.png"), lc, u * 1.4, 0.55, add=True)
    paste(sprite("glow.png"), far, u * 1.5, 0.35, add=True)
    paste(lantern, lc, lw)

    # The trail and the spark, on its way to the bend.
    a, b = at(*path[0]), at(1.55, 1.55)
    trail = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    td = ImageDraw.Draw(trail)
    lift = u * 0.08
    td.line([(a[0], a[1] - lift), (b[0], b[1] - lift)], fill=(255, 150, 70, 110), width=int(u * 0.12))
    td.line([(a[0], a[1] - lift), (b[0], b[1] - lift)], fill=(255, 236, 200, 230), width=int(u * 0.035))
    img.alpha_composite(trail.filter(ImageFilter.GaussianBlur(u * 0.01)))
    spark_at = (b[0], b[1] - lift - u * 0.06)
    paste(sprite("glow.png"), spark_at, u * 1.8, 1.0, add=True)
    paste(sprite("glow.png"), spark_at, u * 0.9, 0.8, add=True)
    paste(sprite("spark.png"), spark_at, u * 0.95)
    return img


def save_site_icons() -> None:
    """The page icons, at the repository root. Browsers and iOS round them,
    so they are square and flat."""
    big = make_site_icon(1024).convert("RGB")
    for name, side in (("favicon.png", 32), ("apple-touch-icon.png", 180)):
        big.resize((side, side), Image.Resampling.LANCZOS).save(SITE / name, "PNG", optimize=True)
        print(f"  {name:18} {side}x{side}")


def main() -> None:
    print("generating")
    tile = make_tile()
    for name, pal in PALETTES.items():
        save(composite_tile_fast(tile, pal["lo"], pal["hi"], pal["edge"]), f"tile_{name}.png")
    spark = make_spark()
    save(spark, "spark.png")
    save(make_glow(), "glow.png")
    gem = make_gem()
    save(gem, "gem.png")
    bomb_rock, bomb_glow = make_bomb()
    save(bomb_rock, "bomb_rock.png")
    save(bomb_glow, "bomb_glow.png")
    save(make_stone_rim(), "stone_rim.png")
    save(make_tether_face(), "tether_face.png")
    save(make_moon(), "moon.png")
    save(make_vignette(), "vignette.png")
    save(make_lantern(False), "lantern_off.png")
    save(make_lantern(True), "lantern_on.png")
    save(make_mote(), "mote.png")
    ring = make_ring()
    save(ring, "ring.png")
    save(make_shadow(), "shadow.png")
    ridge_far = make_ridge(2048, 420, 3, 0.8, 0.55)
    ridge_near = make_ridge(2048, 480, 11, 1.55, 0.42)
    save(ridge_far, "ridge_far.png")
    save(ridge_near, "ridge_near.png")
    mist = make_mist()
    save(mist, "mist.png")
    kanji = make_kanji()
    save(kanji, "kanji.png")
    for name, pal in PALETTES.items():
        save(make_arch(pal["lo"], pal["hi"], pal["edge"]), f"arch_{name}.png")
    save_site_icons()
    build_preview(tile, spark, gem, ring, ridge_far, ridge_near, mist, kanji)


if __name__ == "__main__":
    main()
