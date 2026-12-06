"""
Spielcade Engine v3.0 — World Expansion W4: Blender 5.3 High-Detail 9-Vehicle Dhaka Fleet + Riders
(`tools/blender/build_dhaka_vehicles.py`)

Generates:
  1. 1024x1024 Multi-Tile Dhaka Vehicle Fleet PBR Atlas (`assets-raw/dhaka-horizon/textures/`):
     - `dhaka_vehicles_albedo.png`   (Pearlescent tintable auto paint, Dhaka CNG emerald green,
                                      canvas canopy, UNESCO Dhaka Rickshaw folk art, Dhaka City Bus
                                      red/cream transit livery, DMP Police navy/white/yellow stripes,
                                      reflective tinted glass, chrome, glossy motorbike helmet,
                                      classic commuter crimson frame, Bangladeshi HiAce microbus stripe,
                                      matte steel, authentic Bangladeshi rider skin/cotton shirt/plaid
                                      lungi & gamcha, treaded rubber, spoked alloy rim, quilted vinyl seats,
                                      headlamps, taillights, amber LED bus destination board & police lightbar)
     - `dhaka_vehicles_orm.png`      (R=AO, G=Roughness, B=Metallic)
     - `dhaka_vehicles_emissive.png` (Headlights, brake/tail clusters, amber bus LED route board,
                                      vivid HDR Red/Blue Metro Police roof lightbar!)
  2. Triangulated, MikkTSpace-ready glTF 2.0 9-Vehicle Fleet Pack (`assets-raw/dhaka-horizon/models/dhaka_vehicles.glb`):
     - `Vehicle_City_Sedan`     (4.56m Dhaka Corolla/Premio-class 3-box sedan, per-instance tintable)
     - `Vehicle_Hatchback`      (3.94m Dhaka Aqua/Fit-class 5-door urban hatchback, per-instance tintable)
     - `Vehicle_Cng_Auto`       (2.78m Iconic Dhaka emerald-green 3-wheel CNG Auto w/ safety grill & seated driver!)
     - `Vehicle_Cycle_Rickshaw` (2.48m Colorful hand-painted Dhaka Cycle Rickshaw w/ pleated hood & pedaling puller!)
     - `Vehicle_City_Bus`       (9.60m Dhaka Paribahan transit bus w/ glowing LED board, roof AC & cab driver!)
     - `Vehicle_Police_Suv`     (4.86m Dhaka Metro Police (DMP) Patrol SUV w/ steel bullbar & red/blue lightbar!)
     - `Vehicle_Bicycle`        (1.86m Classic Dhaka commuter steel-frame bicycle w/ carrier & pedaling cyclist!)
     - `Vehicle_Motorbike`      (2.12m Dhaka 150cc street commuter motorcycle w/ LED cowl, exhaust & helmeted rider!)
     - `Vehicle_Microbus`       (4.82m Iconic Bangladeshi HiAce highway microbus/van w/ roof luggage rack & stripes!)
     - Plus 9 matching `_COL` physics colliders!

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/build_dhaka_vehicles.py -- --preview-dir "C:\\path\\to\\previews"
"""

import math
import os
import sys

try:
    import bpy
    import bmesh
    from mathutils import Euler, Vector
except ImportError:
    print("[Dhaka Blender Studio] Must be executed inside Blender 5.3.")
    sys.exit(1)

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
OUT_MODELS_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "models")
OUT_BLEND_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "blender")
OUT_TEX_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "textures")
os.makedirs(OUT_MODELS_DIR, exist_ok=True)
os.makedirs(OUT_BLEND_DIR, exist_ok=True)
os.makedirs(OUT_TEX_DIR, exist_ok=True)

# 4x4 Dhaka Vehicle Fleet PBR Atlas Tiles:
# Full 256x256 tiles use (tx, ty); 128x128 sub-quadrants use (tx, ty, sx, sy) with sx, sy in {0, 1}!
TILE_PAINT_WHITE = (0, 0)
TILE_CNG_GREEN = (1, 0)
TILE_CNG_CANOPY = (2, 0)
TILE_RICKSHAW_ART = (3, 0)

TILE_BUS_LIVERY = (0, 1)
TILE_POLICE_LIVERY = (1, 1)
TILE_GLASS_TINT = (2, 1)
# Sub-quadrants inside tile (3, 1) — chrome + metallic bike enamel + DOT helmet + HiAce highway stripe!
TILE_CHROME_TRIM = (3, 1, 0, 0)
TILE_BIKE_FRAME_RED = (3, 1, 1, 0)
TILE_HELMET_GLOSS = (3, 1, 0, 1)
TILE_MICROBUS_STRIPE = (3, 1, 1, 1)

# Sub-quadrants inside tile (0, 2) — matte steel + authentic Bangladeshi rider skin, shirt & plaid lungi/gamcha!
TILE_MATTE_BLACK = (0, 2, 0, 0)
TILE_RIDER_SKIN = (0, 2, 1, 0)
TILE_RIDER_SHIRT_BLUE = (0, 2, 0, 1)
TILE_RIDER_LUNGI_CHECK = (0, 2, 1, 1)

TILE_TIRE_RUBBER = (1, 2)
TILE_ALLOY_RIM = (2, 2)
TILE_SEAT_VINYL = (3, 2)

TILE_HEADLIGHT_GLOW = (0, 3)
TILE_TAILLIGHT_GLOW = (1, 3)
TILE_BUS_LED_BOARD = (2, 3)
TILE_POLICE_LIGHTBAR = (3, 3)


def parse_cli_preview_dir():
    if "--" not in sys.argv:
        return None
    extra = sys.argv[sys.argv.index("--") + 1 :]
    for i, a in enumerate(extra):
        if a == "--preview-dir" and i + 1 < len(extra):
            return extra[i + 1]
    return None


def sp(sx, sy, sz):
    """Spielcade (+X left, +Y up, +Z forward) -> Blender (+X, -Z, +Y)."""
    return Vector((sx, -sz, sy))


def sp_size(wx, hy, lz):
    return Vector((wx, lz, hy))


def clamp01(v):
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def hash2(ix, iy):
    n = (ix * 374761393 + iy * 668265263) ^ ((ix * 1274126177) >> 13)
    n = (n ^ (n >> 13)) * 1274126177
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    bpy.context.scene.unit_settings.scale_length = 1.0


def generate_vehicles_pbr_atlas():
    size = 1024
    tile_px = 256
    albedo_px = [0.0] * (size * size * 4)
    orm_px = [0.0] * (size * size * 4)
    emissive_px = [0.0] * (size * size * 4)

    for ty in range(4):
        for tx in range(4):
            key = (tx, ty)
            x0, y0 = tx * tile_px, ty * tile_px
            for ly in range(tile_px):
                v = ly / float(tile_px)
                row_off = (y0 + ly) * size
                for lx in range(tile_px):
                    u = lx / float(tile_px)
                    idx = (row_off + x0 + lx) * 4
                    n1 = hash2(lx // 2 + tx * 71, ly // 2 + ty * 113)
                    n2 = hash2(lx // 4 + tx * 37, ly // 4 + ty * 97)
                    grit = (n1 - 0.5) * 0.04 + (n2 - 0.5) * 0.03

                    r, g, b = 0.85, 0.85, 0.85
                    ao, rough, metal = 0.94, 0.35, 0.15
                    er, eg, eb = 0.0, 0.0, 0.0

                    if key == TILE_PAINT_WHITE:
                        # Clean neutral automotive metallic clearcoat (tinted per-instance in GPU!)
                        r = 0.90 + grit * 0.25
                        g = 0.91 + grit * 0.25
                        b = 0.93 + grit * 0.25
                        ao, rough, metal = 0.96, 0.22, 0.42
                    elif key == TILE_CNG_GREEN:
                        # Authentic Dhaka Emerald-Green CNG Auto-Rickshaw paint + golden waist stripe!
                        if 0.42 < v < 0.50:
                            r, g, b = 0.96, 0.78, 0.12
                            ao, rough, metal = 0.95, 0.32, 0.12
                        else:
                            r = 0.05 + grit * 0.25
                            g = 0.46 + grit * 0.35
                            b = 0.22 + grit * 0.25
                            ao, rough, metal = 0.94, 0.30, 0.26
                    elif key == TILE_CNG_CANOPY:
                        # Heavy ribbed charcoal-olive waterproof CNG canopy canvas
                        rib = math.sin(u * 40.0) * 0.025
                        r = 0.18 + grit * 0.5 + rib
                        g = 0.20 + grit * 0.5 + rib
                        b = 0.18 + grit * 0.5 + rib
                        ao, rough, metal = 0.88, 0.88, 0.0
                    elif key == TILE_RICKSHAW_ART:
                        # Iconic UNESCO Dhaka Hand-Painted Rickshaw Folk Art (Crimson, Marigold, Peacock Cyan & Lotus!)
                        border = u < 0.08 or u > 0.92 or v < 0.08 or v > 0.92
                        inner_border = (0.08 <= u < 0.13) or (0.87 < u <= 0.92) or (0.08 <= v < 0.13) or (0.87 < v <= 0.92)
                        du, dv = u - 0.5, v - 0.5
                        rad = math.sqrt(du * du + dv * dv)
                        ang = math.atan2(dv, du)
                        petal = 0.17 + 0.09 * math.cos(ang * 8.0)
                        if border:
                            chk = ((int(u * 24) + int(v * 24)) % 2) == 0
                            r, g, b = (0.98, 0.76, 0.08) if chk else (0.84, 0.08, 0.14)
                        elif inner_border:
                            r, g, b = 0.06, 0.68, 0.78
                        elif rad < 0.09:
                            r, g, b = 0.99, 0.82, 0.12
                        elif rad < petal:
                            r, g, b = 0.96, 0.24, 0.44
                        elif abs(rad - (petal + 0.04)) < 0.025:
                            r, g, b = 0.12, 0.82, 0.46
                        else:
                            dot = ((lx % 24 - 12) ** 2 + (ly % 24 - 12) ** 2) < 9
                            r, g, b = (0.98, 0.80, 0.16) if dot else (0.76, 0.07, 0.13)
                        ao, rough, metal = 0.94, 0.40, 0.06
                    elif key == TILE_BUS_LIVERY:
                        # Authentic Dhaka City Transit Bus Livery (Vermilion Red + Warm Cream + Emerald Transit Stripe)
                        if 0.36 < v < 0.54:
                            r, g, b = 0.95 + grit * 0.2, 0.91 + grit * 0.2, 0.80 + grit * 0.2
                        elif 0.54 <= v < 0.60:
                            r, g, b = 0.06, 0.52, 0.28
                        elif v < 0.14:
                            r, g, b = 0.20, 0.22, 0.25
                        else:
                            r, g, b = 0.82 + grit * 0.3, 0.14 + grit * 0.15, 0.12 + grit * 0.15
                        ao, rough, metal = 0.92, 0.36, 0.22
                    elif key == TILE_POLICE_LIVERY:
                        # Dhaka Metropolitan Police (DMP) Patrol Livery
                        if v < 0.26:
                            r, g, b = 0.06, 0.11, 0.24
                            ao, rough, metal = 0.94, 0.28, 0.35
                        elif 0.26 <= v < 0.40:
                            diag = int((u * 10.0 + v * 6.0)) % 2 == 0
                            r, g, b = (0.98, 0.82, 0.08) if diag else (0.06, 0.58, 0.92)
                            ao, rough, metal = 0.96, 0.22, 0.25
                        elif v > 0.82:
                            r, g, b = 0.06, 0.12, 0.26
                            ao, rough, metal = 0.94, 0.26, 0.38
                        else:
                            r, g, b = 0.92 + grit * 0.2, 0.94 + grit * 0.2, 0.96 + grit * 0.2
                            ao, rough, metal = 0.96, 0.24, 0.30
                    elif key == TILE_GLASS_TINT:
                        grad = 0.08 + v * 0.10
                        r, g, b = 0.07 + grad * 0.6, 0.12 + grad * 0.9, 0.18 + grad * 1.15
                        ao, rough, metal = 0.96, 0.07, 0.52
                    elif key == (3, 1):
                        # 4 crisp 128x128 sub-tiles: Chrome, Bike Enamel Red, Gloss DOT Helmet, HiAce Microbus Livery!
                        sx = 0 if lx < 128 else 1
                        sy = 0 if ly < 128 else 1
                        su = (lx % 128) / 128.0
                        sv = (ly % 128) / 128.0
                        if (sx, sy) == (0, 0):
                            # TILE_CHROME_TRIM
                            streak = math.sin(sv * 80.0) * 0.03
                            r, g, b = 0.78 + streak, 0.81 + streak, 0.85 + streak
                            ao, rough, metal = 0.96, 0.18, 0.92
                        elif (sx, sy) == (1, 0):
                            # TILE_BIKE_FRAME_RED — Glossy crimson-ruby metallic bicycle/motorcycle enamel!
                            r = 0.78 + grit * 0.25
                            g = 0.09 + grit * 0.12
                            b = 0.11 + grit * 0.12
                            ao, rough, metal = 0.95, 0.22, 0.48
                        elif (sx, sy) == (0, 1):
                            # TILE_HELMET_GLOSS — Sleek charcoal-cobalt DOT motorcycle helmet + silver stripe!
                            if 0.44 < su < 0.56:
                                r, g, b = 0.88, 0.90, 0.94
                                ao, rough, metal = 0.96, 0.16, 0.40
                            else:
                                r, g, b = 0.12 + grit * 0.2, 0.16 + grit * 0.2, 0.24 + grit * 0.25
                                ao, rough, metal = 0.96, 0.14, 0.24
                        else:
                            # TILE_MICROBUS_STRIPE — Authentic Bangladeshi HiAce pearl-white van w/ royal blue & vermilion belt stripe!
                            if 0.44 < sv < 0.52:
                                r, g, b = 0.10, 0.34, 0.74  # Royal highway blue stripe
                                ao, rough, metal = 0.94, 0.28, 0.25
                            elif 0.52 <= sv < 0.56:
                                r, g, b = 0.86, 0.18, 0.16  # Vermilion twin accent pinstripe
                                ao, rough, metal = 0.94, 0.30, 0.20
                            elif 0.38 < sv <= 0.44:
                                r, g, b = 0.24, 0.26, 0.30  # Sliding door guide rail
                                ao, rough, metal = 0.86, 0.55, 0.45
                            elif sv < 0.18:
                                r, g, b = 0.66 + grit * 0.2, 0.69 + grit * 0.2, 0.73 + grit * 0.2  # Two-tone silver lower rocker
                                ao, rough, metal = 0.93, 0.32, 0.38
                            else:
                                r, g, b = 0.92 + grit * 0.2, 0.93 + grit * 0.2, 0.95 + grit * 0.2  # Pearl white upper body
                                ao, rough, metal = 0.96, 0.24, 0.32
                    elif key == (0, 2):
                        # 4 crisp 128x128 sub-tiles: Matte Black, Bangladeshi Skin, Cotton Blue Shirt, Plaid Lungi/Gamcha!
                        sx = 0 if lx < 128 else 1
                        sy = 0 if ly < 128 else 1
                        su = (lx % 128) / 128.0
                        sv = (ly % 128) / 128.0
                        if (sx, sy) == (0, 0):
                            # TILE_MATTE_BLACK
                            r, g, b = 0.11 + grit * 0.4, 0.115 + grit * 0.4, 0.125 + grit * 0.4
                            ao, rough, metal = 0.88, 0.72, 0.18
                        elif (sx, sy) == (1, 0):
                            # TILE_RIDER_SKIN — Natural warm South Asian skin tone (zero plastic sheen!)
                            r = 0.56 + grit * 0.35
                            g = 0.37 + grit * 0.25
                            b = 0.25 + grit * 0.20
                            ao, rough, metal = 0.94, 0.64, 0.0
                        elif (sx, sy) == (0, 1):
                            # TILE_RIDER_SHIRT_BLUE — Woven Dhaka sky-blue / slate cotton commuter shirt
                            weave = math.sin(su * 64.0) * 0.015 + math.cos(sv * 64.0) * 0.015
                            r = 0.26 + weave + grit * 0.3
                            g = 0.50 + weave + grit * 0.3
                            b = 0.72 + weave + grit * 0.3
                            ao, rough, metal = 0.92, 0.86, 0.0
                        else:
                            # TILE_RIDER_LUNGI_CHECK — Authentic Bangladeshi indigo, crimson & cream plaid lungi / gamcha!
                            band_u = int(su * 8.0) % 2 == 0
                            band_v = int(sv * 8.0) % 2 == 0
                            fine_u = abs((su * 8.0) % 1.0 - 0.5) < 0.08
                            fine_v = abs((sv * 8.0) % 1.0 - 0.5) < 0.08
                            if fine_u or fine_v:
                                r, g, b = 0.88, 0.80, 0.62  # Cream handloom thread
                            elif band_u and band_v:
                                r, g, b = 0.12, 0.22, 0.48  # Deep indigo square
                            elif band_u or band_v:
                                r, g, b = 0.68, 0.16, 0.18  # Traditional gamcha red weave
                            else:
                                r, g, b = 0.24, 0.44, 0.38  # Forest-teal weave
                            ao, rough, metal = 0.90, 0.90, 0.0
                    elif key == TILE_TIRE_RUBBER:
                        tread = 0.88 if ((lx // 8 + ly // 12) % 2 == 0) else 1.0
                        r = (0.095 + grit * 0.3) * tread
                        g = (0.098 + grit * 0.3) * tread
                        b = (0.105 + grit * 0.3) * tread
                        ao, rough, metal = 0.85 * tread, 0.88, 0.02
                    elif key == TILE_ALLOY_RIM:
                        du, dv = u - 0.5, v - 0.5
                        rad = math.sqrt(du * du + dv * dv)
                        ang = math.atan2(dv, du)
                        spoke = abs(math.sin(ang * 3.0)) < 0.26
                        if rad < 0.12:
                            r, g, b = 0.20, 0.22, 0.26
                            ao, rough, metal = 0.92, 0.28, 0.75
                        elif rad > 0.43 or spoke:
                            r, g, b = 0.78, 0.81, 0.86
                            ao, rough, metal = 0.96, 0.22, 0.88
                        else:
                            r, g, b = 0.12, 0.13, 0.15
                            ao, rough, metal = 0.72, 0.62, 0.30
                    elif key == TILE_SEAT_VINYL:
                        diamond = abs(((u * 8.0 + v * 8.0) % 1.0) - 0.5) < 0.06 or abs(((u * 8.0 - v * 8.0) % 1.0) - 0.5) < 0.06
                        s_mul = 0.72 if diamond else 1.0
                        r, g, b = 0.62 * s_mul, 0.10 * s_mul, 0.14 * s_mul
                        ao, rough, metal = 0.90 * s_mul, 0.55, 0.04
                    elif key == TILE_HEADLIGHT_GLOW:
                        r, g, b = 0.98, 0.96, 0.88
                        er, eg, eb = 0.98, 0.95, 0.84
                        ao, rough, metal = 0.98, 0.10, 0.20
                    elif key == TILE_TAILLIGHT_GLOW:
                        if v < 0.28:
                            r, g, b = 1.0, 0.58, 0.08
                            er, eg, eb = 0.92, 0.48, 0.05
                        else:
                            r, g, b = 0.98, 0.08, 0.12
                            er, eg, eb = 0.98, 0.08, 0.12
                        ao, rough, metal = 0.98, 0.12, 0.15
                    elif key == TILE_BUS_LED_BOARD:
                        border = u < 0.05 or u > 0.95 or v < 0.12 or v > 0.88
                        if border:
                            r, g, b = 0.07, 0.08, 0.10
                            ao, rough = 0.90, 0.35
                        else:
                            dot = ((lx % 8) < 5) and ((ly % 8) < 5)
                            letter_band = (0.30 < v < 0.70) and ((int(u * 18.0) % 3) != 0)
                            if dot and letter_band:
                                r, g, b = 1.0, 0.68, 0.10
                                er, eg, eb = 1.0, 0.66, 0.08
                            else:
                                r, g, b = 0.08, 0.06, 0.04
                                er, eg, eb = 0.04, 0.02, 0.0
                            ao, rough = 0.96, 0.20
                    elif key == TILE_POLICE_LIGHTBAR:
                        if 0.45 < u < 0.55:
                            r, g, b = 0.82, 0.86, 0.92
                            er, eg, eb = 0.55, 0.62, 0.72
                            ao, rough, metal = 0.96, 0.18, 0.82
                        elif u <= 0.45:
                            r, g, b = 1.0, 0.08, 0.12
                            er, eg, eb = 1.0, 0.10, 0.14
                            ao, rough, metal = 0.98, 0.10, 0.10
                        else:
                            r, g, b = 0.08, 0.38, 1.0
                            er, eg, eb = 0.10, 0.46, 1.0
                            ao, rough, metal = 0.98, 0.10, 0.10

                    albedo_px[idx : idx + 4] = [clamp01(r), clamp01(g), clamp01(b), 1.0]
                    orm_px[idx : idx + 4] = [clamp01(ao), clamp01(rough), clamp01(metal), 1.0]
                    emissive_px[idx : idx + 4] = [clamp01(er), clamp01(eg), clamp01(eb), 1.0]

    def save_img(name, pixels, colorspace="sRGB"):
        img = bpy.data.images.new(name, width=size, height=size, alpha=True)
        img.colorspace_settings.name = colorspace
        img.pixels.foreach_set(pixels)
        out_path = os.path.join(OUT_TEX_DIR, f"{name}.png")
        img.filepath_raw = out_path
        img.file_format = "PNG"
        img.save()
        return img, out_path

    alb_img, _ = save_img("dhaka_vehicles_albedo", albedo_px, "sRGB")
    orm_img, _ = save_img("dhaka_vehicles_orm", orm_px, "Non-Color")
    emi_img, _ = save_img("dhaka_vehicles_emissive", emissive_px, "sRGB")
    print("[Dhaka Blender Studio] Generated 1024x1024 9-Vehicle Dhaka Fleet + Rider PBR Atlas")
    return alb_img, orm_img, emi_img


def create_atlas_material(alb_img, orm_img, emi_img):
    mat = bpy.data.materials.new("Dhaka_Vehicles_Atlas_Mat")
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Specular IOR Level"].default_value = 0.42
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_alb = nt.nodes.new("ShaderNodeTexImage")
    tex_alb.image = alb_img
    nt.links.new(tex_alb.outputs["Color"], bsdf.inputs["Base Color"])

    tex_orm = nt.nodes.new("ShaderNodeTexImage")
    tex_orm.image = orm_img
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex_orm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])

    tex_emi = nt.nodes.new("ShaderNodeTexImage")
    tex_emi.image = emi_img
    nt.links.new(tex_emi.outputs["Color"], bsdf.inputs["Emission Color"])
    bsdf.inputs["Emission Strength"].default_value = 2.4
    return mat


def map_box_uv_to_tile(obj, tile):
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    uv_layer = bm.loops.layers.uv.get("UVMap") or bm.loops.layers.uv.new("UVMap")
    if len(tile) == 4:
        tx, ty, sx, sy = tile
        pad = 0.012
        u0 = tx * 0.25 + sx * 0.125 + pad
        u1 = tx * 0.25 + (sx + 1) * 0.125 - pad
        v0 = ty * 0.25 + sy * 0.125 + pad
        v1 = ty * 0.25 + (sy + 1) * 0.125 - pad
    else:
        tx, ty = tile
        pad = 0.010
        u0, u1 = tx * 0.25 + pad, (tx + 1) * 0.25 - pad
        v0, v1 = ty * 0.25 + pad, (ty + 1) * 0.25 - pad
    du, dv = u1 - u0, v1 - v0

    xs = [v.co.x for v in bm.verts]
    ys = [v.co.y for v in bm.verts]
    zs = [v.co.z for v in bm.verts]
    min_x, max_x = min(xs), max(xs)
    min_y, max_y = min(ys), max(ys)
    min_z, max_z = min(zs), max(zs)
    rx = max(max_x - min_x, 1e-4)
    ry = max(max_y - min_y, 1e-4)
    rz = max(max_z - min_z, 1e-4)

    for face in bm.faces:
        nx, ny, nz = abs(face.normal.x), abs(face.normal.y), abs(face.normal.z)
        for loop in face.loops:
            co = loop.vert.co
            if nz >= nx and nz >= ny:
                lu = (co.x - min_x) / rx
                lv = (co.y - min_y) / ry
            elif nx >= ny:
                lu = (co.y - min_y) / ry
                lv = (co.z - min_z) / rz
            else:
                lu = (co.x - min_x) / rx
                lv = (co.z - min_z) / rz
            loop[uv_layer].uv = (u0 + clamp01(lu) * du, v0 + clamp01(lv) * dv)

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()


def add_box(parts, size_xyz, center_xyz, tile, mat, rot_deg=(0.0, 0.0, 0.0), bevel=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=sp(*center_xyz))
    obj = bpy.context.active_object
    obj.scale = sp_size(*size_xyz)
    if any(abs(a) > 1e-4 for a in rot_deg):
        rx, ry, rz = rot_deg
        obj.rotation_euler = Euler((math.radians(rx), math.radians(-rz), math.radians(ry)), "XYZ")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    # Only bevel primary sculptural vehicle body shells (>= 0.035m) to keep 9-vehicle GLB lean (< 850 KB!)
    if bevel >= 0.035:
        mod = obj.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel
        mod.segments = 1
        bpy.ops.object.modifier_apply(modifier=mod.name)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_trapezoid(parts, w_bot, l_bot, w_top, l_top, height, center_xyz, tile, mat, top_z_shift=0.0):
    """Creates a clean sculpted automotive greenhouse / hood / cabin frustum centered at `center_xyz`."""
    mesh = bpy.data.meshes.new("Trap_Mesh")
    obj = bpy.data.objects.new("Trap", mesh)
    bpy.context.scene.collection.objects.link(obj)
    bm = bmesh.new()
    cx, cy, cz = center_xyz
    hy = height * 0.5
    hwb, hlb = w_bot * 0.5, l_bot * 0.5
    hwt, hlt = w_top * 0.5, l_top * 0.5
    v0 = bm.verts.new(sp(cx - hwb, cy - hy, cz - hlb))
    v1 = bm.verts.new(sp(cx + hwb, cy - hy, cz - hlb))
    v2 = bm.verts.new(sp(cx + hwb, cy - hy, cz + hlb))
    v3 = bm.verts.new(sp(cx - hwb, cy - hy, cz + hlb))
    v4 = bm.verts.new(sp(cx - hwt, cy + hy, cz - hlt + top_z_shift))
    v5 = bm.verts.new(sp(cx + hwt, cy + hy, cz - hlt + top_z_shift))
    v6 = bm.verts.new(sp(cx + hwt, cy + hy, cz + hlt + top_z_shift))
    v7 = bm.verts.new(sp(cx - hwt, cy + hy, cz + hlt + top_z_shift))
    bm.faces.new((v0, v1, v2, v3))
    bm.faces.new((v7, v6, v5, v4))
    bm.faces.new((v0, v4, v5, v1))
    bm.faces.new((v1, v5, v6, v2))
    bm.faces.new((v2, v6, v7, v3))
    bm.faces.new((v3, v7, v4, v0))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_sphere(parts, radius, center_xyz, tile, mat, scale_xyz=(1.0, 1.0, 1.0), subdiv=1):
    # Clean 20-tri faceted icosphere for small joints/hands & 8-x-5 UV sphere for rider heads/helmets
    if subdiv >= 2:
        bpy.ops.mesh.primitive_uv_sphere_add(segments=8, ring_count=5, radius=radius, location=sp(*center_xyz))
    else:
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1, radius=radius, location=sp(*center_xyz))
    obj = bpy.context.active_object
    if scale_xyz != (1.0, 1.0, 1.0):
        obj.scale = sp_size(*scale_xyz)
        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_wheel(parts, center_xyz, radius, width, mat, segs=12, is_spoked_rickshaw=False):
    """Adds a grounded automotive, motorcycle or spoked bicycle/rickshaw wheel along Spielcade X."""
    cx, cy, cz = center_xyz
    wsegs = 14 if is_spoked_rickshaw else min(segs, 12)
    bpy.ops.mesh.primitive_cylinder_add(vertices=wsegs, radius=radius, depth=width, location=sp(cx, cy, cz))
    tire = bpy.context.active_object
    tire.rotation_euler = Euler((0.0, math.radians(90.0), 0.0), "XYZ")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    tire.data.materials.append(mat)
    map_box_uv_to_tile(tire, TILE_TIRE_RUBBER)
    parts.append(tire)

    rim_r = radius * (0.83 if is_spoked_rickshaw else 0.64)
    rim_w = width + 0.014
    bpy.ops.mesh.primitive_cylinder_add(vertices=wsegs, radius=rim_r, depth=rim_w, location=sp(cx, cy, cz))
    rim = bpy.context.active_object
    rim.rotation_euler = Euler((0.0, math.radians(90.0), 0.0), "XYZ")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    rim.data.materials.append(mat)
    map_box_uv_to_tile(rim, TILE_CHROME_TRIM if is_spoked_rickshaw else TILE_ALLOY_RIM)
    parts.append(rim)


def add_beam(parts, p0_sp, p1_sp, r0, r1, tile, mat, segs=6):
    v0 = sp(*p0_sp)
    v1 = sp(*p1_sp)
    dv = v1 - v0
    length = dv.length
    if length < 1e-4:
        return None
    mid = (v0 + v1) * 0.5
    bpy.ops.mesh.primitive_cone_add(vertices=segs, radius1=r0, radius2=r1, depth=length, location=mid)
    obj = bpy.context.active_object
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = dv.normalized().to_track_quat("Z", "Y")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_cyl(parts, r_bot, r_top, height, center_xyz, tile, mat, segs=12, rot_deg=(0.0, 0.0, 0.0)):
    bpy.ops.mesh.primitive_cone_add(
        vertices=segs, radius1=r_bot, radius2=r_top, depth=height, location=sp(*center_xyz)
    )
    obj = bpy.context.active_object
    if any(abs(a) > 1e-4 for a in rot_deg):
        rx, ry, rz = rot_deg
        obj.rotation_euler = Euler((math.radians(rx), math.radians(-rz), math.radians(ry)), "XYZ")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_seated_rider(
    parts,
    mat,
    hip_sp,
    lean_fwd_m,
    hand_l_sp,
    hand_r_sp,
    knee_l_sp,
    knee_r_sp,
    foot_l_sp,
    foot_r_sp,
    shirt_tile=TILE_RIDER_SHIRT_BLUE,
    pants_tile=TILE_MATTE_BLACK,
    helmet=False,
    gamcha=False,
    scale=1.0,
):
    """Sculpts an authentic seated Bangladeshi rider/puller/driver with exact handlebar & pedal IK poses!"""
    hx, hy, hz = hip_sp
    sh_y = hy + 0.44 * scale
    sh_z = hz + lean_fwd_m * scale
    head_y = sh_y + 0.19 * scale
    head_z = sh_z + 0.04 * scale

    # Pelvis & sculpted leaning torso (clean low-poly silhouette w/ rounded shoulder caps!)
    add_box(parts, (0.31 * scale, 0.14 * scale, 0.24 * scale), (hx, hy + 0.04 * scale, hz), pants_tile, mat)
    torso_mid = (hx, (hy + sh_y) * 0.5 + 0.04 * scale, (hz + sh_z) * 0.5)
    lean_deg = math.degrees(math.atan2(lean_fwd_m, 0.44))
    add_box(
        parts,
        (0.35 * scale, 0.42 * scale, 0.21 * scale),
        torso_mid,
        shirt_tile,
        mat,
        rot_deg=(lean_deg, 0.0, 0.0),
    )

    # Authentic Bangladeshi red-plaid cotton gamcha draped across right shoulder for Rickshaw Pullers!
    if gamcha:
        add_box(
            parts,
            (0.11 * scale, 0.44 * scale, 0.23 * scale),
            (hx - 0.12 * scale, torso_mid[1] + 0.01 * scale, torso_mid[2] + 0.01 * scale),
            TILE_RIDER_LUNGI_CHECK,
            mat,
            rot_deg=(lean_deg, 0.0, 4.0),
        )

    # Neck + Head (either sculpted Bangladeshi commuter head & hair OR sleek full-face DOT motorbike helmet!)
    add_beam(parts, (hx, sh_y - 0.02 * scale, sh_z), (hx, head_y - 0.05 * scale, head_z), 0.055 * scale, 0.050 * scale, TILE_RIDER_SKIN, mat, segs=6)
    if helmet:
        add_sphere(parts, 0.135 * scale, (hx, head_y + 0.02 * scale, head_z), TILE_HELMET_GLOSS, mat, (0.94, 1.04, 1.12), subdiv=2)
        # Tinted polycarbonate helmet visor wrapping front face
        add_box(
            parts,
            (0.21 * scale, 0.095 * scale, 0.12 * scale),
            (hx, head_y + 0.015 * scale, head_z + 0.095 * scale),
            TILE_GLASS_TINT,
            mat,
            rot_deg=(6.0, 0.0, 0.0),
        )
    else:
        add_sphere(parts, 0.105 * scale, (hx, head_y, head_z), TILE_RIDER_SKIN, mat, (0.90, 1.06, 0.98), subdiv=2)
        # Sculpted dark hair crown
        add_sphere(
            parts,
            0.108 * scale,
            (hx, head_y + 0.045 * scale, head_z - 0.018 * scale),
            TILE_MATTE_BLACK,
            mat,
            (0.94, 0.78, 1.02),
            subdiv=1,
        )

    # Left & Right Sculpted Arms with smooth shoulder caps reaching cleanly to handlebar grips!
    for side_sign, hand_sp in ((1.0, hand_l_sp), (-1.0, hand_r_sp)):
        sh = (hx + side_sign * 0.18 * scale, sh_y - 0.02 * scale, sh_z)
        add_sphere(parts, 0.062 * scale, sh, shirt_tile, mat, subdiv=1)
        elbow = (
            (sh[0] + hand_sp[0]) * 0.5 + side_sign * 0.05 * scale,
            (sh[1] + hand_sp[1]) * 0.5 - 0.06 * scale,
            (sh[2] + hand_sp[2]) * 0.5 - 0.03 * scale,
        )
        forearm_tile = shirt_tile if helmet else TILE_RIDER_SKIN
        hand_tile = TILE_MATTE_BLACK if helmet else TILE_RIDER_SKIN
        add_beam(parts, sh, elbow, 0.055 * scale, 0.045 * scale, shirt_tile, mat, segs=6)
        add_beam(parts, elbow, hand_sp, 0.043 * scale, 0.035 * scale, forearm_tile, mat, segs=6)
        add_sphere(parts, 0.038 * scale, hand_sp, hand_tile, mat, subdiv=1)

    # Left & Right Thighs, Shins & Sandals/Boots positioned on pedals or floorboards!
    for side_sign, knee_sp, foot_sp in ((1.0, knee_l_sp, foot_l_sp), (-1.0, knee_r_sp, foot_r_sp)):
        hip_j = (hx + side_sign * 0.105 * scale, hy + 0.01 * scale, hz + 0.03 * scale)
        shin_tile = TILE_RIDER_SKIN if pants_tile == TILE_RIDER_LUNGI_CHECK else pants_tile
        add_beam(parts, hip_j, knee_sp, 0.072 * scale, 0.058 * scale, pants_tile, mat, segs=6)
        add_beam(parts, knee_sp, foot_sp, 0.055 * scale, 0.042 * scale, shin_tile, mat, segs=6)
        add_box(
            parts,
            (0.085 * scale, 0.055 * scale, 0.17 * scale),
            (foot_sp[0], foot_sp[1] - 0.01 * scale, foot_sp[2] + 0.04 * scale),
            TILE_MATTE_BLACK,
            mat,
        )


def join_and_finalize(parts, name, smooth=False):
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    obj = bpy.context.active_object
    obj.name = name
    obj.data.name = f"{name}_Mesh"

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.quads_convert_to_tris()
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    if smooth:
        bpy.ops.object.shade_smooth()
    else:
        bpy.ops.object.shade_flat()
    bpy.context.scene.cursor.location = (0.0, 0.0, 0.0)
    bpy.ops.object.origin_set(type="ORIGIN_CURSOR")
    return obj


def build_collider_box(name, size_xyz, center_xyz, mat):
    parts = []
    add_box(parts, size_xyz, center_xyz, TILE_MATTE_BLACK, mat)
    return join_and_finalize(parts, name, smooth=False)


# ============================================================================
# 1. ICONIC DHAKA GREEN CNG AUTO-RICKSHAW (`Vehicle_Cng_Auto`) + SEATED DRIVER!
# ============================================================================
def build_cng_auto(mat):
    parts = []
    wr = 0.24
    # 3 Grounded CNG wheels (1 center front wheel + 2 rear axle wheels!)
    add_wheel(parts, (0.0, wr, 1.02), wr, 0.14, mat, segs=14)
    add_wheel(parts, (-0.58, wr, -0.82), wr, 0.16, mat, segs=14)
    add_wheel(parts, (0.58, wr, -0.82), wr, 0.16, mat, segs=14)

    # Dark steel chassis underbody & rear engine cradle
    add_box(parts, (1.22, 0.12, 2.35), (0.0, 0.30, -0.04), TILE_MATTE_BLACK, mat)
    # Front curved emerald-green nose cowling & mudguard over front wheel
    add_trapezoid(parts, 0.68, 0.42, 0.78, 0.32, 0.62, (0.0, 0.68, 1.04), TILE_CNG_GREEN, mat, top_z_shift=-0.06)
    add_box(parts, (0.28, 0.14, 0.42), (0.0, 0.46, 1.08), TILE_CNG_GREEN, mat, bevel=0.03)
    # Single iconic circular central halogen headlamp + chrome bezel + front black steel bumper!
    add_cyl(parts, 0.115, 0.115, 0.08, (0.0, 0.74, 1.24), TILE_CHROME_TRIM, mat, segs=14, rot_deg=(90.0, 0.0, 0.0))
    add_cyl(parts, 0.095, 0.095, 0.09, (0.0, 0.74, 1.25), TILE_HEADLIGHT_GLOW, mat, segs=14, rot_deg=(90.0, 0.0, 0.0))
    add_box(parts, (1.22, 0.07, 0.08), (0.0, 0.40, 1.32), TILE_MATTE_BLACK, mat, bevel=0.015)

    # Main emerald-green steel body tub (lower front cabin + rear passenger engine shell!)
    add_box(parts, (1.34, 0.56, 1.05), (0.0, 0.62, -0.78), TILE_CNG_GREEN, mat, bevel=0.04)
    add_box(parts, (1.30, 0.42, 0.68), (0.0, 0.55, 0.42), TILE_CNG_GREEN, mat, bevel=0.03)
    # Rear upper tapered engine hatch & louver back panel + twin taillights + Dhaka green license plate
    add_trapezoid(parts, 1.34, 0.45, 1.20, 0.34, 0.55, (0.0, 1.12, -1.06), TILE_CNG_GREEN, mat, top_z_shift=0.06)
    for sx in (-0.48, 0.48):
        add_box(parts, (0.20, 0.12, 0.06), (sx, 0.68, -1.32), TILE_TAILLIGHT_GLOW, mat, bevel=0.01)
    add_box(parts, (0.34, 0.14, 0.04), (0.0, 0.66, -1.32), TILE_CHROME_TRIM, mat)

    # Interior quilted scarlet passenger bench + driver seat + handlebar steering column
    add_box(parts, (1.12, 0.14, 0.44), (0.0, 0.64, -0.72), TILE_SEAT_VINYL, mat, bevel=0.02)
    add_box(parts, (1.12, 0.46, 0.12), (0.0, 0.90, -0.94), TILE_SEAT_VINYL, mat, rot_deg=(-10.0, 0.0, 0.0), bevel=0.02)
    add_box(parts, (0.38, 0.12, 0.36), (0.0, 0.62, 0.28), TILE_SEAT_VINYL, mat, bevel=0.02)
    add_beam(parts, (0.0, 0.45, 0.88), (0.0, 0.92, 0.72), 0.025, 0.025, TILE_MATTE_BLACK, mat)
    add_beam(parts, (-0.30, 0.92, 0.72), (0.30, 0.92, 0.72), 0.020, 0.020, TILE_CHROME_TRIM, mat)

    # W4 UPGRADE: Sculpted Seated Dhaka CNG Driver gripping the central handlebar!
    add_seated_rider(
        parts,
        mat,
        hip_sp=(0.0, 0.74, 0.26),
        lean_fwd_m=0.08,
        hand_l_sp=(0.25, 0.93, 0.71),
        hand_r_sp=(-0.25, 0.93, 0.71),
        knee_l_sp=(0.16, 0.70, 0.62),
        knee_r_sp=(-0.16, 0.70, 0.62),
        foot_l_sp=(0.18, 0.39, 0.68),
        foot_r_sp=(-0.18, 0.39, 0.68),
        shirt_tile=TILE_RIDER_SHIRT_BLUE,
        pants_tile=TILE_MATTE_BLACK,
        helmet=False,
        gamcha=False,
        scale=0.92,
    )

    # Angled Front Windshield Frame + Dark Tinted Glass + Side Mirrors
    add_box(parts, (1.16, 0.58, 0.06), (0.0, 1.24, 0.78), TILE_CNG_GREEN, mat, rot_deg=(-18.0, 0.0, 0.0), bevel=0.015)
    add_box(parts, (0.98, 0.44, 0.075), (0.0, 1.25, 0.78), TILE_GLASS_TINT, mat, rot_deg=(-18.0, 0.0, 0.0))
    for sx in (-0.64, 0.64):
        add_beam(parts, (sx * 0.90, 1.12, 0.82), (sx * 1.08, 1.18, 0.84), 0.012, 0.012, TILE_MATTE_BLACK, mat)
        add_box(parts, (0.10, 0.14, 0.03), (sx * 1.10, 1.18, 0.84), TILE_MATTE_BLACK, mat, bevel=0.008)

    # Iconic Dhaka CNG Black Steel Protective Safety Grill Doors (both left & right passenger openings!)
    for sx in (-0.64, 0.64):
        add_beam(parts, (sx, 0.78, 0.64), (sx * 0.94, 1.66, 0.56), 0.022, 0.022, TILE_MATTE_BLACK, mat)
        add_beam(parts, (sx, 0.86, -0.18), (sx * 0.94, 1.68, -0.18), 0.022, 0.022, TILE_MATTE_BLACK, mat)
        add_beam(parts, (sx, 1.28, -1.16), (sx * 0.94, 1.66, -1.08), 0.022, 0.022, TILE_MATTE_BLACK, mat)
        for bar_y in (0.62, 0.82, 1.02, 1.22):
            add_beam(parts, (sx, bar_y, -0.82), (sx, bar_y, -0.16), 0.012, 0.012, TILE_MATTE_BLACK, mat, segs=6)
        for bar_z in (-0.68, -0.48, -0.28):
            add_beam(parts, (sx, 0.58, bar_z), (sx, 1.28, bar_z), 0.012, 0.012, TILE_MATTE_BLACK, mat, segs=6)

    # Sculpted Rounded Olive-Charcoal Waterproof Canvas Canopy Roof
    add_trapezoid(parts, 1.32, 1.98, 1.12, 1.72, 0.22, (0.0, 1.72, -0.24), TILE_CNG_CANOPY, mat, top_z_shift=-0.04)
    add_box(parts, (1.28, 0.08, 0.24), (0.0, 1.56, 0.72), TILE_CNG_GREEN, mat, bevel=0.02)

    obj = join_and_finalize(parts, "Vehicle_Cng_Auto", smooth=False)
    build_collider_box("Vehicle_Cng_Auto_COL", (1.38, 1.82, 2.75), (0.0, 0.91, -0.02), mat)
    return obj


# ============================================================================
# 2. COLORFUL DHAKA CYCLE RICKSHAW (`Vehicle_Cycle_Rickshaw`) + RICKSHAW PULLER!
# ============================================================================
def build_cycle_rickshaw(mat):
    parts = []
    wr = 0.36  # Tall 28-inch spoked tricycle wheels grounded cleanly at y=0.000m!
    add_wheel(parts, (0.0, wr, 0.88), wr, 0.065, mat, segs=18, is_spoked_rickshaw=True)
    add_wheel(parts, (-0.52, wr, -0.68), wr, 0.065, mat, segs=18, is_spoked_rickshaw=True)
    add_wheel(parts, (0.52, wr, -0.68), wr, 0.065, mat, segs=18, is_spoked_rickshaw=True)

    # Classic Black Tubular Steel Bicycle Frame, Fork, Handlebars & Pedal Crank
    add_beam(parts, (0.0, wr, 0.88), (0.0, 0.98, 0.62), 0.022, 0.022, TILE_MATTE_BLACK, mat)
    add_beam(parts, (0.0, 0.98, 0.62), (0.0, 0.82, 0.08), 0.024, 0.024, TILE_MATTE_BLACK, mat)
    add_beam(parts, (0.0, 0.84, 0.66), (0.0, 0.36, 0.14), 0.024, 0.024, TILE_MATTE_BLACK, mat)
    add_beam(parts, (0.0, 0.36, 0.14), (0.0, 0.90, 0.05), 0.022, 0.022, TILE_MATTE_BLACK, mat)
    add_beam(parts, (-0.34, 1.06, 0.48), (0.0, 1.04, 0.62), 0.016, 0.016, TILE_CHROME_TRIM, mat)
    add_beam(parts, (0.34, 1.06, 0.48), (0.0, 1.04, 0.62), 0.016, 0.016, TILE_CHROME_TRIM, mat)
    add_box(parts, (0.18, 0.08, 0.24), (0.0, 0.95, 0.02), TILE_MATTE_BLACK, mat, bevel=0.025)
    add_beam(parts, (-0.52, wr, -0.68), (0.52, wr, -0.68), 0.022, 0.022, TILE_MATTE_BLACK, mat)
    add_box(parts, (0.88, 0.08, 0.72), (0.0, 0.46, -0.44), TILE_MATTE_BLACK, mat, bevel=0.015)

    # W4 UPGRADE: Sculpted Pedaling Bangladeshi Rickshaw Puller (Plaid Lungi + Cotton Shirt + Red Gamcha!)
    add_seated_rider(
        parts,
        mat,
        hip_sp=(0.0, 1.03, 0.01),
        lean_fwd_m=0.14,
        hand_l_sp=(0.31, 1.07, 0.49),
        hand_r_sp=(-0.31, 1.07, 0.49),
        knee_l_sp=(0.15, 0.82, 0.31),
        knee_r_sp=(-0.15, 0.66, 0.24),
        foot_l_sp=(0.13, 0.48, 0.20),
        foot_r_sp=(-0.13, 0.27, 0.12),
        shirt_tile=TILE_RIDER_SHIRT_BLUE,
        pants_tile=TILE_RIDER_LUNGI_CHECK,
        helmet=False,
        gamcha=True,
        scale=0.95,
    )

    # Signature Vibrant Hand-Painted Dhaka Rickshaw Art Body Box + Rear Artwork Plate!
    add_box(parts, (0.94, 0.42, 0.72), (0.0, 0.74, -0.76), TILE_RICKSHAW_ART, mat, bevel=0.025)
    add_box(parts, (0.92, 0.36, 0.05), (0.0, 0.46, -1.12), TILE_RICKSHAW_ART, mat, bevel=0.01)
    # Cushioned Scarlet Quilted Passenger Bench + Backrest + Chrome Side Armrests
    add_box(parts, (0.86, 0.14, 0.46), (0.0, 0.88, -0.66), TILE_SEAT_VINYL, mat, bevel=0.025)
    add_box(parts, (0.86, 0.50, 0.12), (0.0, 1.15, -0.96), TILE_SEAT_VINYL, mat, rot_deg=(-12.0, 0.0, 0.0), bevel=0.025)
    for sx in (-0.44, 0.44):
        add_beam(parts, (sx, 0.94, -0.44), (sx, 0.94, -0.96), 0.020, 0.020, TILE_CHROME_TRIM, mat)
        add_beam(parts, (sx, 0.48, -0.46), (sx, 0.94, -0.44), 0.018, 0.018, TILE_CHROME_TRIM, mat)

    # Iconic Folding Pleated Dhaka Rickshaw Sun-Hood Canopy
    add_box(parts, (0.98, 0.58, 0.10), (0.0, 1.48, -1.04), TILE_RICKSHAW_ART, mat, rot_deg=(-10.0, 0.0, 0.0), bevel=0.025)
    add_box(parts, (1.02, 0.10, 0.96), (0.0, 1.82, -0.64), TILE_RICKSHAW_ART, mat, rot_deg=(8.0, 0.0, 0.0), bevel=0.03)
    for sx in (-0.48, 0.48):
        add_box(parts, (0.06, 0.56, 0.52), (sx, 1.54, -0.86), TILE_RICKSHAW_ART, mat, bevel=0.01)
        add_beam(parts, (sx, 0.98, -0.82), (sx, 1.82, -0.18), 0.014, 0.014, TILE_CHROME_TRIM, mat)

    # Front chrome mudguard + front lantern
    add_box(parts, (0.12, 0.08, 0.44), (0.0, 0.74, 0.90), TILE_CHROME_TRIM, mat, rot_deg=(12.0, 0.0, 0.0), bevel=0.02)
    add_cyl(parts, 0.045, 0.045, 0.08, (0.0, 0.94, 0.74), TILE_HEADLIGHT_GLOW, mat, segs=10, rot_deg=(90.0, 0.0, 0.0))

    obj = join_and_finalize(parts, "Vehicle_Cycle_Rickshaw", smooth=False)
    build_collider_box("Vehicle_Cycle_Rickshaw_COL", (1.12, 1.88, 2.48), (0.0, 0.94, -0.06), mat)
    return obj


# ============================================================================
# 3. DHAKA CITY TRANSIT BUS (`Vehicle_City_Bus`) + OPEN-WINDOW CAB DRIVER!
# ============================================================================
def build_city_bus(mat):
    parts = []
    wr = 0.52
    for sx in (-1.12, 1.12):
        add_wheel(parts, (sx, wr, 2.85), wr, 0.34, mat, segs=16)
        add_wheel(parts, (sx, wr, -2.65), wr, 0.38, mat, segs=16)

    add_box(parts, (2.48, 0.46, 9.40), (0.0, 0.58, 0.0), TILE_MATTE_BLACK, mat, bevel=0.04)
    add_box(parts, (2.54, 0.24, 0.28), (0.0, 0.46, 4.74), TILE_CHROME_TRIM, mat, bevel=0.03)
    add_box(parts, (2.54, 0.24, 0.26), (0.0, 0.48, -4.72), TILE_MATTE_BLACK, mat, bevel=0.03)

    add_box(parts, (2.50, 2.38, 9.48), (0.0, 1.92, 0.0), TILE_BUS_LIVERY, mat, bevel=0.09)
    add_trapezoid(parts, 2.46, 9.30, 2.26, 8.90, 0.22, (0.0, 3.18, 0.0), TILE_PAINT_WHITE, mat)
    add_box(parts, (1.42, 0.24, 2.20), (0.0, 3.38, 0.65), TILE_PAINT_WHITE, mat, bevel=0.05)
    add_box(parts, (1.36, 0.22, 1.85), (0.0, 3.36, -1.95), TILE_PAINT_WHITE, mat, bevel=0.05)
    add_box(parts, (1.10, 0.06, 1.70), (0.0, 3.51, 0.65), TILE_MATTE_BLACK, mat)

    add_box(parts, (2.28, 1.02, 0.08), (0.0, 2.16, 4.74), TILE_GLASS_TINT, mat, rot_deg=(-5.0, 0.0, 0.0), bevel=0.02)
    add_box(parts, (0.07, 1.04, 0.11), (0.0, 2.16, 4.76), TILE_MATTE_BLACK, mat)
    add_box(parts, (1.76, 0.28, 0.08), (0.0, 2.86, 4.75), TILE_BUS_LED_BOARD, mat, bevel=0.015)
    for sx in (-1.34, 1.34):
        add_beam(parts, (sx * 0.92, 2.55, 4.62), (sx * 1.06, 2.48, 4.86), 0.022, 0.022, TILE_MATTE_BLACK, mat)
        add_box(parts, (0.14, 0.34, 0.07), (sx * 1.06, 2.34, 4.86), TILE_MATTE_BLACK, mat, bevel=0.015)

    for sx in (-1.26, 1.26):
        add_box(parts, (0.06, 0.96, 8.65), (sx, 2.28, -0.08), TILE_GLASS_TINT, mat)
        for z_mul in (-3.6, -2.4, -1.2, 0.0, 1.2, 2.4, 3.6):
            add_box(parts, (0.09, 0.98, 0.09), (sx, 2.28, z_mul), TILE_CHROME_TRIM, mat)

    # W4 UPGRADE: Authentic Dhaka Bus Driver visible at the right-hand (-X) open driver cab sill!
    add_box(parts, (0.08, 0.90, 0.98), (-1.27, 2.26, 3.85), TILE_MATTE_BLACK, mat)
    add_box(parts, (0.18, 0.42, 0.30), (-1.25, 2.04, 3.84), TILE_RIDER_SHIRT_BLUE, mat)
    add_sphere(parts, 0.115, (-1.25, 2.36, 3.84), TILE_RIDER_SKIN, mat, (0.9, 1.05, 0.96), subdiv=2)
    add_sphere(parts, 0.118, (-1.25, 2.41, 3.82), TILE_MATTE_BLACK, mat, (0.94, 0.78, 1.0), subdiv=1)
    # Driver arm resting classically on the open Dhaka bus window sill!
    add_beam(parts, (-1.27, 2.14, 3.84), (-1.35, 1.94, 3.96), 0.052, 0.044, TILE_RIDER_SHIRT_BLUE, mat, segs=6)
    add_beam(parts, (-1.35, 1.94, 3.96), (-1.34, 1.92, 4.18), 0.042, 0.036, TILE_RIDER_SKIN, mat, segs=6)

    # Left-side (+X, authentic Dhaka left-hand curb boarding!) front & mid bus passenger doors!
    for door_z in (3.85, -0.45):
        add_box(parts, (0.08, 1.98, 0.92), (1.26, 1.62, door_z), TILE_MATTE_BLACK, mat, bevel=0.015)
        add_box(parts, (0.10, 1.55, 0.72), (1.26, 1.76, door_z), TILE_GLASS_TINT, mat)

    add_box(parts, (2.15, 0.72, 0.08), (0.0, 2.36, -4.74), TILE_GLASS_TINT, mat)
    add_box(parts, (1.42, 0.42, 0.08), (0.0, 0.96, 4.74), TILE_MATTE_BLACK, mat, bevel=0.015)
    for sx in (-0.96, 0.96):
        add_box(parts, (0.38, 0.18, 0.08), (sx, 0.96, 4.75), TILE_HEADLIGHT_GLOW, mat, bevel=0.015)
        add_box(parts, (0.24, 0.56, 0.08), (sx * 1.06, 1.18, -4.75), TILE_TAILLIGHT_GLOW, mat, bevel=0.015)

    obj = join_and_finalize(parts, "Vehicle_City_Bus", smooth=False)
    build_collider_box("Vehicle_City_Bus_COL", (2.54, 3.35, 9.60), (0.0, 1.675, 0.0), mat)
    return obj


# ============================================================================
# 4. DHAKA METROPOLITAN POLICE (DMP) PATROL SUV (`Vehicle_Police_Suv`)
# ============================================================================
def build_police_suv(mat):
    parts = []
    wr = 0.40
    for sx in (-0.88, 0.88):
        add_wheel(parts, (sx, wr, 1.44), wr, 0.28, mat, segs=16)
        add_wheel(parts, (sx, wr, -1.40), wr, 0.28, mat, segs=16)

    add_box(parts, (1.76, 0.22, 4.46), (0.0, 0.44, 0.0), TILE_MATTE_BLACK, mat)
    for sx in (-0.94, 0.94):
        add_box(parts, (0.14, 0.10, 1.98), (sx, 0.42, 0.02), TILE_MATTE_BLACK, mat, bevel=0.02)
        for wz in (1.44, -1.40):
            add_box(parts, (0.18, 0.26, 0.92), (sx, 0.72, wz), TILE_MATTE_BLACK, mat, bevel=0.04)

    add_box(parts, (1.92, 0.68, 4.62), (0.0, 0.86, 0.0), TILE_POLICE_LIVERY, mat, bevel=0.07)
    add_trapezoid(parts, 1.84, 1.48, 1.72, 1.32, 0.16, (0.0, 1.24, 1.48), TILE_POLICE_LIVERY, mat, top_z_shift=-0.06)
    add_box(parts, (1.16, 0.34, 0.08), (0.0, 0.98, 2.32), TILE_CHROME_TRIM, mat, bevel=0.015)
    add_box(parts, (1.96, 0.22, 0.20), (0.0, 0.58, 2.38), TILE_MATTE_BLACK, mat, bevel=0.03)
    for sx in (-0.42, 0.42):
        add_beam(parts, (sx, 0.56, 2.46), (sx, 1.12, 2.42), 0.036, 0.036, TILE_MATTE_BLACK, mat)
    add_beam(parts, (-0.78, 1.06, 2.42), (0.78, 1.06, 2.42), 0.032, 0.032, TILE_MATTE_BLACK, mat)
    add_beam(parts, (-0.78, 0.82, 2.44), (0.78, 0.82, 2.44), 0.032, 0.032, TILE_MATTE_BLACK, mat)

    add_trapezoid(parts, 1.84, 2.74, 1.56, 2.18, 0.62, (0.0, 1.50, -0.46), TILE_POLICE_LIVERY, mat, top_z_shift=-0.10)
    add_trapezoid(parts, 1.54, 2.80, 1.32, 2.24, 0.48, (0.0, 1.49, -0.46), TILE_GLASS_TINT, mat, top_z_shift=-0.10)
    add_trapezoid(parts, 1.88, 2.26, 1.62, 1.78, 0.44, (0.0, 1.49, -0.50), TILE_GLASS_TINT, mat, top_z_shift=-0.08)
    for sx in (-0.84, 0.84):
        add_box(parts, (0.08, 0.48, 0.12), (sx * 1.04, 1.48, -0.02), TILE_MATTE_BLACK, mat)
        add_box(parts, (0.08, 0.48, 0.14), (sx * 1.04, 1.48, -0.92), TILE_MATTE_BLACK, mat)
        add_box(parts, (0.16, 0.12, 0.10), (sx * 1.22, 1.24, 0.64), TILE_MATTE_BLACK, mat, bevel=0.02)
        add_beam(parts, (sx * 0.82, 1.82, 0.48), (sx * 0.82, 1.82, -1.52), 0.025, 0.025, TILE_MATTE_BLACK, mat)

    add_cyl(parts, 0.36, 0.36, 0.22, (0.0, 0.98, -2.40), TILE_TIRE_RUBBER, mat, segs=14, rot_deg=(90.0, 0.0, 0.0))
    add_cyl(parts, 0.24, 0.24, 0.24, (0.0, 0.98, -2.41), TILE_ALLOY_RIM, mat, segs=14, rot_deg=(90.0, 0.0, 0.0))

    for sx in (-0.72, 0.72):
        add_box(parts, (0.34, 0.18, 0.08), (sx, 1.00, 2.32), TILE_HEADLIGHT_GLOW, mat, bevel=0.015)
        add_box(parts, (0.24, 0.36, 0.08), (sx * 1.12, 1.04, -2.32), TILE_TAILLIGHT_GLOW, mat, bevel=0.015)

    add_box(parts, (1.32, 0.05, 0.26), (0.0, 1.84, 0.14), TILE_MATTE_BLACK, mat)
    add_box(parts, (1.28, 0.14, 0.24), (0.0, 1.93, 0.14), TILE_POLICE_LIGHTBAR, mat, bevel=0.03)

    obj = join_and_finalize(parts, "Vehicle_Police_Suv", smooth=False)
    build_collider_box("Vehicle_Police_Suv_COL", (1.98, 2.00, 4.86), (0.0, 1.00, 0.0), mat)
    return obj


# ============================================================================
# 5. DHAKA CITY SEDAN (`Vehicle_City_Sedan` — Premio / Allion / Corolla Class)
# ============================================================================
def build_city_sedan(mat):
    parts = []
    wr = 0.33
    for sx in (-0.82, 0.82):
        add_wheel(parts, (sx, wr, 1.38), wr, 0.22, mat, segs=16)
        add_wheel(parts, (sx, wr, -1.34), wr, 0.22, mat, segs=16)

    add_box(parts, (1.72, 0.16, 4.38), (0.0, 0.28, 0.0), TILE_MATTE_BLACK, mat, bevel=0.03)
    add_box(parts, (1.80, 0.56, 4.48), (0.0, 0.64, 0.0), TILE_PAINT_WHITE, mat, bevel=0.07)
    add_trapezoid(parts, 1.72, 1.32, 1.56, 1.12, 0.12, (0.0, 0.96, 1.48), TILE_PAINT_WHITE, mat, top_z_shift=-0.08)
    add_trapezoid(parts, 1.74, 0.92, 1.60, 0.78, 0.10, (0.0, 0.96, -1.72), TILE_PAINT_WHITE, mat, top_z_shift=0.05)

    add_trapezoid(parts, 1.66, 2.38, 1.36, 1.36, 0.50, (0.0, 1.18, -0.14), TILE_PAINT_WHITE, mat, top_z_shift=-0.10)
    add_trapezoid(parts, 1.42, 2.44, 1.18, 1.42, 0.40, (0.0, 1.17, -0.14), TILE_GLASS_TINT, mat, top_z_shift=-0.10)
    add_trapezoid(parts, 1.70, 1.82, 1.42, 1.18, 0.38, (0.0, 1.17, -0.14), TILE_GLASS_TINT, mat, top_z_shift=-0.08)
    for sx in (-0.78, 0.78):
        add_box(parts, (0.06, 0.40, 0.11), (sx, 1.18, -0.12), TILE_MATTE_BLACK, mat)

    add_box(parts, (0.98, 0.20, 0.07), (0.0, 0.68, 2.24), TILE_CHROME_TRIM, mat, bevel=0.015)
    add_box(parts, (1.28, 0.14, 0.07), (0.0, 0.42, 2.25), TILE_MATTE_BLACK, mat, bevel=0.015)
    for sx in (-0.72, 0.72):
        add_box(parts, (0.34, 0.14, 0.08), (sx, 0.72, 2.24), TILE_HEADLIGHT_GLOW, mat, bevel=0.015)
        add_box(parts, (0.38, 0.15, 0.08), (sx, 0.78, -2.24), TILE_TAILLIGHT_GLOW, mat, bevel=0.015)
        add_box(parts, (0.14, 0.09, 0.10), (sx * 1.30, 0.98, 0.54), TILE_PAINT_WHITE, mat, bevel=0.02)
        add_box(parts, (0.04, 0.04, 0.14), (sx * 1.26, 0.80, 0.22), TILE_CHROME_TRIM, mat)
        add_box(parts, (0.04, 0.04, 0.14), (sx * 1.26, 0.80, -0.58), TILE_CHROME_TRIM, mat)

    obj = join_and_finalize(parts, "Vehicle_City_Sedan", smooth=False)
    build_collider_box("Vehicle_City_Sedan_COL", (1.82, 1.46, 4.56), (0.0, 0.73, 0.0), mat)
    return obj


# ============================================================================
# 6. DHAKA COMPACT URBAN HATCHBACK (`Vehicle_Hatchback` — Aqua / Fit Class)
# ============================================================================
def build_hatchback(mat):
    parts = []
    wr = 0.31
    for sx in (-0.78, 0.78):
        add_wheel(parts, (sx, wr, 1.22), wr, 0.21, mat, segs=16)
        add_wheel(parts, (sx, wr, -1.18), wr, 0.21, mat, segs=16)

    add_box(parts, (1.64, 0.16, 3.78), (0.0, 0.27, 0.0), TILE_MATTE_BLACK, mat, bevel=0.03)
    add_box(parts, (1.72, 0.56, 3.88), (0.0, 0.62, 0.0), TILE_PAINT_WHITE, mat, bevel=0.07)
    add_trapezoid(parts, 1.64, 0.98, 1.50, 0.82, 0.12, (0.0, 0.94, 1.38), TILE_PAINT_WHITE, mat, top_z_shift=-0.08)

    add_trapezoid(parts, 1.62, 2.52, 1.36, 1.72, 0.56, (0.0, 1.20, -0.34), TILE_PAINT_WHITE, mat, top_z_shift=-0.22)
    add_trapezoid(parts, 1.38, 2.58, 1.18, 1.78, 0.44, (0.0, 1.19, -0.34), TILE_GLASS_TINT, mat, top_z_shift=-0.21)
    add_trapezoid(parts, 1.66, 2.02, 1.42, 1.46, 0.42, (0.0, 1.19, -0.36), TILE_GLASS_TINT, mat, top_z_shift=-0.18)
    for sx in (-0.76, 0.76):
        add_box(parts, (0.06, 0.44, 0.11), (sx, 1.19, -0.18), TILE_MATTE_BLACK, mat)
        add_box(parts, (0.06, 0.44, 0.12), (sx, 1.19, -0.96), TILE_MATTE_BLACK, mat)
    add_box(parts, (1.38, 0.07, 0.22), (0.0, 1.46, -1.52), TILE_MATTE_BLACK, mat, bevel=0.015)

    add_box(parts, (0.94, 0.22, 0.07), (0.0, 0.58, 1.94), TILE_MATTE_BLACK, mat, bevel=0.015)
    for sx in (-0.66, 0.66):
        add_box(parts, (0.30, 0.15, 0.08), (sx, 0.74, 1.94), TILE_HEADLIGHT_GLOW, mat, bevel=0.015)
        add_box(parts, (0.24, 0.36, 0.08), (sx * 1.12, 0.92, -1.94), TILE_TAILLIGHT_GLOW, mat, bevel=0.015)
        add_box(parts, (0.14, 0.09, 0.10), (sx * 1.32, 0.98, 0.54), TILE_PAINT_WHITE, mat, bevel=0.02)

    obj = join_and_finalize(parts, "Vehicle_Hatchback", smooth=False)
    build_collider_box("Vehicle_Hatchback_COL", (1.74, 1.52, 3.94), (0.0, 0.76, 0.0), mat)
    return obj


# ============================================================================
# 7. W4 NEW: CLASSIC DHAKA COMMUTER BICYCLE + PEDALING CYCLIST (`Vehicle_Bicycle`)
# ============================================================================
def build_commuter_bicycle(mat):
    parts = []
    wr = 0.34  # 26-inch spoked commuter bicycle wheels grounded cleanly at y=0.000m!
    add_wheel(parts, (0.0, wr, 0.58), wr, 0.055, mat, segs=18, is_spoked_rickshaw=True)
    add_wheel(parts, (0.0, wr, -0.58), wr, 0.055, mat, segs=18, is_spoked_rickshaw=True)

    # Classic Crimson Tubular Steel Diamond Frame (Atlas/Phoenix Dhaka commuter bike!)
    head_top = (0.0, 0.88, 0.42)
    head_bot = (0.0, 0.72, 0.47)
    bb = (0.0, 0.32, -0.06)
    seat_top = (0.0, 0.86, -0.22)
    rear_hub = (0.0, wr, -0.58)
    front_hub = (0.0, wr, 0.58)

    # Front fork blades + head tube + diamond frame tubes + twin chainstays & seatstays
    for sx in (-0.045, 0.045):
        add_beam(parts, (sx, front_hub[1], front_hub[2]), (sx * 0.45, head_bot[1], head_bot[2]), 0.016, 0.018, TILE_BIKE_FRAME_RED, mat, segs=8)
        add_beam(parts, (sx, rear_hub[1], rear_hub[2]), (sx * 0.35, bb[1], bb[2]), 0.015, 0.016, TILE_BIKE_FRAME_RED, mat, segs=8)
        add_beam(parts, (sx, rear_hub[1], rear_hub[2]), (sx * 0.35, seat_top[1] - 0.04, seat_top[2]), 0.014, 0.015, TILE_BIKE_FRAME_RED, mat, segs=8)
    add_beam(parts, head_bot, head_top, 0.022, 0.022, TILE_BIKE_FRAME_RED, mat, segs=8)
    add_beam(parts, head_top, seat_top, 0.020, 0.020, TILE_BIKE_FRAME_RED, mat, segs=8)
    add_beam(parts, head_bot, bb, 0.022, 0.022, TILE_BIKE_FRAME_RED, mat, segs=8)
    add_beam(parts, bb, (0.0, 0.94, -0.24), 0.018, 0.018, TILE_CHROME_TRIM, mat, segs=8)

    # Sweeping Chrome Handlebars, Rubber Grips, Leather Saddle, Crank & Rear Steel Luggage Carrier Rack!
    add_beam(parts, head_top, (0.0, 1.02, 0.38), 0.018, 0.018, TILE_CHROME_TRIM, mat, segs=8)
    add_beam(parts, (-0.30, 1.03, 0.28), (0.0, 1.03, 0.38), 0.015, 0.015, TILE_CHROME_TRIM, mat, segs=8)
    add_beam(parts, (0.30, 1.03, 0.28), (0.0, 1.03, 0.38), 0.015, 0.015, TILE_CHROME_TRIM, mat, segs=8)
    add_box(parts, (0.16, 0.07, 0.25), (0.0, 0.96, -0.25), TILE_MATTE_BLACK, mat, bevel=0.02)
    # Chainring disc + front/rear curved chrome mudguards + rear steel carrier rack + headlamp!
    add_cyl(parts, 0.095, 0.095, 0.03, (-0.055, 0.32, -0.06), TILE_CHROME_TRIM, mat, segs=12, rot_deg=(0.0, 0.0, 90.0))
    add_box(parts, (0.09, 0.06, 0.42), (0.0, 0.70, 0.56), TILE_CHROME_TRIM, mat, rot_deg=(12.0, 0.0, 0.0), bevel=0.015)
    add_box(parts, (0.09, 0.06, 0.46), (0.0, 0.70, -0.58), TILE_CHROME_TRIM, mat, rot_deg=(-12.0, 0.0, 0.0), bevel=0.015)
    add_box(parts, (0.18, 0.04, 0.44), (0.0, 0.76, -0.64), TILE_MATTE_BLACK, mat, bevel=0.01)
    for sx in (-0.08, 0.08):
        add_beam(parts, (sx, rear_hub[1], rear_hub[2]), (sx, 0.75, -0.78), 0.010, 0.010, TILE_MATTE_BLACK, mat, segs=6)
    add_cyl(parts, 0.042, 0.042, 0.07, (0.0, 0.91, 0.50), TILE_HEADLIGHT_GLOW, mat, segs=10, rot_deg=(90.0, 0.0, 0.0))
    add_box(parts, (0.06, 0.05, 0.03), (0.0, 0.74, -0.87), TILE_TAILLIGHT_GLOW, mat)

    # Sculpted Seated Bangladeshi Commuter Cyclist mid-pedal!
    add_seated_rider(
        parts,
        mat,
        hip_sp=(0.0, 1.04, -0.25),
        lean_fwd_m=0.18,
        hand_l_sp=(0.28, 1.04, 0.29),
        hand_r_sp=(-0.28, 1.04, 0.29),
        knee_l_sp=(0.14, 0.78, 0.06),
        knee_r_sp=(-0.14, 0.62, -0.02),
        foot_l_sp=(0.12, 0.45, -0.04),
        foot_r_sp=(-0.12, 0.22, -0.08),
        shirt_tile=TILE_RIDER_SHIRT_BLUE,
        pants_tile=TILE_MATTE_BLACK,
        helmet=False,
        gamcha=False,
        scale=0.94,
    )

    obj = join_and_finalize(parts, "Vehicle_Bicycle", smooth=False)
    build_collider_box("Vehicle_Bicycle_COL", (0.68, 1.72, 1.86), (0.0, 0.86, 0.0), mat)
    return obj


# ============================================================================
# 8. W4 NEW: DHAKA 150cc COMMUTER MOTORBIKE + HELMETED RIDER (`Vehicle_Motorbike`)
# ============================================================================
def build_commuter_motorbike(mat):
    parts = []
    wr = 0.31  # 17-inch street sport motorbike tires grounded at y=0.000m!
    add_wheel(parts, (0.0, wr, 0.68), wr, 0.12, mat, segs=16)
    add_wheel(parts, (0.0, wr, -0.66), wr, 0.14, mat, segs=16)

    # Matte-Black Frame, Finned 150cc Engine Block, Swingarm & Twin Chrome Rear Shocks!
    add_box(parts, (0.32, 0.34, 0.56), (0.0, 0.46, 0.06), TILE_MATTE_BLACK, mat, bevel=0.03)
    add_box(parts, (0.36, 0.16, 0.28), (0.0, 0.42, 0.08), TILE_CHROME_TRIM, mat, bevel=0.02)  # Engine side casing
    for sx in (-0.11, 0.11):
        add_beam(parts, (sx, wr, -0.66), (sx, 0.40, -0.14), 0.025, 0.028, TILE_MATTE_BLACK, mat, segs=8)
        add_beam(parts, (sx * 1.1, wr + 0.06, -0.60), (sx * 1.1, 0.72, -0.34), 0.022, 0.022, TILE_CHROME_TRIM, mat, segs=8)
        # Angled Chrome Telescopic Front Forks
        add_beam(parts, (sx * 0.95, wr, 0.68), (sx * 0.85, 0.94, 0.40), 0.024, 0.026, TILE_CHROME_TRIM, mat, segs=8)

    # Upswept Chrome & Matte-Black 150cc Street Exhaust Muffler on right side (-X)
    add_beam(parts, (-0.12, 0.32, 0.18), (-0.19, 0.28, -0.22), 0.028, 0.032, TILE_CHROME_TRIM, mat, segs=8)
    add_beam(parts, (-0.19, 0.28, -0.22), (-0.21, 0.44, -0.78), 0.048, 0.056, TILE_MATTE_BLACK, mat, segs=10)
    add_cyl(parts, 0.045, 0.045, 0.06, (-0.21, 0.45, -0.80), TILE_CHROME_TRIM, mat, segs=10, rot_deg=(76.0, 0.0, 0.0))

    # Sculpted Crimson Teardrop Fuel Tank, Side Fairing Shrouds, Stepped Seat & Tail Cowl!
    add_trapezoid(parts, 0.36, 0.58, 0.28, 0.44, 0.24, (0.0, 0.80, 0.20), TILE_BIKE_FRAME_RED, mat, top_z_shift=-0.04)
    add_box(parts, (0.40, 0.18, 0.32), (0.0, 0.70, 0.32), TILE_BIKE_FRAME_RED, mat, rot_deg=(14.0, 0.0, 0.0), bevel=0.03)
    add_box(parts, (0.28, 0.14, 0.74), (0.0, 0.76, -0.34), TILE_MATTE_BLACK, mat, rot_deg=(-5.0, 0.0, 0.0), bevel=0.035)
    add_trapezoid(parts, 0.30, 0.46, 0.22, 0.36, 0.14, (0.0, 0.72, -0.66), TILE_BIKE_FRAME_RED, mat, top_z_shift=-0.04)

    # Front Mudguard, Sharp Streetfighter Headlight Visor Cowl, Glowing LED Headlamp, Mirrors & Taillight!
    add_box(parts, (0.16, 0.08, 0.42), (0.0, 0.62, 0.68), TILE_BIKE_FRAME_RED, mat, rot_deg=(16.0, 0.0, 0.0), bevel=0.025)
    add_trapezoid(parts, 0.28, 0.26, 0.22, 0.18, 0.26, (0.0, 0.94, 0.52), TILE_BIKE_FRAME_RED, mat, top_z_shift=-0.06)
    add_box(parts, (0.22, 0.14, 0.08), (0.0, 0.90, 0.64), TILE_HEADLIGHT_GLOW, mat, rot_deg=(-12.0, 0.0, 0.0), bevel=0.02)
    add_box(parts, (0.18, 0.14, 0.05), (0.0, 1.07, 0.48), TILE_GLASS_TINT, mat, rot_deg=(-28.0, 0.0, 0.0))
    add_box(parts, (0.18, 0.09, 0.06), (0.0, 0.78, -0.90), TILE_TAILLIGHT_GLOW, mat, bevel=0.015)
    # Clip-on handlebars + twin rearview mirrors
    add_beam(parts, (-0.36, 0.94, 0.34), (0.36, 0.94, 0.34), 0.018, 0.018, TILE_MATTE_BLACK, mat, segs=8)
    for sx in (-0.28, 0.28):
        add_beam(parts, (sx * 0.85, 0.96, 0.38), (sx * 1.18, 1.12, 0.42), 0.010, 0.010, TILE_MATTE_BLACK, mat, segs=6)
        add_box(parts, (0.11, 0.07, 0.03), (sx * 1.22, 1.13, 0.42), TILE_MATTE_BLACK, mat, bevel=0.01)

    # Sculpted Helmeted Dhaka Commuter Motorbike Rider!
    add_seated_rider(
        parts,
        mat,
        hip_sp=(0.0, 0.86, -0.24),
        lean_fwd_m=0.19,
        hand_l_sp=(0.32, 0.95, 0.34),
        hand_r_sp=(-0.32, 0.95, 0.34),
        knee_l_sp=(0.20, 0.68, 0.12),
        knee_r_sp=(-0.20, 0.68, 0.12),
        foot_l_sp=(0.18, 0.36, -0.02),
        foot_r_sp=(-0.18, 0.36, -0.02),
        shirt_tile=TILE_MATTE_BLACK,
        pants_tile=TILE_RIDER_SHIRT_BLUE,
        helmet=True,
        gamcha=False,
        scale=0.95,
    )

    obj = join_and_finalize(parts, "Vehicle_Motorbike", smooth=False)
    build_collider_box("Vehicle_Motorbike_COL", (0.84, 1.56, 2.12), (0.0, 0.78, 0.0), mat)
    return obj


# ============================================================================
# 9. W4 NEW: ICONIC BANGLADESHI HIACE MICROBUS / VAN (`Vehicle_Microbus`)
# ============================================================================
def build_microbus_van(mat):
    parts = []
    wr = 0.35
    for sx in (-0.84, 0.84):
        add_wheel(parts, (sx, wr, 1.46), wr, 0.24, mat, segs=16)
        add_wheel(parts, (sx, wr, -1.38), wr, 0.24, mat, segs=16)

    # Rugged Commercial Van Lower Chassis & Front/Rear Bumpers
    add_box(parts, (1.78, 0.20, 4.58), (0.0, 0.32, 0.0), TILE_MATTE_BLACK, mat, bevel=0.03)
    add_box(parts, (1.88, 0.28, 0.22), (0.0, 0.44, 2.30), TILE_MATTE_BLACK, mat, bevel=0.03)
    add_box(parts, (1.88, 0.26, 0.20), (0.0, 0.44, -2.30), TILE_MATTE_BLACK, mat, bevel=0.03)

    # Main Sculpted High-Roof HiAce Van Body w/ Bangladeshi Royal-Blue & Vermilion Highway Stripe!
    add_box(parts, (1.86, 0.80, 4.66), (0.0, 0.86, 0.0), TILE_MICROBUS_STRIPE, mat, bevel=0.06)
    # Crisp Royal-Blue & Vermilion side belt molding accent
    for sx in (-0.94, 0.94):
        add_box(parts, (0.03, 0.12, 4.46), (sx, 0.92, 0.0), TILE_MICROBUS_STRIPE, mat)
    # Sleek low-profile Semi-Bonnet Cab-Over Nose + Chrome Radiator Grille
    add_trapezoid(parts, 1.82, 0.56, 1.72, 0.36, 0.16, (0.0, 1.32, 2.04), TILE_PAINT_WHITE, mat, top_z_shift=-0.09)
    add_box(parts, (1.06, 0.24, 0.08), (0.0, 0.86, 2.34), TILE_CHROME_TRIM, mat)

    # Tall Panoramic Microbus Cabin Greenhouse (Bold Raked Front Windshield + Full Side Passenger Glass + B/C/D Pillars!)
    add_trapezoid(parts, 1.82, 4.24, 1.62, 3.62, 0.74, (0.0, 1.64, -0.18), TILE_PAINT_WHITE, mat, top_z_shift=-0.16)
    add_trapezoid(parts, 1.56, 4.28, 1.38, 3.68, 0.60, (0.0, 1.63, -0.18), TILE_GLASS_TINT, mat, top_z_shift=-0.15)
    add_trapezoid(parts, 1.86, 3.56, 1.66, 3.02, 0.54, (0.0, 1.64, -0.26), TILE_GLASS_TINT, mat, top_z_shift=-0.12)
    for sx in (-0.84, 0.84):
        for pz in (0.72, -0.22, -1.16):
            add_box(parts, (0.08, 0.56, 0.11), (sx * 1.05, 1.64, pz), TILE_MATTE_BLACK, mat)
        add_box(parts, (0.14, 0.22, 0.08), (sx * 1.24, 1.36, 1.66), TILE_MATTE_BLACK, mat)

    # Signature Bangladeshi Highway Roof Luggage Carrier Rack (Chrome Rails + Crossbars!)
    for sx in (-0.64, 0.64):
        add_beam(parts, (sx, 2.08, 1.08), (sx, 2.08, -1.68), 0.020, 0.020, TILE_CHROME_TRIM, mat, segs=6)
        for sz in (0.92, -0.30, -1.52):
            add_beam(parts, (sx, 1.98, sz), (sx, 2.08, sz), 0.016, 0.016, TILE_MATTE_BLACK, mat, segs=6)
    for sz in (1.06, 0.36, -0.34, -1.04, -1.66):
        add_beam(parts, (-0.64, 2.08, sz), (0.64, 2.08, sz), 0.016, 0.016, TILE_CHROME_TRIM, mat, segs=6)

    # Wide Bright LED Headlamps & Tall Commercial Vertical Taillights
    for sx in (-0.70, 0.70):
        add_box(parts, (0.34, 0.18, 0.08), (sx, 0.94, 2.34), TILE_HEADLIGHT_GLOW, mat, bevel=0.015)
        add_box(parts, (0.20, 0.44, 0.08), (sx * 1.12, 1.00, -2.34), TILE_TAILLIGHT_GLOW, mat, bevel=0.015)

    obj = join_and_finalize(parts, "Vehicle_Microbus", smooth=False)
    build_collider_box("Vehicle_Microbus_COL", (1.90, 2.10, 4.82), (0.0, 1.05, 0.0), mat)
    return obj


def export_glb(filepath):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(
        filepath=filepath,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_texcoords=True,
        export_normals=True,
        export_tangents=True,
        export_materials="EXPORT",
        export_image_format="NONE",
        export_draco_mesh_compression_enable=False,
    )
    print(f"[Dhaka Blender Studio] Exported {filepath} ({os.path.getsize(filepath)/1024:.1f} KB)")


def render_fleet_preview(png_path):
    """Renders all 9 Dhaka Vehicle Fleet heroes + riders in a crisp 3-row EEVEE studio lineup for visual audit!"""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1440
    scene.render.resolution_y = 860
    scene.render.filepath = png_path

    for obj in list(bpy.data.objects):
        if obj.name.endswith("_COL"):
            obj.hide_render = True

    # Arrange all 9 hero vehicles (front row: Bicycle, Motorbike, Rickshaw, CNG;
    # middle row: Microbus, Sedan, Hatchback, Police SUV; back row: City Bus!)
    layout = [
        ("Vehicle_Bicycle", (-5.0, 0.0, 4.4), 38.0),
        ("Vehicle_Motorbike", (-2.1, 0.0, 4.5), 32.0),
        ("Vehicle_Cycle_Rickshaw", (1.2, 0.0, 4.2), -34.0),
        ("Vehicle_Cng_Auto", (4.8, 0.0, 3.8), -52.0),
        ("Vehicle_Microbus", (-5.4, 0.0, -0.4), 34.0),
        ("Vehicle_City_Sedan", (-0.8, 0.0, -0.4), 24.0),
        ("Vehicle_Hatchback", (3.2, 0.0, -0.4), -28.0),
        ("Vehicle_Police_Suv", (7.2, 0.0, -0.6), -30.0),
        ("Vehicle_City_Bus", (0.2, 0.0, -6.2), -24.0),
    ]
    for name, loc_sp, yaw_deg in layout:
        o = bpy.data.objects.get(name)
        if o:
            o.location = sp(*loc_sp)
            o.rotation_euler = Euler((0.0, 0.0, math.radians(yaw_deg)), "XYZ")

    # Grounded dark asphalt studio floor at y = 0.000m (verifies exact wheel grounding across all 9 vehicles!)
    bpy.ops.mesh.primitive_plane_add(size=56.0, location=sp(0.0, 0.0, 0.0))
    floor = bpy.context.active_object
    fmat = bpy.data.materials.new("Studio_Dhaka_Asphalt")
    fmat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.15, 0.16, 0.18, 1.0)
    fmat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.78
    floor.data.materials.append(fmat)

    world = bpy.data.worlds.new("Fleet_Studio")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.22, 0.30, 0.42, 1.0)
        bg.inputs["Strength"].default_value = 1.25

    bpy.ops.object.light_add(type="SUN", location=(6.0, -10.0, 12.0))
    sun = bpy.context.active_object
    sun.data.energy = 4.0
    sun.rotation_euler = Euler((math.radians(42), math.radians(14), math.radians(32)), "XYZ")

    cam_pos = sp(0.8, 6.2, 16.2)
    target = sp(0.6, 1.15, -0.6)
    bpy.ops.object.camera_add(location=cam_pos)
    cam = bpy.context.active_object
    cam.data.lens = 35.0
    cam.rotation_euler = (target - cam_pos).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka Blender Studio] Rendered 9-Vehicle Dhaka Fleet + Riders EEVEE preview -> {png_path}")


def main():
    preview_dir = parse_cli_preview_dir()
    reset_scene()
    alb, orm, emi = generate_vehicles_pbr_atlas()
    mat = create_atlas_material(alb, orm, emi)

    build_cng_auto(mat)
    build_cycle_rickshaw(mat)
    build_city_bus(mat)
    build_police_suv(mat)
    build_city_sedan(mat)
    build_hatchback(mat)
    build_commuter_bicycle(mat)
    build_commuter_motorbike(mat)
    build_microbus_van(mat)

    blend_path = os.path.join(OUT_BLEND_DIR, "dhaka_vehicles.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "dhaka_vehicles.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_fleet_preview(os.path.join(preview_dir, "dhaka_vehicles_w4_preview.png"))


if __name__ == "__main__":
    main()
