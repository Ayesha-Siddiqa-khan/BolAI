#!/usr/bin/env python3
"""Regenerate the BOL AI brand image assets from the supplied artwork.

Offline, deterministic, Pillow + NumPy-free (Pillow only). Run from the repo root:

    # 1. (shell, once) full platform icon set from the artwork, via the local Tauri CLI:
    node_modules\\.bin\\tauri.exe icon src-tauri\\icons\\source\\bolai-icon-source.png -o src-tauri\\icons
    # 2. this script (derived assets, overwrites the Tauri output where noted):
    python -I scripts/bolai/generate_brand_assets.py

Input (read only):
    src-tauri/icons/source/bolai-icon-source.png   (copy of the owner's artwork)

Writes ONLY under:
    src-tauri/icons/      icon.ico (16/24/32/48 text-free, 64/128/256 full art),
                          32x32.png (text-free), logo.png (1024, full art)
    src-tauri/resources/  tray_*.png, handy*.png, recording.png, transcribing.png
                          (64x64; mono glyphs: light = tray_*.png for dark taskbars,
                          black = tray_*_dark.png for light taskbars; coloured = the rest)
    src-tauri/nsis/       header.bmp (150x57), sidebar.bmp (164x314), 24-bit BMP
    src/assets/           bolai-logo.png (256, full art), bolai-mark.png (128, text-free)

Everything is a crop/resize/tint of the artwork's tile or a redraw of its microphone
motif (capsule, cradle arc, stem, base) with the artwork's palette.
"""
from __future__ import annotations

import os
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "src-tauri/icons/source/bolai-icon-source.png"
ICONS = ROOT / "src-tauri/icons"
RES = ROOT / "src-tauri/resources"
NSIS = ROOT / "src-tauri/nsis"
ASSETS = ROOT / "src/assets"

# Palette sampled from the artwork.
NAVY = (1, 40, 93)
DEEP = (1, 42, 75)
TEAL = (12, 249, 202)
CYAN = (49, 200, 235)
GREEN = (32, 214, 130)
RED = (255, 69, 58)
AMBER = (255, 176, 32)
WHITE = (255, 255, 255)

# Opaque tile bounds inside the 1254 px artwork (measured: x 43..1205, y 60..1211).
TILE_BOX = (43, 60, 1206, 1211)
# Text-free crop: microphone, bubble and AI badge (no wordmark). Laptop is patched out.
MARK_BOX = (345, 215, 875, 745)
LAPTOP_PATCH = (722, 590, 960, 770)


def save_png(img: Image.Image, path: Path, **kw) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, format="PNG", optimize=True, **kw)


def rounded_mask(size: int, radius_frac: float = 0.22, ss: int = 4) -> Image.Image:
    m = Image.new("L", (size * ss, size * ss), 0)
    ImageDraw.Draw(m).rounded_rectangle(
        (0, 0, size * ss - 1, size * ss - 1), radius=int(size * ss * radius_frac), fill=255
    )
    return m.resize((size, size), Image.LANCZOS)


def square_tile(src: Image.Image) -> Image.Image:
    """Full artwork cropped to the tile, padded to a square (RGBA)."""
    t = src.crop(TILE_BOX)
    side = max(t.size)
    out = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    out.paste(t, ((side - t.width) // 2, (side - t.height) // 2))
    return out


def text_free_mark(src: Image.Image) -> Image.Image:
    """Square, text-free derivative: mic + bubble + AI badge on the tile background."""
    im = src.convert("RGB").copy()
    # Patch the laptop out with a feathered fill sampled from the local background.
    x0, y0, x1, y1 = LAPTOP_PATCH
    bg = im.crop((x1, y0, x1 + 1, y1)).resize((x1 - x0, y1 - y0), Image.BILINEAR)
    mask = Image.new("L", im.size, 0)
    ImageDraw.Draw(mask).rectangle((x0 + 14, y0 + 6, x1, y1 - 6), fill=255)
    mask = mask.filter(ImageFilter.GaussianBlur(10))
    layer = im.copy()
    layer.paste(bg, (x0, y0))
    im = Image.composite(layer, im, mask)
    crop = im.crop(MARK_BOX)
    crop = ImageEnhance.Contrast(crop).enhance(1.18)
    crop = ImageEnhance.Color(crop).enhance(1.12)
    return crop.convert("RGBA")


def mark_at(mark: Image.Image, size: int) -> Image.Image:
    out = mark.resize((size, size), Image.LANCZOS)
    if size <= 48:
        out = out.filter(ImageFilter.UnsharpMask(radius=max(0.6, size / 40), percent=70, threshold=2))
    out.putalpha(rounded_mask(size))
    return out


def build_ico(src: Image.Image, mark: Image.Image) -> None:
    full = square_tile(src)
    layers = {}
    for s in (16, 24, 32, 48):
        layers[s] = mark_at(mark, s)
    for s in (64, 128, 256):
        layers[s] = full.resize((s, s), Image.LANCZOS)
    sizes = sorted(layers, reverse=True)
    base = layers[sizes[0]]
    base.save(
        ICONS / "icon.ico",
        format="ICO",
        sizes=[(s, s) for s in sizes],
        append_images=[layers[s] for s in sizes[1:]],
    )
    save_png(mark_at(mark, 32), ICONS / "32x32.png")
    save_png(square_tile(src).resize((1024, 1024), Image.LANCZOS), ICONS / "logo.png")


# --------------------------------------------------------------------------- tray glyphs
SS = 8  # supersampling factor
N = 64


def _canvas() -> tuple[Image.Image, ImageDraw.ImageDraw]:
    im = Image.new("L", (N * SS, N * SS), 0)
    return im, ImageDraw.Draw(im)


def _s(v: float) -> float:
    return v * SS


def mic_mask(scale: float = 1.0, cx: float = 32, cy: float = 32) -> Image.Image:
    """Microphone motif (capsule + cradle arc + stem + base) as an L mask, 64x64 grid."""
    im, d = _canvas()

    def X(x: float) -> float:
        return _s(cx + (x - 32) * scale)

    def Y(y: float) -> float:
        return _s(cy + (y - 32) * scale)

    w = 4.6 * scale  # stroke width
    # capsule (filled)
    d.rounded_rectangle((X(22), Y(4), X(42), Y(36)), radius=_s(10 * scale), fill=255)
    # cradle arc (U around the capsule)
    d.arc((X(14), Y(14), X(50), Y(50)), 0, 180, fill=255, width=int(_s(w)))
    # stem + base
    d.rectangle((X(32) - _s(w / 2), Y(48), X(32) + _s(w / 2), Y(57)), fill=255)
    d.rounded_rectangle((X(21), Y(55), X(43), Y(55) + _s(w)), radius=_s(w / 2), fill=255)
    return im


def bars_mask(x0: float, base: float, heights, bw: float = 5, gap: float = 3) -> Image.Image:
    im, d = _canvas()
    x = x0
    for h in heights:
        d.rounded_rectangle((_s(x), _s(base - h), _s(x + bw), _s(base)), radius=_s(bw / 2), fill=255)
        x += bw + gap
    return im


def dot_mask(cx: float, cy: float, r: float) -> Image.Image:
    im, d = _canvas()
    d.ellipse((_s(cx - r), _s(cy - r), _s(cx + r), _s(cy + r)), fill=255)
    return im


def warn_mask(cx: float, cy: float, r: float) -> tuple[Image.Image, Image.Image]:
    """Rounded warning triangle and its '!' cut-out."""
    tri, d = _canvas()
    pts = [(cx, cy - r), (cx + r * 1.08, cy + r * 0.82), (cx - r * 1.08, cy + r * 0.82)]
    d.polygon([(_s(x), _s(y)) for x, y in pts], fill=255)
    tri = tri.filter(ImageFilter.GaussianBlur(_s(1.1))).point(lambda v: 255 if v > 110 else 0)
    cut, c = _canvas()
    c.rounded_rectangle((_s(cx - 1.7), _s(cy - r * 0.38), _s(cx + 1.7), _s(cy + r * 0.28)), radius=_s(1.7), fill=255)
    c.ellipse((_s(cx - 2.0), _s(cy + r * 0.42), _s(cx + 2.0), _s(cy + r * 0.42 + 4.0)), fill=255)
    return tri, cut


def down(mask: Image.Image) -> Image.Image:
    return mask.resize((N, N), Image.LANCZOS)


def sub(a: Image.Image, b: Image.Image) -> Image.Image:
    return ImageChops.subtract(a, b)


def grow(mask: Image.Image, px: float) -> Image.Image:
    """Dilate by px (grid units) for a clearance halo."""
    k = int(_s(px) * 2 + 1) | 1
    return mask.filter(ImageFilter.MaxFilter(min(k, 255)))


def glyph_mask(state: str) -> Image.Image:
    """Monochrome state glyph as a 64x64 alpha mask."""
    if state == "idle":
        return down(mic_mask(1.0))
    if state == "recording":
        mic = mic_mask(0.80, cx=26, cy=38)
        dot = dot_mask(48, 16, 11)
        return down(ImageChops.lighter(sub(mic, grow(dot, 3.0)), dot))
    if state == "transcribing":
        mic = mic_mask(0.80, cx=24, cy=38)
        bars = bars_mask(41, 53, (13, 26, 18), bw=6, gap=3)
        return down(ImageChops.lighter(sub(mic, grow(bars, 2.2)), bars))
    if state == "warning":
        mic = mic_mask(0.76, cx=22, cy=41)
        tri, cut = warn_mask(47, 18, 15.5)
        badge = sub(tri, cut)
        return down(ImageChops.lighter(sub(mic, grow(tri, 1.6)), badge))
    raise ValueError(state)


def mono(state: str, colour: tuple[int, int, int]) -> Image.Image:
    a = glyph_mask(state)
    out = Image.new("RGBA", (N, N), colour + (0,))
    out.putalpha(a)
    return out


# ------------------------------------------------------------------ coloured (theme "Colored")
def gradient_tile(top=TEAL, mid=CYAN, bottom=NAVY, ss: int = 4) -> Image.Image:
    g = Image.new("RGB", (1, N))
    for y in range(N):
        t = y / (N - 1)
        if t < 0.5:
            u = t / 0.5
            c = tuple(round(top[i] * (1 - u) + mid[i] * u) for i in range(3))
        else:
            u = (t - 0.5) / 0.5
            c = tuple(round(mid[i] * (1 - u) + bottom[i] * u) for i in range(3))
        g.putpixel((0, y), c)
    g = g.resize((N, N), Image.BILINEAR).convert("RGBA")
    g.putalpha(rounded_mask(N, 0.24))
    return g


def coloured(state: str) -> Image.Image:
    tile = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    bg = Image.new("RGBA", (N, N), (6, 56, 104, 255))
    # vertical teal -> navy gradient echoing the artwork's tile
    grad = Image.new("RGB", (1, N))
    for y in range(N):
        u = y / (N - 1)
        grad.putpixel((0, y), tuple(round((10, 60, 110)[i] * (1 - u) + (3, 30, 80)[i] * u) for i in range(3)))
    bg = grad.resize((N, N)).convert("RGBA")
    bg.putalpha(rounded_mask(N, 0.24))
    tile.alpha_composite(bg)

    def colour_layer(mask: Image.Image, rgb) -> Image.Image:
        l = Image.new("RGBA", (N, N), rgb + (0,))
        l.putalpha(mask)
        return l

    if state == "idle":
        tile.alpha_composite(colour_layer(down(mic_mask(0.74, 32, 33)), WHITE))
        im, d = _canvas()
        for bx, bh in ((27.2, 5), (31.0, 11), (34.8, 5)):  # voice bars, as in the artwork
            d.rounded_rectangle((_s(bx), _s(21 - bh / 2), _s(bx + 2.2), _s(21 + bh / 2)), radius=_s(1.1), fill=255)
        tile.alpha_composite(colour_layer(down(im), TEAL))
        return tile
    mic = mic_mask(0.62, cx=24, cy=38)
    if state == "recording":
        dot = dot_mask(46, 19, 10)
        tile.alpha_composite(colour_layer(sub(down(mic), down(grow(dot, 2.4))), WHITE))
        tile.alpha_composite(colour_layer(down(dot), RED))
    elif state == "transcribing":
        bars = bars_mask(38, 52, (11, 22, 15), bw=6, gap=3)
        tile.alpha_composite(colour_layer(sub(down(mic), down(grow(bars, 2.0))), WHITE))
        tile.alpha_composite(colour_layer(down(bars), AMBER))
    elif state == "warning":
        tri, cut = warn_mask(46, 19, 15)
        tile.alpha_composite(colour_layer(sub(down(mic), down(grow(tri, 1.6))), WHITE))
        tile.alpha_composite(colour_layer(down(sub(tri, cut)), AMBER))
    return tile


def build_tray() -> None:
    names = {"idle": "idle", "recording": "recording", "transcribing": "transcribing", "warning": "idle_warning"}
    for state, stem in names.items():
        save_png(mono(state, (255, 255, 255)), RES / f"tray_{stem}.png")
        save_png(mono(state, (0, 0, 0)), RES / f"tray_{stem}_dark.png")
    save_png(coloured("idle"), RES / "handy.png")
    save_png(coloured("warning"), RES / "handy_warning.png")
    save_png(coloured("recording"), RES / "recording.png")
    save_png(coloured("transcribing"), RES / "transcribing.png")


# ------------------------------------------------------------------------------ web + nsis
def build_web(src: Image.Image, mark: Image.Image) -> None:
    ASSETS.mkdir(parents=True, exist_ok=True)
    save_png(square_tile(src).resize((256, 256), Image.LANCZOS), ASSETS / "bolai-logo.png")
    save_png(mark_at(mark, 128), ASSETS / "bolai-mark.png")


def vgrad(w: int, h: int, top, bottom) -> Image.Image:
    col = Image.new("RGB", (1, h))
    for y in range(h):
        u = y / max(1, h - 1)
        col.putpixel((0, y), tuple(round(top[i] * (1 - u) + bottom[i] * u) for i in range(3)))
    return col.resize((w, h))


def build_nsis(src: Image.Image, mark: Image.Image) -> None:
    NSIS.mkdir(parents=True, exist_ok=True)
    # Sidebar 164x314: brand gradient + full logo tile.
    sb = vgrad(164, 314, (6, 70, 110), (1, 22, 62))
    tile = square_tile(src).resize((152, 152), Image.LANCZOS)
    sb = sb.convert("RGBA")
    sb.alpha_composite(tile, (6, 80))
    sb.convert("RGB").save(NSIS / "sidebar.bmp", format="BMP")
    # Header 150x57: gradient, text-free mark left, "BOL AI" wordmark crop right.
    hd = vgrad(150, 57, (4, 60, 104), (1, 28, 74)).convert("RGBA")
    m = mark_at(mark, 49)
    hd.alpha_composite(m, (6, 4))
    word = src.convert("RGB").crop((420, 1000, 835, 1118))
    word = word.resize((84, round(84 * word.height / word.width)), Image.LANCZOS)
    # Key the dark backdrop out so the wordmark sits on the header gradient.
    alpha = ImageChops.lighter(*word.split()[:2]).point(
        lambda v: max(0, min(255, (v - 55) * 5))  # R/G only: the backdrop is blue-heavy
    )
    word_rgba = word.convert("RGBA")
    word_rgba.putalpha(alpha)
    hd.alpha_composite(word_rgba, (60, (57 - word.height) // 2))
    hd.convert("RGB").save(NSIS / "header.bmp", format="BMP")


def main() -> None:
    if not SRC.exists():
        raise SystemExit(f"missing source artwork: {SRC}")
    src = Image.open(SRC).convert("RGBA")
    mark = text_free_mark(src)
    build_ico(src, mark)
    build_tray()
    build_web(src, mark)
    build_nsis(src, mark)
    print("BOL AI brand assets regenerated from", SRC.relative_to(ROOT))


if __name__ == "__main__":
    os.chdir(ROOT)
    main()
