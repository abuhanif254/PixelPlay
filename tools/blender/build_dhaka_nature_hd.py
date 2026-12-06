"""
Spielcade Engine v3.5 — World Expansion Milestone W2: High-Detail Organic Nature,
3D Mountains, Jungle Flora, Coastal Beach Boats & Sculpted Wing-Flapping Sky Birds
(`tools/blender/build_dhaka_nature_hd.py`)

Run headless in Blender 5.3:
  "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" --background --python tools/blender/build_dhaka_nature_hd.py

Outputs:
  - assets-raw/dhaka-horizon/textures/dhaka_nature_hd_albedo.png   (1024x1024 4x4 Botanical & Geological Atlas)
  - assets-raw/dhaka-horizon/textures/dhaka_nature_hd_orm.png      (1024x1024 AO/Roughness/Metallic)
  - assets-raw/dhaka-horizon/textures/dhaka_nature_hd_emissive.png (1024x1024 Emissive)
  - assets-raw/dhaka-horizon/models/dhaka_nature_hd.glb            (9 sculpted HD nature/mountain/bird nodes + _COL)
  - C:/Users/DELL/.gemini/antigravity/brain/fb188714-e6d5-4cab-a707-731c34bdf891/dhaka_nature_hd_preview.png
"""

import math
import os
import random
import bpy
import bmesh
from mathutils import Matrix, Vector, Euler

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
OUT_MODEL_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "models")
OUT_TEX_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "textures")
PREVIEW_PATH = (
    r"C:\Users\DELL\.gemini\antigravity\brain\fb188714-e6d5-4cab-a707-731c34bdf891"
    r"\dhaka_nature_hd_preview.png"
)

os.makedirs(OUT_MODEL_DIR, exist_ok=True)
os.makedirs(OUT_TEX_DIR, exist_ok=True)

# 4x4 PBR Atlas Tile Coordinates (tx, ty)
TILE_BARK_GNARLED = (0, 0)
TILE_BARK_PALM = (1, 0)
TILE_BARK_JUNGLE = (2, 0)
TILE_BAMBOO_CULM = (3, 0)

TILE_LEAF_MANGO_DEEP = (0, 1)
TILE_LEAF_MANGO_SUN = (1, 1)
TILE_LEAF_KRISHNA = (2, 1)
TILE_LEAF_PALM_FROND = (3, 1)

TILE_LEAF_BANANA = (0, 2)
TILE_LEAF_BAMBOO = (1, 2)
TILE_ROCK_GRANITE = (2, 2)
TILE_HILL_TURF = (3, 2)

TILE_WOOD_NOUKA = (0, 3)
TILE_UMBRELLA_FABRIC = (1, 3)
TILE_COCONUT_HUSK = (2, 3)
TILE_BIRD_FEATHER = (3, 3)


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


def fbm2(x, y):
    return (
        0.54 * smooth_noise(x, y)
        + 0.28 * smooth_noise(x * 2.13 + 7.3, y * 2.13 + 3.1)
        + 0.18 * smooth_noise(x * 4.41 + 19.7, y * 4.41 + 11.4)
    )


def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def generate_nature_pbr_atlas(size=1024):
    tile = size // 4
    albedo_px = [0.0] * (size * size * 4)
    orm_px = [0.0] * (size * size * 4)
    emissive_px = [0.0] * (size * size * 4)

    for ty in range(4):
        for tx in range(4):
            key = (tx, ty)
            ox = tx * tile
            oy = ty * tile
            for ly in range(tile):
                v = ly / float(tile)
                py = oy + ly
                row_off = py * size
                for lx in range(tile):
                    u = lx / float(tile)
                    px = ox + lx
                    idx = (row_off + px) * 4

                    n_lo = smooth_noise(u * 10.0 + tx * 5.0, v * 10.0 + ty * 7.0)
                    n_hi = smooth_noise(u * 34.0 + tx * 11.0, v * 34.0 + ty * 13.0)
                    grit = (hash2(lx + tx * 31, ly + ty * 57) - 0.5) * 0.06

                    r, g, b = 0.5, 0.5, 0.5
                    ao, rough, metal = 0.90, 0.90, 0.0
                    er, eg, eb = 0.0, 0.0, 0.0

                    if key == TILE_BARK_GNARLED:
                        furrow = math.sin(u * 48.0 + n_lo * 5.5) * 0.08 + math.sin(u * 96.0 + n_hi * 3.0) * 0.03
                        lichen = clamp01((n_lo - 0.68) * 3.0)
                        r = 0.25 + furrow + grit * 0.7 - lichen * 0.06
                        g = 0.18 + furrow * 0.78 + grit * 0.6 + lichen * 0.08
                        b = 0.12 + furrow * 0.55 + grit * 0.5 - lichen * 0.03
                        ao, rough = 0.80 + 0.16 * clamp01(furrow * 4.0 + 0.5), 0.95
                    elif key == TILE_BARK_PALM:
                        ring = math.sin(v * 72.0 + n_lo * 2.2) * 0.075
                        crack = (n_hi - 0.5) * 0.08
                        r = 0.36 + ring + crack + grit
                        g = 0.30 + ring * 0.88 + crack * 0.8 + grit
                        b = 0.22 + ring * 0.72 + crack * 0.6 + grit
                        ao, rough = 0.84 + 0.12 * clamp01(ring * 5.0 + 0.5), 0.93
                    elif key == TILE_BARK_JUNGLE:
                        furrow = math.sin(u * 54.0 + n_lo * 6.0) * 0.07
                        moss = clamp01((n_lo * 0.7 + n_hi * 0.3 - 0.45) * 2.4)
                        r = (0.19 + furrow) * (1.0 - moss * 0.45) + 0.08 * moss + grit
                        g = (0.15 + furrow * 0.8) * (1.0 - moss * 0.25) + 0.24 * moss + grit
                        b = (0.10 + furrow * 0.6) * (1.0 - moss * 0.45) + 0.06 * moss + grit
                        ao, rough = 0.78 + 0.16 * n_hi, 0.96
                    elif key == TILE_BAMBOO_CULM:
                        node_line = abs((v * 5.0) % 1.0 - 0.5)
                        is_ring = 1.0 if node_line < 0.045 else 0.0
                        sheen = math.sin(u * math.pi) * 0.10
                        r = (0.28 + sheen + n_lo * 0.08) * (1.0 - is_ring * 0.48) + grit * 0.4
                        g = (0.48 + sheen + n_lo * 0.10) * (1.0 - is_ring * 0.42) + grit * 0.5
                        b = (0.15 + n_lo * 0.04) * (1.0 - is_ring * 0.40) + grit * 0.3
                        ao, rough = 0.92 - is_ring * 0.22, 0.74
                    elif key == TILE_LEAF_MANGO_DEEP:
                        # High-frequency botanical leaf cluster texture with dark inner shadow pockets!
                        leaf_cell = smooth_noise(u * 26.0 + n_lo * 2.5, v * 26.0 - n_lo * 2.0)
                        sun_tip = 0.68 + 0.42 * v
                        dapple = 0.58 + 0.52 * leaf_cell
                        r = (0.045 + 0.055 * dapple) * sun_tip + grit * 0.35
                        g = (0.195 + 0.185 * dapple) * sun_tip + grit * 0.55
                        b = (0.040 + 0.045 * dapple) * sun_tip + grit * 0.25
                        ao, rough = 0.72 + 0.24 * leaf_cell, 0.89
                    elif key == TILE_LEAF_MANGO_SUN:
                        leaf_cell = smooth_noise(u * 28.0 - n_lo * 2.2, v * 28.0 + n_lo * 2.4)
                        sun_tip = 0.78 + 0.32 * v
                        dapple = 0.66 + 0.44 * leaf_cell
                        r = (0.11 + 0.11 * dapple) * sun_tip + grit * 0.4
                        g = (0.31 + 0.22 * dapple) * sun_tip + grit * 0.55
                        b = (0.055 + 0.055 * dapple) * sun_tip + grit * 0.25
                        ao, rough = 0.80 + 0.18 * leaf_cell, 0.87
                    elif key == TILE_LEAF_KRISHNA:
                        # Vibrant summer Dhaka Krishnachura flame-scarlet & vermilion blossoms + feathery fern leaves
                        cluster = smooth_noise(u * 22.0 + n_lo * 2.0, v * 22.0 + n_hi * 1.5)
                        if cluster > 0.34:
                            hot = clamp01((cluster - 0.34) / 0.55)
                            r = 0.82 + 0.17 * hot + grit * 0.4
                            g = 0.12 + 0.28 * hot + grit * 0.3
                            b = 0.03 + 0.04 * n_hi
                        else:
                            r = 0.07 + 0.05 * n_hi
                            g = 0.26 + 0.14 * n_hi
                            b = 0.05 + 0.04 * n_hi
                        ao, rough = 0.78 + 0.20 * cluster, 0.90
                    elif key == TILE_LEAF_PALM_FROND:
                        # Feathered coconut palm frond with central yellow-green rachis & parallel serrated leaflets
                        rib = 1.0 if abs(u - 0.5) < 0.045 else 0.0
                        vein = 0.74 + 0.26 * math.sin((v * 90.0 + abs(u - 0.5) * 32.0))
                        if rib > 0.5:
                            r, g, b = 0.34, 0.46, 0.14
                        else:
                            r = (0.095 + 0.065 * v) * vein + grit * 0.3
                            g = (0.33 + 0.15 * v) * vein + grit * 0.5
                            b = (0.065 + 0.035 * v) * vein + grit * 0.2
                        ao, rough = 0.82 + 0.14 * vein, 0.86
                    elif key == TILE_LEAF_BANANA:
                        rib = 1.0 if abs(u - 0.5) < 0.038 else 0.0
                        stripes = 0.86 + 0.14 * math.sin(v * 68.0)
                        if rib > 0.5:
                            r, g, b = 0.32, 0.50, 0.16
                        else:
                            r = (0.12 + 0.08 * n_lo) * stripes + grit * 0.3
                            g = (0.39 + 0.16 * n_lo) * stripes + grit * 0.4
                            b = (0.07 + 0.04 * n_lo) * stripes + grit * 0.2
                        ao, rough = 0.88, 0.72  # Banana leaves have subtle natural waxy sheen!
                    elif key == TILE_LEAF_BAMBOO:
                        slender = smooth_noise(u * 42.0, v * 16.0 + n_lo * 2.0)
                        r = 0.11 + 0.09 * slender + grit * 0.3
                        g = 0.34 + 0.20 * slender + grit * 0.5
                        b = 0.07 + 0.05 * slender + grit * 0.2
                        ao, rough = 0.80 + 0.18 * slender, 0.88
                    elif key == TILE_ROCK_GRANITE:
                        # Layered Sylhet/Chittagong highland sandstone-granite rock with warm mineral striations
                        strata = math.sin(v * 26.0 + n_lo * 4.2) * 0.07
                        crag = (n_hi - 0.5) * 0.16
                        moss = clamp01((n_lo - 0.62) * 2.5) * 0.35
                        r = (0.34 + strata + crag) * (1.0 - moss) + 0.11 * moss + grit
                        g = (0.32 + strata * 0.92 + crag) * (1.0 - moss * 0.5) + 0.23 * moss + grit
                        b = (0.28 + strata * 0.85 + crag) * (1.0 - moss) + 0.08 * moss + grit
                        ao, rough = 0.78 + 0.18 * n_hi, 0.94
                    elif key == TILE_HILL_TURF:
                        # Lush Sylhet highland terraced tea-estate & rolling hill grass
                        terrace = 0.92 + 0.08 * math.sin(v * 38.0 + n_lo * 2.5)
                        r = (0.11 + 0.08 * n_lo) * terrace + grit * 0.4
                        g = (0.30 + 0.15 * n_lo) * terrace + grit * 0.5
                        b = (0.065 + 0.045 * n_lo) * terrace + grit * 0.3
                        ao, rough = 0.84 + 0.12 * n_hi, 0.93
                    elif key == TILE_WOOD_NOUKA:
                        # Weathered Bengal river & sea fishing boat planks + colorful red/teal trim stripe!
                        plank = 1.0 if ((v * 8.0) % 1.0) < 0.08 else 0.0
                        grain = math.sin(u * 40.0 + n_lo * 4.0) * 0.04
                        if 0.78 < v < 0.90:
                            r, g, b = 0.76 + grain, 0.16, 0.14  # Classic red Nouka gunwale stripe!
                        elif 0.68 < v <= 0.78:
                            r, g, b = 0.08, 0.46 + grain, 0.48  # Teal accent trim
                        else:
                            r = (0.28 + grain + n_lo * 0.07) * (1.0 - plank * 0.38)
                            g = (0.19 + grain * 0.8 + n_lo * 0.05) * (1.0 - plank * 0.38)
                            b = (0.12 + grain * 0.6 + n_lo * 0.03) * (1.0 - plank * 0.38)
                        ao, rough = 0.86 - plank * 0.20, 0.84
                    elif key == TILE_UMBRELLA_FABRIC:
                        # Cheerful coastal beach umbrella alternating coral-red, warm ivory & ocean-teal panels
                        band = int(u * 6.0) % 3
                        weave = (n_hi - 0.5) * 0.05
                        if band == 0:
                            r, g, b = 0.86 + weave, 0.22 + weave, 0.18 + weave
                        elif band == 1:
                            r, g, b = 0.95 + weave, 0.92 + weave, 0.84 + weave
                        else:
                            r, g, b = 0.10 + weave, 0.56 + weave, 0.62 + weave
                        ao, rough = 0.90, 0.88
                    elif key == TILE_COCONUT_HUSK:
                        r = 0.24 + 0.10 * n_lo + grit
                        g = 0.34 + 0.12 * n_lo + grit
                        b = 0.10 + 0.05 * n_lo + grit
                        ao, rough = 0.86, 0.80
                    elif key == TILE_BIRD_FEATHER:
                        # Clean neutral-light layered feather plumage (tinted by instance color to Kite/Crow OR White Seagull!)
                        barb = 0.86 + 0.14 * math.sin(u * 55.0 + v * 20.0)
                        tip = 0.62 if v > 0.82 else 1.0  # Dark wingtip primary feathers!
                        r = 0.90 * barb * tip
                        g = 0.90 * barb * tip
                        b = 0.92 * barb * tip
                        ao, rough = 0.90, 0.88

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
        print(f"[Dhaka Nature HD] Saved PBR atlas -> {path} ({os.path.getsize(path)/1024:.1f} KB)")
        return img

    return (
        save_img("dhaka_nature_hd_albedo", albedo_px, False),
        save_img("dhaka_nature_hd_orm", orm_px, True),
        save_img("dhaka_nature_hd_emissive", emissive_px, False),
    )


def make_atlas_material(img_a, img_orm, img_e):
    mat = bpy.data.materials.new(name="Dhaka_Nature_HD_Atlas_PBR")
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
        bsdf.inputs["Specular IOR Level"].default_value = 0.06
    if "Emission Color" in bsdf.inputs:
        nt.links.new(tex_e.outputs["Color"], bsdf.inputs["Emission Color"])
        bsdf.inputs["Emission Strength"].default_value = 0.0
    return mat


def make_collider_mat():
    mat = bpy.data.materials.new(name="Collider_Mat")
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (0.2, 0.8, 0.2, 1.0)
    return mat


def get_uv_layer(bm):
    """CRITICAL Blender 5.3 rule: ALWAYS name the UV layer 'UVMap' so join() never zeros UVs!"""
    return bm.loops.layers.uv.get("UVMap") or bm.loops.layers.uv.new("UVMap")


def assign_tile_uvs_faces(bm, faces, tile_xy):
    uv_layer = get_uv_layer(bm)
    tx, ty = tile_xy
    pad = 0.012
    u0 = tx * 0.25 + pad
    v0 = ty * 0.25 + pad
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
        min_u = min(c[0] for c in coords)
        max_u = max(c[0] for c in coords)
        min_v = min(c[1] for c in coords)
        max_v = max(c[1] for c in coords)
        du = max(max_u - min_u, 1e-4)
        dv = max(max_v - min_v, 1e-4)
        for loop, (cu, cv) in zip(face.loops, coords):
            loop[uv_layer].uv = (u0 + ((cu - min_u) / du) * span, v0 + ((cv - min_v) / dv) * span)


def finalize_bmesh_object(name, bm, mat, smooth=True):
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


def add_tube_path(bm, points, radii, sides, tile_xy, cap_end=True):
    """Sculpts an organic tapered curved branch / trunk / bamboo stalk along 3D `points` with explicit UVMap!"""
    uv_layer = get_uv_layer(bm)
    tx, ty = tile_xy
    pad = 0.012
    u0 = tx * 0.25 + pad
    v0 = ty * 0.25 + pad
    span = 0.25 - 2.0 * pad

    rings = []
    n_pts = len(points)
    for idx, (pt, rad) in enumerate(zip(points, radii)):
        if idx == 0:
            tan = (points[1] - points[0]).normalized()
        elif idx == n_pts - 1:
            tan = (points[-1] - points[-2]).normalized()
        else:
            tan = (points[idx + 1] - points[idx - 1]).normalized()
        if tan.length < 1e-5:
            tan = Vector((0.0, 0.0, 1.0))
        ref = Vector((0.0, 0.0, 1.0)) if abs(tan.z) < 0.92 else Vector((1.0, 0.0, 0.0))
        side_u = tan.cross(ref).normalized()
        side_v = tan.cross(side_u).normalized()

        ring = []
        for s in range(sides):
            ang = (s / float(sides)) * math.tau
            p = pt + (side_u * math.cos(ang) + side_v * math.sin(ang)) * rad
            ring.append(bm.verts.new(p))
        rings.append(ring)

    new_faces = []
    for i in range(n_pts - 1):
        v_lo = i / float(max(n_pts - 1, 1))
        v_hi = (i + 1) / float(max(n_pts - 1, 1))
        r0, r1 = rings[i], rings[i + 1]
        for s in range(sides):
            sn = (s + 1) % sides
            try:
                f = bm.faces.new((r0[s], r0[sn], r1[sn], r1[s]))
                u_lo = s / float(sides)
                u_hi = (s + 1) / float(sides)
                uvs = [
                    (u0 + u_lo * span, v0 + v_lo * span),
                    (u0 + u_hi * span, v0 + v_lo * span),
                    (u0 + u_hi * span, v0 + v_hi * span),
                    (u0 + u_lo * span, v0 + v_hi * span),
                ]
                for loop, uv in zip(f.loops, uvs):
                    loop[uv_layer].uv = uv
                new_faces.append(f)
            except ValueError:
                pass
    if cap_end and len(rings[-1]) >= 3:
        try:
            f = bm.faces.new(rings[-1])
            for loop in f.loops:
                loop[uv_layer].uv = (u0 + 0.5 * span, v0 + 0.92 * span)
            new_faces.append(f)
        except ValueError:
            pass
    return new_faces


def add_organic_foliage_cluster(bm, center, rx, ry, rz, tilt_euler, tile_xy, rng, subdiv=2):
    """Sculpts a lush crinkled multi-lobed botanical leaf bough (subdiv=2 -> smooth organic silhouette, ZERO grazing halo!)."""
    before = set(bm.faces)
    res = bmesh.ops.create_icosphere(bm, subdivisions=subdiv, radius=1.0)
    rot_m = Euler(tilt_euler, "XYZ").to_matrix().to_4x4()
    p_seed = rng.uniform(0.0, 10.0)
    for v in res["verts"]:
        p = v.co
        # Flatten shaded underside slightly & sculpt rich leafy billowing lobes on outer crown!
        z_squash = 0.68 if p.z < 0.0 else 1.08
        lobe = (
            0.84
            + 0.22 * math.sin(p.x * 4.2 + p.y * 3.1 + p_seed)
            + 0.14 * math.cos(p.y * 5.3 - p.z * 3.9 + p_seed * 0.7)
        )
        jitter = rng.uniform(0.92, 1.10)
        local = Vector((p.x * rx * lobe * jitter, p.y * ry * lobe * jitter, p.z * rz * z_squash * jitter))
        v.co = center + (rot_m @ local)
    bm.normal_update()
    new_faces = [f for f in bm.faces if f not in before]
    assign_tile_uvs_faces(bm, new_faces, tile_xy)
    return new_faces


def add_curved_frond(bm, origin, yaw, pitch_start, length, width, droop, segs, tile_xy, v_fold=0.12):
    """Sculpts a 3D arched V-folded tropical palm or banana leaf blade with explicit UVMap!"""
    uv_layer = get_uv_layer(bm)
    tx, ty = tile_xy
    pad = 0.012
    u0 = tx * 0.25 + pad
    v0 = ty * 0.25 + pad
    span = 0.25 - 2.0 * pad

    dir_xy = Vector((math.cos(yaw), math.sin(yaw), 0.0))
    side_xy = Vector((-math.sin(yaw), math.cos(yaw), 0.0))

    rows = []
    for i in range(segs + 1):
        t = i / float(segs)
        # Arch upward smoothly then droop organically toward the tapered tip
        reach = t * length
        z_curve = math.sin(t * math.pi * 0.65) * (length * pitch_start) - (t * t) * droop
        w_profile = math.sin(max(0.06, t) * math.pi) ** 0.72 * width
        if i == segs:
            w_profile = 0.02
        spine = origin + dir_xy * reach + Vector((0.0, 0.0, z_curve))
        fold_drop = w_profile * v_fold
        v_left = bm.verts.new(spine - side_xy * w_profile - Vector((0.0, 0.0, fold_drop)))
        v_mid = bm.verts.new(spine + Vector((0.0, 0.0, fold_drop * 0.45)))
        v_right = bm.verts.new(spine + side_xy * w_profile - Vector((0.0, 0.0, fold_drop)))
        rows.append((v_left, v_mid, v_right, t))

    for i in range(segs):
        l0, m0, r0, t0 = rows[i]
        l1, m1, r1, t1 = rows[i + 1]
        for quad, u_a, u_b in [
            ((l0, m0, m1, l1), 0.0, 0.5),
            ((m0, r0, r1, m1), 0.5, 1.0),
        ]:
            # Two-sided frond geometry (upper + subtle underside) so leaves look full from below!
            for face_verts in (quad, (quad[0], quad[3], quad[2], quad[1])):
                try:
                    f = bm.faces.new(face_verts)
                    uvs = [
                        (u0 + u_a * span, v0 + t0 * span),
                        (u0 + u_b * span, v0 + t0 * span),
                        (u0 + u_b * span, v0 + t1 * span),
                        (u0 + u_a * span, v0 + t1 * span),
                    ]
                    if face_verts != quad:
                        uvs = [uvs[0], uvs[3], uvs[2], uvs[1]]
                    for loop, uv in zip(f.loops, uvs):
                        loop[uv_layer].uv = uv
                except ValueError:
                    pass


def add_collider_box(name, cx, cy, cz, hx, hy, hz, mat):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=2.0)
    for v in bm.verts:
        v.co.x = v.co.x * hx + cx
        v.co.y = v.co.y * hy + cy
        v.co.z = v.co.z * hz + cz
    obj = finalize_bmesh_object(name, bm, mat, smooth=False)
    obj.hide_render = True
    return obj


# =============================================================================
# 1. Tree_Mango_Banyan_HD — Multi-Branched Organic Bangladesh Mango/Banyan Tree
# =============================================================================
def build_tree_mango_banyan_hd(mat, col_mat):
    rng = random.Random(202601)
    bm = bmesh.new()

    # Flared gnarled buttress roots gripping the earth
    for r_i in range(5):
        ang = r_i * (math.tau / 5.0) + rng.uniform(-0.18, 0.18)
        d = Vector((math.cos(ang), math.sin(ang), 0.0))
        pts = [
            d * 1.18 + Vector((0.0, 0.0, -0.10)),
            d * 0.72 + Vector((0.0, 0.0, 0.32)),
            d * 0.28 + Vector((0.0, 0.0, 1.05)),
        ]
        add_tube_path(bm, pts, [0.16, 0.24, 0.30], 5, TILE_BARK_GNARLED, cap_end=False)

    # Organic gently curving main trunk rising to 3.4m
    trunk_pts = [
        Vector((0.0, 0.0, -0.08)),
        Vector((0.08, -0.05, 0.95)),
        Vector((0.14, 0.06, 2.05)),
        Vector((0.06, 0.10, 3.25)),
    ]
    add_tube_path(bm, trunk_pts, [0.58, 0.44, 0.36, 0.30], 7, TILE_BARK_GNARLED)

    # 5 primary gnarled limbs forking outward + 10 secondary boughs + 26 airy leaf clusters!
    crown_hub = trunk_pts[-1]
    for b_i in range(5):
        ang = b_i * (math.tau / 5.0) + rng.uniform(-0.22, 0.22)
        dir_xy = Vector((math.cos(ang), math.sin(ang), 0.0))
        p1 = crown_hub + dir_xy * 1.25 + Vector((0.0, 0.0, 1.05 + rng.uniform(-0.15, 0.25)))
        p2 = crown_hub + dir_xy * 2.75 + Vector((0.0, 0.0, 2.15 + rng.uniform(-0.25, 0.35)))
        add_tube_path(bm, [crown_hub, p1, p2], [0.22, 0.15, 0.09], 5, TILE_BARK_GNARLED)

        # Hanging aerial banyan root filaments from lower limbs!
        if b_i % 2 == 0:
            drop_x = p1.x * 1.15
            drop_y = p1.y * 1.15
            add_tube_path(
                bm,
                [Vector((drop_x, drop_y, p1.z)), Vector((drop_x * 1.04, drop_y * 1.04, 1.8)), Vector((drop_x * 1.06, drop_y * 1.06, -0.05))],
                [0.045, 0.04, 0.055],
                4,
                TILE_BARK_GNARLED,
                cap_end=False,
            )

        # Two secondary forks per primary limb
        for sub_s in (-0.48, 0.48):
            s_ang = ang + sub_s + rng.uniform(-0.12, 0.12)
            s_dir = Vector((math.cos(s_ang), math.sin(s_ang), 0.0))
            sp_end = p1 + s_dir * rng.uniform(1.6, 2.4) + Vector((0.0, 0.0, rng.uniform(1.1, 1.9)))
            add_tube_path(bm, [p1, sp_end], [0.11, 0.055], 4, TILE_BARK_GNARLED)

            # Rich overlapping inner-shadow + sunlit outer botanical canopy billows
            add_organic_foliage_cluster(
                bm,
                sp_end + Vector((0.0, 0.0, 0.08)),
                rng.uniform(1.55, 1.95),
                rng.uniform(1.48, 1.90),
                rng.uniform(0.92, 1.25),
                (rng.uniform(-0.18, 0.18), rng.uniform(-0.18, 0.18), rng.uniform(0, math.tau)),
                TILE_LEAF_MANGO_DEEP,
                rng,
                subdiv=2,
            )
            add_organic_foliage_cluster(
                bm,
                sp_end + s_dir * 0.38 + Vector((0.0, 0.0, 0.72)),
                rng.uniform(1.30, 1.68),
                rng.uniform(1.25, 1.62),
                rng.uniform(0.82, 1.08),
                (rng.uniform(-0.18, 0.18), rng.uniform(-0.18, 0.18), rng.uniform(0, math.tau)),
                TILE_LEAF_MANGO_SUN,
                rng,
                subdiv=2,
            )

        # Outer branch tip billow
        add_organic_foliage_cluster(
            bm,
            p2 + Vector((0.0, 0.0, 0.30)),
            rng.uniform(1.62, 2.02),
            rng.uniform(1.56, 1.95),
            rng.uniform(0.95, 1.22),
            (rng.uniform(-0.15, 0.15), rng.uniform(-0.15, 0.15), ang),
            TILE_LEAF_MANGO_SUN if b_i % 2 == 0 else TILE_LEAF_MANGO_DEEP,
            rng,
            subdiv=2,
        )

    # Central cohesive sunlit upper dome billows
    for c_i in range(4):
        ca = c_i * (math.tau / 4.0) + 0.4
        add_organic_foliage_cluster(
            bm,
            crown_hub + Vector((math.cos(ca) * 1.15, math.sin(ca) * 1.15, 2.85 + rng.uniform(-0.2, 0.45))),
            rng.uniform(1.68, 2.10),
            rng.uniform(1.65, 2.05),
            rng.uniform(1.05, 1.38),
            (0.0, 0.0, ca),
            TILE_LEAF_MANGO_SUN,
            rng,
            subdiv=2,
        )

    obj = finalize_bmesh_object("Tree_Mango_Banyan_HD", bm, mat, smooth=True)
    col = add_collider_box("Tree_Mango_Banyan_HD_COL", 0.0, 0.0, 2.2, 0.65, 0.65, 2.2, col_mat)
    return obj, col


# =============================================================================
# 2. Tree_Krishnachura_HD — Graceful Spreading Flame-Tree of Dhaka
# =============================================================================
def build_tree_krishnachura_hd(mat, col_mat):
    rng = random.Random(202602)
    bm = bmesh.new()

    trunk_pts = [
        Vector((0.0, 0.0, -0.08)),
        Vector((-0.08, 0.05, 1.10)),
        Vector((-0.14, 0.12, 2.35)),
        Vector((-0.06, 0.18, 3.55)),
    ]
    add_tube_path(bm, trunk_pts, [0.38, 0.30, 0.25, 0.21], 6, TILE_BARK_GNARLED)

    hub = trunk_pts[-1]
    # Wide flat-topped spreading umbrella boughs iconic to Dhaka's Ramna & Shahbagh avenues!
    for i in range(6):
        ang = i * (math.tau / 6.0) + rng.uniform(-0.20, 0.20)
        d = Vector((math.cos(ang), math.sin(ang), 0.0))
        p1 = hub + d * 1.45 + Vector((0.0, 0.0, 0.95 + rng.uniform(-0.15, 0.20)))
        p2 = hub + d * 3.10 + Vector((0.0, 0.0, 1.65 + rng.uniform(-0.20, 0.25)))
        add_tube_path(bm, [hub, p1, p2], [0.16, 0.11, 0.06], 5, TILE_BARK_GNARLED)

        # Lower feathery green fern sub-foliage under umbrella bough
        add_organic_foliage_cluster(
            bm,
            p1 + d * 0.55 + Vector((0.0, 0.0, 0.30)),
            1.55, 1.42, 0.65,
            (rng.uniform(-0.10, 0.10), rng.uniform(-0.10, 0.10), ang),
            TILE_LEAF_MANGO_DEEP,
            rng,
            subdiv=2,
        )
        # Fiery scarlet-orange Krishnachura blossom billows crowning the spreading umbrella!
        for off_r, off_z, sc in [(0.0, 0.45, 1.62), (0.72, 0.26, 1.38)]:
            pos = p2 + d * off_r + Vector((rng.uniform(-0.32, 0.32), rng.uniform(-0.32, 0.32), off_z))
            add_organic_foliage_cluster(
                bm,
                pos,
                sc * rng.uniform(0.96, 1.22),
                sc * rng.uniform(0.92, 1.18),
                0.70 * rng.uniform(0.88, 1.14),
                (rng.uniform(-0.12, 0.12), rng.uniform(-0.12, 0.12), rng.uniform(0, math.tau)),
                TILE_LEAF_KRISHNA,
                rng,
                subdiv=2,
            )

    # Crown top fiery blossom billows uniting the iconic flat-topped Dhaka umbrella!
    for k in range(5):
        ka = k * (math.tau / 5.0)
        add_organic_foliage_cluster(
            bm,
            hub + Vector((math.cos(ka) * 1.35, math.sin(ka) * 1.35, 2.22 + rng.uniform(-0.16, 0.30))),
            1.78, 1.68, 0.78,
            (0.0, 0.0, ka),
            TILE_LEAF_KRISHNA,
            rng,
            subdiv=2,
        )

    obj = finalize_bmesh_object("Tree_Krishnachura_HD", bm, mat, smooth=True)
    col = add_collider_box("Tree_Krishnachura_HD_COL", 0.0, 0.0, 2.0, 0.45, 0.45, 2.0, col_mat)
    return obj, col


# =============================================================================
# 3. Tree_Coconut_Palm_HD — Arched Coastal & Village Coconut Palm w/ 12 Fronds
# =============================================================================
def build_tree_coconut_palm_hd(mat, col_mat):
    rng = random.Random(202603)
    bm = bmesh.new()

    # Sweeping curved tropical palm trunk (8.6m tall with organic wind-swept arc!)
    trunk_pts = []
    trunk_rads = []
    n_seg = 9
    for i in range(n_seg):
        t = i / float(n_seg - 1)
        curve_x = math.sin(t * math.pi * 0.72) * 1.15
        curve_y = math.sin(t * math.pi * 0.50) * 0.35
        z = -0.10 + t * 8.70
        rad = 0.34 * ((1.0 - t) ** 0.55) + 0.125
        if i == 0:
            rad = 0.44
        trunk_pts.append(Vector((curve_x, curve_y, z)))
        trunk_rads.append(rad)
    add_tube_path(bm, trunk_pts, trunk_rads, 7, TILE_BARK_PALM)

    crown = trunk_pts[-1]
    # 5 Hanging tropical green-bronze coconuts nestled tightly beneath the crown!
    for c_i in range(5):
        ca = c_i * (math.tau / 5.0) + 0.3
        c_pos = crown + Vector((math.cos(ca) * 0.24, math.sin(ca) * 0.24, -0.28))
        add_organic_foliage_cluster(bm, c_pos, 0.13, 0.13, 0.16, (0.0, 0.0, ca), TILE_COCONUT_HUSK, rng, subdiv=1)

    # 15 Individually sculpted lush arching & drooping coconut palm fronds in 3 natural tiers!
    for f_i in range(15):
        tier = f_i % 3
        yaw = f_i * (math.tau / 15.0) + rng.uniform(-0.12, 0.12)
        if tier == 0:
            length, width, pitch, droop, z_off = rng.uniform(3.7, 4.3), 0.58, 0.28, 2.15, -0.08
        elif tier == 1:
            length, width, pitch, droop, z_off = rng.uniform(3.2, 3.8), 0.52, 0.44, 1.45, 0.05
        else:
            length, width, pitch, droop, z_off = rng.uniform(2.4, 3.0), 0.44, 0.66, 0.68, 0.16
        add_curved_frond(bm, crown + Vector((0.0, 0.0, z_off)), yaw, pitch, length, width, droop, 6, TILE_LEAF_PALM_FROND, v_fold=0.18)

    obj = finalize_bmesh_object("Tree_Coconut_Palm_HD", bm, mat, smooth=True)
    col = add_collider_box("Tree_Coconut_Palm_HD_COL", 0.3, 0.1, 2.5, 0.35, 0.35, 2.5, col_mat)
    return obj, col


# =============================================================================
# 4. Tree_Jungle_Canopy_HD — Towering 17.5m Lawachara Rainforest Emergent Tree
# =============================================================================
def build_tree_jungle_canopy_hd(mat, col_mat):
    rng = random.Random(202604)
    bm = bmesh.new()

    # Dramatic wide buttress roots anchoring the giant rainforest trunk
    for r_i in range(6):
        ang = r_i * (math.tau / 6.0) + rng.uniform(-0.15, 0.15)
        d = Vector((math.cos(ang), math.sin(ang), 0.0))
        add_tube_path(
            bm,
            [d * 1.95 + Vector((0.0, 0.0, -0.12)), d * 1.05 + Vector((0.0, 0.0, 0.85)), d * 0.42 + Vector((0.0, 0.0, 2.35))],
            [0.24, 0.36, 0.42],
            5,
            TILE_BARK_JUNGLE,
            cap_end=False,
        )

    # Tall mossy trunk rising to 10.2m before branching into vast rainforest umbrella tiers!
    trunk_pts = [
        Vector((0.0, 0.0, -0.10)),
        Vector((0.12, -0.08, 2.8)),
        Vector((-0.08, 0.14, 6.2)),
        Vector((0.05, 0.06, 9.8)),
    ]
    add_tube_path(bm, trunk_pts, [0.76, 0.58, 0.46, 0.38], 7, TILE_BARK_JUNGLE)

    # Lower understory side-bough tier (~7.2m)
    mid_hub = trunk_pts[2] + Vector((0.0, 0.0, 0.8))
    for i in range(4):
        ang = i * (math.tau / 4.0) + 0.55
        d = Vector((math.cos(ang), math.sin(ang), 0.0))
        end_p = mid_hub + d * 3.4 + Vector((0.0, 0.0, 1.6))
        add_tube_path(bm, [mid_hub, end_p], [0.22, 0.09], 4, TILE_BARK_JUNGLE)
        add_organic_foliage_cluster(bm, end_p + Vector((0.0, 0.0, 0.4)), 2.5, 2.3, 1.35, (0.0, 0.0, ang), TILE_LEAF_MANGO_DEEP, rng, subdiv=2)

    # Upper emergent crown (10m -> 17.5m) with 6 dramatic limbs & cohesive multi-layered rainforest canopy!
    top_hub = trunk_pts[-1]
    for i in range(6):
        ang = i * (math.tau / 6.0) + rng.uniform(-0.18, 0.18)
        d = Vector((math.cos(ang), math.sin(ang), 0.0))
        p1 = top_hub + d * 2.1 + Vector((0.0, 0.0, 2.2))
        p2 = top_hub + d * 4.5 + Vector((0.0, 0.0, 4.1 + rng.uniform(-0.4, 0.6)))
        add_tube_path(bm, [top_hub, p1, p2], [0.28, 0.18, 0.09], 5, TILE_BARK_JUNGLE)

        add_organic_foliage_cluster(bm, p1 + d * 0.6 + Vector((0.0, 0.0, 0.8)), 2.7, 2.5, 1.45, (0.0, 0.0, ang), TILE_LEAF_MANGO_DEEP, rng, subdiv=2)
        add_organic_foliage_cluster(bm, p2 + Vector((0.0, 0.0, 0.4)), 3.1, 2.8, 1.55, (0.0, 0.0, ang + 0.4), TILE_LEAF_MANGO_SUN, rng, subdiv=2)

    # Crowning high emerald dome
    for k in range(4):
        ka = k * (math.tau / 4.0) + 0.3
        add_organic_foliage_cluster(
            bm,
            top_hub + Vector((math.cos(ka) * 2.0, math.sin(ka) * 2.0, 5.5 + rng.uniform(-0.2, 0.6))),
            2.9, 2.8, 1.65,
            (0.0, 0.0, ka),
            TILE_LEAF_MANGO_SUN,
            rng,
            subdiv=2,
        )

    obj = finalize_bmesh_object("Tree_Jungle_Canopy_HD", bm, mat, smooth=True)
    col = add_collider_box("Tree_Jungle_Canopy_HD_COL", 0.0, 0.0, 3.5, 0.85, 0.85, 3.5, col_mat)
    return obj, col


# =============================================================================
# 5. Jungle_Bamboo_Grove — Swaying Cluster of 9 Segmented Bamboo Stalks & Plumes
# =============================================================================
def build_jungle_bamboo_grove(mat, col_mat):
    rng = random.Random(202605)
    bm = bmesh.new()

    for i in range(9):
        ang = i * (math.tau / 9.0) + rng.uniform(-0.25, 0.25)
        base_r = 0.25 + (i % 3) * 0.38
        bx = math.cos(ang) * base_r
        by = math.sin(ang) * base_r
        height = rng.uniform(6.4, 10.6)
        lean = rng.uniform(0.95, 2.15)
        dir_xy = Vector((math.cos(ang), math.sin(ang), 0.0))

        pts = []
        rads = []
        for s in range(7):
            t = s / 6.0
            bend = (t * t) * lean
            pts.append(Vector((bx, by, -0.06 + t * height)) + dir_xy * bend)
            rads.append(0.082 * (1.0 - t * 0.62))
        add_tube_path(bm, pts, rads, 5, TILE_BAMBOO_CULM)

        # Authentic feathery arched bamboo leaf sprays radiating delicately from upper nodes!
        for p_idx in (4, 5, 6):
            p = pts[p_idx]
            for spray_k in range(3):
                s_yaw = ang + (spray_k - 1) * 1.05 + rng.uniform(-0.25, 0.25)
                add_curved_frond(
                    bm,
                    p,
                    s_yaw,
                    rng.uniform(0.18, 0.42),
                    rng.uniform(1.35, 2.05),
                    rng.uniform(0.32, 0.48),
                    rng.uniform(0.75, 1.25),
                    4,
                    TILE_LEAF_BAMBOO,
                    v_fold=0.14,
                )

    obj = finalize_bmesh_object("Jungle_Bamboo_Grove", bm, mat, smooth=True)
    col = add_collider_box("Jungle_Bamboo_Grove_COL", 0.0, 0.0, 2.0, 1.05, 1.05, 2.0, col_mat)
    return obj, col


# =============================================================================
# 6. Field_Banana_Shrub_Cluster — Tropical Banana Plants & Lush Roadside Bushes
# =============================================================================
def build_field_banana_shrub_cluster(mat):
    rng = random.Random(202606)
    bm = bmesh.new()

    # 3 Lush curved banana plant pseudostems with broad arching banana leaves!
    stems = [
        (Vector((0.0, 0.0, 0.0)), 2.55, 6),
        (Vector((1.05, 0.62, 0.0)), 2.05, 5),
        (Vector((-0.92, 0.55, 0.0)), 1.75, 5),
    ]
    for base, h, n_leaves in stems:
        pts = [
            base + Vector((0.0, 0.0, -0.06)),
            base + Vector((rng.uniform(-0.08, 0.08), rng.uniform(-0.08, 0.08), h * 0.52)),
            base + Vector((rng.uniform(-0.14, 0.14), rng.uniform(-0.14, 0.14), h)),
        ]
        add_tube_path(bm, pts, [0.18, 0.15, 0.12], 5, TILE_BAMBOO_CULM)
        top = pts[-1]
        for l_i in range(n_leaves):
            yaw = l_i * (math.tau / float(n_leaves)) + rng.uniform(-0.22, 0.22)
            add_curved_frond(
                bm,
                top + Vector((0.0, 0.0, rng.uniform(-0.15, 0.12))),
                yaw,
                rng.uniform(0.45, 0.72),
                rng.uniform(1.65, 2.25),
                rng.uniform(0.42, 0.54),
                rng.uniform(0.85, 1.30),
                5,
                TILE_LEAF_BANANA,
                v_fold=0.14,
            )

    # Lush organic emerald field shrubs hugging the base of the banana grove!
    for s_i in range(5):
        sa = s_i * (math.tau / 5.0) + 0.4
        sp = Vector((math.cos(sa) * rng.uniform(0.9, 1.65), math.sin(sa) * rng.uniform(0.9, 1.65), 0.46))
        add_organic_foliage_cluster(
            bm,
            sp,
            rng.uniform(0.85, 1.22),
            rng.uniform(0.85, 1.22),
            rng.uniform(0.52, 0.78),
            (0.0, 0.0, sa),
            TILE_LEAF_MANGO_SUN if s_i % 2 == 0 else TILE_LEAF_MANGO_DEEP,
            rng,
            subdiv=2,
        )

    return finalize_bmesh_object("Field_Banana_Shrub_Cluster", bm, mat, smooth=True)


# =============================================================================
# 7. Mountain_Peak_Ridge — Sculpted 3D Multi-Peak Highland Massif (58m Tall!)
# =============================================================================
def build_mountain_peak_ridge(mat, col_mat):
    """Sculpts a wide sweeping 3D Sylhet/Chittagong mountain range massif (92m x 80m base, twin 38m & 28m peaks)
    with lush terraced green tea-hill foothills and craggy granite upper ridgelines!"""
    bm = bmesh.new()
    uv_layer = get_uv_layer(bm)
    nx, ny = 22, 18
    half_x, half_y = 46.0, 40.0

    pad = 0.012
    span = 0.25 - 2.0 * pad
    rx0, ry0 = TILE_ROCK_GRANITE[0] * 0.25 + pad, TILE_ROCK_GRANITE[1] * 0.25 + pad
    gx0, gy0 = TILE_HILL_TURF[0] * 0.25 + pad, TILE_HILL_TURF[1] * 0.25 + pad

    grid = []
    for iy in range(ny + 1):
        row = []
        ty_n = iy / float(ny)
        wy = (ty_n * 2.0 - 1.0) * half_y
        for ix in range(nx + 1):
            tx_n = ix / float(nx)
            wx = (tx_n * 2.0 - 1.0) * half_x

            dx_n = (tx_n * 2.0 - 1.0)
            dy_n = (ty_n * 2.0 - 1.0)
            edge_r = math.sqrt(dx_n * dx_n + dy_n * dy_n)
            envelope = clamp01(1.0 - max(0.0, edge_r - 0.14) / 0.84)
            envelope = envelope * envelope * (3.0 - 2.0 * envelope)

            # Wide sweeping twin mountain peaks + terraced scenic saddle ridge!
            p1 = math.exp(-(((dx_n + 0.24) / 0.44) ** 2 + ((dy_n - 0.06) / 0.46) ** 2)) * 28.5
            p2 = math.exp(-(((dx_n - 0.32) / 0.40) ** 2 + ((dy_n + 0.10) / 0.44) ** 2)) * 21.5
            spur = math.exp(-(((dx_n - 0.02) / 0.66) ** 2 + ((dy_n + 0.22) / 0.36) ** 2)) * 13.5

            ridge_n = 1.0 - abs(2.0 * fbm2(wx * 0.042 + 3.7, wy * 0.042 + 8.1) - 1.0)
            detail = (fbm2(wx * 0.11 + 11.0, wy * 0.11 + 5.0) - 0.5) * 3.6

            if ix == 0 or ix == nx or iy == 0 or iy == ny:
                wz = -1.5
            else:
                wz = (p1 + p2 + spur) * (0.76 + 0.34 * ridge_n) * envelope + detail * envelope - 0.5
                wz = max(wz, -1.2)
            row.append(bm.verts.new(Vector((wx, wy, wz))))
        grid.append(row)

    for iy in range(ny):
        for ix in range(nx):
            v00 = grid[iy][ix]
            v10 = grid[iy][ix + 1]
            v11 = grid[iy + 1][ix + 1]
            v01 = grid[iy + 1][ix]
            f = bm.faces.new((v00, v10, v11, v01))
            # Continuous granite rock UVs across entire mountain massif (engine Mode 8.0 smoothly blends
            # lush highland emerald grass foothills -> granite cliffs -> misty high ridge per-pixel with ZERO stair-step!)
            u0, v0 = rx0, ry0
            uvs = [
                (u0 + ((ix % 4) / 4.0) * span, v0 + ((iy % 4) / 4.0) * span),
                (u0 + (((ix % 4) + 1) / 4.0) * span, v0 + ((iy % 4) / 4.0) * span),
                (u0 + (((ix % 4) + 1) / 4.0) * span, v0 + (((iy % 4) + 1) / 4.0) * span),
                (u0 + ((ix % 4) / 4.0) * span, v0 + (((iy % 4) + 1) / 4.0) * span),
            ]
            for loop, uv in zip(f.loops, uvs):
                loop[uv_layer].uv = uv

    obj = finalize_bmesh_object("Mountain_Peak_Ridge", bm, mat, smooth=False)
    col = add_collider_box("Mountain_Peak_Ridge_COL", 0.0, 0.0, 10.0, 26.0, 22.0, 10.0, col_mat)
    return obj, col


# =============================================================================
# 8. Coastal_Beach_Boat_Props — Bangladeshi Fishing Nouka Boat, Boulders & Umbrella
# =============================================================================
def build_coastal_beach_boat_props(mat, col_mat):
    rng = random.Random(202608)
    bm = bmesh.new()
    uv_layer = get_uv_layer(bm)

    # A. Traditional Curved Double-Ended Wooden Bangladeshi Fishing Boat (`Nouka`) resting on golden sand!
    boat_len = 5.4
    n_s = 10
    hull_rings = []
    for i in range(n_s + 1):
        t = i / float(n_s)
        x = (t - 0.5) * boat_len
        beam = math.sin(t * math.pi) ** 0.72 * 0.92
        sheer = (abs(t - 0.5) * 2.0) ** 2.2 * 0.62
        keel_z = 0.02 + sheer * 0.55
        gunwale_z = 0.68 + sheer
        # Cross-section U-shape: port gunwale -> port chine -> keel -> stbd chine -> stbd gunwale
        ring = [
            bm.verts.new(Vector((x, -beam, gunwale_z))),
            bm.verts.new(Vector((x, -beam * 0.68, keel_z + 0.16))),
            bm.verts.new(Vector((x, 0.0, keel_z))),
            bm.verts.new(Vector((x, beam * 0.68, keel_z + 0.16))),
            bm.verts.new(Vector((x, beam, gunwale_z))),
        ]
        hull_rings.append(ring)

    tx, ty = TILE_WOOD_NOUKA
    pad = 0.012
    u0, v0 = tx * 0.25 + pad, ty * 0.25 + pad
    span = 0.25 - 2.0 * pad
    for i in range(n_s):
        r0, r1 = hull_rings[i], hull_rings[i + 1]
        u_a, u_b = i / float(n_s), (i + 1) / float(n_s)
        for k in range(4):
            v_a, v_b = k / 4.0, (k + 1) / 4.0
            for quad in ((r0[k], r1[k], r1[k + 1], r0[k + 1]), (r0[k], r0[k + 1], r1[k + 1], r1[k])):
                try:
                    f = bm.faces.new(quad)
                    for loop in f.loops:
                        loop[uv_layer].uv = (u0 + (u_a + u_b) * 0.5 * span, v0 + (v_a + v_b) * 0.5 * span)
                except ValueError:
                    pass

    # Arched woven bamboo boat hood (`Chhoi`) over midship!
    chhoi_rings = []
    for i in range(5):
        x = -0.85 + (i / 4.0) * 1.70
        ring = []
        for s in range(7):
            ang = (s / 6.0) * math.pi
            ring.append(bm.verts.new(Vector((x, -math.cos(ang) * 0.86, 0.68 + math.sin(ang) * 0.72))))
        chhoi_rings.append(ring)
    before_c = set(bm.faces)
    for i in range(4):
        for s in range(6):
            for quad in (
                (chhoi_rings[i][s], chhoi_rings[i + 1][s], chhoi_rings[i + 1][s + 1], chhoi_rings[i][s + 1]),
                (chhoi_rings[i][s], chhoi_rings[i][s + 1], chhoi_rings[i + 1][s + 1], chhoi_rings[i + 1][s]),
            ):
                try:
                    bm.faces.new(quad)
                except ValueError:
                    pass
    bm.normal_update()
    assign_tile_uvs_faces(bm, [f for f in bm.faces if f not in before_c], TILE_BAMBOO_CULM)

    # B. Striped Coastal Beach Umbrella tilted gently beside the boat
    u_base = Vector((2.6, 2.1, 0.0))
    u_top = u_base + Vector((-0.25, 0.15, 2.35))
    add_tube_path(bm, [u_base, u_top], [0.045, 0.040], 6, TILE_WOOD_NOUKA)
    before_u = set(bm.faces)
    center_v = bm.verts.new(u_top + Vector((0.0, 0.0, 0.34)))
    rim_verts = []
    for s in range(12):
        ang = (s / 12.0) * math.tau
        rim_verts.append(bm.verts.new(u_top + Vector((math.cos(ang) * 1.48, math.sin(ang) * 1.48, -0.22))))
    for s in range(12):
        sn = (s + 1) % 12
        for tri in ((center_v, rim_verts[s], rim_verts[sn]), (center_v, rim_verts[sn], rim_verts[s])):
            try:
                bm.faces.new(tri)
            except ValueError:
                pass
    bm.normal_update()
    assign_tile_uvs_faces(bm, [f for f in bm.faces if f not in before_u], TILE_UMBRELLA_FABRIC)

    # C. 2 Sculpted Coastal Granite Boulders resting in the sand
    for b_pos, b_rad in [(Vector((-2.6, -1.6, 0.35)), (1.15, 0.92, 0.65)), (Vector((-1.5, -2.2, 0.22)), (0.72, 0.64, 0.44))]:
        add_organic_foliage_cluster(bm, b_pos, b_rad[0], b_rad[1], b_rad[2], (0.2, -0.1, 0.7), TILE_ROCK_GRANITE, rng, subdiv=1)

    obj = finalize_bmesh_object("Coastal_Beach_Boat_Props", bm, mat, smooth=False)
    col = add_collider_box("Coastal_Beach_Boat_Props_COL", 0.0, 0.0, 0.8, 3.0, 1.3, 0.8, col_mat)
    return obj, col


# =============================================================================
# 9. Bird_Sky_Flock — Sculpted Aerodynamic Black Kite / Coastal Seagull
#    (Wings span along +/- X for Mode 15.0 GPU Wingbeat! Head faces Blender -Y -> Engine +Z!)
# =============================================================================
def build_bird_sky_flock(mat):
    bm = bmesh.new()
    uv_layer = get_uv_layer(bm)
    tx, ty = TILE_BIRD_FEATHER
    pad = 0.015
    u0, v0 = tx * 0.25 + pad, ty * 0.25 + pad
    span = 0.25 - 2.0 * pad

    # Streamlined avian fuselage along Blender Y (head at -Y = engine +Z forward, tail at +Y!)
    body_pts = [
        Vector((0.0, -0.44, 0.01)),  # Beak tip
        Vector((0.0, -0.32, 0.03)),  # Head
        Vector((0.0, -0.16, 0.04)),  # Chest
        Vector((0.0, 0.08, 0.02)),   # Mid body
        Vector((0.0, 0.32, 0.01)),   # Tail base
    ]
    body_rads = [0.014, 0.052, 0.072, 0.056, 0.022]
    add_tube_path(bm, body_pts, body_rads, 6, TILE_BIRD_FEATHER)

    # Fanned aerodynamic V-tail
    t0 = bm.verts.new(Vector((-0.025, 0.28, 0.015)))
    t1 = bm.verts.new(Vector((0.025, 0.28, 0.015)))
    t2 = bm.verts.new(Vector((0.16, 0.56, 0.025)))
    t3 = bm.verts.new(Vector((0.0, 0.50, 0.018)))
    t4 = bm.verts.new(Vector((-0.16, 0.56, 0.025)))
    for tri in (
        (t0, t1, t3), (t1, t2, t3), (t0, t3, t4),
        (t0, t3, t1), (t1, t3, t2), (t0, t4, t3),
    ):
        try:
            f = bm.faces.new(tri)
            for loop in f.loops:
                loop[uv_layer].uv = (u0 + 0.5 * span, v0 + 0.88 * span)
        except ValueError:
            pass

    # Multi-segment cambered gull/kite M-arch swept Left (-X) & Right (+X) wings (1.68m total wingspan!)
    stations = [
        (0.05, -0.20, 0.14, 0.03),
        (0.28, -0.24, 0.11, 0.12),
        (0.54, -0.14, 0.15, 0.08),
        (0.84, 0.08, 0.22, -0.02),
    ]
    for sign in (-1.0, 1.0):
        rows = []
        for idx, (x_abs, y_lead, y_trail, z_arch) in enumerate(stations):
            v_frac = idx / float(len(stations) - 1)
            x = sign * x_abs
            v_l = bm.verts.new(Vector((x, y_lead, z_arch)))
            v_m = bm.verts.new(Vector((x, (y_lead + y_trail) * 0.45, z_arch + 0.018)))
            v_t = bm.verts.new(Vector((x, y_trail, z_arch - 0.012)))
            rows.append((v_l, v_m, v_t, v_frac))
        for i in range(len(rows) - 1):
            l0, m0, t0_, v0f = rows[i]
            l1, m1, t1_, v1f = rows[i + 1]
            for quad in ((l0, l1, m1, m0), (m0, m1, t1_, t0_)):
                for face_v in (quad, (quad[0], quad[3], quad[2], quad[1])):
                    try:
                        f = bm.faces.new(face_v)
                        for loop in f.loops:
                            loop[uv_layer].uv = (u0 + 0.5 * span, v0 + (v0f + v1f) * 0.5 * span)
                    except ValueError:
                        pass

    return finalize_bmesh_object("Bird_Sky_Flock", bm, mat, smooth=True)


# =============================================================================
# EEVEE Studio Showcase Render (Visual Verification Gate!)
# =============================================================================
def render_eevee_studio_preview(hero_objs):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1440
    scene.render.resolution_y = 820
    scene.render.filepath = PREVIEW_PATH
    scene.render.image_settings.file_format = "PNG"

    world = bpy.data.worlds.new("StudioSky")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (0.48, 0.72, 0.96, 1.0)
        bg.inputs["Strength"].default_value = 1.15

    # Studio ground pad
    bm_g = bmesh.new()
    bmesh.ops.create_grid(bm_g, x_segments=1, y_segments=1, size=90.0)
    g_mat = bpy.data.materials.new("PreviewGround")
    g_mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.28, 0.42, 0.22, 1.0)
    g_mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.95
    ground = finalize_bmesh_object("_Preview_Ground", bm_g, g_mat, smooth=False)
    ground.location = (0.0, 0.0, -0.02)

    # Arrange studio copies neatly in a panoramic showcase lineup (keep originals untouched at origin!)
    placements = {
        "Tree_Mango_Banyan_HD": ((-15.5, 0.0, 0.0), 1.0),
        "Tree_Krishnachura_HD": ((-7.5, 0.0, 0.0), 1.0),
        "Tree_Coconut_Palm_HD": ((-1.0, 0.0, 0.0), 1.0),
        "Tree_Jungle_Canopy_HD": ((7.5, 2.0, 0.0), 0.78),
        "Jungle_Bamboo_Grove": ((14.5, -1.0, 0.0), 1.0),
        "Field_Banana_Shrub_Cluster": ((-11.5, -6.5, 0.0), 1.15),
        "Coastal_Beach_Boat_Props": ((4.0, -7.2, 0.0), 1.0),
        "Bird_Sky_Flock": ((0.0, -6.0, 6.2), 2.4),  # Scaled 2.4x in preview so silhouette is clearly inspectable!
        "Mountain_Peak_Ridge": ((0.0, 56.0, 0.0), 0.55),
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
            # Show 2 extra birds flanking the sky showcase!
            if obj.name == "Bird_Sky_Flock":
                for bx, bz in [(-5.5, 7.6), (5.5, 7.2)]:
                    b2 = obj.copy()
                    b2.data = obj.data
                    b2.location = (bx, -4.5, bz)
                    b2.scale = (2.2, 2.2, 2.2)
                    b2.rotation_euler = (0.12, -0.22 if bx < 0 else 0.22, 0.4 if bx < 0 else -0.4)
                    b2.hide_render = False
                    bpy.context.collection.objects.link(b2)
                    temp_objs.append(b2)

    # Golden sunlight key + sky fill
    sun_d = bpy.data.lights.new("SunKey", type="SUN")
    sun_d.energy = 4.2
    sun_d.color = (1.0, 0.94, 0.84)
    sun = bpy.data.objects.new("SunKey", sun_d)
    sun.rotation_euler = (math.radians(48), math.radians(15), math.radians(-35))
    bpy.context.collection.objects.link(sun)
    temp_objs.append(sun)

    cam_d = bpy.data.cameras.new("PreviewCam")
    cam_d.lens = 36.0
    cam_d.clip_end = 300.0
    cam = bpy.data.objects.new("PreviewCam", cam_d)
    cam.location = (0.0, -34.0, 9.2)
    direction = Vector((0.0, 2.0, 5.2)) - cam.location
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam)
    scene.camera = cam
    temp_objs.append(cam)

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka Nature HD] Rendered EEVEE showcase -> {PREVIEW_PATH}")

    for t in temp_objs:
        bpy.data.objects.remove(t, do_unlink=True)
    for obj in hero_objs:
        obj.hide_render = False


def main():
    clear_scene()
    img_a, img_orm, img_e = generate_nature_pbr_atlas(1024)
    mat = make_atlas_material(img_a, img_orm, img_e)
    col_mat = make_collider_mat()

    t_banyan, c_banyan = build_tree_mango_banyan_hd(mat, col_mat)
    t_krishna, c_krishna = build_tree_krishnachura_hd(mat, col_mat)
    t_palm, c_palm = build_tree_coconut_palm_hd(mat, col_mat)
    t_jungle, c_jungle = build_tree_jungle_canopy_hd(mat, col_mat)
    t_bamboo, c_bamboo = build_jungle_bamboo_grove(mat, col_mat)
    t_banana = build_field_banana_shrub_cluster(mat)
    m_peak, c_peak = build_mountain_peak_ridge(mat, col_mat)
    p_boat, c_boat = build_coastal_beach_boat_props(mat, col_mat)
    p_bird = build_bird_sky_flock(mat)

    hero_objs = [t_banyan, t_krishna, t_palm, t_jungle, t_bamboo, t_banana, m_peak, p_boat, p_bird]
    col_objs = [c_banyan, c_krishna, c_palm, c_jungle, c_bamboo, c_peak, c_boat]

    for o in hero_objs:
        print(f"[Dhaka Nature HD] {o.name:28s} -> {len(o.data.vertices):4d} verts | {len(o.data.polygons):4d} polys")

    # Render EEVEE Visual Audit preview BEFORE exporting clean GLB!
    render_eevee_studio_preview(hero_objs)

    # Export clean, ultra-compact GLB with zero warnings
    bpy.ops.object.select_all(action="DESELECT")
    for o in hero_objs + col_objs:
        o.select_set(True)

    out_glb = os.path.join(OUT_MODEL_DIR, "dhaka_nature_hd.glb")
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
    print(f"[Dhaka Nature HD] Exported {out_glb} ({os.path.getsize(out_glb)/1024:.1f} KB)")


if __name__ == "__main__":
    main()
