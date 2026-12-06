"""
Spielcade Engine v3.5 — World Expansion Milestone W3: High-Detail Anti-Repetition
Bangladesh Open-World Architecture Pack (`tools/blender/build_dhaka_world_buildings.py`)

Run headless in Blender 5.3:
  "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --python tools/blender/build_dhaka_world_buildings.py

Outputs:
  - assets-raw/dhaka-horizon/textures/dhaka_world_buildings_albedo.png   (1024x1024 4x4 PBR Atlas)
  - assets-raw/dhaka-horizon/textures/dhaka_world_buildings_orm.png      (1024x1024 AO/Roughness/Metallic)
  - assets-raw/dhaka-horizon/textures/dhaka_world_buildings_emissive.png (1024x1024 Dusk-Reactive Windows/Lanterns)
  - assets-raw/dhaka-horizon/models/dhaka_world_buildings.glb            (8 sculpted HD buildings + 8 _COL)
  - C:/Users/DELL/.gemini/antigravity/brain/fb188714-e6d5-4cab-a707-731c34bdf891/dhaka_world_buildings_preview.png
"""

import math
import os
import bpy
import bmesh
from mathutils import Vector, Euler

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
OUT_MODEL_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "models")
OUT_TEX_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "textures")
PREVIEW_PATH = (
    r"C:\Users\DELL\.gemini\antigravity\brain\fb188714-e6d5-4cab-a707-731c34bdf891"
    r"\dhaka_world_buildings_preview.png"
)

os.makedirs(OUT_MODEL_DIR, exist_ok=True)
os.makedirs(OUT_TEX_DIR, exist_ok=True)

# 4x4 Architectural PBR Atlas Tile Coordinates (tx, ty)
TILE_GLASS_CURTAIN = (0, 0)     # Modern Dhaka Skyscraper reflective blue-teal mullion glazing + warm lit floors
TILE_TOWER_CONCRETE = (1, 0)    # Clean architectural stone/aluminum cladding ribs
TILE_RED_BRICK = (2, 0)         # Authentic weathered Bengal red terracotta clay brickwork
TILE_PLASTER_WARM = (3, 0)      # Warm sunlit cream-ochre Dhaka limewash stucco

TILE_APART_WINDOWS = (0, 1)     # Recessed residential balconies, shutters & warm dusk-glow windows
TILE_CORRUGATED_TIN = (1, 1)    # Authentic rural Bangladesh silver-weathered corrugated roof tin (`Dheu Tin`)
TILE_BAMBOO_WEAVE = (2, 1)      # Woven rural bamboo mat wall (`Chatai`) with dark timber cross-framing
TILE_THATCH_STRAW = (3, 1)      # Golden braided paddy-straw thatched cottage roof & haystacks

TILE_MARKET_AWNING = (0, 2)     # Vibrant Old Dhaka bazaar striped red/amber/teal fabric canopy
TILE_PRODUCE_CRATES = (1, 2)    # Stacked colorful bazaar fruits, vegetables, spices & woven baskets
TILE_MARKET_SIGN = (2, 2)       # Illuminated emerald/gold/crimson Bengali commercial shop fascia signboard
TILE_MOSQUE_MARBLE = (3, 2)     # Crisp white sculpted heritage mosque plaster & recessed arch reliefs

TILE_MOSQUE_DOME = (0, 3)       # Luminous emerald-teal & ivory mosaic mosque dome tiles
TILE_GOLD_TRIM = (1, 3)         # Polished brass crescent finials, spire bands & warm lanterns
TILE_DARK_TIMBER = (2, 3)       # Weathered teak beams, barn double-doors, stilts & railings
TILE_WARM_GLOW = (3, 3)         # Glowing warm tungsten market bulbs, cottage oil-lamps & lobby portals


def clamp01(v):
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def hash2(ix, iy):
    n = (ix * 374761393 + iy * 668265263) ^ (ix * 1274126177)
    n = (n ^ (n >> 13)) * 1274126177
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def smooth_noise(x, y):
    ix, iy = int(math.floor(x)), int(math.floor(y))
    fx, fy = x - ix, y - iy
    ux = fx * fx * (3.0 - 2.0 * fx)
    uy = fy * fy * (3.0 - 2.0 * fy)
    a = hash2(ix, iy)
    b = hash2(ix + 1, iy)
    c = hash2(ix, iy + 1)
    d = hash2(ix + 1, iy + 1)
    return (a * (1.0 - ux) + b * ux) * (1.0 - uy) + (c * (1.0 - ux) + d * ux) * uy


def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def generate_buildings_pbr_atlas(size=1024):
    tile = size // 4
    albedo_px = [0.0] * (size * size * 4)
    orm_px = [0.0] * (size * size * 4)
    emissive_px = [0.0] * (size * size * 4)

    for ty in range(4):
        for tx in range(4):
            key = (tx, ty)
            ox, oy = tx * tile, ty * tile
            for ly in range(tile):
                v = ly / float(tile)
                py = oy + ly
                row_off = py * size
                for lx in range(tile):
                    u = lx / float(tile)
                    px = ox + lx
                    idx = (row_off + px) * 4

                    n1 = smooth_noise(u * 12.0 + tx * 3.1, v * 12.0 + ty * 4.7)
                    n2 = smooth_noise(u * 36.0 + tx * 7.3, v * 36.0 + ty * 9.1)
                    grit = (hash2(lx + tx * 29, ly + ty * 43) - 0.5) * 0.05

                    r, g, b = 0.72, 0.70, 0.66
                    ao, rough, metal = 0.90, 0.86, 0.02
                    er, eg, eb = 0.0, 0.0, 0.0

                    if key == TILE_GLASS_CURTAIN:
                        # Modern Gulshan skyscraper: 4 cols x 6 floor panes with aluminum mullions & warm interior offices!
                        fu = (u * 4.0) % 1.0
                        fv = (v * 6.0) % 1.0
                        col_i = int(u * 4.0)
                        row_i = int(v * 6.0)
                        is_frame = fu < 0.10 or fu > 0.90 or fv < 0.16 or fv > 0.90
                        if is_frame:
                            r, g, b = 0.24 + grit, 0.27 + grit, 0.31 + grit
                            ao, rough, metal = 0.85, 0.42, 0.75
                        else:
                            room_h = hash2(col_i * 17 + 3, row_i * 31 + 7)
                            sky_refl = 0.78 + 0.22 * fv
                            r = 0.10 * sky_refl + n1 * 0.05
                            g = 0.24 * sky_refl + n1 * 0.07
                            b = 0.38 * sky_refl + n1 * 0.08
                            ao, rough, metal = 0.95, 0.14, 0.62
                            if room_h > 0.48:
                                # Warm golden-cream & soft cyan modern office lighting!
                                if room_h > 0.78:
                                    er, eg, eb = 0.42, 0.68, 0.86
                                else:
                                    er, eg, eb = 0.88, 0.66, 0.36
                    elif key == TILE_TOWER_CONCRETE:
                        seam_v = 1.0 if ((v * 6.0) % 1.0) < 0.05 else 0.0
                        seam_u = 1.0 if ((u * 4.0) % 1.0) < 0.04 else 0.0
                        seam = max(seam_v, seam_u)
                        base = 0.74 + 0.08 * n1 + grit
                        r = base * (1.0 - seam * 0.22)
                        g = (base - 0.01) * (1.0 - seam * 0.22)
                        b = (base - 0.02) * (1.0 - seam * 0.22)
                        ao, rough, metal = 0.92 - seam * 0.20, 0.76, 0.06
                    elif key == TILE_RED_BRICK:
                        row = int(v * 14.0)
                        rv = (v * 14.0) % 1.0
                        ru = (u * 7.0 + (0.5 if row % 2 else 0.0)) % 1.0
                        mortar = 1.0 if (rv < 0.12 or ru < 0.08) else 0.0
                        if mortar > 0.5:
                            r, g, b = 0.62 + grit, 0.58 + grit, 0.52 + grit
                            ao, rough = 0.76, 0.94
                        else:
                            bh = hash2(int(u * 7.0 + (0.5 if row % 2 else 0.0)) + row * 13, row * 23)
                            r = 0.56 + 0.14 * bh + grit
                            g = 0.23 + 0.08 * bh + grit * 0.7
                            b = 0.15 + 0.05 * bh + grit * 0.5
                            ao, rough = 0.90, 0.90
                    elif key == TILE_PLASTER_WARM:
                        weather = clamp01(1.0 - v * 0.22) * 0.08
                        r = 0.88 - weather + (n1 - 0.5) * 0.08 + grit
                        g = 0.83 - weather + (n1 - 0.5) * 0.07 + grit
                        b = 0.74 - weather + (n1 - 0.5) * 0.06 + grit
                        ao, rough = 0.90 - weather, 0.89
                    elif key == TILE_APART_WINDOWS:
                        # 3 cols x 4 rows of Dhaka recessed apartment windows with shutters & warm home lights
                        fu = (u * 3.0) % 1.0
                        fv = (v * 4.0) % 1.0
                        ci, ri = int(u * 3.0), int(v * 4.0)
                        in_win = (0.18 < fu < 0.82) and (0.20 < fv < 0.82)
                        if in_win:
                            pane_bar = (abs(fu - 0.5) < 0.04) or (abs(fv - 0.52) < 0.04)
                            if pane_bar:
                                r, g, b = 0.22, 0.18, 0.15
                                ao, rough = 0.82, 0.78
                            else:
                                wh = hash2(ci * 19 + 5, ri * 29 + 11)
                                r, g, b = 0.12, 0.16, 0.22
                                ao, rough, metal = 0.90, 0.22, 0.35
                                if wh > 0.38:
                                    er, eg, eb = 0.95, 0.68, 0.32
                        else:
                            sill = 1.0 if (0.14 < fv <= 0.20 and 0.14 < fu < 0.86) else 0.0
                            r = (0.85 if sill < 0.5 else 0.68) + (n1 - 0.5) * 0.07 + grit
                            g = (0.79 if sill < 0.5 else 0.64) + (n1 - 0.5) * 0.06 + grit
                            b = (0.71 if sill < 0.5 else 0.58) + (n1 - 0.5) * 0.05 + grit
                            ao, rough = 0.90 - sill * 0.12, 0.88
                    elif key == TILE_CORRUGATED_TIN:
                        # Classic rural Bangladesh corrugated steel roof (`Dheu Tin`) with sunlit ridges & faint warm patina
                        rib = math.sin(u * 130.0) * 0.11
                        seam = 1.0 if ((v * 3.0) % 1.0) < 0.03 else 0.0
                        patina = clamp01((n1 * 0.7 + n2 * 0.3 - 0.58) * 2.5) * 0.45
                        base_g = (0.58 + rib) * (1.0 - seam * 0.30)
                        r = base_g * (1.0 - patina) + 0.48 * patina + grit
                        g = base_g * (1.0 - patina) + 0.30 * patina + grit
                        b = (base_g + 0.03) * (1.0 - patina) + 0.18 * patina + grit
                        ao, rough, metal = 0.86 + rib * 0.5, 0.54 + patina * 0.32, 0.62 - patina * 0.40
                    elif key == TILE_BAMBOO_WEAVE:
                        # Authentic rural Bangladesh woven bamboo `Chatai` wall mat with horizontal/vertical diagonal checks!
                        diag = ((int(u * 26.0) + int(v * 26.0)) % 2)
                        strand = math.sin((u if diag == 0 else v) * 165.0) * 0.05
                        beam = 1.0 if (u < 0.06 or u > 0.94 or abs(v - 0.5) < 0.035) else 0.0
                        if beam > 0.5:
                            r, g, b = 0.28 + grit, 0.21 + grit, 0.13 + grit
                            ao, rough = 0.80, 0.92
                        else:
                            tone = 0.54 + (0.07 if diag else -0.04) + strand + (n1 - 0.5) * 0.08
                            r, g, b = tone + 0.08, tone * 0.90, tone * 0.56
                            ao, rough = 0.86, 0.92
                    elif key == TILE_THATCH_STRAW:
                        # Golden bundled rice-paddy straw thatch roof & haystacks!
                        straw = math.sin(u * 140.0 + n1 * 7.0) * 0.07
                        tier = 1.0 if ((v * 6.0) % 1.0) < 0.08 else 0.0
                        shade = 1.0 - tier * 0.26
                        r = (0.68 + straw + (n1 - 0.5) * 0.10) * shade + grit
                        g = (0.55 + straw * 0.85 + (n1 - 0.5) * 0.08) * shade + grit
                        b = (0.27 + straw * 0.50 + (n1 - 0.5) * 0.05) * shade + grit
                        ao, rough = 0.84 - tier * 0.18, 0.96
                    elif key == TILE_MARKET_AWNING:
                        # Bold Old Dhaka Haat Bazaar striped cloth canopy (crimson, golden-ochre, emerald & cream!)
                        band = int(u * 8.0) % 4
                        fold = math.sin(v * 40.0) * 0.04
                        if band == 0:
                            r, g, b = 0.82 + fold, 0.16 + fold, 0.14 + fold
                        elif band == 1:
                            r, g, b = 0.94 + fold, 0.86 + fold, 0.68 + fold
                        elif band == 2:
                            r, g, b = 0.10 + fold, 0.52 + fold, 0.36 + fold
                        else:
                            r, g, b = 0.90 + fold, 0.64 + fold, 0.16 + fold
                        ao, rough = 0.88, 0.92
                    elif key == TILE_PRODUCE_CRATES:
                        # Colorful stacked Old Dhaka fruits/spices/baskets (mangoes, oranges, limes, chilies, timber!)
                        ci, ri = int(u * 4.0), int(v * 3.0)
                        fu, fv = (u * 4.0) % 1.0, (v * 3.0) % 1.0
                        crate_rim = fu < 0.10 or fu > 0.90 or fv < 0.18
                        if crate_rim:
                            r, g, b = 0.42 + grit, 0.29 + grit, 0.16 + grit
                            ao, rough = 0.82, 0.92
                        else:
                            pick = (ci + ri * 3) % 5
                            bump = 0.82 + 0.24 * n2
                            if pick == 0:
                                r, g, b = 0.92 * bump, 0.58 * bump, 0.08 * bump  # Golden Mangoes
                            elif pick == 1:
                                r, g, b = 0.82 * bump, 0.14 * bump, 0.10 * bump  # Red Chilies / Tomatoes
                            elif pick == 2:
                                r, g, b = 0.22 * bump, 0.58 * bump, 0.14 * bump  # Fresh Limes / Greens
                            elif pick == 3:
                                r, g, b = 0.88 * bump, 0.72 * bump, 0.16 * bump  # Turmeric / Bananas
                            else:
                                r, g, b = 0.54 * bump, 0.16 * bump, 0.42 * bump  # Eggplant / Spices
                            ao, rough = 0.84, 0.82
                    elif key == TILE_MARKET_SIGN:
                        # Glowing Dhaka shopfront fascia banner (deep emerald/navy background + golden/cyan script blocks)
                        border = v < 0.12 or v > 0.88 or u < 0.04 or u > 0.96
                        band_y = 0.34 < v < 0.70
                        glyph = (int(u * 22.0) % 2 == 0) and (0.10 < u < 0.90) and band_y and (n2 > 0.34)
                        if border:
                            r, g, b = 0.92, 0.72, 0.18
                            er, eg, eb = 0.42, 0.30, 0.06
                        elif glyph:
                            r, g, b = 1.0, 0.92, 0.62
                            er, eg, eb = 0.95, 0.82, 0.38
                        else:
                            r, g, b = 0.06, 0.34, 0.28
                            er, eg, eb = 0.04, 0.22, 0.18
                        ao, rough = 0.92, 0.42
                    elif key == TILE_MOSQUE_MARBLE:
                        # Crisp white heritage mosque plaster with subtle recessed panel seams
                        seam = 1.0 if (((u * 4.0) % 1.0) < 0.04 or ((v * 4.0) % 1.0) < 0.04) else 0.0
                        r = (0.94 + (n1 - 0.5) * 0.04 + grit) * (1.0 - seam * 0.12)
                        g = (0.94 + (n1 - 0.5) * 0.04 + grit) * (1.0 - seam * 0.12)
                        b = (0.91 + (n1 - 0.5) * 0.04 + grit) * (1.0 - seam * 0.12)
                        ao, rough = 0.94 - seam * 0.12, 0.72
                    elif key == TILE_MOSQUE_DOME:
                        # Luminous emerald-teal mosaic mosque dome tile pattern with subtle ivory geometric stars
                        pat = math.sin(u * 48.0) * math.sin(v * 48.0)
                        star = 1.0 if pat > 0.72 else 0.0
                        r = 0.07 + star * 0.48 + grit * 0.5
                        g = 0.44 + star * 0.34 + n1 * 0.06
                        b = 0.34 + star * 0.28 + n1 * 0.05
                        ao, rough, metal = 0.92, 0.36, 0.18
                    elif key == TILE_GOLD_TRIM:
                        r, g, b = 0.92 + grit, 0.74 + grit, 0.24 + grit
                        ao, rough, metal = 0.96, 0.26, 0.85
                    elif key == TILE_DARK_TIMBER:
                        grain = math.sin(v * 64.0 + n1 * 5.0) * 0.05
                        plank = 1.0 if ((u * 6.0) % 1.0) < 0.06 else 0.0
                        r = (0.30 + grain) * (1.0 - plank * 0.32) + grit
                        g = (0.20 + grain * 0.8) * (1.0 - plank * 0.32) + grit
                        b = (0.12 + grain * 0.6) * (1.0 - plank * 0.32) + grit
                        ao, rough = 0.84 - plank * 0.18, 0.88
                    elif key == TILE_WARM_GLOW:
                        # Crisp framed warm tungsten window / lobby portal with dark architectural mullions!
                        frame_m = u < 0.09 or u > 0.91 or v < 0.09 or v > 0.91
                        mullion = abs(u - 0.5) < 0.035 or abs(v - 0.5) < 0.035
                        if frame_m or mullion:
                            r, g, b = 0.22 + grit, 0.17 + grit, 0.13 + grit
                            ao, rough = 0.80, 0.72
                        else:
                            warm_grad = 0.84 + 0.16 * (1.0 - abs(v - 0.5) * 1.4)
                            r, g, b = 0.96 * warm_grad, 0.76 * warm_grad, 0.44 * warm_grad
                            er, eg, eb = 0.98 * warm_grad, 0.72 * warm_grad, 0.30 * warm_grad
                            ao, rough = 0.96, 0.26

                    albedo_px[idx] = clamp01(r)
                    albedo_px[idx + 1] = clamp01(g)
                    albedo_px[idx + 2] = clamp01(b)
                    albedo_px[idx + 3] = 1.0

                    orm_px[idx] = clamp01(ao)
                    orm_px[idx + 1] = clamp01(rough)
                    orm_px[idx + 2] = clamp01(metal)
                    orm_px[idx + 3] = 1.0

                    emissive_px[idx] = clamp01(er)
                    emissive_px[idx + 1] = clamp01(eg)
                    emissive_px[idx + 2] = clamp01(eb)
                    emissive_px[idx + 3] = 1.0

    def save_img(name, pixels, is_data=False):
        img = bpy.data.images.new(name=name, width=size, height=size, alpha=True)
        img.pixels.foreach_set(pixels)
        if is_data:
            img.colorspace_settings.name = "Non-Color"
        path = os.path.join(OUT_TEX_DIR, f"{name}.png")
        img.filepath_raw = path
        img.file_format = "PNG"
        img.save()
        print(f"[Dhaka World Buildings] Saved PBR atlas -> {path} ({os.path.getsize(path)/1024:.1f} KB)")
        return img

    return (
        save_img("dhaka_world_buildings_albedo", albedo_px, False),
        save_img("dhaka_world_buildings_orm", orm_px, True),
        save_img("dhaka_world_buildings_emissive", emissive_px, False),
    )


def make_atlas_material(img_a, img_orm, img_e):
    mat = bpy.data.materials.new(name="Dhaka_World_Buildings_Atlas_PBR")
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")

    tex_a = nt.nodes.new("ShaderNodeTexImage")
    tex_a.image = img_a
    nt.links.new(tex_a.outputs["Color"], bsdf.inputs["Base Color"])

    tex_orm = nt.nodes.new("ShaderNodeTexImage")
    tex_orm.image = img_orm
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex_orm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])

    tex_e = nt.nodes.new("ShaderNodeTexImage")
    tex_e.image = img_e
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.24
    if "Emission Color" in bsdf.inputs:
        nt.links.new(tex_e.outputs["Color"], bsdf.inputs["Emission Color"])
        bsdf.inputs["Emission Strength"].default_value = 1.4
    return mat


def make_collider_mat():
    mat = bpy.data.materials.new(name="Collider_Mat")
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.2, 0.8, 0.2, 1.0)
    return mat


def get_uv_layer(bm):
    return bm.loops.layers.uv.get("UVMap") or bm.loops.layers.uv.new("UVMap")


def assign_tile_uvs_faces(bm, faces, tile_xy, u_scale=1.0, v_scale=1.0):
    uv_layer = get_uv_layer(bm)
    tx, ty = tile_xy
    pad = 0.012
    u0, v0 = tx * 0.25 + pad, ty * 0.25 + pad
    span = 0.25 - 2.0 * pad
    for face in faces:
        n = face.normal
        ax, ay, az = abs(n.x), abs(n.y), abs(n.z)
        coords = []
        for loop in face.loops:
            p = loop.vert.co
            if az >= ax and az >= ay:
                coords.append((p.x, p.y))
            elif ax >= ay and ax >= az:
                coords.append((p.y, p.z))
            else:
                coords.append((p.x, p.z))
        min_u, max_u = min(c[0] for c in coords), max(c[0] for c in coords)
        min_v, max_v = min(c[1] for c in coords), max(c[1] for c in coords)
        du, dv = max(max_u - min_u, 1e-4), max(max_v - min_v, 1e-4)
        for loop, (cu, cv) in zip(face.loops, coords):
            uu = clamp01(((cu - min_u) / du) * u_scale)
            vv = clamp01(((cv - min_v) / dv) * v_scale)
            loop[uv_layer].uv = (u0 + uu * span, v0 + vv * span)


def add_box(bm, cx, cy, cz, sx, sy, sz, tile_xy, rot_euler=(0.0, 0.0, 0.0)):
    before = set(bm.faces)
    res = bmesh.ops.create_cube(bm, size=1.0)
    rot_m = Euler(rot_euler, "XYZ").to_matrix().to_4x4()
    for v in res["verts"]:
        local = Vector((v.co.x * sx, v.co.y * sy, v.co.z * sz))
        v.co = Vector((cx, cy, cz)) + (rot_m @ local)
    bm.normal_update()
    new_f = [f for f in bm.faces if f not in before]
    assign_tile_uvs_faces(bm, new_f, tile_xy)
    return new_f


def add_cylinder(bm, cx, cy, cz_bot, r_bot, r_top, height, segs, tile_xy):
    before = set(bm.faces)
    res = bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=segs,
        radius1=r_bot,
        radius2=r_top,
        depth=height,
    )
    for v in res["verts"]:
        v.co.x += cx
        v.co.y += cy
        v.co.z += cz_bot + height * 0.5
    bm.normal_update()
    new_f = [f for f in bm.faces if f not in before]
    assign_tile_uvs_faces(bm, new_f, tile_xy)
    return new_f


def add_gable_roof(bm, cx, cy, z_eave, width_x, depth_y, ridge_h, tile_xy, ridge_along_x=True):
    """Sculpts a crisp pitched triangular gable roof (for Village Bari, Cottages & Farmhouses!)."""
    before = set(bm.faces)
    hx, hy = width_x * 0.5, depth_y * 0.5
    if ridge_along_x:
        v0 = bm.verts.new(Vector((cx - hx, cy - hy, z_eave)))
        v1 = bm.verts.new(Vector((cx + hx, cy - hy, z_eave)))
        v2 = bm.verts.new(Vector((cx + hx, cy + hy, z_eave)))
        v3 = bm.verts.new(Vector((cx - hx, cy + hy, z_eave)))
        r0 = bm.verts.new(Vector((cx - hx, cy, z_eave + ridge_h)))
        r1 = bm.verts.new(Vector((cx + hx, cy, z_eave + ridge_h)))
        bm.faces.new((v0, v1, r1, r0))
        bm.faces.new((v2, v3, r0, r1))
        bm.faces.new((v3, v0, r0))
        bm.faces.new((v1, v2, r1))
        bm.faces.new((v0, v3, v2, v1))
    else:
        v0 = bm.verts.new(Vector((cx - hx, cy - hy, z_eave)))
        v1 = bm.verts.new(Vector((cx + hx, cy - hy, z_eave)))
        v2 = bm.verts.new(Vector((cx + hx, cy + hy, z_eave)))
        v3 = bm.verts.new(Vector((cx - hx, cy + hy, z_eave)))
        r0 = bm.verts.new(Vector((cx, cy - hy, z_eave + ridge_h)))
        r1 = bm.verts.new(Vector((cx, cy + hy, z_eave + ridge_h)))
        bm.faces.new((v0, r0, r1, v3))
        bm.faces.new((r0, v1, v2, r1))
        bm.faces.new((v0, v1, r0))
        bm.faces.new((v2, v3, r1))
        bm.faces.new((v0, v3, v2, v1))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    new_f = [f for f in bm.faces if f not in before]
    assign_tile_uvs_faces(bm, new_f, tile_xy)
    return new_f


def add_hip_roof(bm, cx, cy, z_eave, width_x, depth_y, ridge_h, ridge_len, tile_xy):
    """Sculpts a traditional 4-sided pitched hip/chal roof (authentic Bengal cottage & cabana roof!)."""
    before = set(bm.faces)
    hx, hy, hr = width_x * 0.5, depth_y * 0.5, ridge_len * 0.5
    v0 = bm.verts.new(Vector((cx - hx, cy - hy, z_eave)))
    v1 = bm.verts.new(Vector((cx + hx, cy - hy, z_eave)))
    v2 = bm.verts.new(Vector((cx + hx, cy + hy, z_eave)))
    v3 = bm.verts.new(Vector((cx - hx, cy + hy, z_eave)))
    if hr < 0.08:
        tip = bm.verts.new(Vector((cx, cy, z_eave + ridge_h)))
        bm.faces.new((v0, v1, tip))
        bm.faces.new((v1, v2, tip))
        bm.faces.new((v2, v3, tip))
        bm.faces.new((v3, v0, tip))
    else:
        r0 = bm.verts.new(Vector((cx - hr, cy, z_eave + ridge_h)))
        r1 = bm.verts.new(Vector((cx + hr, cy, z_eave + ridge_h)))
        bm.faces.new((v0, v1, r1, r0))
        bm.faces.new((v2, v3, r0, r1))
        bm.faces.new((v3, v0, r0))
        bm.faces.new((v1, v2, r1))
    bm.faces.new((v0, v3, v2, v1))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    new_f = [f for f in bm.faces if f not in before]
    assign_tile_uvs_faces(bm, new_f, tile_xy)
    return new_f


def add_onion_dome(bm, cx, cy, z_base, radius, height, segs, rings, tile_xy):
    """Sculpts a graceful pointed Islamic dome for Heritage_Mosque_Landmark!"""
    before = set(bm.faces)
    ring_verts = []
    for r_i in range(rings):
        t = r_i / float(rings)
        # Slight bulb swell at t=0.25 tapering gracefully to a pointed finial apex!
        rad = radius * math.sin((1.0 - t) * math.pi * 0.52) ** 0.72 * (1.0 + 0.14 * math.sin(t * math.pi))
        z = z_base + height * (t ** 0.88)
        row = []
        for s in range(segs):
            ang = (s / float(segs)) * math.tau
            row.append(bm.verts.new(Vector((cx + math.cos(ang) * rad, cy + math.sin(ang) * rad, z))))
        ring_verts.append(row)
    apex = bm.verts.new(Vector((cx, cy, z_base + height * 1.06)))
    for r_i in range(rings - 1):
        r0, r1 = ring_verts[r_i], ring_verts[r_i + 1]
        for s in range(segs):
            sn = (s + 1) % segs
            bm.faces.new((r0[s], r0[sn], r1[sn], r1[s]))
    top_r = ring_verts[-1]
    for s in range(segs):
        sn = (s + 1) % segs
        bm.faces.new((top_r[s], top_r[sn], apex))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    new_f = [f for f in bm.faces if f not in before]
    assign_tile_uvs_faces(bm, new_f, tile_xy)
    return new_f


def finalize_mesh(name, bm, mat, smooth=False):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    if smooth:
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.data.materials.append(mat)
    return obj


def add_collider_box(name, cx, cy, cz, hx, hy, hz, col_mat):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=2.0)
    for v in bm.verts:
        v.co.x = v.co.x * hx + cx
        v.co.y = v.co.y * hy + cy
        v.co.z = v.co.z * hz + cz
    obj = finalize_mesh(name, bm, col_mat, smooth=False)
    obj.hide_render = True
    return obj


# =============================================================================
# 1. Town_Glass_Skyscraper — Sleek 32m Modern Dhaka Corporate Tower
# =============================================================================
def build_town_glass_skyscraper(mat, col_mat):
    bm = bmesh.new()
    # Ground-floor grand lobby podium + illuminated entrance portico
    add_box(bm, 0.0, 0.0, 2.2, 16.0, 14.0, 4.4, TILE_TOWER_CONCRETE)
    add_box(bm, 0.0, -7.2, 2.1, 8.6, 0.8, 3.8, TILE_WARM_GLOW)
    add_box(bm, 0.0, -8.3, 4.2, 10.4, 2.8, 0.45, TILE_TOWER_CONCRETE)
    # Main glass curtain-wall shaft (20m) + stepped modern architectural side ribs
    add_box(bm, 0.0, 0.0, 14.4, 13.8, 11.8, 20.0, TILE_GLASS_CURTAIN)
    for sx in (-7.0, -2.4, 2.4, 7.0):
        add_box(bm, sx, -5.95, 14.4, 0.65, 0.55, 20.4, TILE_TOWER_CONCRETE)
        add_box(bm, sx, 5.95, 14.4, 0.65, 0.55, 20.4, TILE_TOWER_CONCRETE)
    for sy in (-3.6, 0.0, 3.6):
        add_box(bm, -6.95, sy, 14.4, 0.55, 0.65, 20.4, TILE_TOWER_CONCRETE)
        add_box(bm, 6.95, sy, 14.4, 0.55, 0.65, 20.4, TILE_TOWER_CONCRETE)
    # Horizontal sky-terrace setback band & upper executive glass penthouse
    add_box(bm, 0.0, 0.0, 24.7, 14.6, 12.6, 0.7, TILE_TOWER_CONCRETE)
    add_box(bm, 0.0, 0.0, 28.5, 10.8, 9.4, 7.0, TILE_GLASS_CURTAIN)
    add_box(bm, 0.0, 0.0, 32.3, 11.4, 10.0, 0.75, TILE_TOWER_CONCRETE)
    # Rooftop mechanical penthouse + illuminated Dhaka corporate crown band + spire
    add_box(bm, 0.0, 0.0, 33.4, 6.2, 5.2, 1.8, TILE_TOWER_CONCRETE)
    add_box(bm, 0.0, 0.0, 32.65, 11.55, 10.15, 0.25, TILE_GOLD_TRIM)
    add_cylinder(bm, 0.0, 0.0, 34.3, 0.24, 0.05, 5.6, 8, TILE_GOLD_TRIM)
    add_box(bm, 0.0, 0.0, 40.0, 0.35, 0.35, 0.35, TILE_WARM_GLOW)

    obj = finalize_mesh("Town_Glass_Skyscraper", bm, mat, smooth=False)
    col = add_collider_box("Town_Glass_Skyscraper_COL", 0.0, 0.0, 16.0, 8.1, 7.2, 16.0, col_mat)
    return obj, col


# =============================================================================
# 2. Town_Terrace_Midrise — Distinct Modern Brick & Balcony Dhaka Mid-Rise
# =============================================================================
def build_town_terrace_midrise(mat, col_mat):
    bm = bmesh.new()
    # Ground-floor brick arcade plinth
    add_box(bm, 0.0, 0.0, 1.8, 14.4, 12.2, 3.6, TILE_RED_BRICK)
    add_box(bm, 0.0, -6.15, 1.7, 4.2, 0.3, 3.0, TILE_WARM_GLOW)
    # 4-story warm stucco & window body + brick corner pilasters
    add_box(bm, 0.0, 0.0, 10.2, 14.0, 11.6, 13.2, TILE_APART_WINDOWS)
    for sx in (-6.85, 6.85):
        for sy in (-5.65, 5.65):
            add_box(bm, sx, sy, 10.2, 1.15, 1.15, 13.4, TILE_RED_BRICK)
    # Protruding stacked cantilevered verandas + sunshades (`chajja`) on front & sides!
    for fl in range(4):
        fz = 4.0 + fl * 3.3
        # Balcony floor slabs & dark iron parapet railings
        add_box(bm, -3.5, -6.5, fz, 4.4, 1.5, 0.26, TILE_PLASTER_WARM)
        add_box(bm, -3.5, -7.15, fz + 0.55, 4.4, 0.16, 0.88, TILE_RED_BRICK)
        add_box(bm, 3.5, -6.5, fz, 4.4, 1.5, 0.26, TILE_PLASTER_WARM)
        add_box(bm, 3.5, -7.15, fz + 0.55, 4.4, 0.16, 0.88, TILE_DARK_TIMBER)
        # Side architectural sunshade ledges
        add_box(bm, -7.35, 0.0, fz + 2.3, 0.7, 7.2, 0.22, TILE_PLASTER_WARM)
        add_box(bm, 7.35, 0.0, fz + 2.3, 0.7, 7.2, 0.22, TILE_PLASTER_WARM)
    # Rooftop terrace parapet, stair penthouse & iconic Dhaka rooftop water tank!
    add_box(bm, 0.0, 0.0, 17.15, 14.5, 12.1, 0.75, TILE_RED_BRICK)
    add_box(bm, -3.6, 2.2, 18.7, 4.2, 3.8, 2.6, TILE_PLASTER_WARM)
    add_cylinder(bm, 3.8, 2.4, 17.5, 1.05, 1.05, 1.85, 10, TILE_TOWER_CONCRETE)
    # Rooftop timber garden pergola
    for px in (-2.0, 0.0, 2.0):
        add_box(bm, px, -3.2, 18.8, 0.22, 0.22, 2.6, TILE_DARK_TIMBER)
    add_box(bm, 0.0, -3.2, 20.1, 5.2, 2.6, 0.20, TILE_DARK_TIMBER)

    obj = finalize_mesh("Town_Terrace_Midrise", bm, mat, smooth=False)
    col = add_collider_box("Town_Terrace_Midrise_COL", 0.0, 0.0, 9.0, 7.4, 6.6, 9.0, col_mat)
    return obj, col


# =============================================================================
# 3. Market_Haat_Arcade — Colorful Old Dhaka Bazaar Row w/ Fabric Awnings & Crates
# =============================================================================
def build_market_haat_arcade(mat, col_mat):
    bm = bmesh.new()
    # 3 Terraced Colorful Bazaar Shops side by side (16.4m wide!)
    add_box(bm, 0.0, 0.6, 2.3, 16.0, 7.8, 4.6, TILE_PLASTER_WARM)
    # Upper 2nd-story bazaar storage/veranda on left & center bays (asymmetric organic Old Dhaka skyline!)
    add_box(bm, -2.6, 0.9, 6.2, 10.6, 7.0, 3.2, TILE_APART_WINDOWS)
    add_box(bm, -2.6, 0.9, 8.05, 11.0, 7.4, 0.45, TILE_RED_BRICK)
    # Pitched tin roof over right-hand bazaar spice shop
    add_gable_roof(bm, 5.2, 0.6, 4.6, 5.8, 8.2, 1.45, TILE_CORRUGATED_TIN, ridge_along_x=False)
    # Glowing colorful Bengali bazaar signboards above all 3 bays!
    for bx, bw in [(-5.2, 4.6), (0.0, 4.8), (5.2, 4.6)]:
        add_box(bm, bx, -3.45, 4.15, bw, 0.28, 0.95, TILE_MARKET_SIGN)
        # Angled vibrant striped cloth bazaar awning shading customers!
        add_box(bm, bx, -4.65, 3.25, bw + 0.35, 2.8, 0.14, TILE_MARKET_AWNING, rot_euler=(0.32, 0.0, 0.0))
        # Warm glowing shop interior alcove + hanging tungsten market bulb
        add_box(bm, bx, -3.28, 1.55, bw * 0.74, 0.25, 2.55, TILE_WARM_GLOW)
        add_box(bm, bx, -4.9, 2.55, 0.22, 0.22, 0.26, TILE_WARM_GLOW)
        # Timber awning support posts
        for px in (bx - bw * 0.46, bx + bw * 0.46):
            add_box(bm, px, -5.8, 1.4, 0.14, 0.14, 2.8, TILE_DARK_TIMBER)
        # Overflowing colorful produce/fruit/spice crates out front!
        add_box(bm, bx - 1.1, -4.2, 0.55, 1.45, 1.15, 1.10, TILE_PRODUCE_CRATES)
        add_box(bm, bx + 0.9, -4.35, 0.45, 1.55, 1.05, 0.90, TILE_PRODUCE_CRATES)

    obj = finalize_mesh("Market_Haat_Arcade", bm, mat, smooth=False)
    col = add_collider_box("Market_Haat_Arcade_COL", 0.0, -0.6, 3.8, 8.2, 5.2, 3.8, col_mat)
    return obj, col


# =============================================================================
# 4. Heritage_Mosque_Landmark — Domed Bangladesh Mosque w/ Twin Minarets
# =============================================================================
def build_heritage_mosque(mat, col_mat):
    bm = bmesh.new()
    # Raised marble prayer courtyard plinth + wide entrance steps
    add_box(bm, 0.0, 0.0, 0.45, 17.6, 15.6, 0.90, TILE_MOSQUE_MARBLE)
    add_box(bm, 0.0, -8.3, 0.22, 7.6, 1.2, 0.44, TILE_MOSQUE_MARBLE)
    # Main white sculpted sanctuary hall + ornate upper parapet cornice
    add_box(bm, 0.0, 0.4, 4.4, 14.4, 11.8, 7.0, TILE_MOSQUE_MARBLE)
    add_box(bm, 0.0, 0.4, 8.15, 15.0, 12.4, 0.55, TILE_GOLD_TRIM)
    # Grand recessed arched entrance portal & warm backlit sanctuary windows
    add_box(bm, 0.0, -5.65, 3.6, 5.4, 0.65, 5.6, TILE_MOSQUE_MARBLE)
    add_box(bm, 0.0, -5.58, 3.0, 3.4, 0.35, 4.4, TILE_WARM_GLOW)
    for wx in (-4.8, 4.8):
        add_box(bm, wx, -5.55, 3.4, 1.9, 0.25, 3.4, TILE_WARM_GLOW)
        add_box(bm, wx, -5.65, 5.3, 2.2, 0.35, 0.4, TILE_MOSQUE_DOME)
    # Central octagonal drum + grand emerald mosaic Onion Dome + golden crescent finial!
    add_cylinder(bm, 0.0, 0.4, 8.4, 4.3, 4.2, 1.4, 12, TILE_MOSQUE_MARBLE)
    add_onion_dome(bm, 0.0, 0.4, 9.7, 4.25, 5.2, 16, 7, TILE_MOSQUE_DOME)
    add_cylinder(bm, 0.0, 0.4, 15.1, 0.14, 0.05, 1.8, 8, TILE_GOLD_TRIM)
    # Twin flanking side domes
    for dx in (-4.8, 4.8):
        add_onion_dome(bm, dx, 0.4, 8.4, 2.15, 2.8, 12, 5, TILE_MOSQUE_DOME)
        add_cylinder(bm, dx, 0.4, 11.3, 0.09, 0.03, 1.0, 6, TILE_GOLD_TRIM)
    # Twin tall slender corner Minarets with balconies & crowning emerald cupolas!
    for mx in (-7.6, 7.6):
        add_cylinder(bm, mx, -5.8, 0.9, 1.12, 0.92, 11.0, 10, TILE_MOSQUE_MARBLE)
        add_cylinder(bm, mx, -5.8, 11.9, 1.38, 1.32, 0.75, 10, TILE_GOLD_TRIM)  # Balcony ring
        add_cylinder(bm, mx, -5.8, 12.65, 0.82, 0.74, 4.4, 10, TILE_MOSQUE_MARBLE)
        add_onion_dome(bm, mx, -5.8, 17.0, 0.92, 1.75, 10, 5, TILE_MOSQUE_DOME)
        add_cylinder(bm, mx, -5.8, 18.8, 0.07, 0.02, 1.2, 6, TILE_GOLD_TRIM)

    obj = finalize_mesh("Heritage_Mosque_Landmark", bm, mat, smooth=False)
    col = add_collider_box("Heritage_Mosque_Landmark_COL", 0.0, 0.0, 7.0, 8.8, 7.8, 7.0, col_mat)
    return obj, col


# =============================================================================
# 5. Village_Tin_Bari — Authentic Rural Bangladeshi Corrugated Tin Homestead
# =============================================================================
def build_village_tin_bari(mat, col_mat):
    bm = bmesh.new()
    # Raised warm clay-and-brick veranda plinth (`Bhita`) + courtyard entrance steps
    add_box(bm, 0.0, -0.4, 0.35, 10.6, 8.4, 0.70, TILE_RED_BRICK)
    add_box(bm, 0.0, -4.95, 0.18, 2.8, 0.85, 0.36, TILE_RED_BRICK)
    # Main limewashed rural house body + timber doorway + glowing evening windows!
    add_box(bm, 0.0, 0.5, 2.25, 9.4, 5.8, 3.1, TILE_PLASTER_WARM)
    add_box(bm, 0.0, -2.42, 1.85, 1.45, 0.18, 2.3, TILE_DARK_TIMBER)
    for wx in (-2.9, 2.9):
        add_box(bm, wx, -2.42, 2.25, 1.35, 0.16, 1.25, TILE_WARM_GLOW)
        add_box(bm, wx, -2.48, 2.95, 1.55, 0.32, 0.14, TILE_DARK_TIMBER)
    # Iconic rural Bangladesh overhanging corrugated steel gable roof (`Dheu Tin`)!
    add_gable_roof(bm, 0.0, 0.5, 3.80, 10.6, 6.8, 1.85, TILE_CORRUGATED_TIN, ridge_along_x=True)
    # Shaded front veranda lean-to tin roof + 4 carved timber porch pillars
    add_box(bm, 0.0, -3.55, 3.25, 10.4, 2.6, 0.14, TILE_CORRUGATED_TIN, rot_euler=(0.24, 0.0, 0.0))
    for px in (-4.4, -1.6, 1.6, 4.4):
        add_box(bm, px, -4.35, 1.85, 0.22, 0.22, 2.3, TILE_DARK_TIMBER)
    # Low woven bamboo courtyard side fence
    add_box(bm, -5.6, -1.5, 1.05, 0.16, 6.8, 1.4, TILE_BAMBOO_WEAVE)
    add_box(bm, 5.6, -1.5, 1.05, 0.16, 6.8, 1.4, TILE_BAMBOO_WEAVE)

    obj = finalize_mesh("Village_Tin_Bari", bm, mat, smooth=False)
    col = add_collider_box("Village_Tin_Bari_COL", 0.0, -0.3, 2.6, 5.6, 4.4, 2.6, col_mat)
    return obj, col


# =============================================================================
# 6. Village_Bamboo_Cottage — Woven Bamboo Cottage + Straw Thatch & Haystack
# =============================================================================
def build_village_bamboo_cottage(mat, col_mat):
    bm = bmesh.new()
    # Raised earthen mud plinth
    add_box(bm, -0.8, 0.0, 0.28, 7.6, 6.4, 0.56, TILE_DARK_TIMBER)
    # Cozy woven bamboo-mat (`Chatai`) walls + doorway + glowing oil-lamp window
    add_box(bm, -0.8, 0.2, 1.95, 6.6, 5.0, 2.8, TILE_BAMBOO_WEAVE)
    add_box(bm, -0.8, -2.32, 1.65, 1.25, 0.16, 2.1, TILE_DARK_TIMBER)
    add_box(bm, 1.2, -2.32, 2.05, 1.05, 0.16, 1.0, TILE_WARM_GLOW)
    # Steep overhanging golden paddy-straw thatched hip roof (`Chhaner Ghor`)!
    add_hip_roof(bm, -0.8, 0.1, 3.25, 8.6, 7.2, 2.45, 2.8, TILE_THATCH_STRAW)
    # Veranda bamboo support poles
    for px in (-3.6, -1.8, 1.8):
        add_box(bm, px, -2.85, 1.75, 0.16, 0.16, 2.9, TILE_DARK_TIMBER)
    # Iconic rural Bangladesh golden conical stacked Haystack (`Khorer Gada`) beside the cottage!
    add_cylinder(bm, 4.9, 0.4, 0.0, 1.85, 1.65, 1.8, 10, TILE_THATCH_STRAW)
    add_cylinder(bm, 4.9, 0.4, 1.8, 1.70, 0.18, 2.0, 10, TILE_THATCH_STRAW)
    add_cylinder(bm, 4.9, 0.4, 0.0, 0.10, 0.08, 4.3, 6, TILE_DARK_TIMBER)  # Center bamboo pole!

    obj = finalize_mesh("Village_Bamboo_Cottage", bm, mat, smooth=False)
    col = add_collider_box("Village_Bamboo_Cottage_COL", 0.6, 0.0, 2.4, 5.8, 3.6, 2.4, col_mat)
    return obj, col


# =============================================================================
# 7. Field_Farmhouse_Barn — Red-Brick Countryside Farmhouse & Timber Grain Barn
# =============================================================================
def build_field_farmhouse_barn(mat, col_mat):
    bm = bmesh.new()
    # Main red-brick farmhouse barn structure
    add_box(bm, 0.0, 0.4, 2.4, 11.4, 7.6, 4.8, TILE_RED_BRICK)
    add_gable_roof(bm, 0.0, 0.4, 4.8, 12.6, 8.6, 2.55, TILE_CORRUGATED_TIN, ridge_along_x=True)
    # Wide rustic timber barn double doors + warm loft window
    add_box(bm, -2.2, -3.42, 1.9, 3.4, 0.22, 3.6, TILE_DARK_TIMBER)
    add_box(bm, 2.8, -3.42, 2.2, 1.8, 0.18, 1.6, TILE_WARM_GLOW)
    add_box(bm, 0.0, -3.42, 3.7, 1.6, 0.18, 1.1, TILE_WARM_GLOW)
    # Attached timber hay/equipment lean-to shed on right side
    add_box(bm, 7.6, 0.6, 3.2, 4.2, 6.8, 0.16, TILE_CORRUGATED_TIN, rot_euler=(0.0, 0.24, 0.0))
    for sy in (-2.4, 3.4):
        add_box(bm, 9.4, sy, 1.45, 0.24, 0.24, 2.9, TILE_DARK_TIMBER)
    # Stacked golden hay bales inside the lean-to
    add_box(bm, 7.4, 1.2, 0.75, 2.2, 1.8, 1.5, TILE_THATCH_STRAW)
    add_box(bm, 7.6, -1.0, 0.60, 1.8, 1.5, 1.2, TILE_THATCH_STRAW)
    # Split-rail wooden field fence framing the front yard
    for fx in (-6.5, -3.5, 5.5, 8.5):
        add_box(bm, fx, -5.2, 0.65, 0.18, 0.18, 1.3, TILE_DARK_TIMBER)
    add_box(bm, -5.0, -5.2, 0.95, 3.2, 0.10, 0.14, TILE_DARK_TIMBER)
    add_box(bm, -5.0, -5.2, 0.50, 3.2, 0.10, 0.14, TILE_DARK_TIMBER)
    add_box(bm, 7.0, -5.2, 0.95, 3.2, 0.10, 0.14, TILE_DARK_TIMBER)
    add_box(bm, 7.0, -5.2, 0.50, 3.2, 0.10, 0.14, TILE_DARK_TIMBER)

    obj = finalize_mesh("Field_Farmhouse_Barn", bm, mat, smooth=False)
    col = add_collider_box("Field_Farmhouse_Barn_COL", 1.4, 0.2, 3.4, 7.8, 4.4, 3.4, col_mat)
    return obj, col


# =============================================================================
# 8. Beach_Resort_Cabana — Elevated Timber Coastal Resort & Lifeguard Watchtower
# =============================================================================
def build_beach_resort_cabana(mat, col_mat):
    bm = bmesh.new()
    # Elevated timber beach deck on coastal stilts (1.1m off the sand!)
    for sx in (-4.4, -1.4, 1.6, 4.4):
        for sy in (-3.2, 0.0, 3.2):
            add_box(bm, sx, sy, 0.6, 0.28, 0.28, 1.3, TILE_DARK_TIMBER)
    add_box(bm, 0.0, 0.0, 1.25, 10.2, 7.6, 0.26, TILE_DARK_TIMBER)
    # Front sandy-beach wooden steps
    for st in range(3):
        add_box(bm, -1.6, -4.0 - st * 0.45, 0.95 - st * 0.32, 2.4, 0.45, 0.18, TILE_DARK_TIMBER)
    # Cozy woven-bamboo coastal resort suite cabin on deck + glowing warm resort windows
    add_box(bm, -1.5, 0.6, 2.9, 6.2, 5.2, 3.1, TILE_BAMBOO_WEAVE)
    add_box(bm, -1.5, -2.05, 2.8, 2.6, 0.16, 2.1, TILE_WARM_GLOW)
    # Steep tropical thatched resort hip roof overhanging the ocean deck
    add_hip_roof(bm, -1.5, 0.2, 4.35, 8.2, 7.6, 2.55, 2.0, TILE_THATCH_STRAW)
    # Attached elevated Coastal Lifeguard / Sea-View Watchtower on right deck!
    for tx_o in (2.8, 5.0):
        for ty_o in (-2.4, 0.4):
            add_box(bm, tx_o, ty_o, 3.6, 0.24, 0.24, 6.8, TILE_DARK_TIMBER)
    add_box(bm, 3.9, -1.0, 5.4, 3.0, 3.4, 0.22, TILE_DARK_TIMBER)
    add_box(bm, 3.9, -2.6, 6.0, 3.0, 0.14, 1.0, TILE_MARKET_AWNING)  # Bright striped coastal lookout rail!
    add_hip_roof(bm, 3.9, -1.0, 7.0, 3.8, 4.2, 1.45, 0.2, TILE_THATCH_STRAW)
    add_box(bm, 3.9, -1.0, 6.8, 0.30, 0.30, 0.34, TILE_WARM_GLOW)  # Beacon resort lantern!

    obj = finalize_mesh("Beach_Resort_Cabana", bm, mat, smooth=False)
    col = add_collider_box("Beach_Resort_Cabana_COL", 0.3, 0.0, 3.6, 5.4, 4.0, 3.6, col_mat)
    return obj, col


# =============================================================================
# EEVEE Studio Showcase Render (Mandatory Visual Audit Gate!)
# =============================================================================
def render_eevee_studio_preview(hero_objs):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1600
    scene.render.resolution_y = 900
    scene.render.filepath = PREVIEW_PATH
    scene.render.image_settings.file_format = "PNG"

    world = bpy.data.worlds.new("ArchStudioSky")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.52, 0.74, 0.96, 1.0)
        bg.inputs["Strength"].default_value = 1.15

    bm_g = bmesh.new()
    bmesh.ops.create_grid(bm_g, x_segments=1, y_segments=1, size=140.0)
    g_mat = bpy.data.materials.new("ArchGround")
    g_mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.34, 0.44, 0.28, 1.0)
    g_mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.94
    ground = finalize_mesh("_Preview_Ground", bm_g, g_mat, smooth=False)
    ground.location = (0.0, 0.0, -0.02)

    # Two neat staggered rows so ALL 8 buildings are clearly inspectable in one panoramic studio render!
    placements = {
        # Back row (tall urban & landmark hero buildings)
        "Town_Glass_Skyscraper": ((-24.0, 14.0, 0.0), 0.72),
        "Town_Terrace_Midrise": ((-6.0, 14.0, 0.0), 0.85),
        "Heritage_Mosque_Landmark": ((14.0, 14.0, 0.0), 0.85),
        "Market_Haat_Arcade": ((33.0, 11.0, 0.0), 0.92),
        # Front row (village, field & coastal beach buildings)
        "Village_Tin_Bari": ((-24.0, -10.0, 0.0), 1.0),
        "Village_Bamboo_Cottage": ((-8.0, -10.0, 0.0), 1.0),
        "Field_Farmhouse_Barn": ((10.0, -10.0, 0.0), 0.95),
        "Beach_Resort_Cabana": ((28.0, -10.0, 0.0), 1.0),
    }

    temp_objs = [ground]
    for obj in hero_objs:
        obj.hide_render = True
        if obj.name in placements:
            loc, sc = placements[obj.name]
            dup = obj.copy()
            dup.data = obj.data
            dup.location = loc
            dup.scale = (sc, sc, sc)
            dup.hide_render = False
            dup.hide_viewport = False
            bpy.context.collection.objects.link(dup)
            temp_objs.append(dup)

    sun_d = bpy.data.lights.new("SunKey", type="SUN")
    sun_d.energy = 4.4
    sun_d.color = (1.0, 0.94, 0.84)
    sun = bpy.data.objects.new("SunKey", sun_d)
    sun.rotation_euler = (math.radians(46), math.radians(14), math.radians(-38))
    bpy.context.collection.objects.link(sun)
    temp_objs.append(sun)

    cam_d = bpy.data.cameras.new("PreviewCam")
    cam_d.lens = 32.0
    cam_d.clip_end = 400.0
    cam = bpy.data.objects.new("PreviewCam", cam_d)
    cam.location = (4.0, -68.0, 24.5)
    direction = Vector((4.0, 2.0, 7.5)) - cam.location
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    scene.camera = cam
    temp_objs.append(cam)

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka World Buildings] Rendered EEVEE showcase -> {PREVIEW_PATH}")

    for t in temp_objs:
        bpy.data.objects.remove(t, do_unlink=True)
    for obj in hero_objs:
        obj.hide_render = False


def main():
    clear_scene()
    img_a, img_orm, img_e = generate_buildings_pbr_atlas(1024)
    mat = make_atlas_material(img_a, img_orm, img_e)
    col_mat = make_collider_mat()

    b1, c1 = build_town_glass_skyscraper(mat, col_mat)
    b2, c2 = build_town_terrace_midrise(mat, col_mat)
    b3, c3 = build_market_haat_arcade(mat, col_mat)
    b4, c4 = build_heritage_mosque(mat, col_mat)
    b5, c5 = build_village_tin_bari(mat, col_mat)
    b6, c6 = build_village_bamboo_cottage(mat, col_mat)
    b7, c7 = build_field_farmhouse_barn(mat, col_mat)
    b8, c8 = build_beach_resort_cabana(mat, col_mat)

    hero_objs = [b1, b2, b3, b4, b5, b6, b7, b8]
    col_objs = [c1, c2, c3, c4, c5, c6, c7, c8]

    for o in hero_objs:
        print(f"[Dhaka World Buildings] {o.name:28s} -> {len(o.data.vertices):4d} verts | {len(o.data.polygons):4d} polys")

    render_eevee_studio_preview(hero_objs)

    bpy.ops.object.select_all(action="DESELECT")
    for o in hero_objs + col_objs:
        o.select_set(True)

    out_glb = os.path.join(OUT_MODEL_DIR, "dhaka_world_buildings.glb")
    bpy.ops.export_scene.gltf(
        filepath=out_glb,
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
        export_texcoords=True,
        export_normals=True,
        export_tangents=False,
        export_materials="NONE",
        export_cameras=False,
        export_lights=False,
    )
    print(f"[Dhaka World Buildings] Exported {out_glb} ({os.path.getsize(out_glb)/1024:.1f} KB)")


if __name__ == "__main__":
    main()
