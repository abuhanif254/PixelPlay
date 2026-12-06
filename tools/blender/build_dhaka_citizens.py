"""
Spielcade Engine v3.0 — World Expansion W5: Blender 5.3 Multi-Archetype Bangladeshi Citizens Pack
(`tools/blender/build_dhaka_citizens.py`)

Generates:
  1. 1024x1024 16-tile Dhaka Citizens PBR Atlas (`assets-raw/dhaka-horizon/textures/`):
     - Row 0 (uv.y < 0.25, UN-TINTED in Mode 17.0): Warm South Asian skin, dark hair, shoes/sandals, leather satchel
     - Row 1 (0.25..0.50, 100% PER-INSTANCE TINTED across 16 Bangladeshi colors!): Woven shirt, Jamdani Sari silk,
       Khadi Panjabi, sporty cotton jersey
     - Row 2 (0.50..0.75, UN-TINTED authentic cultural trim): Golden Sari Zari border, crimson-white plaid Gamcha,
       collar accents & pack straps
     - Row 3 (0.75..1.00, SUBTLE 30% COMPLEMENTARY TINT): Tailored trousers, washed denim, woven Bangladeshi Lungi,
       relaxed field chinos
     - Produces `dhaka_citizens_albedo.png`, `dhaka_citizens_orm.png`, `dhaka_citizens_emissive.png`
  2. Triangulated, MikkTSpace-ready glTF 2.0 Citizen Pack (`assets-raw/dhaka-horizon/models/dhaka_citizens.glb`):
     - `Citizen_Urban_Walker`      (1.74m Modern Dhaka commuter in collared shirt, trousers & crossbody satchel)
     - `Citizen_Traditional_Local` (1.66m Bangladeshi woman in graceful pleated Sari w/ golden border, diagonal pallu & hair bun)
     - `Citizen_Market_Vendor`     (1.72m Dhaka bazaar merchant / village uncle in long Panjabi, plaid Lungi & shoulder Gamcha)
     - `Citizen_Field_Youth`       (1.68m Energetic student / park & beach visitor in casual tee, denim & backpack)
     - Plus 4 matching `_COL` cylinder/box proxy colliders!

Every citizen is grounded cleanly at `y = 0.000m`, facing `+Z` (Spielcade forward), with hips at `y = 0.86m`,
shoulders at `y = 1.40m`, and arms outside `|x| >= 0.165m` for silky Mode 17.0 Zero-CPU GPU walk & idle animation!

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/build_dhaka_citizens.py -- --preview-dir "C:\\path\\to\\previews"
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

# 4x4 Dhaka Citizens Atlas Tiles (tx, ty) — aligned strictly with Mode 17.0 selective UV-row tinting!
# Row 0 (ty=0, uv.y in [0.00, 0.25]): Un-tinted natural human skin, hair, shoes, leather bags
TILE_SKIN_WARM = (0, 0)
TILE_HAIR_DARK = (1, 0)
TILE_SHOES_LEATHER = (2, 0)
TILE_ACCESSORY_BAG = (3, 0)

# Row 1 (ty=1, uv.y in [0.25, 0.50]): 100% per-instance tintable neutral woven fabrics (16-color crowd variety!)
TILE_UPPER_COTTON = (0, 1)
TILE_UPPER_SARI_SILK = (1, 1)
TILE_UPPER_PANJABI = (2, 1)
TILE_UPPER_TEE = (3, 1)

# Row 2 (ty=2, uv.y in [0.50, 0.75]): Un-tinted vivid cultural accents (Zari Gold, Crimson Gamcha, Straps)
TILE_SARI_GOLD_BORDER = (0, 2)
TILE_ACCESSORY_GAMCHA = (1, 2)
TILE_COLLAR_WHITE = (2, 2)
TILE_PACK_STRAP = (3, 2)

# Row 3 (ty=3, uv.y in [0.75, 1.00]): Lower garments (30% subtle complementary tint in Mode 17.0)
TILE_LOWER_TROUSERS = (0, 3)
TILE_LOWER_DENIM = (1, 3)
TILE_LOWER_LUNGI = (2, 3)
TILE_LOWER_CHINOS = (3, 3)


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


def generate_citizens_pbr_atlas():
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
                    n1 = hash2(lx // 2 + tx * 83, ly // 2 + ty * 131)
                    n2 = hash2(lx // 4 + tx * 41, ly // 4 + ty * 97)
                    grit = (n1 - 0.5) * 0.035 + (n2 - 0.5) * 0.025
                    weave = math.sin(u * 92.0) * 0.015 + math.cos(v * 92.0) * 0.015

                    r, g, b = 0.88, 0.88, 0.88
                    ao, rough, metal = 0.94, 0.84, 0.0

                    if key == TILE_SKIN_WARM:
                        # Authentic warm Bangladeshi South Asian skin (matte, zero plastic glare!)
                        r = 0.58 + grit * 0.35
                        g = 0.38 + grit * 0.25
                        b = 0.25 + grit * 0.18
                        ao, rough, metal = 0.94, 0.68, 0.0
                    elif key == TILE_HAIR_DARK:
                        strand = math.sin(u * 130.0) * 0.015
                        r = 0.075 + strand + grit * 0.15
                        g = 0.062 + strand + grit * 0.15
                        b = 0.058 + strand + grit * 0.15
                        ao, rough, metal = 0.90, 0.58, 0.04
                    elif key == TILE_SHOES_LEATHER:
                        if v < 0.24:
                            # Crisp off-white cushioned sneaker midsole
                            r, g, b = 0.84 + grit * 0.2, 0.83 + grit * 0.2, 0.80 + grit * 0.2
                            ao, rough = 0.92, 0.72
                        else:
                            r, g, b = 0.14 + grit * 0.3, 0.13 + grit * 0.3, 0.14 + grit * 0.3
                            ao, rough = 0.90, 0.62
                    elif key == TILE_ACCESSORY_BAG:
                        # Warm saddle-tan stitched leather commuter satchel / canvas backpack
                        stitch = abs(u - 0.12) < 0.015 or abs(u - 0.88) < 0.015 or abs(v - 0.72) < 0.02
                        r = (0.48 if stitch else 0.36) + grit * 0.4
                        g = (0.31 if stitch else 0.22) + grit * 0.3
                        b = (0.18 if stitch else 0.13) + grit * 0.2
                        ao, rough, metal = 0.90, 0.74, 0.05
                    elif key == TILE_UPPER_COTTON:
                        # Neutral crisp off-white collared cotton shirt (tinted by 16 colors on GPU!)
                        placket = abs(u - 0.50) < 0.032
                        shade = 0.86 if placket else 0.95
                        r = shade + weave + grit * 0.2
                        g = shade + weave + grit * 0.2
                        b = shade + weave + grit * 0.2
                        ao, rough, metal = 0.94, 0.84, 0.0
                    elif key == TILE_UPPER_SARI_SILK:
                        # Neutral bright Jamdani/Tant silk Sari fabric w/ subtle diamond brocade motif!
                        d_u = abs(((u * 10.0) % 1.0) - 0.5)
                        d_v = abs(((v * 10.0) % 1.0) - 0.5)
                        motif = (d_u + d_v) < 0.14
                        shade = 1.0 if motif else 0.90
                        r = shade + weave * 0.8
                        g = shade * 0.98 + weave * 0.8
                        b = shade * 0.95 + weave * 0.8
                        ao, rough, metal = 0.96, 0.68, 0.06
                    elif key == TILE_UPPER_PANJABI:
                        # Traditional handloom Khadi Panjabi cotton w/ subtle embroidered vertical front placket
                        emb = abs(u - 0.50) < 0.055 and v > 0.45
                        if emb:
                            chk = ((lx // 6 + ly // 6) % 2) == 0
                            shade = 0.99 if chk else 0.78
                        else:
                            shade = 0.93
                        r = shade + weave * 1.2 + grit * 0.25
                        g = shade + weave * 1.2 + grit * 0.25
                        b = shade * 0.97 + weave * 1.2 + grit * 0.25
                        ao, rough, metal = 0.93, 0.88, 0.0
                    elif key == TILE_UPPER_TEE:
                        # Casual cotton jersey tee w/ subtle athletic chest horizontal stripe
                        stripe = 0.58 < v < 0.67
                        shade = 0.78 if stripe else 0.95
                        r = shade + weave + grit * 0.2
                        g = shade + weave + grit * 0.2
                        b = shade + weave + grit * 0.2
                        ao, rough, metal = 0.94, 0.86, 0.0
                    elif key == TILE_SARI_GOLD_BORDER:
                        # Rich Bengali golden zari weave & deep ruby trim along Sari hem/pallu!
                        pat = ((int(u * 20.0) + int(v * 16.0)) % 2) == 0
                        if v < 0.22 or v > 0.78:
                            r, g, b = 0.68, 0.10, 0.14  # Deep ruby piping
                            ao, rough, metal = 0.94, 0.55, 0.12
                        else:
                            r, g, b = (0.94, 0.74, 0.24) if pat else (0.82, 0.58, 0.14)
                            ao, rough, metal = 0.96, 0.42, 0.45
                    elif key == TILE_ACCESSORY_GAMCHA:
                        # Authentic vivid crimson & ivory handloom Bangladeshi Gamcha checkered cotton towel!
                        cu = int(u * 10.0) % 2 == 0
                        cv = int(v * 10.0) % 2 == 0
                        if cu and cv:
                            r, g, b = 0.82, 0.12, 0.14
                        elif cu or cv:
                            r, g, b = 0.94, 0.88, 0.76
                        else:
                            r, g, b = 0.14, 0.46, 0.26
                        ao, rough, metal = 0.92, 0.90, 0.0
                    elif key == TILE_COLLAR_WHITE:
                        r, g, b = 0.92 + weave, 0.91 + weave, 0.88 + weave
                        ao, rough, metal = 0.95, 0.82, 0.0
                    elif key == TILE_PACK_STRAP:
                        r, g, b = 0.14 + grit * 0.3, 0.15 + grit * 0.3, 0.17 + grit * 0.3
                        ao, rough, metal = 0.88, 0.78, 0.10
                    elif key == TILE_LOWER_TROUSERS:
                        r = 0.22 + weave + grit * 0.25
                        g = 0.24 + weave + grit * 0.25
                        b = 0.28 + weave + grit * 0.25
                        ao, rough, metal = 0.92, 0.86, 0.0
                    elif key == TILE_LOWER_DENIM:
                        twill = math.sin((u + v) * 110.0) * 0.018
                        r = 0.20 + twill + grit * 0.25
                        g = 0.31 + twill + grit * 0.25
                        b = 0.48 + twill + grit * 0.25
                        ao, rough, metal = 0.92, 0.88, 0.0
                    elif key == TILE_LOWER_LUNGI:
                        # Authentic Bangladeshi plaid cotton Lungi (indigo, forest teal, crimson & cream stripes!)
                        bu = int(u * 8.0) % 2 == 0
                        bv = int(v * 8.0) % 2 == 0
                        line = abs((u * 8.0) % 1.0 - 0.5) < 0.08 or abs((v * 8.0) % 1.0 - 0.5) < 0.08
                        if line:
                            r, g, b = 0.88, 0.82, 0.66
                        elif bu and bv:
                            r, g, b = 0.15, 0.24, 0.48
                        elif bu or bv:
                            r, g, b = 0.24, 0.48, 0.42
                        else:
                            r, g, b = 0.58, 0.18, 0.20
                        ao, rough, metal = 0.91, 0.90, 0.0
                    elif key == TILE_LOWER_CHINOS:
                        r = 0.54 + weave + grit * 0.3
                        g = 0.46 + weave + grit * 0.3
                        b = 0.34 + weave + grit * 0.25
                        ao, rough, metal = 0.92, 0.86, 0.0

                    albedo_px[idx : idx + 4] = [clamp01(r), clamp01(g), clamp01(b), 1.0]
                    orm_px[idx : idx + 4] = [clamp01(ao), clamp01(rough), clamp01(metal), 1.0]
                    emissive_px[idx : idx + 4] = [0.0, 0.0, 0.0, 1.0]

    def save_img(name, pixels, colorspace="sRGB"):
        img = bpy.data.images.new(name, width=size, height=size, alpha=True)
        img.colorspace_settings.name = colorspace
        img.pixels.foreach_set(pixels)
        out_path = os.path.join(OUT_TEX_DIR, f"{name}.png")
        img.filepath_raw = out_path
        img.file_format = "PNG"
        img.save()
        return img, out_path

    alb_img, _ = save_img("dhaka_citizens_albedo", albedo_px, "sRGB")
    orm_img, _ = save_img("dhaka_citizens_orm", orm_px, "Non-Color")
    emi_img, _ = save_img("dhaka_citizens_emissive", emissive_px, "sRGB")
    print("[Dhaka Blender Studio] Generated 1024x1024 4-Archetype Dhaka Citizens PBR Atlas")
    return alb_img, orm_img, emi_img


def create_atlas_material(alb_img, orm_img, name="Dhaka_Citizens_Atlas_Mat", sample_tint=None):
    mat = bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Specular IOR Level"].default_value = 0.14
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_alb = nt.nodes.new("ShaderNodeTexImage")
    tex_alb.image = alb_img

    if sample_tint is not None:
        # In studio preview only, simulate Mode 17.0 selective Row-1 clothing tinting so we inspect exact final colors!
        uv_node = nt.nodes.new("ShaderNodeTexCoord")
        sep_uv = nt.nodes.new("ShaderNodeSeparateXYZ")
        nt.links.new(uv_node.outputs["UV"], sep_uv.inputs["Vector"])

        gt = nt.nodes.new("ShaderNodeMath")
        gt.operation = "GREATER_THAN"
        gt.inputs[1].default_value = 0.25
        nt.links.new(sep_uv.outputs["Y"], gt.inputs[0])

        lt = nt.nodes.new("ShaderNodeMath")
        lt.operation = "LESS_THAN"
        lt.inputs[1].default_value = 0.50
        nt.links.new(sep_uv.outputs["Y"], lt.inputs[0])

        mask = nt.nodes.new("ShaderNodeMath")
        mask.operation = "MULTIPLY"
        nt.links.new(gt.outputs["Value"], mask.inputs[0])
        nt.links.new(lt.outputs["Value"], mask.inputs[1])

        mul_col = nt.nodes.new("ShaderNodeMix")
        mul_col.data_type = "RGBA"
        mul_col.blend_type = "MULTIPLY"
        mul_col.inputs["Factor"].default_value = 1.0
        mul_col.inputs["B"].default_value = (*sample_tint, 1.0)
        nt.links.new(tex_alb.outputs["Color"], mul_col.inputs["A"])

        final_mix = nt.nodes.new("ShaderNodeMix")
        final_mix.data_type = "RGBA"
        nt.links.new(mask.outputs["Value"], final_mix.inputs["Factor"])
        nt.links.new(tex_alb.outputs["Color"], final_mix.inputs["A"])
        nt.links.new(mul_col.outputs["Result"], final_mix.inputs["B"])
        nt.links.new(final_mix.outputs["Result"], bsdf.inputs["Base Color"])
    else:
        nt.links.new(tex_alb.outputs["Color"], bsdf.inputs["Base Color"])

    tex_orm = nt.nodes.new("ShaderNodeTexImage")
    tex_orm.image = orm_img
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex_orm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    return mat


def map_box_uv_to_tile(obj, tile):
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    uv_layer = bm.loops.layers.uv.get("UVMap") or bm.loops.layers.uv.new("UVMap")
    tx, ty = tile
    pad = 0.014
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


def add_box(parts, size_xyz, center_xyz, tile, mat, rot_deg=(0.0, 0.0, 0.0)):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=sp(*center_xyz))
    obj = bpy.context.active_object
    obj.scale = sp_size(*size_xyz)
    if any(abs(a) > 1e-4 for a in rot_deg):
        rx, ry, rz = rot_deg
        obj.rotation_euler = Euler((math.radians(rx), math.radians(-rz), math.radians(ry)), "XYZ")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_taper(parts, r_bot, r_top, height, center_xyz, tile, mat, segs=8, scale_xz=(1.0, 1.0), rot_deg=(0.0, 0.0, 0.0)):
    bpy.ops.mesh.primitive_cone_add(
        vertices=segs, radius1=r_bot, radius2=r_top, depth=height, location=sp(*center_xyz)
    )
    obj = bpy.context.active_object
    if scale_xz != (1.0, 1.0):
        obj.scale = Vector((scale_xz[0], scale_xz[1], 1.0))
    if any(abs(a) > 1e-4 for a in rot_deg):
        rx, ry, rz = rot_deg
        obj.rotation_euler = Euler((math.radians(rx), math.radians(-rz), math.radians(ry)), "XYZ")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_sphere(parts, radius, center_xyz, tile, mat, scale_xyz=(1.0, 1.0, 1.0), detail=1):
    if detail >= 2:
        bpy.ops.mesh.primitive_uv_sphere_add(segments=10, ring_count=6, radius=radius, location=sp(*center_xyz))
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


def add_beam(parts, p0_sp, p1_sp, r0, r1, tile, mat, segs=7):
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


def add_human_head(parts, mat, head_y, hair_bun=False, scale=1.0):
    """Sculpts a crisp proportioned Bangladeshi citizen head, neck, ears/jawline & hair (or classic Khopa hair bun)."""
    # Neck
    add_taper(parts, 0.056 * scale, 0.050 * scale, 0.11 * scale, (0.0, head_y - 0.13 * scale, 0.0), TILE_SKIN_WARM, mat, segs=8)
    # Head
    add_sphere(parts, 0.106 * scale, (0.0, head_y, 0.01 * scale), TILE_SKIN_WARM, mat, (0.88, 1.08, 0.96), detail=2)
    # Hair cap
    if hair_bun:
        add_sphere(parts, 0.112 * scale, (0.0, head_y + 0.032 * scale, -0.016 * scale), TILE_HAIR_DARK, mat, (0.96, 0.94, 1.04), detail=2)
        # Traditional low braided Khopa hair bun at back of head!
        add_sphere(parts, 0.068 * scale, (0.0, head_y - 0.02 * scale, -0.115 * scale), TILE_HAIR_DARK, mat, (1.05, 0.95, 0.92), detail=1)
    else:
        add_sphere(parts, 0.110 * scale, (0.0, head_y + 0.046 * scale, -0.012 * scale), TILE_HAIR_DARK, mat, (0.94, 0.78, 1.04), detail=2)


def add_pair_of_arms(parts, mat, sh_y, sh_x, upper_tile, lower_tile, scale=1.0, relaxed_out=0.04):
    """Adds left & right arms cleanly outside `|x| >= 0.165m` so Mode 17.0 counter-swings arms cleanly."""
    for sx in (-1.0, 1.0):
        sh = (sx * sh_x, sh_y, 0.0)
        elbow = (sx * (sh_x + relaxed_out), sh_y - 0.28 * scale, -0.01 * scale)
        wrist = (sx * (sh_x + relaxed_out + 0.01), sh_y - 0.55 * scale, 0.03 * scale)
        add_sphere(parts, 0.056 * scale, (sh[0], sh[1] - 0.01 * scale, 0.0), upper_tile, mat, (0.95, 0.88, 0.95), detail=1)
        add_beam(parts, sh, elbow, 0.054 * scale, 0.044 * scale, upper_tile, mat, segs=7)
        add_beam(parts, elbow, wrist, 0.042 * scale, 0.032 * scale, lower_tile, mat, segs=7)
        add_sphere(parts, 0.036 * scale, (wrist[0], wrist[1] - 0.03 * scale, wrist[2] + 0.01 * scale), TILE_SKIN_WARM, mat, (0.85, 1.15, 0.95), detail=1)


def add_pair_of_legs(parts, mat, hip_y, hip_x, pants_tile, shoe_tile=TILE_SHOES_LEATHER, scale=1.0, ankle_skin=False):
    """Adds grounded left & right legs + shoes (`y = 0.000m` exact sole contact!) for Mode 17.0 stride."""
    for sx in (-1.0, 1.0):
        hip = (sx * hip_x, hip_y, 0.0)
        knee = (sx * hip_x, hip_y * 0.52, 0.015 * scale)
        ankle = (sx * hip_x, 0.08 * scale, 0.0)
        add_beam(parts, hip, knee, 0.082 * scale, 0.064 * scale, pants_tile, mat, segs=8)
        shin_tile = TILE_SKIN_WARM if ankle_skin else pants_tile
        add_beam(parts, knee, ankle, 0.060 * scale, 0.046 * scale, shin_tile, mat, segs=8)
        # Grounded shoe/sandal cleanly touching y = 0.000m!
        add_box(parts, (0.095 * scale, 0.080 * scale, 0.23 * scale), (sx * hip_x, 0.040 * scale, 0.045 * scale), shoe_tile, mat)


def join_and_finalize(parts, name):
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
    bpy.ops.object.shade_flat()
    bpy.context.scene.cursor.location = (0.0, 0.0, 0.0)
    bpy.ops.object.origin_set(type="ORIGIN_CURSOR")
    return obj


def build_collider(name, height, radius, mat):
    parts = []
    add_taper(parts, radius, radius, height, (0.0, height * 0.5, 0.0), TILE_PACK_STRAP, mat, segs=8)
    return join_and_finalize(parts, name)


# ============================================================================
# 1. URBAN COMMUTER WALKER (`Citizen_Urban_Walker` — 1.74m Shirt, Trousers & Satchel)
# ============================================================================
def build_urban_walker(mat):
    parts = []
    # Grounded legs & tailored urban trousers
    add_pair_of_legs(parts, mat, hip_y=0.86, hip_x=0.105, pants_tile=TILE_LOWER_TROUSERS, scale=1.0)
    # Waist / pelvis & tucked collared commuter shirt torso
    add_taper(parts, 0.175, 0.165, 0.16, (0.0, 0.88, 0.0), TILE_LOWER_TROUSERS, mat, segs=8, scale_xz=(1.08, 0.68))
    add_taper(parts, 0.165, 0.215, 0.48, (0.0, 1.18, 0.0), TILE_UPPER_COTTON, mat, segs=8, scale_xz=(1.05, 0.64))
    # Crisp folded shirt collar
    add_taper(parts, 0.095, 0.082, 0.06, (0.0, 1.44, 0.01), TILE_COLLAR_WHITE, mat, segs=8)
    # Half-sleeve shirt arms + warm forearms
    add_pair_of_arms(parts, mat, sh_y=1.355, sh_x=0.205, upper_tile=TILE_UPPER_COTTON, lower_tile=TILE_SKIN_WARM, scale=1.0)
    # Leather messenger satchel slung at left hip + clean proud chest strap (zero torso clipping!)
    add_box(parts, (0.09, 0.24, 0.26), (0.21, 0.84, -0.02), TILE_ACCESSORY_BAG, mat)
    add_beam(parts, (-0.14, 1.41, 0.135), (0.03, 1.18, 0.155), 0.018, 0.018, TILE_PACK_STRAP, mat, segs=6)
    add_beam(parts, (0.03, 1.18, 0.155), (0.19, 0.94, 0.125), 0.018, 0.018, TILE_PACK_STRAP, mat, segs=6)
    add_beam(parts, (-0.14, 1.41, -0.135), (0.19, 0.94, -0.120), 0.018, 0.018, TILE_PACK_STRAP, mat, segs=6)
    # Head
    add_human_head(parts, mat, head_y=1.60, hair_bun=False, scale=1.0)

    obj = join_and_finalize(parts, "Citizen_Urban_Walker")
    build_collider("Citizen_Urban_Walker_COL", 1.74, 0.28, mat)
    return obj


# ============================================================================
# 2. TRADITIONAL LOCAL IN BANGLADESHI SARI (`Citizen_Traditional_Local` — 1.66m)
# ============================================================================
def build_traditional_local(mat):
    parts = []
    # Grounded sandals peeking beneath pleated Sari hem (`y = 0.000m` exact!)
    for sx in (-1.0, 1.0):
        add_box(parts, (0.085, 0.055, 0.20), (sx * 0.095, 0.028, 0.035), TILE_SHOES_LEATHER, mat)
        # Subtle inner ankles supporting lower Sari
        add_beam(parts, (sx * 0.095, 0.24, 0.0), (sx * 0.095, 0.06, 0.0), 0.048, 0.038, TILE_SKIN_WARM, mat, segs=6)

    # Flowing Graceful Pleated Sari Skirt (overlaps waist cleanly at y=0.93m -> ZERO waist gap!)
    add_taper(parts, 0.255, 0.168, 0.86, (0.0, 0.50, 0.0), TILE_UPPER_SARI_SILK, mat, segs=10, scale_xz=(1.02, 0.86))
    # Authentic Golden Zari Woven Sari Hem Border at base of skirt!
    add_taper(parts, 0.262, 0.248, 0.11, (0.0, 0.125, 0.0), TILE_SARI_GOLD_BORDER, mat, segs=10, scale_xz=(1.02, 0.86))

    # Fitted Blouse Torso + Graceful Diagonal Sari Pallu (Aanchal) sweeping across chest & left shoulder!
    add_taper(parts, 0.160, 0.192, 0.45, (0.0, 1.12, 0.0), TILE_UPPER_SARI_SILK, mat, segs=8, scale_xz=(1.02, 0.70))
    # Diagonal Sari Pallu sash + golden Zari border draped over left shoulder & trailing gracefully down back!
    add_box(parts, (0.19, 0.44, 0.21), (0.03, 1.13, 0.02), TILE_UPPER_SARI_SILK, mat, rot_deg=(0.0, 0.0, 22.0))
    add_box(parts, (0.052, 0.46, 0.225), (0.11, 1.13, 0.025), TILE_SARI_GOLD_BORDER, mat, rot_deg=(0.0, 0.0, 22.0))
    # Trailing back pallu drape behind left shoulder
    add_box(parts, (0.17, 0.48, 0.045), (0.10, 1.06, -0.14), TILE_UPPER_SARI_SILK, mat, rot_deg=(10.0, 0.0, 4.0))
    add_box(parts, (0.175, 0.08, 0.050), (0.10, 0.84, -0.18), TILE_SARI_GOLD_BORDER, mat, rot_deg=(10.0, 0.0, 4.0))

    # Short-sleeve Sari blouse arms + graceful forearms
    add_pair_of_arms(parts, mat, sh_y=1.285, sh_x=0.190, upper_tile=TILE_UPPER_SARI_SILK, lower_tile=TILE_SKIN_WARM, scale=0.92)
    # Head with traditional low braided Khopa hair bun!
    add_human_head(parts, mat, head_y=1.52, hair_bun=True, scale=0.94)

    obj = join_and_finalize(parts, "Citizen_Traditional_Local")
    build_collider("Citizen_Traditional_Local_COL", 1.66, 0.28, mat)
    return obj


# ============================================================================
# 3. MARKET VENDOR / VILLAGE ELDER (`Citizen_Market_Vendor` — 1.72m Panjabi, Lungi & Gamcha)
# ============================================================================
def build_market_vendor(mat):
    parts = []
    # Grounded sandals + lower ankles peeking below classic Bangladeshi woven plaid Lungi!
    for sx in (-1.0, 1.0):
        add_box(parts, (0.095, 0.060, 0.22), (sx * 0.105, 0.030, 0.040), TILE_SHOES_LEATHER, mat)
        add_beam(parts, (sx * 0.105, 0.22, 0.0), (sx * 0.105, 0.06, 0.0), 0.052, 0.042, TILE_SKIN_WARM, mat, segs=6)

    # Classic Woven Checkered Bangladeshi Lungi wrapping waist to ankles (tucked cleanly INSIDE Panjabi hem!)
    add_taper(parts, 0.205, 0.182, 0.72, (0.0, 0.48, 0.0), TILE_LOWER_LUNGI, mat, segs=10, scale_xz=(1.00, 0.76))
    # Traditional Long Bengali Khadi Panjabi / Kurta draping cleanly OUTSIDE the Lungi!
    add_taper(parts, 0.236, 0.208, 0.34, (0.0, 0.83, 0.0), TILE_UPPER_PANJABI, mat, segs=10, scale_xz=(1.06, 0.86))
    add_taper(parts, 0.206, 0.224, 0.46, (0.0, 1.18, 0.0), TILE_UPPER_PANJABI, mat, segs=8, scale_xz=(1.06, 0.78))
    # Mandarin Panjabi collar
    add_taper(parts, 0.095, 0.088, 0.065, (0.0, 1.43, 0.01), TILE_UPPER_PANJABI, mat, segs=8)
    # Iconic Crimson-White Checkered Bangladeshi Gamcha folded neatly over right shoulder (-X)!
    add_box(parts, (0.105, 0.42, 0.265), (-0.145, 1.21, 0.01), TILE_ACCESSORY_GAMCHA, mat, rot_deg=(0.0, 0.0, -4.0))
    # Long-sleeve Panjabi arms
    add_pair_of_arms(parts, mat, sh_y=1.345, sh_x=0.215, upper_tile=TILE_UPPER_PANJABI, lower_tile=TILE_UPPER_PANJABI, scale=0.98)
    # Head
    add_human_head(parts, mat, head_y=1.58, hair_bun=False, scale=1.0)

    obj = join_and_finalize(parts, "Citizen_Market_Vendor")
    build_collider("Citizen_Market_Vendor_COL", 1.72, 0.30, mat)
    return obj


# ============================================================================
# 4. PARK, FIELD & BEACH YOUTH (`Citizen_Field_Youth` — 1.68m Sport Tee, Denim & Backpack)
# ============================================================================
def build_field_youth(mat):
    parts = []
    # Grounded sporty denim legs + cushioned white-sole sneakers
    add_pair_of_legs(parts, mat, hip_y=0.83, hip_x=0.100, pants_tile=TILE_LOWER_DENIM, scale=0.96)
    # Relaxed athletic cotton tee torso
    add_taper(parts, 0.165, 0.155, 0.15, (0.0, 0.85, 0.0), TILE_LOWER_DENIM, mat, segs=8, scale_xz=(1.04, 0.66))
    add_taper(parts, 0.160, 0.200, 0.47, (0.0, 1.14, 0.0), TILE_UPPER_TEE, mat, segs=8, scale_xz=(1.04, 0.64))
    # Casual college/travel backpack on back + clean proud twin shoulder straps!
    add_box(parts, (0.28, 0.38, 0.15), (0.0, 1.14, -0.175), TILE_ACCESSORY_BAG, mat)
    add_box(parts, (0.24, 0.16, 0.05), (0.0, 1.03, -0.255), TILE_PACK_STRAP, mat)
    for sx in (-0.115, 0.115):
        add_box(parts, (0.040, 0.36, 0.26), (sx, 1.18, 0.005), TILE_PACK_STRAP, mat)
    # Half-sleeve tee arms + bare forearms
    add_pair_of_arms(parts, mat, sh_y=1.315, sh_x=0.195, upper_tile=TILE_UPPER_TEE, lower_tile=TILE_SKIN_WARM, scale=0.95)
    # Youthful head
    add_human_head(parts, mat, head_y=1.55, hair_bun=False, scale=0.96)

    obj = join_and_finalize(parts, "Citizen_Field_Youth")
    build_collider("Citizen_Field_Youth_COL", 1.68, 0.26, mat)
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


def render_citizens_preview(png_path, alb_img, orm_img):
    """Renders all 4 Bangladeshi citizen archetypes side-by-side with realistic Mode 17.0 sample clothing tints!"""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.filepath = png_path

    for obj in list(bpy.data.objects):
        if obj.name.endswith("_COL"):
            obj.hide_render = True

    # Apply realistic sample clothing tints (only in the preview pass after GLB export!) to verify Mode 17.0 palette!
    showcase = [
        ("Citizen_Urban_Walker", (-1.95, 0.0, 0.0), 18.0, (0.14, 0.56, 0.62)),       # Peacock Teal shirt
        ("Citizen_Traditional_Local", (-0.65, 0.0, 0.0), 8.0, (0.86, 0.14, 0.34)),   # Crimson-Magenta Jamdani Sari
        ("Citizen_Market_Vendor", (0.65, 0.0, 0.0), -8.0, (0.94, 0.72, 0.18)),       # Marigold-Saffron Panjabi
        ("Citizen_Field_Youth", (1.95, 0.0, 0.0), -18.0, (0.20, 0.42, 0.84)),        # Royal Cobalt Tee
    ]
    for name, loc_sp, yaw_deg, tint_rgb in showcase:
        o = bpy.data.objects.get(name)
        if o:
            o.location = sp(*loc_sp)
            o.rotation_euler = Euler((0.0, 0.0, math.radians(yaw_deg)), "XYZ")
            preview_mat = create_atlas_material(alb_img, orm_img, name=f"Preview_{name}", sample_tint=tint_rgb)
            o.data.materials.clear()
            o.data.materials.append(preview_mat)

    # Grounded concrete footpath studio floor at y = 0.000m (verifies exact shoe grounding!)
    bpy.ops.mesh.primitive_plane_add(size=18.0, location=sp(0.0, 0.0, 0.0))
    floor = bpy.context.active_object
    fmat = bpy.data.materials.new("Studio_Footpath_Floor")
    fmat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.34, 0.33, 0.31, 1.0)
    fmat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.86
    floor.data.materials.append(fmat)

    world = bpy.data.worlds.new("Citizen_Studio")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.26, 0.35, 0.48, 1.0)
        bg.inputs["Strength"].default_value = 1.2

    bpy.ops.object.light_add(type="SUN", location=(4.0, -6.0, 8.0))
    sun = bpy.context.active_object
    sun.data.energy = 3.8
    sun.rotation_euler = Euler((math.radians(40), math.radians(15), math.radians(28)), "XYZ")

    cam_pos = sp(0.0, 1.25, 5.2)
    target = sp(0.0, 0.90, 0.0)
    bpy.ops.object.camera_add(location=cam_pos)
    cam = bpy.context.active_object
    cam.data.lens = 42.0
    cam.rotation_euler = (target - cam_pos).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka Blender Studio] Rendered 4-Archetype Dhaka Citizens EEVEE preview -> {png_path}")


def main():
    preview_dir = parse_cli_preview_dir()
    reset_scene()
    alb, orm, _emi = generate_citizens_pbr_atlas()
    mat = create_atlas_material(alb, orm)

    build_urban_walker(mat)
    build_traditional_local(mat)
    build_market_vendor(mat)
    build_field_youth(mat)

    blend_path = os.path.join(OUT_BLEND_DIR, "dhaka_citizens.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "dhaka_citizens.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_citizens_preview(os.path.join(preview_dir, "dhaka_citizens_preview.png"), alb, orm)


if __name__ == "__main__":
    main()
