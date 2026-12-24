#!/usr/bin/env python3
"""Экспортирует слои Blender в mipmap/adaptive/legacy/Play512/preview (шаг 46)."""
import os
from PIL import Image, ImageDraw

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
ICON = os.path.dirname(os.path.abspath(__file__))
LAYERS = os.path.join(ICON, "layers")
RES = os.path.join(ROOT, "app", "src", "main", "res")

DENSITIES = {
    "mdpi": 1.0,
    "hdpi": 1.5,
    "xhdpi": 2.0,
    "xxhdpi": 3.0,
    "xxxhdpi": 4.0,
}
BASE_SIZE = 108  # adaptive icon layer 108dp

fg = Image.open(os.path.join(LAYERS, "foreground_432.png")).convert("RGBA")
bg = Image.open(os.path.join(LAYERS, "background_432.png")).convert("RGBA")
mono = Image.open(os.path.join(LAYERS, "monochrome_432.png")).convert("RGBA")
comp = Image.open(os.path.join(LAYERS, "composite_512.png")).convert("RGBA")


def rounded_mask(size, radius_ratio):
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    radius = int(size * radius_ratio)
    draw.rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return mask


def circular_mask(size):
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    draw.ellipse((0, 0, size - 1, size - 1), fill=255)
    return mask


def composite_square(size, round_icon=False):
    bg_s = bg.resize((size, size), Image.Resampling.LANCZOS)
    fg_s = fg.resize((size, size), Image.Resampling.LANCZOS)
    base = Image.alpha_composite(bg_s, fg_s)
    mask = circular_mask(size) if round_icon else rounded_mask(size, 0.22)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(base, (0, 0), mask)
    return out


for density, scale in DENSITIES.items():
    d = os.path.join(RES, f"mipmap-{density}")
    os.makedirs(d, exist_ok=True)
    layer_px = int(round(BASE_SIZE * scale))
    fg.resize((layer_px, layer_px), Image.Resampling.LANCZOS).save(os.path.join(d, "ic_launcher_foreground.png"))
    bg.resize((layer_px, layer_px), Image.Resampling.LANCZOS).save(os.path.join(d, "ic_launcher_background.png"))
    monochrome = mono.resize((layer_px, layer_px), Image.Resampling.LANCZOS)
    # Monochrome layer должен быть белым с альфа-каналом, без цветных пикселей.
    white = Image.new("RGBA", monochrome.size, (255, 255, 255, 0))
    white.putalpha(monochrome.getchannel("A"))
    white.save(os.path.join(d, "ic_launcher_monochrome.png"))
    legacy_px = int(round(48 * scale))
    composite_square(legacy_px).save(os.path.join(d, "ic_launcher.png"))
    composite_square(legacy_px, round_icon=True).save(os.path.join(d, "ic_launcher_round.png"))

anydpi = os.path.join(RES, "mipmap-anydpi-v26")
os.makedirs(anydpi, exist_ok=True)
adaptive_xml = """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@mipmap/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
    <monochrome android:drawable="@mipmap/ic_launcher_monochrome" />
</adaptive-icon>
"""
for name in ("ic_launcher.xml", "ic_launcher_round.xml"):
    with open(os.path.join(anydpi, name), "w", encoding="utf-8") as f:
        f.write(adaptive_xml)

# Play 512 и preview.
play = composite_square(512)
play.save(os.path.join(ICON, "play_512.png"))
preview = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
# preview: слева-сверху adaptive foreground на фоне, по центру rounded legacy.
p_bg = bg.resize((240, 240), Image.Resampling.LANCZOS)
p_fg = fg.resize((240, 240), Image.Resampling.LANCZOS)
preview.alpha_composite(Image.alpha_composite(p_bg, p_fg), (16, 16))
preview.alpha_composite(composite_square(240), (256, 16))
preview.alpha_composite(composite_square(240, round_icon=True), (16, 256))
p_mono = mono.resize((240, 240), Image.Resampling.LANCZOS)
white = Image.new("RGBA", p_mono.size, (255, 255, 255, 0))
white.putalpha(p_mono.getchannel("A"))
mono_bg = Image.new("RGBA", (240, 240), (32, 38, 44, 255))
preview.alpha_composite(Image.alpha_composite(mono_bg, white), (256, 256))
preview.save(os.path.join(ICON, "preview.png"))
play.save(os.path.join(ICON, "play_512.png"))
# Композит Blender-слоёв также сохраняем как отдельный слой 512 без маски.
comp.save(os.path.join(LAYERS, "composite_512.png"))
print("EXPORT ANDROID DONE")
