#!/usr/bin/env python3
"""Generate Hibana's sprite set. Deterministic; re-run from the repo root.

    python3 tools/generate_art.py

The stone texture is channel-packed so the game can recolor it per act:
    R = lacquer lighting (0 dark, 1 lit)
    G = rim / inlay mask
    B = additive specular
    A = coverage
"""

from __future__ import annotations

import math
import os
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[1]
SPRITE = ROOT / "assets" / "sprites"
PREVIEW = ROOT / "tools" / "preview"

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
    w = h = 192
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = w / 2, h / 2 + 4
    # Soft halo.
    halo = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    hp = [(0.0, 0.0, 0.0, 0.0)] * (w * h)
    _radial(hp, w, h, cx, cy, 70, (0.55, 0.9, 1.0, 0.55), power=1.8)
    halo = _to_image(hp, w, h)
    body = [
        (cx, 18),
        (cx + 36, cy - 8),
        (cx + 24, cy + 48),
        (cx, cy + 70),
        (cx - 24, cy + 48),
        (cx - 36, cy - 8),
    ]
    d.polygon(body, fill=(120, 226, 255, 235))
    d.polygon([(cx, 18), (cx + 36, cy - 8), (cx, cy + 6), (cx - 36, cy - 8)], fill=(230, 253, 255, 245))
    d.polygon([(cx, cy + 6), (cx + 36, cy - 8), (cx + 24, cy + 48), (cx, cy + 70)], fill=(70, 176, 230, 230))
    d.polygon([(cx, cy + 6), (cx - 14, cy + 20), (cx, cy + 70)], fill=(190, 246, 255, 180))
    d.line([(cx, 22), (cx, cy + 64)], fill=(255, 255, 255, 160), width=2)
    img = Image.alpha_composite(halo, img)
    return img.filter(ImageFilter.GaussianBlur(radius=0.35))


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


def make_grain() -> Image.Image:
    w = h = 128
    rng = random.Random(7)
    px = []
    for _ in range(w * h):
        v = int(rng.gauss(128, 28))
        v = int(clamp(v, 0, 255))
        px.append((v, v, v, 255))
    img = Image.new("RGBA", (w, h))
    img.putdata(px)
    return img.filter(ImageFilter.GaussianBlur(radius=0.45))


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


def make_speaker(muted: bool) -> Image.Image:
    w = h = 128
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    col = (246, 241, 231, 255)
    d.polygon([(22, 52), (22, 76), (44, 76), (68, 98), (68, 30), (44, 52)], fill=col)
    if muted:
        d.line((78, 46, 110, 82), fill=col, width=6)
        d.line((110, 46, 78, 82), fill=col, width=6)
    else:
        d.arc((70, 40, 100, 88), 300, 60, fill=col, width=5)
        d.arc((78, 30, 116, 98), 300, 60, fill=col, width=5)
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


def make_arch() -> Image.Image:
    """A short, wide portal. White so the game can color it for the gate ahead."""
    w, h = 520, 300
    outer = Image.new("L", (w, h), 0)
    od = ImageDraw.Draw(outer)
    od.pieslice([28, 8, 492, 430], 180, 360, fill=255)
    od.rectangle([28, 150, 64, 286], fill=255)
    od.rectangle([456, 150, 492, 286], fill=255)
    inner = Image.new("L", (w, h), 0)
    ind = ImageDraw.Draw(inner)
    ind.pieslice([70, 46, 450, 400], 180, 360, fill=255)
    ind.rectangle([70, 168, 450, 300], fill=255)
    band = Image.new("L", (w, h), 0)
    ImageDraw.Draw(band).arc([48, 26, 472, 410], 198, 342, fill=255, width=4)
    mask = Image.new("L", (w, h), 0)
    opx, ipx, mpx = outer.load(), inner.load(), mask.load()
    for y in range(h):
        for x in range(w):
            if opx[x, y] and not ipx[x, y]:
                mpx[x, y] = 255
    mask = mask.filter(ImageFilter.GaussianBlur(0.8))
    glow = mask.filter(ImageFilter.GaussianBlur(7))
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    haze = Image.new("RGBA", (w, h), (255, 255, 255, 0))
    haze.putalpha(glow.point(lambda a: int(a * 0.45)))
    img.alpha_composite(haze)
    body = Image.new("RGBA", (w, h), (255, 248, 236, 255))
    body.putalpha(mask)
    img.alpha_composite(body)
    rim = Image.new("RGBA", (w, h), (255, 255, 255, 0))
    rim.putalpha(band.filter(ImageFilter.GaussianBlur(0.6)).point(lambda a: int(min(255, a * 1.3))))
    img.alpha_composite(rim)
    return img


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
    save(make_grain(), "grain.png")
    kanji = make_kanji()
    save(kanji, "kanji.png")
    save(make_speaker(False), "speaker_on.png")
    save(make_speaker(True), "speaker_off.png")
    save(make_arch(), "arch.png")
    save(make_icon(tile), "icon.png")
    # Project icon lives at the root as well.
    make_icon(tile).save(ROOT / "icon.png", "PNG", optimize=True)
    build_preview(tile, spark, gem, ring, ridge_far, ridge_near, mist, kanji)


if __name__ == "__main__":
    main()
