"""Собирает иконку Shrink в Blender headless (шаг 46 плана).

Запуск:
  blender --background --python-exit-code 1 --python design/icon/build_icon.py
Создаёт design/icon/shrink_icon.blend и PNG-слои/компоновки:
  design/icon/layers/{foreground_432,background_432,monochrome_432,composite_512}.png
Затем вызывает export_android.py (Pillow) для mipmap/adaptive/legacy/Play512/preview.
"""
import math
import os
import subprocess
import sys

import bpy
from mathutils import Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
ICON = os.path.dirname(os.path.abspath(__file__))
LAYERS = os.path.join(ICON, "layers")
os.makedirs(LAYERS, exist_ok=True)


def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def hex_rgba(hex_color, alpha=1.0):
    h = hex_color.lstrip("#")
    r, g, b = (int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4))
    return (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b), alpha)


def material(name, color_hex, rough=0.3, metallic=0.0, emission=0.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = hex_rgba(color_hex)
    bsdf.inputs["Roughness"].default_value = rough
    if "Metallic" in bsdf.inputs:
        bsdf.inputs["Metallic"].default_value = metallic
    if emission > 0.0:
        if "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = hex_rgba(color_hex)
            bsdf.inputs["Emission Strength"].default_value = emission
        elif "Emission" in bsdf.inputs:
            bsdf.inputs["Emission"].default_value = hex_rgba(color_hex)
    return mat


def mono_material():
    mat = bpy.data.materials.new("GlyphMonochrome")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    if "Emission Color" in bsdf.inputs:
        bsdf.inputs["Emission Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        bsdf.inputs["Emission Strength"].default_value = 1.0
    if "Roughness" in bsdf.inputs:
        bsdf.inputs["Roughness"].default_value = 0.5
    return mat


def add_beveled_box(name, location, scale, rotation_z, mat, bevel=0.045):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=location)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = scale
    obj.rotation_euler = (0.0, 0.0, math.radians(rotation_z))
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    bevel_mod = obj.modifiers.new("Bevel", "BEVEL")
    bevel_mod.width = bevel
    bevel_mod.segments = 3
    bevel_mod.limit_method = "ANGLE"
    obj.data.materials.append(mat)
    return obj


def build_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "8"
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"

    world = bpy.data.worlds.new("ShrinkWorld")
    scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.0, 0.0, 0.0, 1.0)
    bg.inputs["Strength"].default_value = 0.0

    cam_data = bpy.data.cameras.new("Camera")
    cam = bpy.data.objects.new("Camera", cam_data)
    scene.collection.objects.link(cam)
    cam.location = (0.0, 0.0, 8.0)
    cam.rotation_euler = (0.0, 0.0, 0.0)
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = 2.75
    scene.camera = cam

    def area(name, loc, energy, size, color=(1.0, 1.0, 1.0)):
        data = bpy.data.lights.new(name, "AREA")
        data.energy = energy
        data.size = size
        data.color = color
        obj = bpy.data.objects.new(name, data)
        obj.location = loc
        direction = Vector((0.0, 0.0, 0.0)) - Vector(loc)
        obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(obj)
        return obj

    area("KeyLight", (2.2, 2.8, 4.5), 380.0, 4.0, (1.0, 0.98, 0.94))
    area("FillLight", (-2.6, -1.8, 3.5), 160.0, 3.5, (0.72, 0.95, 0.86))
    area("RimLight", (0.0, -3.0, 2.4), 90.0, 2.0, (0.65, 1.0, 0.82))

    emerald = material("Emerald", "#00C896", rough=0.24, metallic=0.15, emission=0.22)
    emerald_dark = material("EmeraldDark", "#00866B", rough=0.34, metallic=0.1, emission=0.08)
    ice = material("Ice", "#F4F7F6", rough=0.22, metallic=0.0, emission=0.05)
    mono = mono_material()

    glyph_objects = []
    # Две встречные стрелки сжатия (шевроны) из скруглённых брусков.
    bar_len = 0.66
    bar_w = 0.155
    bar_h = 0.16
    for side in (-1.0, 1.0):
        for sign in (-1.0, 1.0):
            # Точка схода стрелки ближе к центру; хвост — снаружи.
            cx = side * 0.60
            cy = sign * 0.21
            angle = 0.0
            # Наклон бруска к центру: для левой стрелки верхний брус идёт вниз-вправо и т.д.
            angle = (-side) * (-sign) * 38.0
            obj = add_beveled_box(
                f"Chevron_{'L' if side < 0 else 'R'}_{'U' if sign > 0 else 'D'}",
                (cx, cy, 0.18),
                (bar_len, bar_w, bar_h),
                angle,
                emerald if sign > 0 else emerald_dark,
                bevel=0.045,
            )
            glyph_objects.append(obj)

    # Центральный «сжатый кадр» — светлый ромб/скруглённый квадрат.
    center = add_beveled_box("CenterFrame", (0.0, 0.0, 0.24), (0.30, 0.30, 0.20), 45.0, ice, bevel=0.055)
    glyph_objects.append(center)
    inner = add_beveled_box("CenterCut", (0.0, 0.0, 0.34), (0.11, 0.11, 0.12), 45.0, emerald, bevel=0.025)
    glyph_objects.append(inner)

    # Фон adaptive: мягкий градиент графит → тёмный изумруд.
    bg_mat = bpy.data.materials.new("BackgroundGradient")
    bg_mat.use_nodes = True
    nt = bg_mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    emission = nt.nodes.new("ShaderNodeEmission")
    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    mapping = nt.nodes.new("ShaderNodeMapping")
    mapping.inputs["Location"].default_value = (0.5, 0.5, 0.0)
    mapping.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(35.0))
    mapping.inputs["Scale"].default_value = (0.9, 0.9, 1.0)
    gradient = nt.nodes.new("ShaderNodeTexGradient")
    gradient.gradient_type = "LINEAR"
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position = 0.0
    ramp.color_ramp.elements[0].color = hex_rgba("#101418")
    ramp.color_ramp.elements[1].position = 1.0
    ramp.color_ramp.elements[1].color = hex_rgba("#0C4D40")
    mid = ramp.color_ramp.elements.new(0.52)
    mid.color = hex_rgba("#1B2A2E")
    nt.links.new(tex_coord.outputs["Generated"], mapping.inputs["Vector"])
    nt.links.new(mapping.outputs["Vector"], gradient.inputs["Vector"])
    nt.links.new(gradient.outputs["Fac"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], emission.inputs["Color"])
    emission.inputs["Strength"].default_value = 1.0
    nt.links.new(emission.outputs["Emission"], out.inputs["Surface"])

    bpy.ops.mesh.primitive_plane_add(size=20.0, location=(0.0, 0.0, -0.6))
    bg_plane = bpy.context.active_object
    bg_plane.name = "AdaptiveBackground"
    bg_plane.data.materials.append(bg_mat)

    # Legacy-плитка (скруглённый квадрат) для композита/Play 512.
    tile_mat = material("AdaptiveTile", "#1B2329", rough=0.42, metallic=0.05, emission=0.04)
    tile = add_beveled_box("RoundedTile", (0.0, 0.0, -0.30), (2.34, 2.34, 0.26), 0.0, tile_mat, bevel=0.28)
    return scene, glyph_objects, bg_plane, tile, mono


def render(path, size, transparent):
    scene = bpy.context.scene
    scene.render.resolution_x = size
    scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = transparent
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    scene, glyphs, bg_plane, tile, mono = build_scene()
    # 1) Adaptive background: только фон, непрозрачный.
    bg_plane.hide_render = False
    tile.hide_render = True
    for g in glyphs:
        g.hide_render = True
    render(os.path.join(LAYERS, "background_432.png"), 432, transparent=False)

    # 2) Adaptive foreground: только глиф, прозрачный фон (safe zone ~61%).
    bg_plane.hide_render = True
    tile.hide_render = True
    for g in glyphs:
        g.hide_render = False
    render(os.path.join(LAYERS, "foreground_432.png"), 432, transparent=True)

    # 3) Monochrome: тот же глиф белым, прозрачный фон.
    originals = []
    for g in glyphs:
        originals.append([slot.material for slot in g.material_slots])
        for slot in g.material_slots:
            slot.material = mono
    render(os.path.join(LAYERS, "monochrome_432.png"), 432, transparent=True)
    for g, mats in zip(glyphs, originals):
        for slot, mat in zip(g.material_slots, mats):
            slot.material = mat

    # 4) Композит Play 512: плитка + глиф на прозрачном фоне.
    bg_plane.hide_render = True
    tile.hide_render = False
    for g in glyphs:
        g.hide_render = False
    render(os.path.join(LAYERS, "composite_512.png"), 512, transparent=True)

    # Возвращаем сцену в состояние foreground и пересохраняем .blend.
    bg_plane.hide_render = True
    tile.hide_render = True
    for g in glyphs:
        g.hide_render = False
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(ICON, "shrink_icon.blend"))

    # Экспорт Android-ресурсов (Pillow).
    subprocess.run(
        [sys.executable if os.path.basename(sys.executable).startswith("python") else "python3",
         os.path.join(ICON, "export_android.py")],
        check=True,
    )
    print("ICON BUILD DONE")


if __name__ == "__main__":
    main()
