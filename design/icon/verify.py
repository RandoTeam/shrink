#!/usr/bin/env python3
"""Проверяет иконку Shrink (шаг 46): .blend, слои, mipmap/adaptive/monochrome, Play 512, preview."""
import os
import sys
from PIL import Image

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
ICON = os.path.dirname(os.path.abspath(__file__))
LAYERS = os.path.join(ICON, "layers")
RES = os.path.join(ROOT, "app", "src", "main", "res")
DPI = {"mdpi": 1.0, "hdpi": 1.5, "xhdpi": 2.0, "xxhdpi": 3.0, "xxxhdpi": 4.0}
errors = []


def check(cond, msg):
    if not cond:
        errors.append(msg)


def req(path, min_size=1):
    check(os.path.isfile(path) and os.path.getsize(path) >= min_size, f"нет/пуст: {os.path.relpath(path, ROOT)}")
    return path if os.path.isfile(path) else None


def img(path):
    req(path)
    try:
        return Image.open(path)
    except Exception as e:
        errors.append(f"не читается PNG {path}: {e}")
        return None


req(os.path.join(ICON, "shrink_icon.blend"), 1024)
for layer, size in (("foreground_432.png", 432), ("background_432.png", 432), ("monochrome_432.png", 432), ("composite_512.png", 512)):
    im = img(os.path.join(LAYERS, layer))
    if im:
        check(im.size == (size, size), f"{layer}: размер {im.size} != {size}")

fg = img(os.path.join(LAYERS, "foreground_432.png"))
if fg:
    alpha = fg.getchannel("A")
    bbox = alpha.getbbox()
    check(bbox is not None, "foreground пуст (нет глифа)")
    if bbox:
        w = bbox[2] - bbox[0]
        h = bbox[3] - bbox[1]
        # Safe zone adaptive: глиф в центральных ~66% (допуск до 68%).
        check(w <= 432 * 0.68 and h <= 432 * 0.68, f"foreground выходит из safe zone: bbox={bbox}")
        check(w >= 432 * 0.35, f"foreground слишком мал: bbox={bbox}")

mono = img(os.path.join(LAYERS, "monochrome_432.png"))
if mono:
    mono_rgba = mono.convert("RGBA")
    px = list(mono_rgba.get_flattened_data() if hasattr(mono_rgba, "get_flattened_data") else mono_rgba.getdata())
    coloured = 0
    opaque = 0
    for r, g, b, a in px:
        if a > 16:
            opaque += 1
            if abs(r - g) > 8 or abs(g - b) > 8 or min(r, g, b) < 220:
                coloured += 1
    check(opaque > 1000, f"monochrome почти пуст (opaque={opaque})")
    check(coloured == 0, f"monochrome содержит цветные пиксели ({coloured})")

bg = img(os.path.join(LAYERS, "background_432.png"))
if bg:
    check(bg.getchannel("A").getextrema()[0] >= 250, "background должен быть непрозрачным")
    # фон не должен быть однотонным/пустым
    colors = bg.convert("RGB").resize((32, 32)).getcolors(maxcolors=4096)
    check(colors is not None and len(colors) > 8, f"background слишком однотонный: {len(colors or [])} цветов")

for density, scale in DPI.items():
    d = os.path.join(RES, f"mipmap-{density}")
    layer_px = int(round(108 * scale))
    legacy_px = int(round(48 * scale))
    for name in ("ic_launcher_foreground.png", "ic_launcher_background.png", "ic_launcher_monochrome.png"):
        im = img(os.path.join(d, name))
        if im:
            check(im.size == (layer_px, layer_px), f"{density}/{name}: {im.size} != {layer_px}")
    m = img(os.path.join(d, "ic_launcher_monochrome.png"))
    if m:
        rgb = m.convert("RGBA")
        flat = list(rgb.get_flattened_data() if hasattr(rgb, "get_flattened_data") else rgb.getdata())
        for r, g, b, a in flat[::97]:
            if a > 16:
                check(r == 255 and g == 255 and b == 255, f"{density}/monochrome не белый: {(r,g,b,a)}")
                break
    for name in ("ic_launcher.png", "ic_launcher_round.png"):
        im = img(os.path.join(d, name))
        if im:
            check(im.size == (legacy_px, legacy_px), f"{density}/{name}: {im.size} != {legacy_px}")
            check(im.mode == "RGBA", f"{density}/{name}: mode={im.mode}")
            ext = im.getchannel("A").getextrema()
            check(ext[0] == 0 and ext[1] == 255, f"{density}/{name}: альфа-маска не скруглена: {ext}")

anydpi = os.path.join(RES, "mipmap-anydpi-v26")
for name in ("ic_launcher.xml", "ic_launcher_round.xml"):
    path = req(os.path.join(anydpi, name))
    if path:
        text = open(path, encoding="utf-8").read()
        for part in ("<adaptive-icon", "@mipmap/ic_launcher_background", "@mipmap/ic_launcher_foreground", "<monochrome", "@mipmap/ic_launcher_monochrome"):
            check(part in text, f"{name}: нет {part}")

manifest = req(os.path.join(ROOT, "app/src/main/AndroidManifest.xml"))
if manifest:
    text = open(manifest, encoding="utf-8").read()
    check('android:icon="@mipmap/ic_launcher"' in text, "манифест: icon не @mipmap/ic_launcher")
    check('android:roundIcon="@mipmap/ic_launcher_round"' in text, "манифест: нет roundIcon")

play = img(os.path.join(ICON, "play_512.png"))
if play:
    check(play.size == (512, 512), f"play_512: размер {play.size}")
    check(play.mode == "RGBA", f"play_512: mode {play.mode}")
    check(play.getchannel("A").getextrema() == (0, 255), "play_512: нет скруглённой прозрачности")
preview = img(os.path.join(ICON, "preview.png"))
if preview:
    check(preview.size == (512, 512), f"preview: размер {preview.size}")

if errors:
    for e in errors:
        print(f"ICON FAIL: {e}", file=sys.stderr)
    sys.exit(1)
print("ICON OK: blend, adaptive foreground/background/monochrome, 5 mipmap densities, legacy/round, Play 512, preview")
