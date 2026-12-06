"""
Spielcade Engine v3.0 — Dhaka Horizon Blender 5.3 Street-Life & Iconic Trees Kit
(`tools/blender/build_dhaka_street_life.py`)

Generates:
  1. 1024x1024 16-tile Street-Life & Foliage PBR Atlas (`assets-raw/dhaka-horizon/textures/`):
     - `dhaka_street_life_albedo.png`
     - `dhaka_street_life_orm.png`
     - `dhaka_street_life_emissive.png`
  2. Triangulated, MikkTSpace-ready glTF 2.0 pack (`assets-raw/dhaka-horizon/models/dhaka_street_life.glb`):
     - `Pan_Tea_Stall`       (Dhaka Tong / Pan betel-leaf shop: tin roof, wood counter, glass snack jars,
                              hanging chip strips, samovar kettle, glowing tungsten bulb & customer stool)
     - `Street_Food_Cart`    (Dhaka mobile Fuchka/Chotpoti cart: spoked bicycle wheels, glass display
                              case with golden Fuchka mounds, copper pot & colorful striped umbrella)
     - `Roadside_Billboard`  (Twin-leg Dhaka steel overhead billboard gantry + floodlight arms + backlit ad)
     - `Roadside_Banner`     (Pole-mounted vertical vibrant festival/brand Dhaka street banner)
     - `Park_Bench`          (Cast-concrete & warm teak-slat Dhaka footpath/park bench)
     - `Traffic_Signal_Pole` (Cantilevered Dhaka intersection signal gantry w/ R/Y/G lenses & streetlamp)
     - `Tree_Krishnachura`   (Branching umbrella canopy bursting with flame-red Dhaka Krishnachura blossoms)
     - `Tree_Banyan`         (Majestic gnarled Dhaka Bot-Gach shade tree with hanging aerial prop roots)
     - `Tree_Palm`           (Curved ringed Dhaka coconut palm with clustered coconuts & arching fronds)
     + `_COL` collision envelopes for solid street furniture!

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/build_dhaka_street_life.py -- --preview-dir "C:\\path\\to\\previews"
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

# 4x4 Street-Life & Foliage PBR Atlas Tiles (tx, ty)
TILE_WOOD_TEAK = (0, 0)
TILE_STALL_TEAL = (1, 0)
TILE_TIN_ROOF = (2, 0)
TILE_CONCRETE = (3, 0)

TILE_STEEL_DARK = (0, 1)
TILE_UMBRELLA_STRIPE = (1, 1)
TILE_SNACK_PACKS = (2, 1)
TILE_PAN_FUCHKA = (3, 1)

TILE_BILLBOARD_AD = (0, 2)
TILE_BANNER_FESTIVE = (1, 2)
TILE_WARM_BULB = (2, 2)
TILE_SIGNAL_RYG = (3, 2)

TILE_BARK_GNARLED = (0, 3)
TILE_LEAF_TROPICAL = (1, 3)
TILE_KRISHNACHURA_RED = (2, 3)
TILE_PALM_FROND = (3, 3)


def parse_cli_preview_dir():
    if "--" not in sys.argv:
        return None
    extra = sys.argv[sys.argv.index("--") + 1 :]
    for i, a in enumerate(extra):
        if a == "--preview-dir" and i + 1 < len(extra):
            return extra[i + 1]
    return None


def sp(sx, sy, sz):
    return Vector((sx, -sz, sy))


def sp_size(wx, hy, lz):
    return Vector((wx, lz, hy))


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    bpy.context.scene.unit_settings.scale_length = 1.0


def clamp01(v):
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def hash2(ix, iy):
    n = (ix * 374761393 + iy * 668265263) ^ ((ix * 1274126177) >> 13)
    n = (n ^ (n >> 13)) * 1274126177
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def generate_street_life_pbr_atlas():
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

                    n1 = hash2(lx // 2 + tx * 83, ly // 2 + ty * 127)
                    n2 = hash2(lx // 5 + tx * 41, ly // 5 + ty * 59)
                    grit = (n1 - 0.5) * 0.08 + (n2 - 0.5) * 0.07

                    r, g, b = 0.5, 0.5, 0.5
                    ao, rough, metal = 0.92, 0.72, 0.04
                    er, eg, eb = 0.0, 0.0, 0.0

                    if key == TILE_WOOD_TEAK:
                        grain = math.sin(v * 68.0 + math.sin(u * 14.0) * 2.0) * 0.06
                        plank = 0.78 if abs(((v * 4.0) % 1.0) - 0.5) > 0.47 else 1.0
                        r = (0.44 + grain + grit * 0.6) * plank
                        g = (0.26 + grain * 0.6 + grit * 0.5) * plank
                        b = (0.12 + grain * 0.3 + grit * 0.3) * plank
                        ao, rough = 0.90 * plank, 0.74
                    elif key == TILE_STALL_TEAL:
                        # Classic Dhaka painted wooden Tong tea stall planks (teal-green w/ warm folk stripe!)
                        plank = 0.84 if abs(((u * 6.0) % 1.0) - 0.5) > 0.47 else 1.0
                        stripe = (0.14 < v < 0.24) or (0.78 < v < 0.86)
                        if stripe:
                            r, g, b = 0.88 + grit * 0.4, 0.56 + grit * 0.4, 0.14
                        else:
                            r = (0.10 + grit * 0.5) * plank
                            g = (0.46 + grit * 0.6) * plank
                            b = (0.42 + grit * 0.6) * plank
                        ao, rough = 0.90, 0.68
                    elif key == TILE_TIN_ROOF:
                        # Corrugated galvanized tin roof sheet with slight Dhaka monsoon rust patina
                        wave = 0.76 + 0.24 * math.sin(u * 96.0)
                        rust = clamp01((n2 - 0.56) * 2.2)
                        r = (0.52 * wave + grit * 0.4) * (1.0 - rust * 0.25) + 0.36 * rust
                        g = (0.55 * wave + grit * 0.4) * (1.0 - rust * 0.45) + 0.18 * rust
                        b = (0.58 * wave + grit * 0.4) * (1.0 - rust * 0.65) + 0.08 * rust
                        ao, rough, metal = 0.88 * wave, 0.42 + rust * 0.35, 0.72 * (1.0 - rust * 0.7)
                    elif key == TILE_CONCRETE:
                        r = 0.62 + grit
                        g = 0.61 + grit
                        b = 0.58 + grit
                        ao, rough = 0.90, 0.82
                    elif key == TILE_STEEL_DARK:
                        r, g, b = 0.15 + grit * 0.4, 0.17 + grit * 0.4, 0.20 + grit * 0.4
                        ao, rough, metal = 0.92, 0.38, 0.80
                    elif key == TILE_UMBRELLA_STRIPE:
                        # Bright 4-color festive Dhaka Fuchka vendor umbrella canopy!
                        band = int(u * 8.0) % 4
                        if band == 0:
                            r, g, b = 0.86, 0.14, 0.14
                        elif band == 1:
                            r, g, b = 0.96, 0.78, 0.12
                        elif band == 2:
                            r, g, b = 0.10, 0.58, 0.34
                        else:
                            r, g, b = 0.94, 0.92, 0.86
                        ao, rough = 0.94, 0.62
                    elif key == TILE_SNACK_PACKS:
                        # Colorful hanging chips/chanachur/biscuit packet strips at Dhaka Pan-Tong stalls!
                        cell_x = int(u * 6.0)
                        cell_y = int(v * 6.0)
                        fu = (u * 6.0) % 1.0
                        fv = (v * 6.0) % 1.0
                        if fu < 0.12 or fu > 0.88 or fv < 0.12 or fv > 0.88:
                            r, g, b = 0.14, 0.14, 0.16
                            rough = 0.8
                        else:
                            cid = (cell_x * 7 + cell_y * 3) % 4
                            if cid == 0:
                                r, g, b = 0.92, 0.16, 0.14
                            elif cid == 1:
                                r, g, b = 0.96, 0.76, 0.10
                            elif cid == 2:
                                r, g, b = 0.14, 0.62, 0.24
                            else:
                                r, g, b = 0.16, 0.44, 0.88
                            rough, metal = 0.26, 0.25
                    elif key == TILE_PAN_FUCHKA:
                        # Crispy golden Fuchka spheres + vibrant green Pan betel leaves & copper pot warmth!
                        if u < 0.5:
                            # Golden Fuchka puffs
                            d = math.sin(u * 48.0) * math.cos(v * 48.0)
                            r = 0.84 + 0.10 * d
                            g = 0.58 + 0.10 * d
                            b = 0.18 + 0.05 * d
                            rough = 0.65
                        else:
                            # Lush emerald Dhaka Pan (betel) leaf stack + red katha accents
                            leaf = 0.78 + 0.22 * math.sin(v * 42.0 + u * 20.0)
                            r, g, b = 0.12 * leaf, 0.54 * leaf, 0.16 * leaf
                            rough = 0.45
                    elif key == TILE_BILLBOARD_AD:
                        # Rich Dhaka commercial billboard artwork (sunset gradient + city skyline + crisp ad bars!)
                        border = (u < 0.025 or u > 0.975 or v < 0.04 or v > 0.96)
                        if border:
                            r, g, b = 0.09, 0.11, 0.14
                            rough, metal = 0.45, 0.65
                        else:
                            # Stylized Dhaka skyline silhouette along bottom 26% of billboard
                            sky_h = 0.14 + 0.16 * hash2(int(u * 18.0), 7)
                            is_skyline = v < sky_h
                            # Crisp hero badge circle on left + sleek horizontal headline bars on right
                            dx_c, dy_c = (u - 0.22) * 1.4, (v - 0.60)
                            in_badge = (dx_c * dx_c + dy_c * dy_c) < 0.042
                            hl1 = (0.64 < v < 0.74) and (0.38 < u < 0.88) and ((int(u * 44.0) % 7) != 0)
                            hl2 = (0.48 < v < 0.55) and (0.38 < u < 0.78) and ((int(u * 52.0) % 6) != 0)
                            if is_skyline:
                                r, g, b = 0.06, 0.10, 0.18
                                er, eg, eb = 0.03, 0.05, 0.10
                            elif in_badge:
                                r, g, b = 0.98, 0.74, 0.16
                                er, eg, eb = 0.92, 0.68, 0.12
                            elif hl1:
                                r, g, b = 0.98, 0.96, 0.90
                                er, eg, eb = 0.94, 0.90, 0.82
                            elif hl2:
                                r, g, b = 0.96, 0.82, 0.34
                                er, eg, eb = 0.90, 0.74, 0.26
                            else:
                                r = 0.07 + 0.62 * (u * u)
                                g = 0.36 + 0.22 * (1.0 - v)
                                b = 0.64 * (1.0 - u * 0.75) + 0.14 * u
                                er, eg, eb = r * 0.42, g * 0.42, b * 0.42
                            rough = 0.26
                    elif key == TILE_BANNER_FESTIVE:
                        # Vibrant Dhaka crimson-gold-emerald vertical street banner!
                        if u < 0.06 or u > 0.94:
                            r, g, b = 0.95, 0.76, 0.18
                            er, eg, eb = 0.30, 0.22, 0.04
                        elif 0.36 < v < 0.64:
                            r, g, b = 0.08, 0.56, 0.34
                            er, eg, eb = 0.05, 0.24, 0.14
                        else:
                            r, g, b = 0.84, 0.12, 0.16
                            er, eg, eb = 0.28, 0.04, 0.05
                        rough = 0.58
                    elif key == TILE_WARM_BULB:
                        # Glowing Dhaka Pan/Tong stall warm incandescent tungsten bulb & streetlamp LED!
                        r, g, b = 1.0, 0.88, 0.56
                        er, eg, eb = 1.0, 0.78, 0.36
                        rough = 0.15
                    elif key == TILE_SIGNAL_RYG:
                        # Vertical 3-lens Traffic Signal face (Top=Red, Mid=Yellow, Bottom=Green)
                        cx = abs(u - 0.5)
                        if cx < 0.32 and abs(v - 0.80) < 0.12:
                            r, g, b = 1.0, 0.14, 0.10
                            er, eg, eb = 1.0, 0.12, 0.08
                        elif cx < 0.32 and abs(v - 0.50) < 0.12:
                            r, g, b = 1.0, 0.74, 0.08
                            er, eg, eb = 0.95, 0.66, 0.06
                        elif cx < 0.32 and abs(v - 0.20) < 0.12:
                            r, g, b = 0.12, 0.96, 0.34
                            er, eg, eb = 0.10, 0.92, 0.28
                        else:
                            r, g, b = 0.08, 0.09, 0.10
                        rough = 0.32
                    elif key == TILE_BARK_GNARLED:
                        # Deeply furrowed tropical Banyan / Krishnachura / ringed Coconut Palm bark!
                        furrow = math.sin(u * 54.0 + math.sin(v * 20.0) * 1.5) * 0.08
                        ring = math.sin(v * 64.0) * 0.04
                        r = 0.26 + furrow + ring + grit * 0.7
                        g = 0.19 + furrow * 0.7 + ring * 0.7 + grit * 0.6
                        b = 0.13 + furrow * 0.5 + grit * 0.5
                        ao, rough, metal = 0.86, 0.95, 0.0
                    elif key == TILE_LEAF_TROPICAL:
                        # Rich layered matte tropical Dhaka Banyan & Mango emerald leaf canopy!
                        dapple = 0.64 + 0.36 * hash2(lx // 5 + 19, ly // 5 + 37)
                        sun_tip = 0.74 + 0.34 * v
                        r = (0.06 + 0.07 * dapple) * sun_tip + grit * 0.3
                        g = (0.22 + 0.20 * dapple) * sun_tip + grit * 0.5
                        b = (0.05 + 0.05 * dapple) * sun_tip + grit * 0.2
                        ao, rough, metal = 0.82 + 0.16 * v, 0.94, 0.0
                    elif key == TILE_KRISHNACHURA_RED:
                        # Iconic Dhaka summer Krishnachura flame-red & scarlet-orange blossoms over feathery green!
                        spot = hash2(lx // 5 + 91, ly // 5 + 43)
                        if spot > 0.26:
                            r = 0.88 + 0.12 * n1
                            g = 0.16 + 0.28 * (spot - 0.26)
                            b = 0.04 + 0.05 * n2
                        else:
                            r, g, b = 0.09, 0.30, 0.07
                        ao, rough, metal = 0.86 + 0.12 * v, 0.93, 0.0
                    elif key == TILE_PALM_FROND:
                        # Feathered tropical Dhaka Coconut Palm leaf blades with central midrib!
                        rib = abs(u - 0.5) < 0.05
                        leaflet = 0.74 + 0.26 * math.sin(v * 110.0)
                        if rib:
                            r, g, b = 0.28, 0.42, 0.14
                        else:
                            r = 0.10 * leaflet + grit * 0.3
                            g = 0.36 * leaflet + grit * 0.5
                            b = 0.08 * leaflet + grit * 0.2
                        ao, rough, metal = 0.88 * leaflet, 0.90, 0.0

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
        print(f"[Dhaka Blender Studio] Saved PBR atlas -> {path} ({os.path.getsize(path)/1024:.1f} KB)")
        return img

    return (
        save_img("dhaka_street_life_albedo", albedo_px, False),
        save_img("dhaka_street_life_orm", orm_px, True),
        save_img("dhaka_street_life_emissive", emissive_px, False),
    )


def make_atlas_material(img_a, img_orm, img_e):
    mat = bpy.data.materials.new(name="Dhaka_StreetLife_Atlas_PBR")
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
        bsdf.inputs["Emission Strength"].default_value = 2.0

    return mat


def make_simple_mat(name, base_color, roughness=0.7):
    mat = bpy.data.materials.new(name=name)
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (*base_color, 1.0)
        bsdf.inputs["Roughness"].default_value = roughness
    return mat


def assign_tile_uvs(bm, tile_xy):
    uv_layer = bm.loops.layers.uv.verify()
    tx, ty = tile_xy
    pad = 0.010
    u0 = tx * 0.25 + pad
    v0 = ty * 0.25 + pad
    span = 0.25 - 2.0 * pad
    for face in bm.faces:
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
            loop[uv_layer].uv = (u0 + ((cu - min_u) / du) * span, v0 + ((cv - min_v) / dv) * span)


def link_obj(name, bm, mat):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.data.materials.append(mat)
    return obj


def add_box(parts, size_sp, center_sp, tile, mat, rot_deg=(0, 0, 0)):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = sp_size(*size_sp)
    for v in bm.verts:
        v.co.x *= sx
        v.co.y *= sy
        v.co.z *= sz
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assign_tile_uvs(bm, tile)
    if any(rot_deg):
        rx, ry, rz = (math.radians(a) for a in rot_deg)
        bmesh.ops.transform(bm, matrix=Euler((rx, -rz, ry), "XYZ").to_matrix().to_4x4(), verts=bm.verts)
    bmesh.ops.translate(bm, vec=sp(*center_sp), verts=bm.verts)
    parts.append(link_obj("_b", bm, mat))


def add_cyl(parts, r1, r2, height, center_sp, tile, mat, segs=12, rot_deg=(0, 0, 0)):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=segs, radius1=r1, radius2=r2, depth=height)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assign_tile_uvs(bm, tile)
    if any(rot_deg):
        rx, ry, rz = (math.radians(a) for a in rot_deg)
        bmesh.ops.transform(bm, matrix=Euler((rx, -rz, ry), "XYZ").to_matrix().to_4x4(), verts=bm.verts)
    bmesh.ops.translate(bm, vec=sp(*center_sp), verts=bm.verts)
    parts.append(link_obj("_c", bm, mat))


def add_beam(parts, p0_sp, p1_sp, r0, r1, tile, mat, segs=8):
    p0, p1 = sp(*p0_sp), sp(*p1_sp)
    diff = p1 - p0
    if diff.length < 1e-4:
        return
    z_axis = diff.normalized()
    ref = Vector((0, 0, 1)) if abs(z_axis.z) < 0.92 else Vector((1, 0, 0))
    x_axis = ref.cross(z_axis).normalized()
    y_axis = z_axis.cross(x_axis).normalized()
    bm = bmesh.new()
    ring0, ring1 = [], []
    for i in range(segs):
        a = (i / segs) * math.tau
        ca, sa = math.cos(a), math.sin(a)
        ring0.append(bm.verts.new(p0 + (x_axis * ca + y_axis * sa) * r0))
        ring1.append(bm.verts.new(p1 + (x_axis * ca + y_axis * sa) * r1))
    for i in range(segs):
        j = (i + 1) % segs
        bm.faces.new((ring0[i], ring0[j], ring1[j], ring1[i]))
    bm.faces.new(list(reversed(ring0)))
    bm.faces.new(ring1)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assign_tile_uvs(bm, tile)
    parts.append(link_obj("_bm", bm, mat))


def add_canopy_blob(parts, radii_sp, center_sp, tile, mat, subdivs=2, seed=1):
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=subdivs, radius=1.0)
    rx, ry, rz = sp_size(*radii_sp)
    for i, v in enumerate(bm.verts):
        jitter = 0.76 + 0.44 * hash2(i + seed * 31, seed * 17)
        lobe = 0.90 + 0.18 * math.sin(v.co.x * 4.2 + seed) * math.cos(v.co.y * 4.2 - seed)
        v.co.x *= rx * jitter * lobe
        v.co.y *= ry * jitter * lobe
        v.co.z *= rz * (0.85 + 0.22 * jitter)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assign_tile_uvs(bm, tile)
    bmesh.ops.translate(bm, vec=sp(*center_sp), verts=bm.verts)
    parts.append(link_obj("_blob", bm, mat))


def join_and_finalize(parts, name, smooth=False):
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = name
    obj.data.name = name
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(obj.data)
    bm.free()

    for poly in obj.data.polygons:
        poly.use_smooth = smooth

    obj.select_set(False)
    return obj


def build_col(name, size_sp, center_sp, mat_col):
    parts = []
    add_box(parts, size_sp, center_sp, TILE_CONCRETE, mat_col)
    return join_and_finalize(parts, name, smooth=False)


# ============================================================================
# 1. PAN (BETEL LEAF) & TONG TEA STALL
# ============================================================================
def build_pan_tea_stall(mat, mat_col):
    parts = []
    # Wooden plinth & colorful teal Dhaka Tong cabin enclosure
    add_box(parts, (2.5, 0.14, 1.9), (0.0, 0.07, 0.0), TILE_WOOD_TEAK, mat)
    add_box(parts, (2.4, 1.05, 1.8), (0.0, 0.66, 0.0), TILE_STALL_TEAL, mat)
    # Rear wall & half side walls up to roof
    add_box(parts, (2.4, 1.25, 0.12), (0.0, 1.75, -0.84), TILE_STALL_TEAL, mat)
    add_box(parts, (0.12, 1.25, 1.8), (-1.14, 1.75, 0.0), TILE_STALL_TEAL, mat)
    add_box(parts, (0.12, 1.25, 1.8), (1.14, 1.75, 0.0), TILE_STALL_TEAL, mat)
    # Front wooden counter shelf + corner awning support poles
    add_box(parts, (2.55, 0.10, 0.56), (0.0, 1.20, 0.85), TILE_WOOD_TEAK, mat)
    for sx in (-1.14, 1.14):
        add_cyl(parts, 0.045, 0.045, 2.35, (sx, 1.25, 0.90), TILE_STEEL_DARK, mat, segs=8)
    # Sloped corrugated galvanized tin roof overhanging front footpath!
    add_box(parts, (2.95, 0.09, 2.75), (0.0, 2.48, 0.24), TILE_TIN_ROOF, mat, rot_deg=(11.0, 0.0, 0.0))

    # Authentic Dhaka Pan & Tong props on the counter!
    # Betel-leaf (Pan) tray + 4 glass biscuit/candy jars + silver tea kettle
    add_box(parts, (0.68, 0.14, 0.44), (-0.65, 1.32, 0.82), TILE_PAN_FUCHKA, mat)
    for jx in (-0.05, 0.25, 0.55, 0.85):
        add_cyl(parts, 0.11, 0.11, 0.28, (jx, 1.39, 0.82), TILE_SNACK_PACKS, mat, segs=10)
    add_cyl(parts, 0.16, 0.12, 0.30, (-0.72, 1.40, 0.28), TILE_TIN_ROOF, mat, segs=10)

    # Hanging colorful crisp/chanachur packet strips along front beam!
    for hx in (-0.82, -0.35, 0.35, 0.82):
        add_box(parts, (0.24, 0.62, 0.05), (hx, 1.98, 0.92), TILE_SNACK_PACKS, mat)
    # Warm glowing Dhaka hanging incandescent bulb under roof!
    add_cyl(parts, 0.02, 0.02, 0.36, (0.0, 2.24, 0.60), TILE_STEEL_DARK, mat, segs=6)
    add_canopy_blob(parts, (0.12, 0.14, 0.12), (0.0, 2.02, 0.60), TILE_WARM_BULB, mat, subdivs=1)

    # Low wooden customer tea bench right in front of the stall
    add_box(parts, (1.65, 0.08, 0.38), (0.0, 0.44, 1.58), TILE_WOOD_TEAK, mat)
    for lx in (-0.65, 0.65):
        add_box(parts, (0.09, 0.42, 0.34), (lx, 0.21, 1.58), TILE_WOOD_TEAK, mat)

    obj = join_and_finalize(parts, "Pan_Tea_Stall", smooth=False)
    build_col("Pan_Tea_Stall_COL", (2.6, 2.5, 2.2), (0.0, 1.25, 0.1), mat_col)
    return obj


# ============================================================================
# 2. MOBILE DHAKA FUCHKA / CHOTPOTI STREET FOOD CART
# ============================================================================
def build_street_food_cart(mat, mat_col):
    parts = []
    # Main wooden cart box (y = 0.46..1.12) with festive folk trim
    add_box(parts, (1.95, 0.62, 1.10), (0.0, 0.82, 0.0), TILE_STALL_TEAL, mat)
    add_box(parts, (2.06, 0.08, 1.18), (0.0, 1.15, 0.0), TILE_WOOD_TEAK, mat)
    # Rear vendor push handles
    for hz in (-0.42, 0.42):
        add_beam(parts, (-0.98, 1.02, hz), (-1.45, 1.05, hz), 0.032, 0.032, TILE_WOOD_TEAK, mat, segs=6)
    # Front steel kickstands
    for kz in (-0.42, 0.42):
        add_cyl(parts, 0.03, 0.03, 0.56, (0.76, 0.28, kz), TILE_STEEL_DARK, mat, segs=6)

    # Two spoked bicycle wheels on sides (`z = +-0.64`)!
    for wz in (-0.64, 0.64):
        # Tire rim torus-approximation via 14-segment ring + hub + 6 crossed spokes
        wheel_r = 0.40
        add_cyl(parts, 0.07, 0.07, 0.12, (-0.18, wheel_r, wz), TILE_STEEL_DARK, mat, segs=10, rot_deg=(90.0, 0.0, 0.0))
        segs = 14
        for i in range(segs):
            a0 = (i / segs) * math.tau
            a1 = ((i + 1) / segs) * math.tau
            p0 = (-0.18 + math.cos(a0) * wheel_r, wheel_r + math.sin(a0) * wheel_r, wz)
            p1 = (-0.18 + math.cos(a1) * wheel_r, wheel_r + math.sin(a1) * wheel_r, wz)
            add_beam(parts, p0, p1, 0.042, 0.042, TILE_STEEL_DARK, mat, segs=6)
        for s in range(6):
            a = (s / 6.0) * math.pi
            p0 = (-0.18 + math.cos(a) * wheel_r, wheel_r + math.sin(a) * wheel_r, wz)
            p1 = (-0.18 - math.cos(a) * wheel_r, wheel_r - math.sin(a) * wheel_r, wz)
            add_beam(parts, p0, p1, 0.014, 0.014, TILE_TIN_ROOF, mat, segs=5)

    # Elevated display case packed with golden Fuchka pyramid + copper Chotpoti pot + warm lantern!
    add_box(parts, (0.95, 0.56, 0.85), (0.38, 1.46, 0.0), TILE_PAN_FUCHKA, mat)
    add_box(parts, (1.02, 0.06, 0.92), (0.38, 1.76, 0.0), TILE_STEEL_DARK, mat)
    # Copper Chotpoti handi cauldron + serving bowl
    add_cyl(parts, 0.24, 0.28, 0.34, (-0.48, 1.34, 0.0), TILE_WOOD_TEAK, mat, segs=12)
    add_canopy_blob(parts, (0.10, 0.12, 0.10), (0.38, 1.88, 0.0), TILE_WARM_BULB, mat, subdivs=1)

    # Tall central striped street vendor umbrella canopy!
    add_cyl(parts, 0.032, 0.032, 1.75, (-0.05, 1.98, 0.0), TILE_STEEL_DARK, mat, segs=8)
    add_cyl(parts, 1.28, 0.10, 0.48, (-0.05, 2.74, 0.0), TILE_UMBRELLA_STRIPE, mat, segs=8)

    obj = join_and_finalize(parts, "Street_Food_Cart", smooth=False)
    build_col("Street_Food_Cart_COL", (2.2, 2.6, 1.4), (0.0, 1.3, 0.0), mat_col)
    return obj


# ============================================================================
# 3. ROADSIDE OVERHEAD BILLBOARD & VERTICAL STREET BANNER
# ============================================================================
def build_roadside_billboard(mat, mat_col):
    parts = []
    # Twin anchored concrete footings + structural steel columns + diagonal bracing
    for lx in (-2.8, 2.8):
        add_box(parts, (0.95, 0.65, 0.95), (lx, 0.325, 0.0), TILE_CONCRETE, mat)
        add_cyl(parts, 0.22, 0.20, 6.2, (lx, 3.65, 0.0), TILE_STEEL_DARK, mat, segs=10)
    add_beam(parts, (-2.8, 2.0, 0.0), (2.8, 4.8, 0.0), 0.08, 0.08, TILE_STEEL_DARK, mat, segs=6)
    add_beam(parts, (2.8, 2.0, 0.0), (-2.8, 4.8, 0.0), 0.08, 0.08, TILE_STEEL_DARK, mat, segs=6)

    # Massive double-sided steel billboard frame + backlit Dhaka graphic faces + catwalk!
    add_box(parts, (8.6, 3.8, 0.42), (0.0, 7.65, 0.0), TILE_STEEL_DARK, mat)
    add_box(parts, (8.2, 3.4, 0.10), (0.0, 7.65, 0.24), TILE_BILLBOARD_AD, mat)
    add_box(parts, (8.2, 3.4, 0.10), (0.0, 7.65, -0.24), TILE_BILLBOARD_AD, mat)
    add_box(parts, (8.6, 0.12, 0.85), (0.0, 5.65, 0.45), TILE_STEEL_DARK, mat)

    # 3 overhead LED floodlight arms illuminating the billboard at night!
    for fx in (-2.8, 0.0, 2.8):
        add_beam(parts, (fx, 9.55, 0.15), (fx, 9.85, 1.25), 0.045, 0.045, TILE_STEEL_DARK, mat, segs=6)
        add_box(parts, (0.42, 0.16, 0.26), (fx, 9.82, 1.32), TILE_WARM_BULB, mat)

    obj = join_and_finalize(parts, "Roadside_Billboard", smooth=False)
    build_col("Roadside_Billboard_COL", (6.5, 9.8, 1.2), (0.0, 4.9, 0.0), mat_col)
    return obj


def build_roadside_banner(mat):
    parts = []
    add_box(parts, (0.46, 0.34, 0.46), (0.0, 0.17, 0.0), TILE_CONCRETE, mat)
    add_cyl(parts, 0.075, 0.055, 5.4, (0.0, 2.95, 0.0), TILE_STEEL_DARK, mat, segs=10)
    # Horizontal bracket arms + double-sided festive Dhaka vertical street banner
    add_cyl(parts, 0.028, 0.028, 1.4, (0.72, 5.15, 0.0), TILE_STEEL_DARK, mat, segs=6, rot_deg=(0.0, 0.0, 90.0))
    add_cyl(parts, 0.028, 0.028, 1.4, (0.72, 2.65, 0.0), TILE_STEEL_DARK, mat, segs=6, rot_deg=(0.0, 0.0, 90.0))
    add_box(parts, (1.18, 2.42, 0.05), (0.74, 3.90, 0.0), TILE_BANNER_FESTIVE, mat)
    return join_and_finalize(parts, "Roadside_Banner", smooth=False)


# ============================================================================
# 4. PARK BENCH & TRAFFIC SIGNAL POLE
# ============================================================================
def build_park_bench(mat, mat_col):
    parts = []
    # Sculpted concrete end supports with armrests
    for bx in (-0.82, 0.82):
        add_box(parts, (0.14, 0.44, 0.62), (bx, 0.22, 0.0), TILE_CONCRETE, mat)
        add_box(parts, (0.12, 0.56, 0.12), (bx, 0.64, -0.26), TILE_CONCRETE, mat, rot_deg=(-12.0, 0.0, 0.0))
        add_box(parts, (0.14, 0.08, 0.52), (bx, 0.62, 0.02), TILE_CONCRETE, mat)
    # 4 teak-wood seat slats + 3 angled backrest slats
    for sz in (-0.20, -0.06, 0.08, 0.22):
        add_box(parts, (1.96, 0.055, 0.11), (0.0, 0.45, sz), TILE_WOOD_TEAK, mat)
    for i, by in enumerate((0.58, 0.72, 0.86)):
        add_box(parts, (1.96, 0.11, 0.05), (0.0, by, -0.25 - i * 0.03), TILE_WOOD_TEAK, mat, rot_deg=(-14.0, 0.0, 0.0))

    obj = join_and_finalize(parts, "Park_Bench", smooth=False)
    build_col("Park_Bench_COL", (2.0, 0.9, 0.7), (0.0, 0.45, 0.0), mat_col)
    return obj


def build_traffic_signal_pole(mat, mat_col):
    parts = []
    # Heavy bolted concrete base + 6.4m octagonal galvanized steel pole
    add_box(parts, (0.72, 0.48, 0.72), (0.0, 0.24, 0.0), TILE_CONCRETE, mat)
    add_cyl(parts, 0.16, 0.11, 6.4, (0.0, 3.60, 0.0), TILE_STEEL_DARK, mat, segs=8)
    # Horizontal cantilevered gantry arm reaching over road lanes (+X)
    add_beam(parts, (0.0, 5.45, 0.0), (4.6, 5.65, 0.0), 0.095, 0.065, TILE_STEEL_DARK, mat, segs=8)
    # Dual traffic light housings (side mast + overhead lane head) with R/Y/G lenses + visors!
    for hx, hy in ((0.45, 3.85), (3.85, 5.20)):
        add_box(parts, (0.44, 1.15, 0.34), (hx, hy, 0.0), TILE_STEEL_DARK, mat)
        add_box(parts, (0.36, 1.02, 0.06), (hx, hy, 0.19), TILE_SIGNAL_RYG, mat)
        add_box(parts, (0.36, 1.02, 0.06), (hx, hy, -0.19), TILE_SIGNAL_RYG, mat)
        # Hood visors above each lens
        for vy in (0.32, 0.0, -0.32):
            add_box(parts, (0.36, 0.05, 0.22), (hx, hy + vy + 0.14, 0.28), TILE_STEEL_DARK, mat)
    # Upper Dhaka LED streetlamp arm extending from mast top!
    add_beam(parts, (0.0, 6.65, 0.0), (2.2, 7.25, 0.0), 0.055, 0.04, TILE_STEEL_DARK, mat, segs=6)
    add_box(parts, (0.65, 0.14, 0.34), (2.35, 7.24, 0.0), TILE_STEEL_DARK, mat)
    add_box(parts, (0.52, 0.06, 0.26), (2.35, 7.16, 0.0), TILE_WARM_BULB, mat)

    obj = join_and_finalize(parts, "Traffic_Signal_Pole", smooth=False)
    build_col("Traffic_Signal_Pole_COL", (0.75, 6.8, 0.75), (0.0, 3.4, 0.0), mat_col)
    return obj


# ============================================================================
# 5. ICONIC DHAKA TREES (Krishnachura, Banyan, Coconut Palm)
# ============================================================================
def build_tree_krishnachura(mat):
    """Flame-of-the-Forest: wide graceful spreading limbs bursting with layered crimson-orange & green fern boughs!"""
    parts = []
    # Buttressed main trunk + 6 wide forked umbrella branches
    add_beam(parts, (0.0, 0.0, 0.0), (0.14, 3.3, 0.08), 0.46, 0.28, TILE_BARK_GNARLED, mat, segs=9)
    for b_i in range(3):
        a = b_i * (math.tau / 3.0) + 0.4
        add_beam(parts, (math.cos(a) * 0.72, 0.0, math.sin(a) * 0.72), (math.cos(a) * 0.20, 1.35, math.sin(a) * 0.20), 0.18, 0.12, TILE_BARK_GNARLED, mat, segs=5)
    limbs = [
        ((0.14, 3.1, 0.08), (2.9, 5.7, 1.5), (4.0, 6.4, 2.1)),
        ((0.14, 3.1, 0.08), (-2.9, 5.6, 1.2), (-4.1, 6.3, 1.8)),
        ((0.14, 3.2, 0.08), (1.5, 5.9, -2.7), (2.2, 6.6, -3.7)),
        ((0.14, 3.2, 0.08), (-2.0, 5.8, -2.5), (-3.0, 6.5, -3.4)),
        ((0.14, 3.3, 0.08), (0.2, 5.8, 2.8), (0.4, 6.6, 3.8)),
        ((0.14, 3.3, 0.08), (-0.1, 6.7, -0.1), (0.2, 7.6, 0.2)),
    ]
    for p0, p1, p2 in limbs:
        add_beam(parts, p0, p1, 0.21, 0.12, TILE_BARK_GNARLED, mat, segs=7)
        add_beam(parts, p1, p2, 0.12, 0.06, TILE_BARK_GNARLED, mat, segs=6)

    # Interlaced organic layered tropical fern-green & blazing scarlet Krishnachura canopy boughs
    green_clusters = [
        ((3.4, 6.1, 1.7), (1.85, 0.78, 1.75), 1),
        ((-3.5, 6.0, 1.5), (1.90, 0.80, 1.70), 2),
        ((1.8, 6.2, -3.1), (1.80, 0.78, 1.75), 3),
        ((-2.4, 6.1, -2.9), (1.85, 0.80, 1.75), 4),
        ((0.3, 6.2, 3.2), (1.80, 0.76, 1.65), 5),
        ((0.0, 6.6, 0.0), (2.20, 0.88, 2.15), 6),
        ((2.2, 6.8, -0.5), (1.55, 0.72, 1.50), 7),
        ((-2.1, 6.7, -0.4), (1.60, 0.72, 1.55), 8),
    ]
    for c, rad, sd in green_clusters:
        add_canopy_blob(parts, rad, c, TILE_LEAF_TROPICAL, mat, subdivs=2, seed=sd)

    blossom_clusters = [
        ((0.1, 7.7, 0.1), (2.05, 0.82, 1.95), 11),
        ((3.8, 6.7, 2.0), (1.65, 0.72, 1.55), 12),
        ((-3.8, 6.6, 1.7), (1.70, 0.75, 1.55), 13),
        ((2.1, 6.8, -3.4), (1.65, 0.72, 1.60), 14),
        ((-2.7, 6.7, -3.1), (1.70, 0.74, 1.55), 15),
        ((0.4, 6.7, 3.5), (1.60, 0.70, 1.50), 16),
        ((-1.5, 7.5, 1.6), (1.55, 0.72, 1.50), 17),
        ((1.7, 7.5, -1.2), (1.55, 0.72, 1.50), 18),
        ((-1.8, 7.3, -1.6), (1.45, 0.68, 1.45), 19),
        ((1.9, 7.2, 1.9), (1.45, 0.68, 1.40), 20),
    ]
    for c, rad, sd in blossom_clusters:
        add_canopy_blob(parts, rad, c, TILE_KRISHNACHURA_RED, mat, subdivs=2, seed=sd)

    return join_and_finalize(parts, "Tree_Krishnachura", smooth=False)


def build_tree_banyan(mat):
    """Majestic Dhaka Bot-Gach Banyan: circular whitewashed brick seating ghatla, hanging aerial roots & deep shade crown!"""
    parts = []
    # Iconic Dhaka octagonal brick & concrete tree-seating plinth ('ghatla') around base!
    add_cyl(parts, 2.15, 2.10, 0.46, (0.0, 0.23, 0.0), TILE_CONCRETE, mat, segs=8)
    add_cyl(parts, 2.26, 2.26, 0.10, (0.0, 0.50, 0.0), TILE_WOOD_TEAK, mat, segs=8)

    # Thick buttressed central trunk
    add_cyl(parts, 0.94, 0.66, 4.3, (0.0, 2.15, 0.0), TILE_BARK_GNARLED, mat, segs=10)
    for i in range(4):
        a = i * math.pi * 0.5 + 0.35
        add_beam(parts, (math.cos(a) * 1.45, 0.45, math.sin(a) * 1.45), (math.cos(a) * 0.45, 2.35, math.sin(a) * 0.45), 0.32, 0.22, TILE_BARK_GNARLED, mat, segs=6)

    # Heavy horizontal spreading limbs + iconic hanging aerial prop roots reaching the ground!
    for i in range(6):
        a = (i / 6.0) * math.tau
        ca, sa = math.cos(a), math.sin(a)
        tip = (ca * 3.7, 5.4, sa * 3.7)
        add_beam(parts, (ca * 0.4, 3.7, sa * 0.4), tip, 0.30, 0.14, TILE_BARK_GNARLED, mat, segs=7)
        rx, rz = ca * 2.75, sa * 2.75
        add_beam(parts, (rx, 4.8, rz), (rx * 1.06, 0.0, rz * 1.06), 0.09, 0.13, TILE_BARK_GNARLED, mat, segs=6)

    # Rich multi-tiered organic emerald boughs (14 sculpted overlapping clusters, crisp matte foliage!)
    blobs = [
        ((0.0, 7.6, 0.0), (3.1, 1.8, 3.1), 21),
        ((3.4, 6.2, 1.4), (2.0, 1.25, 1.9), 22),
        ((-3.3, 6.1, 1.8), (2.1, 1.25, 2.0), 23),
        ((2.3, 6.3, -3.1), (2.0, 1.25, 2.0), 24),
        ((-2.7, 6.0, -2.7), (2.1, 1.25, 1.9), 25),
        ((0.3, 8.9, -0.2), (2.2, 1.25, 2.1), 26),
        ((-1.7, 7.9, 2.3), (1.9, 1.20, 1.8), 27),
        ((2.1, 7.8, 2.2), (1.85, 1.18, 1.8), 28),
        ((-2.3, 7.8, -1.7), (1.9, 1.20, 1.8), 29),
        ((2.5, 7.7, -1.6), (1.85, 1.18, 1.8), 30),
        ((0.0, 6.2, 3.5), (1.95, 1.22, 1.8), 31),
        ((0.0, 6.2, -3.5), (1.95, 1.22, 1.8), 32),
        ((3.5, 6.4, -1.2), (1.75, 1.10, 1.75), 33),
        ((-3.5, 6.3, -0.8), (1.75, 1.10, 1.75), 34),
    ]
    for c, rad, sd in blobs:
        add_canopy_blob(parts, rad, c, TILE_LEAF_TROPICAL, mat, subdivs=2, seed=sd)

    return join_and_finalize(parts, "Tree_Banyan", smooth=False)


def build_tree_palm(mat):
    """Graceful curving tropical Dhaka Coconut Palm with clustered coconuts & 12 arching fronds!"""
    parts = []
    segs = 8
    pts = []
    for i in range(segs + 1):
        t = i / float(segs)
        px = math.sin(t * 1.8) * 1.15
        py = t * 9.8
        pz = (t * t) * 0.65
        pts.append((px, py, pz))
    for i in range(segs):
        t0 = i / float(segs)
        t1 = (i + 1) / float(segs)
        r0 = 0.34 - t0 * 0.14
        r1 = 0.34 - t1 * 0.14
        add_beam(parts, pts[i], pts[i + 1], r0, r1, TILE_BARK_GNARLED, mat, segs=8)

    top = pts[-1]
    for c_i in range(5):
        a = (c_i / 5.0) * math.tau
        add_canopy_blob(
            parts,
            (0.18, 0.22, 0.18),
            (top[0] + math.cos(a) * 0.26, top[1] - 0.22, top[2] + math.sin(a) * 0.26),
            TILE_LEAF_TROPICAL,
            mat,
            subdivs=1,
            seed=30 + c_i,
        )

    # 12 gracefully arching multi-segment palm fronds radiating from crown!
    for f_i in range(12):
        a = (f_i / 12.0) * math.tau
        ca, sa = math.cos(a), math.sin(a)
        pitch_hi = 1.15 if (f_i % 2 == 0) else 0.55
        f_pts = []
        for k in range(6):
            u = k / 5.0
            dist = u * 3.7
            arc_y = pitch_hi * math.sin(u * 2.2) - (u * u) * 1.65
            f_pts.append((top[0] + ca * dist, top[1] + 0.15 + arc_y, top[2] + sa * dist))
        for k in range(5):
            p0, p1 = f_pts[k], f_pts[k + 1]
            mid = ((p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5, (p0[2] + p1[2]) * 0.5)
            dx, dy, dz = p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]
            seg_len = math.sqrt(dx * dx + dy * dy + dz * dz)
            yaw_deg = math.degrees(math.atan2(dx, dz))
            horiz = max(math.sqrt(dx * dx + dz * dz), 1e-4)
            pitch_deg = -math.degrees(math.atan2(dy, horiz))
            leaf_w = 0.78 * math.sin(((k + 0.45) / 5.0) * math.pi) + 0.12
            add_box(parts, (leaf_w, 0.055, seg_len * 1.08), mid, TILE_PALM_FROND, mat, rot_deg=(pitch_deg, yaw_deg, 0.0))

    return join_and_finalize(parts, "Tree_Palm", smooth=False)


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


def render_street_life_preview(png_path):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1440
    scene.render.resolution_y = 810
    scene.render.image_settings.file_format = "PNG"
    scene.render.filepath = png_path

    hidden = []
    for o in bpy.data.objects:
        if o.name.endswith("_COL"):
            o.hide_render = True
            hidden.append(o)

    orig_locs = {o.name: o.location.copy() for o in bpy.data.objects}
    # Arrange all 9 Dhaka street-life props & trees with ZERO occlusion so every single asset shines!
    placements = {
        "Tree_Krishnachura": sp(-14.0, 0.0, -3.2),
        "Roadside_Billboard": sp(-4.5, 0.0, -10.5),
        "Tree_Banyan": sp(5.5, 0.0, -7.2),
        "Tree_Palm": sp(14.5, 0.0, -3.0),
        "Traffic_Signal_Pole": sp(9.2, 0.0, 2.2),
        "Roadside_Banner": sp(14.0, 0.0, 4.2),
        "Pan_Tea_Stall": sp(-6.2, 0.0, 6.2),
        "Street_Food_Cart": sp(-0.2, 0.0, 6.8),
        "Park_Bench": sp(5.0, 0.0, 6.8),
    }
    for name, loc in placements.items():
        if name in bpy.data.objects:
            bpy.data.objects[name].location = loc

    world = bpy.data.worlds.new("DhakaStreetWorld")
    scene.world = world
    bg = world.node_tree.nodes.get("Background") if world.node_tree else None
    if bg:
        bg.inputs[0].default_value = (0.32, 0.50, 0.78, 1.0)
        bg.inputs[1].default_value = 0.80

    temp_objs = []
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=100.0)
    floor_mat = make_simple_mat("StudioPavement", (0.18, 0.19, 0.21), roughness=0.78)
    temp_objs.append(link_obj("_PreviewFloor", bm, floor_mat))

    sun_data = bpy.data.lights.new("DhakaSun", type="SUN")
    sun_data.energy = 4.5
    sun_data.color = (1.0, 0.88, 0.70)
    sun = bpy.data.objects.new("DhakaSun", sun_data)
    sun.rotation_euler = Euler((math.radians(46.0), math.radians(-20.0), math.radians(32.0)), "XYZ")
    bpy.context.collection.objects.link(sun)
    temp_objs.append(sun)

    fill_data = bpy.data.lights.new("SkyFill", type="AREA")
    fill_data.energy = 5500.0
    fill_data.size = 32.0
    fill_data.color = (0.68, 0.82, 1.0)
    fill = bpy.data.objects.new("SkyFill", fill_data)
    fill.location = sp(-12.0, 18.0, 24.0)
    fill.rotation_euler = Euler((math.radians(52.0), 0.0, math.radians(-18.0)), "XYZ")
    bpy.context.collection.objects.link(fill)
    temp_objs.append(fill)

    cam_data = bpy.data.cameras.new("StudioCam")
    cam_data.lens = 30.0
    cam_data.clip_end = 300.0
    cam = bpy.data.objects.new("StudioCam", cam_data)
    cam.location = sp(0.2, 7.8, 30.0)
    direction = sp(0.2, 4.2, -2.0) - cam.location
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    scene.camera = cam
    temp_objs.append(cam)

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka Blender Studio] Rendered EEVEE preview -> {png_path}")

    for o in temp_objs:
        bpy.data.objects.remove(o, do_unlink=True)
    for o in hidden:
        o.hide_render = False
    for name, loc in orig_locs.items():
        if name in bpy.data.objects:
            bpy.data.objects[name].location = loc


def build_dhaka_street_life_kit(preview_dir=None):
    reset_scene()
    img_a, img_orm, img_e = generate_street_life_pbr_atlas()
    mat_atlas = make_atlas_material(img_a, img_orm, img_e)
    mat_col = make_simple_mat("Collider_Mat", (0.2, 0.8, 0.2), roughness=0.9)

    build_pan_tea_stall(mat_atlas, mat_col)
    build_street_food_cart(mat_atlas, mat_col)
    build_roadside_billboard(mat_atlas, mat_col)
    build_roadside_banner(mat_atlas)
    build_park_bench(mat_atlas, mat_col)
    build_traffic_signal_pole(mat_atlas, mat_col)
    build_tree_krishnachura(mat_atlas)
    build_tree_banyan(mat_atlas)
    build_tree_palm(mat_atlas)

    blend_path = os.path.join(OUT_BLEND_DIR, "dhaka_street_life.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "dhaka_street_life.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_street_life_preview(os.path.join(preview_dir, "dhaka_street_life_preview.png"))


if __name__ == "__main__":
    pdir = parse_cli_preview_dir()
    build_dhaka_street_life_kit(preview_dir=pdir)
    print("[Dhaka Blender Studio] Phase 1 Day 8 Dhaka Street-Life & Trees Kit complete!")
